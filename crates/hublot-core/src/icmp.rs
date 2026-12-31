//! Primitives réseau Windows sans droits administrateur (iphlpapi, ws2_32) :
//! ping ICMP (`IcmpSendEcho`, `Icmp6SendEcho2`), adresse MAC (`SendARP`) et
//! DNS inverse (`GetNameInfoW`). Aucune console ouverte, aucun processus lancé.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::time::Duration;

use anyhow::{bail, Context, Result};

/// Réponse à un écho ICMP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Echo {
    pub rtt_ms: u32,
    /// TTL de la réponse (indisponible en IPv6).
    pub ttl: Option<u8>,
}

/// Résout un nom (ou lit une IP), en préférant IPv4.
pub fn resolve(host: &str) -> Result<IpAddr> {
    let host = host.trim();
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip);
    }
    // `[::1]` toléré.
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        return Ok(ip);
    }
    let addrs: Vec<IpAddr> =
        (host, 0).to_socket_addrs().with_context(|| tr!("nom introuvable : {host}", host = host))?.map(|a| a.ip()).collect();
    addrs.iter().find(|a| a.is_ipv4()).or(addrs.first()).copied().with_context(|| tr!("aucune adresse pour {host}", host = host))
}

/// Envoie un écho ICMP. `Ok(None)` : pas de réponse dans le délai (ou hôte
/// injoignable) ; `Err` : la pile ICMP de Windows est indisponible.
pub fn ping(ip: IpAddr, timeout: Duration) -> Result<Option<Echo>> {
    let ms = timeout.as_millis().clamp(1, u32::MAX as u128) as u32;
    match ip {
        IpAddr::V4(v4) => sys::ping4(v4, ms),
        IpAddr::V6(v6) => sys::ping6(v6, ms),
    }
}

/// Adresse MAC d'un hôte du même sous-réseau (requête ARP).
pub fn mac_address(ip: Ipv4Addr) -> Option<[u8; 6]> {
    sys::send_arp(ip)
}

/// Nom DNS (ou NetBIOS/LLMNR) d'une adresse, si elle en a un.
pub fn reverse_dns(ip: IpAddr) -> Option<String> {
    sys::name_info(ip)
}

/// `AA-BB-CC-DD-EE-FF`.
pub fn fmt_mac(mac: &[u8; 6]) -> String {
    mac.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join("-")
}

#[cfg(windows)]
#[allow(non_snake_case, clippy::upper_case_acronyms)]
mod sys {
    use super::*;
    use std::ffi::c_void;
    use std::net::Ipv6Addr;
    use std::ptr::{null, null_mut};

    type HANDLE = *mut c_void;
    const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
    const IP_SUCCESS: u32 = 0;
    const AF_INET: u16 = 2;
    const AF_INET6: u16 = 23;
    const NI_NAMEREQD: i32 = 0x04;

    #[repr(C)]
    struct IpOptionInformation {
        ttl: u8,
        tos: u8,
        flags: u8,
        options_size: u8,
        options_data: *mut u8,
    }

    #[repr(C)]
    struct IcmpEchoReply {
        address: u32,
        status: u32,
        round_trip_time: u32,
        data_size: u16,
        reserved: u16,
        data: *mut c_void,
        options: IpOptionInformation,
    }

    #[repr(C)]
    struct SockaddrIn {
        family: u16,
        port: u16,
        addr: [u8; 4],
        zero: [u8; 8],
    }

    #[repr(C)]
    struct SockaddrIn6 {
        family: u16,
        port: u16,
        flowinfo: u32,
        addr: [u8; 16],
        scope_id: u32,
    }

