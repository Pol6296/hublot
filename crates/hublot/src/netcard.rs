//! Cartes réseau de Windows : lecture de leur configuration IPv4, et écriture par `netsh`.
//!
//! Lecture : le registre dit ce que Windows garde après un redémarrage, même carte débranchée ;
//! `GetAdaptersAddresses` dit ce qui est en service, DHCP compris. Aucun droit n'est demandé.
//!
//! Écriture : `netsh`, livré avec Windows. L'API IP Helper crée des adresses qui disparaissent au
//! redémarrage et ne sait pas revenir au DHCP. Son texte, traduit par Windows, n'est jamais lu :
//! son code de sortie dit si l'étape est passée, et la carte est relue ensuite.
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use hublot_core::netprofile::{Address, Card, Live, Machine, NetConfig, Step};
use uuid::Uuid;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, IF_TYPE_ETHERNET_CSMACD,
    IF_TYPE_IEEE80211, IP_ADAPTER_ADDRESSES_LH, IP_ADAPTER_IPV4_ENABLED,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{
    IpDadStateDeprecated, IpDadStateDuplicate, IpDadStatePreferred, IpPrefixOriginManual, AF_INET, SOCKADDR_IN, SOCKET_ADDRESS,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_LOCAL_MACHINE, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

const INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Une étape de netsh dure moins d'une seconde ; au-delà, elle est bloquée.
const STEP_TIMEOUT: Duration = Duration::from_secs(20);

// ---------- Lecture ----------

/// Valeurs du registre pour une carte, telles quelles.
#[derive(Debug, Default)]
struct Stored {
    dhcp: bool,
    ips: Vec<String>,
    masks: Vec<String>,
    gateways: Vec<String>,
    dns: String,
}

impl Stored {
    /// Configuration enregistrée, et si elle dit tout.
    fn config(&self) -> (NetConfig, bool) {
        let real = |v: &[String]| v.iter().filter(|s| !s.is_empty() && *s != "0.0.0.0").cloned().collect::<Vec<_>>();
        let mut config = NetConfig::default();
        let servers: Vec<_> = self.dns.split([' ', ',', ';']).filter(|s| !s.is_empty()).collect();
        config.dns = servers.iter().filter_map(|s| s.parse().ok()).collect();
        let mut exact = config.dns.len() == servers.len();
        // En DHCP, d'anciennes adresses fixes peuvent traîner dans le registre sans servir.
        if !self.dhcp {
            for (ip, mask) in self.ips.iter().zip(&self.masks).filter(|(ip, _)| !ip.is_empty() && *ip != "0.0.0.0") {
                match (ip.parse(), mask.parse::<Ipv4Addr>().map(Ipv4Addr::to_bits)) {
                    (Ok(ip), Ok(m)) if m.leading_ones() + m.trailing_zeros() >= 32 => {
                        config.addresses.push(Address { ip, prefix: m.leading_ones() as u8 })
                    }
                    _ => exact = false,
                }
            }
            let gateways = real(&self.gateways);
            config.gateway = gateways.first().and_then(|g| g.parse().ok());
            // Sans adresse fixe, `NetConfig` se lirait comme du DHCP.
            exact &= !config.addresses.is_empty() && gateways.len() <= 1 && config.gateway.is_some() == (gateways.len() == 1);
        }
        (config, exact)
    }
}

fn value(card: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(format!(r"{INTERFACES}\{card}")), HSTRING::from(name));
    let mut size = 0u32;
    // SAFETY : premier appel sans tampon, pour la taille ; le second reçoit un tampon de cette taille.
    unsafe {
        if RegGetValueW(HKEY_LOCAL_MACHINE, &path, &name, kind, None, None, Some(&mut size)) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let r = RegGetValueW(HKEY_LOCAL_MACHINE, &path, &name, kind, None, Some(buf.as_mut_ptr().cast()), Some(&mut size));
        buf.truncate(size as usize);
        (r == ERROR_SUCCESS).then_some(buf)
    }
}

