//! Boîte à outils de l'admin : ping, test de ports, DNS, Wake-on-LAN,
//! calculateur de sous-réseau, générateur de mots de passe.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use rand::seq::{IndexedRandom, SliceRandom};

// ---------- Ping ----------

/// Envoie `count` pings ICMP et renvoie un compte rendu lisible.
pub fn ping(host: &str, count: u32) -> Result<String> {
    let ip = crate::icmp::resolve(host)?;
    let mut out = tr!("Ping de {host} [{ip}]\n", host = host, ip = ip);
    let mut times = Vec::new();
    for i in 0..count {
        match crate::icmp::ping(ip, Duration::from_secs(2))? {
            Some(e) => {
                let ttl = e.ttl.map(|t| format!("  TTL {t}")).unwrap_or_default();
                let ms = if e.rtt_ms == 0 { "< 1".to_string() } else { e.rtt_ms.to_string() };
                out.push_str(&tr!("Réponse de {ip} : {ms} ms{ttl}\n", ip = ip, ms = ms, ttl = ttl));
                times.push(e.rtt_ms);
            }
            None => out.push_str(tr!("Pas de réponse\n")),
        }
        if i + 1 < count {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    let lost = count as usize - times.len();
    out.push_str(&tr!("\n{count} envoyés, {} reçus, {lost} perdus", times.len(), count = count, lost = lost));
    if let (Some(min), Some(max)) = (times.iter().min(), times.iter().max()) {
        let avg = times.iter().sum::<u32>() / times.len() as u32;
        out.push_str(&tr!("\nTemps : min {min} ms, moyenne {avg} ms, max {max} ms", min = min, avg = avg, max = max));
    }
    Ok(out)
}

// ---------- Ports ----------

/// Résout l'hôte puis tente une connexion TCP sur chaque port.
pub fn check_ports(host: &str, ports: &[u16], timeout: Duration) -> Result<Vec<(u16, bool)>> {
    if ports.len() > 1025 {
        bail!(tr!("1025 ports au plus ici ; pour tous les ports d'un hôte, utilise le Scanner réseau"));
    }
    let ip = resolve(host)?.into_iter().next().context(tr!("aucune adresse"))?;
    let test = |p: u16| (p, TcpStream::connect_timeout(&SocketAddr::new(ip, p), timeout).is_ok());
    // En parallèle : un port filtré coûte tout le délai.
    let chunk = ports.len().div_ceil(64).max(1);
    Ok(std::thread::scope(|s| {
        let jobs: Vec<_> = ports.chunks(chunk).map(|c| s.spawn(move || c.iter().map(|&p| test(p)).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().expect("test de port")).collect()
    }))
}

/// `"22, 80,443-445"` → `[22, 80, 443, 444, 445]`, sans doublon.
pub fn parse_ports(s: &str) -> Result<Vec<u16>> {
    let port = |t: &str| match t.trim().parse::<u16>() {
        Ok(p) if p > 0 => Ok(p),
        _ => bail!(tr!("port invalide : « {} » (1 à 65535)", t.trim())),
    };
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (port(a)?, port(b)?);
                if a > b {
                    bail!(tr!("plage invalide : {part}", part = part));
                }
                out.extend(a..=b);
            }
            None => out.push(port(part)?),
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(*p));
    Ok(out)
}

// ---------- DNS ----------

pub fn resolve(host: &str) -> Result<Vec<IpAddr>> {
    let mut ips: Vec<IpAddr> =
        (host, 0).to_socket_addrs().with_context(|| tr!("résolution de {host} impossible", host = host))?.map(|a| a.ip()).collect();
    let mut seen = std::collections::HashSet::new();
    ips.retain(|ip| seen.insert(*ip));
    Ok(ips)
}

// ---------- Wake-on-LAN ----------

pub fn parse_mac(mac: &str) -> Result<[u8; 6]> {
    let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() != 12 {
        bail!(tr!("adresse MAC invalide : {mac}", mac = mac));
    }
    let mut out = [0u8; 6];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)?;
    }
    Ok(out)
}

