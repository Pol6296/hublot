//! Scanner réseau : plages d'adresses, découverte (ping ICMP puis TCP),
//! nom, MAC, fabricant, ports ouverts. Tourne en tâche de fond avec un
//! parallélisme borné, annulable, résultats envoyés au fil de l'eau.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};

use crate::icmp;
use crate::model::Protocol;
use crate::tools::Subnet;

/// Nombre maximal d'adresses par scan.
pub const MAX_ADDRESSES: usize = 65_536;
/// Fils de découverte simultanés.
pub const THREADS: usize = 64;
/// Ports testés en même temps sur un équipement pendant un scan de plage.
const PORT_THREADS: usize = 4;
/// Connexions simultanées vers un seul hôte.
pub const HOST_THREADS: usize = 256;

/// Préréglages de ports (libellé, liste).
pub const PRESETS: [(&str, &str); 5] = [
    (msg!("Rapide"), "21, 22, 23, 25, 53, 80, 135, 139, 443, 445, 3389, 5900, 8080, 8443"),
    (msg!("Ports les plus utilisés"), COMMON),
    (msg!("Web"), "80, 443, 8000, 8008, 8080, 8443, 8888, 9443"),
    (msg!("Windows"), "135, 139, 445, 3389, 5985, 5986"),
    (msg!("Tous les ports"), "1-65535"),
];

/// Services courants des systèmes, serveurs, bases de données, NAS, sauvegardes,
/// hyperviseurs, imprimantes, caméras et équipements réseau.
const COMMON: &str = "20-23, 25, 53, 80, 81, 88, 110, 111, 119, 123, 135, 139, 143, 161, 179, 389, 427, 443-445, 465, 500, 502, 514, 515, \
    543, 548, 554, 587, 593, 623, 631, 636, 873, 902, 990, 993, 995, 1080, 1194, 1433, 1434, 1521, 1723, 1812, 1883, 2049, 2082, 2083, \
    2179, 2222, 2375, 2376, 3000, 3128, 3260, 3268, 3269, 3306, 3389, 4443, 4444, 5000, 5001, 5060, 5061, 5432, 5480, 5601, 5631, 5672, \
    5900, 5901, 5985, 5986, 6379, 6443, 7070, 7547, 8000, 8006, 8008, 8009, 8080, 8081, 8083, 8086, 8088, 8123, 8291, 8443, 8530, 8531, \
    8728, 8834, 8883, 8888, 9000, 9090, 9100, 9200, 9392, 9398, 9401, 9419, 9443, 10000, 10050, 10051, 15672, 17988, 27017, 32400, 49152";

/// Liste de ports par défaut.
pub fn default_ports() -> &'static str {
    PRESETS[0].1
}

// ---------- Plages ----------

fn parse_ip(s: &str, line: usize) -> Result<Ipv4Addr> {
    s.trim().parse().with_context(|| tr!("ligne {line} : adresse IPv4 invalide « {} »", s.trim(), line = line))
}

/// Lit les plages, une par ligne (virgules et points-virgules acceptés aussi) :
/// `192.168.1.0/24`, `10.0.0.1-10.0.0.50`, `10.0.0.1-50`, adresse seule.
/// Les doublons sont retirés, l'ordre est conservé.
pub fn parse_ranges(text: &str) -> Result<Vec<Ipv4Addr>> {
    let mut spans: Vec<(u32, u32)> = Vec::new();
    let mut total: u64 = 0;
    for (n, raw) in text.lines().enumerate() {
        let line = n + 1;
        for part in raw.split([',', ';']).map(str::trim).filter(|p| !p.is_empty() && !p.starts_with('#')) {
            let (a, b) = if part.contains('/') {
                let s = Subnet::parse(part).map_err(|e| anyhow::anyhow!("ligne {line} : {e}"))?;
                (u32::from(s.first), u32::from(s.last))
            } else if let Some((a, b)) = part.split_once('-') {
                let start = parse_ip(a, line)?;
                let b = b.trim();
                let end = if b.contains('.') {
                    parse_ip(b, line)?
                } else {
                    let last: u8 = b.parse().with_context(|| tr!("ligne {line} : fin de plage invalide « {b} »", line = line, b = b))?;
                    let o = start.octets();
                    Ipv4Addr::new(o[0], o[1], o[2], last)
                };
                let (a, b) = (u32::from(start), u32::from(end));
                if b < a {
                    bail!(tr!("ligne {line} : plage inversée « {part} »", line = line, part = part));
                }
                (a, b)
            } else {
                let ip = u32::from(parse_ip(part, line)?);
                (ip, ip)
            };
            total += (b - a) as u64 + 1;
            if total > MAX_ADDRESSES as u64 {
                bail!(tr!(
                    "plage trop grande : plus de {MAX_ADDRESSES} adresses (ligne {line})",
                    MAX_ADDRESSES = MAX_ADDRESSES,
                    line = line
                ));
            }
            spans.push((a, b));
        }
    }
    if spans.is_empty() {
        bail!(tr!("aucune plage à scanner"));
    }
    let mut seen = HashSet::new();
    Ok(spans.into_iter().flat_map(|(a, b)| a..=b).filter(|ip| seen.insert(*ip)).map(Ipv4Addr::from).collect())
}