    #[link(name = "iphlpapi")]
    unsafe extern "system" {
        fn IcmpCreateFile() -> HANDLE;
        fn Icmp6CreateFile() -> HANDLE;
        fn IcmpCloseHandle(h: HANDLE) -> i32;
        fn GetBestRoute(dest: u32, source: u32, row: *mut [u32; 14]) -> u32;
        fn IcmpSendEcho(
            h: HANDLE,
            dest: u32,
            data: *const c_void,
            size: u16,
            options: *const IpOptionInformation,
            reply: *mut c_void,
            reply_size: u32,
            timeout: u32,
        ) -> u32;
        fn Icmp6SendEcho2(
            h: HANDLE,
            event: HANDLE,
            apc: *const c_void,
            apc_ctx: *const c_void,
            source: *const SockaddrIn6,
            dest: *const SockaddrIn6,
            data: *const c_void,
            size: u16,
            options: *const IpOptionInformation,
            reply: *mut c_void,
            reply_size: u32,
            timeout: u32,
        ) -> u32;
        fn SendARP(dest: u32, src: u32, mac: *mut c_void, len: *mut u32) -> u32;
    }

    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAStartup(version: u16, data: *mut c_void) -> i32;
        fn GetNameInfoW(
            addr: *const c_void,
            addr_len: i32,
            host: *mut u16,
            host_len: u32,
            serv: *mut u16,
            serv_len: u32,
            flags: i32,
        ) -> i32;
    }

    const PAYLOAD: [u8; 32] = *b"Hublot multi-ping abcdefghijklmn";

    /// Poignée ICMP fermée automatiquement.
    struct Icmp(HANDLE);
    impl Drop for Icmp {
        fn drop(&mut self) {
            unsafe { IcmpCloseHandle(self.0) };
        }
    }

    fn open(v6: bool) -> Result<Icmp> {
        let h = unsafe {
            if v6 {
                Icmp6CreateFile()
            } else {
                IcmpCreateFile()
            }
        };
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            bail!(tr!("pile ICMP de Windows indisponible"));
        }
        Ok(Icmp(h))
    }

    pub fn ping4(ip: Ipv4Addr, timeout: u32) -> Result<Option<Echo>> {
        let h = open(false)?;
        // Tampon aligné : réponse + données renvoyées + marge pour une erreur ICMP.
        let mut buf = [0u64; 64];
        let n = unsafe {
            IcmpSendEcho(
                h.0,
                u32::from_ne_bytes(ip.octets()),
                PAYLOAD.as_ptr().cast(),
                PAYLOAD.len() as u16,
                null(),
                buf.as_mut_ptr().cast(),
                std::mem::size_of_val(&buf) as u32,
                timeout,
            )
        };
        if n == 0 {
            return Ok(None);
        }
        let reply = unsafe { &*(buf.as_ptr() as *const IcmpEchoReply) };
        Ok((reply.status == IP_SUCCESS).then_some(Echo { rtt_ms: reply.round_trip_time, ttl: Some(reply.options.ttl) }))
    }

    pub fn ping6(ip: Ipv6Addr, timeout: u32) -> Result<Option<Echo>> {
        let h = open(true)?;
        let source = SockaddrIn6 { family: AF_INET6, port: 0, flowinfo: 0, addr: [0; 16], scope_id: 0 };
        let dest = SockaddrIn6 { family: AF_INET6, port: 0, flowinfo: 0, addr: ip.octets(), scope_id: 0 };
        let mut buf = [0u64; 64];
        let n = unsafe {
            Icmp6SendEcho2(
                h.0,
                null_mut(),
                null(),
                null(),
                &source,
                &dest,
                PAYLOAD.as_ptr().cast(),
                PAYLOAD.len() as u16,
                null(),
                buf.as_mut_ptr().cast(),
                std::mem::size_of_val(&buf) as u32,
                timeout,
            )
        };
        if n == 0 {
            return Ok(None);
        }
        // ICMPV6_ECHO_REPLY : IPV6_ADDRESS_EX compacté (26 o), puis Status et
        // RoundTripTime alignés sur 4 octets.
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), 40) };
        let status = u32::from_ne_bytes(bytes[28..32].try_into().unwrap());
        let rtt = u32::from_ne_bytes(bytes[32..36].try_into().unwrap());
        Ok((status == IP_SUCCESS).then_some(Echo { rtt_ms: rtt, ttl: None }))
    }

    pub fn send_arp(ip: Ipv4Addr) -> Option<[u8; 6]> {
        // Hors du sous-réseau local, SendARP renverrait l'adresse MAC du routeur.
        // MIB_IPFORWARDROW : 14 DWORD, le 6e (dwForwardType) vaut 4 pour une route indirecte.
        let mut row = [0u32; 14];
        let dest = u32::from_ne_bytes(ip.octets());
        if unsafe { GetBestRoute(dest, 0, &mut row) } != 0 || row[5] == 4 {
            return None;
        }
        let mut mac = [0u32; 2];
        let mut len: u32 = 6;
        let rc = unsafe { SendARP(u32::from_ne_bytes(ip.octets()), 0, mac.as_mut_ptr().cast(), &mut len) };
        if rc != 0 || len < 6 {
            return None;
        }
        let b: [u8; 8] = unsafe { std::mem::transmute(mac) };
        let out = [b[0], b[1], b[2], b[3], b[4], b[5]];
        (out != [0; 6]).then_some(out)
    }

    fn wsa_init() {
        use std::sync::Once;
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            let mut data = [0u64; 64]; // WSADATA (≈ 408 o en 64 bits)
            unsafe { WSAStartup(0x0202, data.as_mut_ptr().cast()) };
        });
    }

    pub fn name_info(ip: IpAddr) -> Option<String> {
        wsa_init();
        let mut host = [0u16; 1025];
        let rc = match ip {
            IpAddr::V4(v4) => {
                let sa = SockaddrIn { family: AF_INET, port: 0, addr: v4.octets(), zero: [0; 8] };
                unsafe {
                    GetNameInfoW(
                        (&sa as *const SockaddrIn).cast(),
                        std::mem::size_of::<SockaddrIn>() as i32,
                        host.as_mut_ptr(),
                        host.len() as u32,
                        null_mut(),
                        0,
                        NI_NAMEREQD,
                    )
                }
            }
            IpAddr::V6(v6) => {
                let sa = SockaddrIn6 { family: AF_INET6, port: 0, flowinfo: 0, addr: v6.octets(), scope_id: 0 };
                unsafe {
                    GetNameInfoW(
                        (&sa as *const SockaddrIn6).cast(),
                        std::mem::size_of::<SockaddrIn6>() as i32,
                        host.as_mut_ptr(),
                        host.len() as u32,
                        null_mut(),
                        0,
                        NI_NAMEREQD,
                    )
                }
            }
        };
        if rc != 0 {
            return None;
        }
        let end = host.iter().position(|&c| c == 0).unwrap_or(host.len());
        let name = String::from_utf16_lossy(&host[..end]);
        (!name.is_empty() && name.parse::<IpAddr>().is_err()).then_some(name)
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;
    use std::net::Ipv6Addr;

    pub fn ping4(_: Ipv4Addr, _: u32) -> Result<Option<Echo>> {
        bail!(tr!("ping ICMP disponible uniquement sous Windows"))
    }
    pub fn ping6(_: Ipv6Addr, _: u32) -> Result<Option<Echo>> {
        bail!(tr!("ping ICMP disponible uniquement sous Windows"))
    }
    pub fn send_arp(_: Ipv4Addr) -> Option<[u8; 6]> {
        None
    }
    pub fn name_info(_: IpAddr) -> Option<String> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn localhost_replies_to_icmp() {
        let echo = ping(IpAddr::V4(Ipv4Addr::LOCALHOST), Duration::from_millis(1000)).unwrap();
        let echo = echo.expect("127.0.0.1 doit répondre");
        assert!(echo.rtt_ms < 1000);
        assert!(echo.ttl.unwrap() > 0);
    }

    #[test]
    fn ipv6_loopback_replies_to_icmp() {
        let echo = ping("::1".parse().unwrap(), Duration::from_millis(1000)).unwrap();
        assert!(echo.expect("::1 doit répondre").rtt_ms < 1000);
    }

    #[test]
    fn unroutable_address_times_out() {
        // TEST-NET-1 (RFC 5737) : jamais routée.
        let r = ping("192.0.2.1".parse().unwrap(), Duration::from_millis(300)).unwrap();
        assert!(r.is_none());
    }

    #[test]
    fn resolve_prefers_ipv4() {
        assert_eq!(resolve("127.0.0.1").unwrap(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(resolve("[::1]").unwrap(), "::1".parse::<IpAddr>().unwrap());
        assert!(resolve("localhost").unwrap().is_ipv4());
        assert!(resolve("nom-inexistant.invalid").is_err());
    }

    #[test]
    fn mac_formatting() {
        assert_eq!(fmt_mac(&[0x00, 0x15, 0x5D, 0x0A, 0xBC, 0x01]), "00-15-5D-0A-BC-01");
    }

    #[test]
    fn reverse_dns_does_not_crash() {
        // Le résultat dépend du poste : on vérifie seulement l'appel.
        let _ = reverse_dns(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
}