/// Paquet magique : 6 × 0xFF puis 16 × la MAC.
pub fn magic_packet(mac: [u8; 6]) -> [u8; 102] {
    let mut p = [0xFFu8; 102];
    for i in 0..16 {
        p[6 + i * 6..12 + i * 6].copy_from_slice(&mac);
    }
    p
}

pub fn wake_on_lan(mac: &str, broadcast: Ipv4Addr) -> Result<()> {
    let packet = magic_packet(parse_mac(mac)?);
    let sock = UdpSocket::bind("0.0.0.0:0")?;
    sock.set_broadcast(true)?;
    sock.send_to(&packet, (broadcast, 9))?;
    Ok(())
}

// ---------- Sous-réseau ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subnet {
    pub network: Ipv4Addr,
    pub prefix: u8,
    pub mask: Ipv4Addr,
    pub broadcast: Ipv4Addr,
    pub first: Ipv4Addr,
    pub last: Ipv4Addr,
    pub hosts: u64,
}

impl Subnet {
    /// Accepte `192.168.1.10/24` ou `192.168.1.10 255.255.255.0`.
    pub fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        let (ip, rest) = s.split_once(['/', ' ']).context(tr!("format attendu : 192.168.1.0/24"))?;
        let ip: Ipv4Addr = ip.trim().parse().ok().with_context(|| tr!("adresse invalide : « {} »", ip.trim()))?;
        let rest = rest.trim();
        let prefix: u8 = if rest.contains('.') {
            let m = u32::from(rest.parse::<Ipv4Addr>().ok().with_context(|| tr!("masque invalide : « {rest} »", rest = rest))?);
            if m.leading_ones() + m.trailing_zeros() != 32 {
                bail!(tr!("masque non contigu"));
            }
            m.leading_ones() as u8
        } else {
            rest.parse().ok().with_context(|| tr!("préfixe invalide : « {rest} » (0 à 32)", rest = rest))?
        };
        if prefix > 32 {
            bail!(tr!("préfixe > 32"));
        }
        let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
        let net = u32::from(ip) & mask;
        let bcast = net | !mask;
        let (first, last, hosts) = match prefix {
            32 => (net, net, 1),
            31 => (net, bcast, 2),
            _ => (net + 1, bcast - 1, (1u64 << (32 - prefix)) - 2),
        };
        Ok(Self { network: net.into(), prefix, mask: mask.into(), broadcast: bcast.into(), first: first.into(), last: last.into(), hosts })
    }
}

// ---------- Mots de passe ----------

#[derive(Debug, Clone, Copy)]
pub struct PasswordSpec {
    pub length: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Exclut les caractères ambigus (0/O, 1/l/I).
    pub no_ambiguous: bool,
}

impl Default for PasswordSpec {
    fn default() -> Self {
        Self { length: 20, upper: true, lower: true, digits: true, symbols: true, no_ambiguous: true }
    }
}