// ---------- Fabricants ----------

/// Petite table OUI (3 premiers octets de la MAC) des fabricants courants.
const OUI: &[([u8; 3], &str)] = &[
    ([0x00, 0x00, 0x0C], "Cisco"),
    ([0x00, 0x40, 0x96], "Cisco"),
    ([0x00, 0x00, 0x48], "Epson"),
    ([0x00, 0x00, 0x74], "Ricoh"),
    ([0x00, 0x00, 0x85], "Canon"),
    ([0x00, 0x00, 0xAA], "Xerox"),
    ([0x00, 0x03, 0x93], "Apple"),
    ([0x00, 0x0A, 0x95], "Apple"),
    ([0x00, 0x05, 0x69], "VMware"),
    ([0x00, 0x0C, 0x29], "VMware"),
    ([0x00, 0x50, 0x56], "VMware"),
    ([0x00, 0x05, 0x85], "Juniper"),
    ([0x00, 0x05, 0x5D], "D-Link"),
    ([0x00, 0x09, 0x0F], "Fortinet"),
    ([0x00, 0x09, 0x5B], "Netgear"),
    ([0x00, 0x0B, 0x86], "Aruba"),
    ([0x00, 0x0C, 0x42], "MikroTik"),
    ([0x4C, 0x5E, 0x0C], "MikroTik"),
    ([0x00, 0x0D, 0xB9], "PC Engines"),
    ([0x00, 0x0E, 0x58], "Sonos"),
    ([0x00, 0x0E, 0x8C], "Siemens"),
    ([0x00, 0x11, 0x32], "Synology"),
    ([0x00, 0x08, 0x9B], "QNAP"),
    ([0x24, 0x5E, 0xBE], "QNAP"),
    ([0x00, 0x14, 0x22], "Dell"),
    ([0xB8, 0xAC, 0x6F], "Dell"),
    ([0x00, 0x15, 0x5D], "Microsoft Hyper-V"),
    ([0x00, 0x15, 0x6D], "Ubiquiti"),
    ([0x04, 0x18, 0xD6], "Ubiquiti"),
    ([0x24, 0xA4, 0x3C], "Ubiquiti"),
    ([0xF0, 0x9F, 0xC2], "Ubiquiti"),
    ([0x00, 0x17, 0x88], "Philips Hue"),
    ([0x00, 0x1A, 0x8C], "Sophos"),
    ([0x00, 0x1B, 0x17], "Palo Alto Networks"),
    ([0x00, 0x1B, 0x21], "Intel"),
    ([0x00, 0x1C, 0x42], "Parallels"),
    ([0x00, 0x1F, 0x29], "HP"),
    ([0x3C, 0xD9, 0x2B], "HP"),
    ([0x00, 0x20, 0x00], "Lexmark"),
    ([0x00, 0x24, 0xD4], "Freebox"),
    ([0x00, 0x07, 0xCB], "Freebox"),
    ([0x00, 0x25, 0x90], "Supermicro"),
    ([0xAC, 0x1F, 0x6B], "Supermicro"),
    ([0x00, 0x40, 0x8C], "Axis"),
    ([0xAC, 0xCC, 0x8E], "Axis"),
    ([0x00, 0x80, 0x77], "Brother"),
    ([0x00, 0x80, 0xF4], "Schneider Electric"),
    ([0x00, 0xA0, 0xC5], "Zyxel"),
    ([0x00, 0xC0, 0xEE], "Kyocera"),
    ([0x00, 0xE0, 0xFC], "Huawei"),
    ([0x08, 0x00, 0x27], "VirtualBox"),
    ([0x14, 0xCC, 0x20], "TP-Link"),
    ([0x50, 0xC7, 0xBF], "TP-Link"),
    ([0xF4, 0xF2, 0x6D], "TP-Link"),
    ([0x44, 0x19, 0xB6], "Hikvision"),
    ([0x52, 0x54, 0x00], "QEMU / KVM"),
    ([0xB8, 0x27, 0xEB], "Raspberry Pi"),
    ([0xDC, 0xA6, 0x32], "Raspberry Pi"),
    ([0xE4, 0x5F, 0x01], "Raspberry Pi"),
    ([0xF4, 0xF5, 0xD8], "Google"),
];

/// Fabricant d'après la MAC, s'il est dans la table intégrée.
pub fn vendor(mac: &[u8; 6]) -> Option<&'static str> {
    OUI.iter().find(|(p, _)| p[..] == mac[..3]).map(|(_, v)| *v)
}

