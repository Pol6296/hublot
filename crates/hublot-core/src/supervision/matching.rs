//! Association d'une fiche à un hôte Zabbix.
use std::net::IpAddr;

use uuid::Uuid;

use super::zabbix::{Host, Snapshot};
use super::{Config, Server};
use crate::model::Protocol;
use crate::Entry;

/// Hôte d'un serveur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRef {
    pub server: Uuid,
    pub hostid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    None,
    One(HostRef),
    /// Plusieurs hôtes possibles : choix à la main.
    Many(Vec<HostRef>),
    /// L'hôte choisi à la main n'existe plus dans Zabbix.
    Lost,
}

/// Hôte de `entry` parmi les derniers relevés des serveurs Zabbix.
/// Le choix fait à la main passe avant ; puis l'adresse ; puis le nom.
pub fn find(config: &Config, entry: &Entry, snapshots: &[(&Server, &Snapshot)]) -> Match {
    let covering = || snapshots.iter().filter(|(s, _)| s.covers(&entry.folder));
    let href = |s: &Server, h: &Host| HostRef { server: s.id, hostid: h.hostid.clone(), name: h.name.clone() };

    // Choix vers un serveur sans relevé (ou d'un autre client) : ignoré.
    for link in config.links.iter().filter(|l| l.entry == entry.id) {
        if let Some((s, snap)) = covering().find(|(s, _)| s.id == link.server) {
            return snap.hosts.iter().find(|h| h.hostid == link.hostid).map_or(Match::Lost, |h| Match::One(href(s, h)));
        }
    }

    let address = address(entry);
    let ip = address.parse::<IpAddr>().ok();
    if address.is_empty() || address == "localhost" || ip.is_some_and(|ip| ip.is_loopback() || ip.is_unspecified()) {
        return Match::None;
    }
    let search = |matches: &dyn Fn(&Host) -> bool| -> Vec<HostRef> {
        covering().flat_map(|(s, snap)| snap.hosts.iter().filter(|h| matches(h)).map(move |h| href(s, h))).collect()
    };
    let mut found = search(&|h| match ip {
        Some(ip) => h.ips.iter().chain(&h.dns).any(|a| a.parse() == Ok(ip)),
        None => h.dns.iter().any(|d| normalize(d) == address),
    });
    if found.is_empty() {
        let name = entry.name.trim().to_lowercase();
        found =
            search(&|h| [&h.host, &h.name].iter().map(|n| n.trim().to_lowercase()).any(|n| !n.is_empty() && (n == name || n == address)));
    }
    match found.len() {
        0 => Match::None,
        1 => Match::One(found.remove(0)),
        _ => Match::Many(found),
    }
}

fn normalize(name: &str) -> String {
    name.trim().trim_end_matches('.').to_lowercase()
}

/// Hôte seul de la fiche, normalisé. Une fiche Web peut contenir une URL entière.
fn address(entry: &Entry) -> String {
    let mut a = entry.host.trim();
    if entry.protocol == Protocol::Web {
        a = a.split_once("://").map_or(a, |(_, rest)| rest);
        a = a.split(['/', '?', '#']).next().unwrap_or_default();
        a = a.rsplit('@').next().unwrap_or_default();
        // Un seul `:` = port ; plusieurs sans crochets = IPv6 nue.
        if a.matches(':').count() == 1 {
            a = a.split(':').next().unwrap_or_default();
        }
    }
    if let Some(inner) = a.strip_prefix('[') {
        a = inner.split(']').next().unwrap_or_default();
    }
    normalize(a)
}

#[cfg(test)]
mod tests {
    use super::super::{Link, ServerKind};
    use super::*;

    fn server(folder: &str) -> Server {
        let (id, url) = (Uuid::new_v4(), "https://zbx.exemple.test".into());
        Server { id, kind: ServerKind::Zabbix, name: "Z".into(), url, folder: folder.into(), accept_invalid_cert: false }
    }

    fn host(id: &str, ips: &[&str], dns: &[&str]) -> Host {
        Host {
            hostid: id.into(),
            host: format!("tech-{id}"),
            name: format!("Affiché {id}"),
            ips: ips.iter().map(|s| s.to_string()).collect(),
            dns: dns.iter().map(|s| s.to_string()).collect(),
            maintenance: false,
        }
    }

    fn snap(hosts: Vec<Host>) -> Snapshot {
        Snapshot { hosts, ..Snapshot::default() }
    }

    fn entry(name: &str, address: &str) -> Entry {
        let mut e = Entry::new(name, Protocol::Rdp);
        e.host = address.into();
        e
    }

    fn href(s: &Server, id: &str) -> HostRef {
        HostRef { server: s.id, hostid: id.into(), name: format!("Affiché {id}") }
    }

    /// Recherche dans un seul serveur sans dossier.
    fn find_in(e: &Entry, hosts: Vec<Host>) -> (Match, Server) {
        let (s, sn) = (server(""), snap(hosts));
        (find(&Config::default(), e, &[(&s, &sn)]), s)
    }