/// Texte ou liste de textes : des chaînes terminées par un zéro.
fn strings(card: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Vec<String> {
    let bytes = value(card, name, kind).unwrap_or_default();
    let units: Vec<u16> = bytes.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    let mut list: Vec<String> = units.split(|u| *u == 0).map(|s| String::from_utf16_lossy(s).trim().to_string()).collect();
    while list.last().is_some_and(String::is_empty) {
        list.pop();
    }
    list
}

/// « 0 », ou rien : Windows choisit la métrique lui-même.
fn chosen(metric: &str) -> bool {
    metric.parse::<u32>().is_ok_and(|m| m != 0)
}

fn stored(card: &str) -> Stored {
    Stored {
        dhcp: value(card, "EnableDHCP", RRF_RT_REG_DWORD).is_some_and(|b| b.iter().any(|x| *x != 0)),
        ips: strings(card, "IPAddress", RRF_RT_REG_MULTI_SZ),
        masks: strings(card, "SubnetMask", RRF_RT_REG_MULTI_SZ),
        gateways: strings(card, "DefaultGateway", RRF_RT_REG_MULTI_SZ),
        dns: strings(card, "NameServer", RRF_RT_REG_SZ).join(" "),
    }
}

/// SAFETY : `a` vient de `GetAdaptersAddresses`, son tampon est vivant.
unsafe fn ipv4(a: &SOCKET_ADDRESS) -> Option<Ipv4Addr> {
    let s = a.lpSockaddr.cast::<SOCKADDR_IN>().as_ref()?;
    (s.sin_family == AF_INET).then(|| Ipv4Addr::from(s.sin_addr.S_un.S_addr.to_ne_bytes()))
}

/// Parcourt une liste chaînée de Windows.
/// SAFETY : `first` et ses suivants sont vivants pendant tout le parcours.
unsafe fn chain<T: Copy>(first: *mut T, next: impl Fn(&T) -> *mut T) -> Vec<T> {
    let (mut out, mut p) = (vec![], first);
    while let Some(x) = p.as_ref() {
        out.push(*x);
        p = next(x);
    }
    out
}

/// Cartes Ethernet et Wi-Fi qui parlent IPv4, les branchées d'abord. Les tunnels n'y sont pas ;
/// un VPN qui se présente comme une carte Ethernet, si : rien de sûr ne le distingue.
pub fn cards() -> Result<Vec<Card>> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    // Tampon de mots de 8 octets : les structures de Windows y sont alignées.
    let mut buf: Vec<u64> = vec![0; 2048];
    let mut code = ERROR_BUFFER_OVERFLOW.0;
    for _ in 0..4 {
        let mut size = (buf.len() * 8) as u32;
        // SAFETY : `buf` a bien la taille annoncée.
        code = unsafe { GetAdaptersAddresses(AF_INET.0.into(), flags, None, Some(buf.as_mut_ptr().cast()), &mut size) };
        if code != ERROR_BUFFER_OVERFLOW.0 {
            break;
        }
        // Une carte peut arriver entre deux appels : un peu de marge.
        buf = vec![0; size as usize / 8 + 512];
    }
    if code == ERROR_NO_DATA.0 {
        return Ok(vec![]);
    }
    if code != 0 {
        bail!("{}", tr!("Windows ne donne pas la liste des cartes réseau (code {})", code));
    }
    // SAFETY : l'appel a réussi, la liste chaînée est dans `buf`, vivant jusqu'à la fin.
    let mut cards: Vec<Card> =
        unsafe { chain(buf.as_mut_ptr().cast(), |a: &IP_ADAPTER_ADDRESSES_LH| a.Next).iter().filter_map(|a| card(a)).collect() };
    // « Connexion au réseau local* 1 » : carte interne du Wi-Fi, que Windows cache aussi. Il refuse
    // l'astérisque dans un nom choisi à la main.
    cards.retain(|c| !c.name.contains('*'));
    cards.sort_by_key(|c| (!c.connected, c.live.gateways.is_empty(), c.name.to_lowercase()));
    Ok(cards)
}