// ---------- Équipements ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub ip: Ipv4Addr,
    pub name: Option<String>,
    pub mac: Option<[u8; 6]>,
    pub vendor: Option<&'static str>,
    /// Temps de réponse (ping, sinon connexion TCP), en ms.
    pub rtt: Option<u32>,
    pub open_ports: Vec<u16>,
    /// Ce que le service annonce de lui-même (port, texte) : version SSH,
    /// titre de page web…
    pub banners: Vec<(u16, String)>,
}

impl Device {
    pub fn banner(&self, port: u16) -> Option<&str> {
        self.banners.iter().find(|(p, _)| *p == port).map(|(_, b)| b.as_str())
    }
}

/// Ports où un serveur HTTP est attendu : les seuls à qui l'on envoie une requête
/// (écrire sur un port inconnu peut, par exemple, faire imprimer une page).
const HTTP_PORTS: [u16; 7] = [80, 5985, 8000, 8008, 8080, 8081, 8888];
/// Ports où le serveur parle le premier : on ne fait qu'écouter.
const TALKING_PORTS: [u16; 10] = [21, 22, 23, 25, 110, 143, 587, 2222, 3306, 5900];

/// Lit ce que le service d'un port ouvert annonce.
fn identify(stream: &mut TcpStream, ip: Ipv4Addr, port: u16, timeout: Duration) -> Option<String> {
    use std::io::{Read, Write};
    let http = HTTP_PORTS.contains(&port);
    if !http && !TALKING_PORTS.contains(&port) {
        return None;
    }
    let limit = Instant::now() + timeout.max(Duration::from_millis(800));
    if http {
        stream.set_write_timeout(Some(timeout)).ok()?;
        stream.write_all(format!("GET / HTTP/1.0\r\nHost: {ip}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    }
    let mut data = Vec::new();
    let mut buf = [0u8; 2048];
    while data.len() < 16_384 {
        let left = limit.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            break;
        }
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => data.extend_from_slice(&buf[..n]),
            _ => break,
        }
        // Une annonce tient en une ligne ; une page se lit jusqu'au titre.
        if !http || data.windows(8).any(|w| w.eq_ignore_ascii_case(b"</title>")) {
            break;
        }
    }
    let text = String::from_utf8_lossy(&data);
    if http {
        http_summary(&text)
    } else {
        clean(text.lines().next().unwrap_or_default())
    }
}

/// « Titre (serveur) » d'une réponse HTTP.
fn http_summary(resp: &str) -> Option<String> {
    let (head, body) = resp.split_once("\r\n\r\n").unwrap_or((resp, ""));
    let server =
        head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("server"))).and_then(|(_, v)| clean(v));
    let lower = body.to_ascii_lowercase();
    let title = lower.find("<title").and_then(|i| {
        let start = i + lower[i..].find('>')? + 1;
        let end = start + lower[start..].find("</title")?;
        clean(&body[start..end])
    });
    match (title, server) {
        (Some(t), Some(s)) => Some(format!("{t} ({s})")),
        (t, s) => t.or(s),
    }
}

/// Une ligne affichable, bornée : le texte vient d'une machine inconnue.
fn clean(s: &str) -> Option<String> {
    let s: String = s.chars().map(|c| if c.is_control() || c == '\u{fffd}' { ' ' } else { c }).collect();
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    (!s.is_empty()).then_some(s)
}

/// Nom du service habituel d'un port.
pub fn service(port: u16) -> Option<&'static str> {
    Some(match port {
        21 => "FTP",
        22 => "SSH",
        23 => "Telnet",
        25 => "SMTP",
        53 => "DNS",
        80 => "HTTP",
        135 => "RPC",
        139 => "NetBIOS",
        443 => "HTTPS",
        445 => "SMB",
        88 => "Kerberos",
        111 => "RPC (Unix)",
        110 => "POP3",
        143 => "IMAP",
        389 => "LDAP",
        502 => "Modbus",
        515 => tr!("Impression (LPD)"),
        554 => tr!("Vidéo (RTSP)"),
        587 | 465 => tr!("Envoi d'e-mails"),
        623 => "IPMI",
        631 => tr!("Impression (IPP)"),
        636 => "LDAPS",
        873 => "rsync",
        902 => "VMware",
        993 => "IMAPS",
        995 => "POP3S",
        1433 => "SQL Server",
        1521 => "Oracle",
        1723 => "VPN (PPTP)",
        2049 => "NFS",
        2179 => "Hyper-V",
        3260 => "iSCSI",
        3268 | 3269 => tr!("Catalogue global AD"),
        3306 => "MySQL / MariaDB",
        5000 | 5001 => tr!("Synology DSM, ou autre"),
        5060 | 5061 => tr!("Téléphonie (SIP)"),
        5432 => "PostgreSQL",
        6379 => "Redis",
        8006 => "Proxmox",
        8291 => "MikroTik (Winbox)",
        9100 => tr!("Impression directe"),
        9392 | 9398 | 9401 | 9419 => "Veeam",
        10050 | 10051 => "Zabbix",
        3389 => "RDP",
        5900 => "VNC",
        5985 => "WinRM",
        5986 => "WinRM (TLS)",
        8080 | 8000 | 8008 | 8888 => "HTTP (alt.)",
        8443 | 9443 => "HTTPS (alt.)",
        _ => return None,
    })
}