/// Génère un mot de passe contenant au moins un caractère de chaque classe choisie.
pub fn generate_password(spec: &PasswordSpec) -> Result<String> {
    let classes: Vec<&str> = [
        (spec.upper, "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        (spec.lower, "abcdefghijklmnopqrstuvwxyz"),
        (spec.digits, "0123456789"),
        (spec.symbols, "!@#$%^&*()-_=+[]{};:,.?/"),
    ]
    .into_iter()
    .filter_map(|(on, set)| on.then_some(set))
    .collect();
    if classes.is_empty() {
        bail!(tr!("choisis au moins un type de caractère"));
    }
    if spec.length < classes.len() {
        bail!(tr!("longueur trop courte"));
    }
    let clean = |set: &str| -> Vec<char> { set.chars().filter(|c| !spec.no_ambiguous || !"0O1lI".contains(*c)).collect() };
    let sets: Vec<Vec<char>> = classes.iter().map(|s| clean(s)).collect();
    let all: Vec<char> = sets.concat();
    let mut rng = rand::rng();
    let mut out: Vec<char> = sets.iter().map(|s| *s.choose(&mut rng).unwrap()).collect();
    while out.len() < spec.length {
        out.push(*all.choose(&mut rng).unwrap());
    }
    out.shuffle(&mut rng);
    Ok(out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_parsing_accepts_common_formats() {
        let want = [0xAA, 0xBB, 0xCC, 0x00, 0x11, 0x22];
        assert_eq!(parse_mac("AA:BB:CC:00:11:22").unwrap(), want);
        assert_eq!(parse_mac("aa-bb-cc-00-11-22").unwrap(), want);
        assert_eq!(parse_mac("aabb.cc00.1122").unwrap(), want);
        assert!(parse_mac("AA:BB").is_err());
    }

    #[test]
    fn magic_packet_layout() {
        let mac = [1, 2, 3, 4, 5, 6];
        let p = magic_packet(mac);
        assert_eq!(&p[..6], &[0xFF; 6]);
        assert_eq!(&p[6..12], &mac);
        assert_eq!(&p[96..102], &mac);
    }

    #[test]
    fn subnet_24() {
        let s = Subnet::parse("192.168.1.77/24").unwrap();
        assert_eq!(s.network, Ipv4Addr::new(192, 168, 1, 0));
        assert_eq!(s.broadcast, Ipv4Addr::new(192, 168, 1, 255));
        assert_eq!(s.first, Ipv4Addr::new(192, 168, 1, 1));
        assert_eq!(s.last, Ipv4Addr::new(192, 168, 1, 254));
        assert_eq!(s.hosts, 254);
    }

    #[test]
    fn subnet_with_dotted_mask_and_edges() {
        let s = Subnet::parse("10.1.2.3 255.255.252.0").unwrap();
        assert_eq!(s.prefix, 22);
        assert_eq!(s.network, Ipv4Addr::new(10, 1, 0, 0));
        assert_eq!(Subnet::parse("10.0.0.1/32").unwrap().hosts, 1);
        assert_eq!(Subnet::parse("10.0.0.0/31").unwrap().hosts, 2);
        assert!(Subnet::parse("10.0.0.0 255.0.255.0").is_err());
        assert!(Subnet::parse("10.0.0.0/33").is_err());
    }

    #[test]
    fn ports_sans_zero_ni_doublon() {
        assert_eq!(parse_ports("80, 22, 79-81").unwrap(), vec![80, 22, 79, 81]);
        for bad in ["0", "0-5", "70000", "abc"] {
            let err = parse_ports(bad).unwrap_err().to_string();
            assert!(err.contains("port invalide"), "{bad} : {err}");
        }
    }

    #[test]
    fn ports_testes_dans_l_ordre() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open = l.local_addr().unwrap().port();
        let ports = [1, open, 2];
        let r = check_ports("127.0.0.1", &ports, Duration::from_millis(500)).unwrap();
        assert_eq!(r, vec![(1, false), (open, true), (2, false)]);
    }

    #[test]
    fn ports_parsing() {
        assert_eq!(parse_ports("22, 80,443-445").unwrap(), [22, 80, 443, 444, 445]);
        assert!(parse_ports("10-5").is_err());
        assert_eq!(parse_ports("1-65535").unwrap().len(), 65_535);
        assert!(parse_ports("abc").is_err());
    }

    #[test]
    fn password_respects_spec() {
        let spec = PasswordSpec { length: 32, symbols: false, ..Default::default() };
        let p = generate_password(&spec).unwrap();
        assert_eq!(p.chars().count(), 32);
        assert!(p.chars().all(|c| c.is_ascii_alphanumeric()));
        assert!(p.chars().any(|c| c.is_ascii_uppercase()));
        assert!(p.chars().any(|c| c.is_ascii_digit()));
        assert!(!p.contains(['0', 'O', '1', 'l', 'I']));
    }

    #[test]
    fn password_rejects_empty_spec() {
        let spec = PasswordSpec { upper: false, lower: false, digits: false, symbols: false, ..Default::default() };
        assert!(generate_password(&spec).is_err());
    }

    #[test]
    fn resolve_localhost() {
        assert!(!resolve("localhost").unwrap().is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn ping_natif_de_la_machine_locale() {
        let r = ping("127.0.0.1", 1).unwrap();
        assert!(r.contains("1 envoyés, 1 reçus, 0 perdus"), "{r}");
    }
}