    fn found(e: &Entry, hosts: Vec<Host>) -> Option<String> {
        match find_in(e, hosts).0 {
            Match::One(h) => Some(h.hostid),
            Match::None => None,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn par_ip() {
        let hosts = vec![host("1", &["192.0.2.1"], &[]), host("2", &["192.0.2.2"], &[])];
        let (m, s) = find_in(&entry("x", " 192.0.2.2 "), hosts);
        assert_eq!(m, Match::One(href(&s, "2")));
    }

    #[test]
    fn ip_non_canonique() {
        let hosts = || vec![host("1", &["2001:db8::1"], &[])];
        assert_eq!(found(&entry("x", "2001:DB8:0:0:0:0:0:1"), hosts()).as_deref(), Some("1"));
        assert_eq!(found(&entry("x", "[2001:db8::0001]"), hosts()).as_deref(), Some("1"));
    }

    #[test]
    fn par_dns_sans_casse_ni_point_final() {
        let hosts = vec![host("1", &[], &["Srv.Acme.Test."])];
        assert_eq!(found(&entry("x", "srv.acme.test"), hosts).as_deref(), Some("1"));
    }

    #[test]
    fn par_nom_seulement_sans_adresse() {
        for (name, address) in [("TECH-1", "a.test"), ("affiché 1", "a.test"), ("x", "tech-1"), ("x", "Affiché 1")] {
            assert_eq!(found(&entry(name, address), vec![host("1", &[], &[])]).as_deref(), Some("1"), "{name} {address}");
        }
        let hosts = vec![host("1", &[], &[]), host("2", &["192.0.2.2"], &[])];
        assert_eq!(found(&entry("tech-1", "192.0.2.2"), hosts).as_deref(), Some("2"));
    }

    #[test]
    fn adresse_d_un_serveur_avant_le_nom_d_un_autre() {
        let (a, b) = (server(""), server(""));
        let (sa, sb) = (snap(vec![host("1", &[], &[])]), snap(vec![host("2", &["192.0.2.2"], &[])]));
        let m = find(&Config::default(), &entry("tech-1", "192.0.2.2"), &[(&a, &sa), (&b, &sb)]);
        assert_eq!(m, Match::One(href(&b, "2")));
    }

    #[test]
    fn deux_hotes_meme_ip() {
        let hosts = vec![host("1", &["192.0.2.1"], &[]), host("2", &["192.0.2.1"], &[])];
        let (m, s) = find_in(&entry("x", "192.0.2.1"), hosts);
        assert_eq!(m, Match::Many(vec![href(&s, "1"), href(&s, "2")]));
    }

    #[test]
    fn meme_hote_par_deux_interfaces() {
        let hosts = vec![host("1", &["192.0.2.1", "192.0.2.1"], &[])];
        assert_eq!(found(&entry("x", "192.0.2.1"), hosts).as_deref(), Some("1"));
    }

    #[test]
    fn dossier_client() {
        let (acme, beta) = (server("Clients/Acme"), server("Clients/Beta"));
        let (sa, sb) = (snap(vec![host("1", &["192.0.2.1"], &[])]), snap(vec![host("2", &["192.0.2.1"], &[])]));
        let all = [(&acme, &sa), (&beta, &sb)];
        let mut e = entry("x", "192.0.2.1");
        e.folder = "Clients/Beta/Paris".into();
        assert_eq!(find(&Config::default(), &e, &all), Match::One(href(&beta, "2")));
        e.folder = String::new();
        assert_eq!(find(&Config::default(), &e, &all), Match::None);
    }

    #[test]
    fn fiche_web_en_url() {
        let cases = [
            ("https://fw.acme.test:8443/admin?x=1", "fw.acme.test"),
            ("HTTP://moi@FW.acme.test./", "fw.acme.test"),
            ("fw.acme.test/admin", "fw.acme.test"),
            ("https://[2001:db8::1]:8443/", "2001:db8::1"),
            ("2001:db8::1", "2001:db8::1"),
            ("https://192.0.2.9", "192.0.2.9"),
        ];
        for (url, address) in cases {
            let mut e = entry("x", url);
            e.protocol = Protocol::Web;
            assert_eq!(found(&e, vec![host("1", &[address], &[address])]).as_deref(), Some("1"), "{url}");
        }
    }

    #[test]
    fn adresses_sans_pastille() {
        for address in ["", "  ", "localhost", "LocalHost.", "127.0.0.1", "0.0.0.0", "::1"] {
            let hosts = vec![host("1", &["127.0.0.1", "0.0.0.0", "::1", ""], &["localhost", ""])];
            assert_eq!(found(&entry("tech-1", address), hosts), None, "{address:?}");
        }
    }

    #[test]
    fn champs_vides_jamais_associes() {
        let mut h = host("1", &[""], &["", "."]);
        h.host.clear();
        h.name.clear();
        assert_eq!(found(&entry("", "."), vec![h.clone()]), None);
        assert_eq!(found(&entry("", "a.test"), vec![h]), None);
    }

    #[test]
    fn choix_a_la_main() {
        let (s, absent) = (server(""), server(""));
        let sn = snap(vec![host("1", &["192.0.2.1"], &[]), host("2", &[], &[])]);
        let e = entry("x", "192.0.2.1");
        let link =
            |server: Uuid, hostid: &str| Config { links: vec![Link { entry: e.id, server, hostid: hostid.into() }], ..Config::default() };
        assert_eq!(find(&link(s.id, "2"), &e, &[(&s, &sn)]), Match::One(href(&s, "2")));
        assert_eq!(find(&link(s.id, "9"), &e, &[(&s, &sn)]), Match::Lost);
        assert_eq!(find(&link(absent.id, "9"), &e, &[(&s, &sn)]), Match::One(href(&s, "1")));
    }

    #[test]
    fn choix_hors_du_dossier_ignore() {
        let s = server("Clients/Acme");
        let sn = snap(vec![host("1", &["192.0.2.1"], &[])]);
        let e = entry("x", "192.0.2.1");
        let c = Config { links: vec![Link { entry: e.id, server: s.id, hostid: "1".into() }], ..Config::default() };
        assert_eq!(find(&c, &e, &[(&s, &sn)]), Match::None);
    }
}