/// Protocole de fiche suggéré : RDP si 3389, SSH si 22, Web si 443/80,
/// VNC si 5900, PowerShell si 5985.
pub fn suggest_protocol(open_ports: &[u16]) -> Option<Protocol> {
    let has = |p: u16| open_ports.contains(&p);
    if has(3389) {
        Some(Protocol::Rdp)
    } else if has(22) {
        Some(Protocol::Ssh)
    } else if has(443) || has(80) {
        Some(Protocol::Web)
    } else if has(5900) {
        Some(Protocol::Vnc)
    } else if has(5985) {
        Some(Protocol::PowerShell)
    } else {
        None
    }
}

impl Device {
    /// Fiche prête à enregistrer (protocole suggéré, RDP par défaut).
    pub fn to_entry(&self, folder: &str) -> crate::Entry {
        let proto = suggest_protocol(&self.open_ports).unwrap_or(Protocol::Rdp);
        let name = self.name.clone().unwrap_or_else(|| self.ip.to_string());
        let mut e = crate::Entry::new(name, proto);
        e.folder = folder.to_string();
        e.host = match proto {
            Protocol::Web if self.open_ports.contains(&443) => format!("https://{}", self.ip),
            Protocol::Web => format!("http://{}", self.ip),
            _ => self.ip.to_string(),
        };
        let mut notes = tr!("Découvert par le scanner réseau. Ports ouverts : {}.", fmt_ports(&self.open_ports));
        if let Some(mac) = &self.mac {
            notes.push_str(&format!(" MAC : {}", icmp::fmt_mac(mac)));
            if let Some(v) = self.vendor {
                notes.push_str(&format!(" ({v})"));
            }
            notes.push('.');
        }
        e.notes = notes;
        e
    }
}

pub fn fmt_ports(ports: &[u16]) -> String {
    if ports.is_empty() {
        return tr!("aucun").into();
    }
    ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")
}

/// Texte venu du réseau : jamais interprété comme une formule par un tableur.
pub(crate) fn csv_text(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

/// Export CSV (séparateur `;` pour Excel en français).
pub fn devices_csv(devices: &[Device]) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    w.write_record(["IP", tr!("Nom"), "MAC", tr!("Fabricant"), tr!("Temps (ms)"), tr!("Ports ouverts"), tr!("Services")])?;
    for d in devices {
        w.write_record([
            d.ip.to_string(),
            csv_text(d.name.as_deref().unwrap_or_default()),
            d.mac.as_ref().map(icmp::fmt_mac).unwrap_or_default(),
            d.vendor.unwrap_or_default().to_string(),
            d.rtt.map(|r| r.to_string()).unwrap_or_default(),
            d.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(" "),
            csv_text(&d.banners.iter().map(|(p, b)| format!("{p} : {b}")).collect::<Vec<_>>().join(" | ")),
        ])?;
    }
    Ok(String::from_utf8(w.into_inner()?)?)
}

/// Sonde une adresse : ping puis ports TCP. `None` si rien ne répond.
pub fn probe(ip: Ipv4Addr, ports: &[u16], timeout: Duration, cancel: &AtomicBool) -> Option<Device> {
    let echo = icmp::ping(IpAddr::V4(ip), timeout).ok().flatten();
    let mut rtt = echo.map(|e| e.rtt_ms);
    // Une adresse muette coûte le délai entier pour chaque port : quelques-uns à la fois.
    let next = AtomicUsize::new(0);
    let work = || {
        let mut found: Vec<(u16, u32, Option<String>)> = Vec::new();
        while let (false, Some(&port)) = (cancel.load(Ordering::Relaxed), ports.get(next.fetch_add(1, Ordering::Relaxed))) {
            let t = Instant::now();
            if let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), timeout) {
                let ms = t.elapsed().as_millis() as u32;
                found.push((port, ms, identify(&mut s, ip, port, timeout)));
            }
        }
        found
    };
    let mut found = std::thread::scope(|s| {
        let others: Vec<_> = (1..PORT_THREADS.min(ports.len())).map(|_| s.spawn(work)).collect();
        let mut found = work();
        found.extend(others.into_iter().flat_map(|t| t.join().unwrap_or_default()));
        found
    });
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    found.sort_by_key(|f| f.0);
    rtt = rtt.or(found.iter().map(|f| f.1).min());
    let mut open_ports: Vec<u16> = found.iter().map(|f| f.0).collect();
    let banners: Vec<(u16, String)> = found.into_iter().filter_map(|(p, _, b)| Some((p, b?))).collect();
    if echo.is_none() && open_ports.is_empty() {
        return None;
    }
    open_ports.dedup();
    let mac = icmp::mac_address(ip);
    Some(Device { ip, name: icmp::reverse_dns(IpAddr::V4(ip)), vendor: mac.as_ref().and_then(vendor), mac, rtt, open_ports, banners })
}