/// SAFETY : `a` vient de `GetAdaptersAddresses`, son tampon est vivant.
unsafe fn card(a: &IP_ADAPTER_ADDRESSES_LH) -> Option<Card> {
    let usual = matches!(a.IfType, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211);
    if !usual || a.Anonymous2.Flags & IP_ADAPTER_IPV4_ENABLED == 0 {
        return None;
    }
    let guid = a.AdapterName.to_string().ok()?;
    let id = Uuid::parse_str(&guid).ok()?;
    let (config, mut exact) = stored(&guid).config();
    let metric = config.gateway.is_some() && strings(&guid, "DefaultGatewayMetric", RRF_RT_REG_MULTI_SZ).iter().any(|m| chosen(m));
    let mut live = Live::default();
    for u in chain(a.FirstUnicastAddress, |u| u.Next) {
        let Some(ip) = ipv4(&u.Address) else { continue };
        if u.DadState == IpDadStateDuplicate {
            live.conflicts.push(ip);
        } else if u.DadState == IpDadStatePreferred || u.DadState == IpDadStateDeprecated {
            live.addresses.push(Address { ip, prefix: u.OnLinkPrefixLength });
        }
        // Adresse fixe ajoutée à côté du DHCP : le registre ne la montre pas clairement.
        exact &= !(config.dhcp() && u.PrefixOrigin == IpPrefixOriginManual);
    }
    live.gateways = chain(a.FirstGatewayAddress, |g| g.Next).iter().filter_map(|g| ipv4(&g.Address)).collect();
    live.dns = chain(a.FirstDnsServerAddress, |d| d.Next).iter().filter_map(|d| ipv4(&d.Address)).collect();
    let connected = a.OperStatus == IfOperStatusUp;
    if !connected {
        // Restes du dernier branchement.
        live = Live::default();
    }
    let text = |p: windows::core::PWSTR| if p.is_null() { String::new() } else { String::from_utf16_lossy(p.as_wide()) };
    let index = a.Anonymous1.Anonymous.IfIndex;
    Some(Card { id, index, name: text(a.FriendlyName), description: text(a.Description), connected, config, exact, metric, live })
}

// ---------- Écriture ----------

/// Dossier System32, demandé à Windows : ni le PATH ni une variable d'environnement ne le détournent.
pub fn system_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    // SAFETY : la taille passée est celle du tampon.
    let n = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    (n > 0 && n < buf.len()).then(|| String::from_utf16_lossy(&buf[..n]).into())
}