/// Au-delà de ce nombre de ports, un scan de plage cherche d'abord les équipements.
pub const LONG_LIST: usize = 1025;
/// Équipements dont tous les ports sont testés en même temps.
const DEEP_HOSTS: usize = 4;

/// Teste `ports` sur un seul hôte, en parallèle ; `step` est appelé après chaque port.
fn open_ports(ip: Ipv4Addr, ports: &[u16], threads: usize, timeout: Duration, cancel: &AtomicBool, step: &(dyn Fn() + Sync)) -> Vec<u16> {
    let next = AtomicUsize::new(0);
    let open = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.min(ports.len()) {
            s.spawn(|| {
                while let (false, Some(&port)) = (cancel.load(Ordering::Relaxed), ports.get(next.fetch_add(1, Ordering::Relaxed))) {
                    if TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), timeout).is_ok() {
                        open.lock().unwrap().push(port);
                    }
                    step();
                }
            });
        }
    });
    let mut open = open.into_inner().unwrap();
    open.sort_unstable();
    open
}

/// Rappel appelé à chaque progrès (ex. : redessiner l'interface).
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// Un scan en cours ; les équipements trouvés arrivent sur `rx`.
pub struct Scan {
    pub rx: Receiver<Device>,
    pub total: usize,
    pub started: Instant,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    deep: Option<Arc<Deep>>,
}

/// Avancement de la seconde étape d'un scan en profondeur.
#[derive(Default)]
struct Deep {
    ports: usize,
    found: AtomicUsize,
    tested: AtomicUsize,
}

impl Scan {
    pub fn start(targets: Vec<Ipv4Addr>, ports: Vec<u16>, timeout: Duration, notify: Notify) -> Self {
        let (tx, rx) = channel();
        let total = targets.len();
        let done = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let targets = Arc::new(targets);
        let ports = Arc::new(ports);
        let next = Arc::new(AtomicUsize::new(0));
        let (d, c, f) = (done.clone(), cancel.clone(), finished.clone());
        std::thread::spawn(move || {
            let workers: Vec<_> = (0..THREADS.min(total.max(1)))
                .map(|_| {
                    let (targets, ports, next, done, cancel, tx, notify) =
                        (targets.clone(), ports.clone(), next.clone(), d.clone(), c.clone(), tx.clone(), notify.clone());
                    std::thread::spawn(move || loop {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&ip) = targets.get(i) else { break };
                        if let Some(dev) = probe(ip, &ports, timeout, &cancel) {
                            let _ = tx.send(dev);
                        }
                        done.fetch_add(1, Ordering::Relaxed);
                        notify();
                    })
                })
                .collect();
            for w in workers {
                let _ = w.join();
            }
            f.store(true, Ordering::SeqCst);
            notify();
        });
        Self { rx, total, started: Instant::now(), done, cancel, finished, deep: None }
    }

    /// Scan de tous les `ports` d'une seule adresse, en parallèle ; `total` et
    /// `done` comptent des ports. L'équipement arrive sur `rx` à la fin.
    pub fn start_host(ip: Ipv4Addr, ports: Vec<u16>, timeout: Duration, notify: Notify) -> Self {
        let (tx, rx) = channel();
        let total = ports.len();
        let done = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let (d, c, f) = (done.clone(), cancel.clone(), finished.clone());
        std::thread::spawn(move || {
            let step = || {
                if d.fetch_add(1, Ordering::Relaxed) % 64 == 0 {
                    notify();
                }
            };
            let open = open_ports(ip, &ports, HOST_THREADS, timeout, &c, &step);
            // Nom, MAC et annonces des seuls ports ouverts. Un scan annulé garde ce qu'il a trouvé.
            if let Some(dev) = probe(ip, &open, timeout.max(Duration::from_millis(500)), &AtomicBool::new(false)) {
                let _ = tx.send(dev);
            }
            f.store(true, Ordering::SeqCst);
            notify();
        });
        Self { rx, total, started: Instant::now(), done, cancel, finished, deep: None }
    }

    /// Longue liste de ports sur des plages : d'abord les équipements présents (ping et
    /// ports les plus utilisés), puis tous les `ports` de chacun. Les équipements arrivent
    /// sur `rx` une première fois dès qu'ils répondent, puis complétés.
    pub fn start_deep(targets: Vec<Ipv4Addr>, ports: Vec<u16>, timeout: Duration, notify: Notify) -> Self {
        let (tx, rx) = channel();
        let total = targets.len();
        let done = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let deep = Arc::new(Deep { ports: ports.len(), ..Default::default() });
        let (d, c, f, dp) = (done.clone(), cancel.clone(), finished.clone(), deep.clone());
        std::thread::spawn(move || {
            let common = crate::tools::parse_ports(COMMON).unwrap_or_default();
            let next = AtomicUsize::new(0);
            let alive = std::sync::Mutex::new(Vec::new());
            std::thread::scope(|s| {
                for _ in 0..THREADS.min(total) {
                    s.spawn(|| {
                        while let (false, Some(&ip)) = (c.load(Ordering::Relaxed), targets.get(next.fetch_add(1, Ordering::Relaxed))) {
                            if let Some(dev) = probe(ip, &common, timeout, &c) {
                                alive.lock().unwrap().push(dev.clone());
                                let _ = tx.send(dev);
                            }
                            d.fetch_add(1, Ordering::Relaxed);
                            notify();
                        }
                    });
                }
            });
            let mut alive = alive.into_inner().unwrap();
            alive.sort_by_key(|d| d.ip);
            dp.found.store(alive.len(), Ordering::Relaxed);
            let next = AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..DEEP_HOSTS.min(alive.len()) {
                    s.spawn(|| {
                        while let (false, Some(dev)) = (c.load(Ordering::Relaxed), alive.get(next.fetch_add(1, Ordering::Relaxed))) {
                            let step = || {
                                if dp.tested.fetch_add(1, Ordering::Relaxed) % 256 == 0 {
                                    notify();
                                }
                            };
                            let mut open = open_ports(dev.ip, &ports, HOST_THREADS / DEEP_HOSTS, timeout, &c, &step);
                            // Un port vu à la découverte n'est pas perdu si l'hôte sature ensuite.
                            open.extend(dev.open_ports.iter().filter(|p| ports.contains(p)));
                            open.sort_unstable();
                            open.dedup();
                            let mut full = dev.clone();
                            for &port in open.iter().filter(|p| dev.banner(**p).is_none()) {
                                if let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(dev.ip), port), timeout) {
                                    full.banners.extend(identify(&mut s, dev.ip, port, timeout).map(|b| (port, b)));
                                }
                            }
                            full.banners.retain(|(p, _)| open.contains(p));
                            full.banners.sort_by_key(|b| b.0);
                            full.open_ports = open;
                            let _ = tx.send(full);
                            notify();
                        }
                    });
                }
            });
            f.store(true, Ordering::SeqCst);
            notify();
        });
        Self { rx, total, started: Instant::now(), done, cancel, finished, deep: Some(deep) }
    }

    /// Seconde étape d'un scan en profondeur : (équipements, ports testés, ports à tester).
    pub fn deep_progress(&self) -> Option<(usize, usize, usize)> {
        let d = self.deep.as_ref()?;
        let found = d.found.load(Ordering::Relaxed);
        (found > 0).then(|| (found, d.tested.load(Ordering::Relaxed), found * d.ports))
    }

    /// Adresses (ou ports, pour un seul hôte) déjà sondées.
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed).min(self.total)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    #[test]
    fn ranges_cidr_excludes_network_and_broadcast() {
        let v = parse_ranges("192.168.1.0/24").unwrap();
        assert_eq!(v.len(), 254);
        assert_eq!(v[0], ip("192.168.1.1"));
        assert_eq!(v[253], ip("192.168.1.254"));
        assert_eq!(parse_ranges("10.0.0.7/32").unwrap(), [ip("10.0.0.7")]);
    }

    #[test]
    fn ranges_all_formats_and_dedup() {
        let v = parse_ranges("10.0.0.1-10.0.0.3\n10.0.0.2-5\n\n 172.16.0.9 ; 10.0.0.1").unwrap();
        assert_eq!(v, ["10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4", "10.0.0.5", "172.16.0.9"].map(ip));
        // Plage à cheval sur un octet.
        let v = parse_ranges("10.0.0.254-10.0.1.1").unwrap();
        assert_eq!(v.len(), 4);
        assert_eq!(v[2], ip("10.0.1.0"));
    }

    #[test]
    fn ranges_limits() {
        assert_eq!(parse_ranges("10.0.0.0/16").unwrap().len(), 65_534);
        assert_eq!(parse_ranges("10.0.0.0-10.0.255.255").unwrap().len(), MAX_ADDRESSES);
        let e = parse_ranges("10.0.0.0/15").unwrap_err().to_string();
        assert!(e.contains("trop grande"), "{e}");
        assert!(parse_ranges("10.0.0.0/16\n10.1.0.0/24").is_err());
        assert!(parse_ranges("10.0.0.0/8").is_err());
    }

    #[test]
    fn ranges_errors_are_french_with_line() {
        let e = parse_ranges("10.0.0.1\n10.0.0.9-3").unwrap_err().to_string();
        assert!(e.contains("ligne 2") && e.contains("inversée"), "{e}");
        let e = parse_ranges("serveur").unwrap_err().to_string();
        assert!(e.contains("adresse IPv4 invalide"), "{e}");
        assert!(parse_ranges("10.0.0.1-300").unwrap_err().to_string().contains("fin de plage"));
        assert!(parse_ranges("  \n").unwrap_err().to_string().contains("aucune plage"));
        assert!(parse_ranges("10.0.0.0/40").unwrap_err().to_string().contains("ligne 1"));
    }

    #[test]
    fn presets_parse() {
        for (_, list) in PRESETS {
            assert!(!crate::tools::parse_ports(list).unwrap().is_empty());
        }
        assert_eq!(crate::tools::parse_ports(default_ports()).unwrap().len(), 14);
        let common = crate::tools::parse_ports(COMMON).unwrap();
        assert!((100..=150).contains(&common.len()), "{}", common.len());
        // Tout ce que Hublot sait ouvrir ou nommer est cherché.
        assert!([22, 80, 443, 3389, 5001, 5900, 5985, 8006, 8080, 9419].iter().all(|p| common.contains(p)));
        assert_eq!(crate::tools::parse_ports(PRESETS[4].1).unwrap().len(), 65_535);
    }

    #[test]
    fn oui_lookup() {
        assert_eq!(vendor(&[0x00, 0x50, 0x56, 1, 2, 3]), Some("VMware"));
        assert_eq!(vendor(&[0xB8, 0x27, 0xEB, 9, 9, 9]), Some("Raspberry Pi"));
        assert_eq!(vendor(&[0x12, 0x34, 0x56, 0, 0, 0]), None);
        // Pas de doublon de préfixe dans la table.
        let mut seen = HashSet::new();
        assert!(OUI.iter().all(|(p, _)| seen.insert(*p)));
    }

    #[test]
    fn protocol_suggestion() {
        assert_eq!(suggest_protocol(&[22, 80, 3389]), Some(Protocol::Rdp));
        assert_eq!(suggest_protocol(&[22, 443]), Some(Protocol::Ssh));
        assert_eq!(suggest_protocol(&[80]), Some(Protocol::Web));
        assert_eq!(suggest_protocol(&[5900]), Some(Protocol::Vnc));
        assert_eq!(suggest_protocol(&[5985]), Some(Protocol::PowerShell));
        assert_eq!(suggest_protocol(&[53]), None);
    }

    #[test]
    fn device_to_entry() {
        let d = Device {
            ip: ip("192.168.50.8"),
            name: None,
            mac: Some([0x00, 0x11, 0x32, 1, 2, 3]),
            vendor: Some("Synology"),
            rtt: Some(1),
            open_ports: vec![80, 443],
            banners: Vec::new(),
        };
        let e = d.to_entry("Scanner");
        assert_eq!(e.protocol, Protocol::Web);
        assert_eq!(e.host, "https://192.168.50.8");
        assert_eq!(e.name, "192.168.50.8");
        assert_eq!(e.folder, "Scanner");
        assert!(e.notes.contains("Synology") && e.notes.contains("80, 443"));
        let d = Device { name: Some("srv".into()), open_ports: vec![3389], ..d };
        let e = d.to_entry("Scanner");
        assert_eq!((e.protocol, e.host.as_str(), e.name.as_str(), e.port), (Protocol::Rdp, "192.168.50.8", "srv", 3389));
    }

    #[test]
    fn csv_escapes_fields() {
        let d = Device {
            ip: ip("10.0.0.1"),
            name: Some("nas; \"cave\"".into()),
            mac: Some([0xAA, 0xBB, 0xCC, 0, 1, 2]),
            vendor: None,
            rtt: Some(3),
            open_ports: vec![22, 445],
            banners: vec![(22, "SSH-2.0-x".into())],
        };
        let csv = devices_csv(&[d]).unwrap();
        let mut lines = csv.lines();
        assert_eq!(lines.next().unwrap(), "IP;Nom;MAC;Fabricant;Temps (ms);Ports ouverts;Services");
        assert_eq!(lines.next().unwrap(), "10.0.0.1;\"nas; \"\"cave\"\"\";AA-BB-CC-00-01-02;;3;22 445;22 : SSH-2.0-x");
    }

    #[cfg(windows)]
    #[test]
    fn probe_finds_listener_on_localhost() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // Port voisin très probablement fermé.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let cancel = AtomicBool::new(false);
        let d = probe(Ipv4Addr::LOCALHOST, &[closed, port], Duration::from_millis(300), &cancel).expect("localhost trouvé");
        assert_eq!(d.open_ports, [port]);
        assert!(d.rtt.is_some());
    }

    #[cfg(windows)]
    #[test]
    fn scan_streams_results_and_finishes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let scan = Scan::start(parse_ranges("127.0.0.1-2").unwrap(), vec![port], Duration::from_millis(300), Arc::new(|| {}));
        let t = Instant::now();
        while !scan.is_finished() && t.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(scan.is_finished());
        assert_eq!(scan.done(), 2);
        let found: Vec<Device> = scan.rx.try_iter().collect();
        let me = found.iter().find(|d| d.ip == Ipv4Addr::LOCALHOST).expect("127.0.0.1");
        assert_eq!(me.open_ports, [port]);
    }

    #[test]
    fn cancelled_scan_stops() {
        let scan = Scan::start(parse_ranges("192.0.2.0/24").unwrap(), vec![9], Duration::from_millis(200), Arc::new(|| {}));
        scan.cancel();
        let t = Instant::now();
        while !scan.is_finished() && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(scan.is_finished() && scan.is_cancelled());
        assert!(scan.done() < 254);
    }

    #[test]
    fn resume_http_et_texte_hostile() {
        let r = "HTTP/1.0 200 OK\r\nServer: nginx/1.26\r\n\r\n<html><TITLE>\n Portail\u{7} NAS </title>";
        assert_eq!(http_summary(r).unwrap(), "Portail NAS (nginx/1.26)");
        assert_eq!(http_summary("HTTP/1.0 401 x\r\nserver: IIS\r\n\r\n").unwrap(), "IIS");
        assert_eq!(http_summary("n'importe quoi"), None);
        assert_eq!(clean(&"a".repeat(500)).unwrap().len(), 80);
        assert_eq!(csv_text("=cmd()"), "'=cmd()");
    }

    #[test]
    fn scan_complet_d_un_hote_trouve_le_port_et_son_annonce() {
        use std::io::Write;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || l.incoming().for_each(|s| drop(s.unwrap().write_all(b"x"))));
        let ports: Vec<u16> = (port.saturating_sub(20)..=port).collect();
        let scan = Scan::start_host(Ipv4Addr::LOCALHOST, ports.clone(), Duration::from_millis(300), Arc::new(|| {}));
        let dev = scan.rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(dev.open_ports.contains(&port));
        assert_eq!(scan.done(), ports.len());
        // Port hors liste : rien ne lui est envoyé ni demandé.
        assert_eq!(dev.banner(port), None);
    }

    /// Longue liste sur plusieurs plages : les ports rares des équipements présents sont trouvés.
    #[cfg(windows)]
    #[test]
    fn scan_en_profondeur_de_plusieurs_plages() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let ports: Vec<u16> = (port.saturating_sub(1200)..=port).collect();
        let targets = parse_ranges("127.0.0.1\n192.0.2.1-2").unwrap();
        let scan = Scan::start_deep(targets, ports.clone(), Duration::from_millis(60), Arc::new(|| {}));
        let t = Instant::now();
        while !scan.is_finished() && t.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(scan.is_finished());
        let got: Vec<Device> = scan.rx.try_iter().collect();
        assert_eq!(got.len(), 2, "vu à la découverte, puis complété");
        assert!(got.iter().all(|d| d.ip == Ipv4Addr::LOCALHOST));
        assert!(got[1].open_ports.contains(&port));
        assert!(got[1].open_ports.iter().all(|p| ports.contains(p)), "seulement les ports demandés");
        assert_eq!((scan.done(), scan.deep_progress()), (3, Some((1, ports.len(), ports.len()))));
    }

    #[test]
    fn scan_en_profondeur_annulable() {
        let targets = parse_ranges("127.0.0.1").unwrap();
        let scan = Scan::start_deep(targets, (1..=u16::MAX).collect(), Duration::from_millis(300), Arc::new(|| {}));
        std::thread::sleep(Duration::from_millis(300));
        scan.cancel();
        let t = Instant::now();
        while !scan.is_finished() && t.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(scan.is_finished());
    }

    #[test]
    fn annonce_ssh_lue_sans_rien_envoyer() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut s = l.accept().unwrap().0;
            s.write_all(b"SSH-2.0-OpenSSH_9.9\r\n").unwrap();
            let mut b = Vec::new();
            let _ = s.read_to_end(&mut b);
            b
        });
        let mut s = TcpStream::connect(addr).unwrap();
        assert_eq!(identify(&mut s, Ipv4Addr::LOCALHOST, 22, Duration::from_millis(300)).unwrap(), "SSH-2.0-OpenSSH_9.9");
        drop(s);
        assert!(t.join().unwrap().is_empty());
    }
}