/// Lance netsh par son chemin complet, sans rien reprendre de l'environnement de l'appelant.
fn netsh(system: &Path, args: &[String]) -> bool {
    let windows = system.parent().unwrap_or(system);
    let child = Command::new(system.join("netsh.exe"))
        .args(args)
        .current_dir(system)
        .env_clear()
        .env("SystemRoot", windows)
        .env("windir", windows)
        .env("PATH", system)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let Ok(mut child) = child else { return false };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() < STEP_TIMEOUT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Le vrai Windows. `run` demande les droits d'administrateur.
pub struct Windows {
    system: PathBuf,
}

impl Windows {
    /// `None` : netsh n'est pas là.
    pub fn new() -> Option<Self> {
        system_dir().filter(|d| d.join("netsh.exe").is_file()).map(|system| Self { system })
    }
}

impl Machine for Windows {
    fn read(&mut self, id: Uuid) -> Option<Card> {
        cards().ok()?.into_iter().find(|c| c.id == id)
    }

    fn run(&mut self, id: Uuid, step: &Step) -> bool {
        if cfg!(test) {
            panic!("aucun essai ne règle une vraie carte");
        }
        // Index relu à chaque étape : il change quand une carte est retirée puis remise.
        let Ok(cards) = cards() else { return false };
        let Some(index) = index_of(&cards, id) else { return false };
        netsh(&self.system, &step.netsh(index))
    }

    fn wait(&mut self) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Index de la carte ; rien si une autre carte porte ce nombre pour nom, car netsh pourrait la choisir.
fn index_of(cards: &[Card], id: Uuid) -> Option<u32> {
    let index = cards.iter().find(|c| c.id == id)?.index;
    (!cards.iter().any(|c| c.id != id && c.name.trim() == index.to_string())).then_some(index)
}

/// Texte terminé par un zéro, pour Windows.
pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}

pub fn pcwstr(s: &[u16]) -> PCWSTR {
    PCWSTR(s.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(dhcp: bool, ips: &[&str], masks: &[&str], gateways: &[&str], dns: &str) -> Stored {
        let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Stored { dhcp, ips: list(ips), masks: list(masks), gateways: list(gateways), dns: dns.into() }
    }

    #[test]
    fn registre_en_dhcp() {
        let (c, exact) = stored(true, &[], &[], &[], "").config();
        assert!(exact && c == NetConfig::default());
        // Reste d'une ancienne adresse fixe : elle ne sert plus.
        let (c, exact) = stored(true, &["10.0.0.5"], &["255.0.0.0"], &["10.0.0.1"], "8.8.8.8,8.8.4.4").config();
        assert!(exact && c.dhcp() && c.gateway.is_none());
        assert_eq!(c.dns, [Ipv4Addr::new(8, 8, 8, 8), Ipv4Addr::new(8, 8, 4, 4)]);
    }

    #[test]
    fn registre_en_adresse_fixe() {
        let (c, exact) =
            stored(false, &["10.0.0.5", "192.168.1.9"], &["255.0.0.0", "255.255.255.0"], &["10.0.0.1"], "1.1.1.1 1.0.0.1").config();
        assert!(exact);
        assert_eq!(c.addresses.iter().map(|a| a.prefix).collect::<Vec<_>>(), [8, 24]);
        assert_eq!((c.gateway, c.dns.len()), (Some(Ipv4Addr::new(10, 0, 0, 1)), 2));
        let (c, exact) = stored(false, &["10.0.0.5"], &["255.0.0.0"], &["", "0.0.0.0"], "").config();
        assert!(exact && c.gateway.is_none());
    }

    #[test]
    fn metrique_choisie_a_la_main() {
        assert_eq!(["", "0", "25"].map(chosen), [false, false, true]);
    }

    /// Ce que Hublot ne saurait pas remettre est signalé.
    #[test]
    fn registre_particulier() {
        for s in [
            stored(false, &[], &[], &[], ""),
            stored(false, &["0.0.0.0"], &["0.0.0.0"], &[], ""),
            stored(false, &["10.0.0.5"], &["255.0.255.0"], &[], ""),
            stored(false, &["10.0.0.5"], &["255.0.0.0"], &["10.0.0.1", "10.0.0.2"], ""),
            stored(true, &[], &[], &[], "8.8.8.8 dns.local"),
        ] {
            assert!(!s.config().1, "{s:?}");
        }
    }

    #[test]
    fn carte_nommee_comme_un_index() {
        let card = |id, index, name: &str| Card {
            id: Uuid::from_u128(id),
            index,
            name: name.into(),
            description: String::new(),
            connected: true,
            config: NetConfig::default(),
            exact: true,
            metric: false,
            live: Live::default(),
        };
        let id = Uuid::from_u128(1);
        assert_eq!(index_of(&[card(1, 12, "Wi-Fi"), card(2, 7, "Ethernet")], id), Some(12));
        assert_eq!(index_of(&[card(1, 12, "Wi-Fi"), card(2, 7, "12")], id), None);
        assert_eq!(index_of(&[card(2, 7, "Ethernet")], id), None);
    }

    #[test]
    fn netsh_vient_de_system32() {
        let dir = system_dir().unwrap();
        assert!(dir.is_absolute() && dir.join("netsh.exe").is_file());
    }

    /// Lecture seule du vrai PC : `cargo test -p hublot vraies_cartes -- --ignored --nocapture`.
    #[test]
    #[ignore = "lit les vraies cartes réseau, sans rien changer"]
    fn vraies_cartes_lues() {
        let list = cards().unwrap();
        for c in &list {
            println!("{c:#?}");
        }
        assert!(list.iter().all(|c| !c.name.is_empty() && !c.name.contains('*') && c.index > 0));
        let show = |what: &str| netsh(&system_dir().unwrap(), &["interface", "ipv4", "show", what].map(String::from));
        assert!(show("interfaces"), "netsh marche sans l'environnement de l'appelant");
        assert!(!show("nimportequoi"), "un refus se voit au code de sortie");
    }
}
