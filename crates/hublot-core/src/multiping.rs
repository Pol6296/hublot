//! Multi-ping façon PingInfoView : chaque hôte est pingé dans son propre fil
//! à intervalle régulier ; les statistiques sont partagées avec l'interface.

use std::collections::VecDeque;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;

use crate::icmp::{self, Echo};
use crate::netscan::{csv_text, Notify};

/// Nombre de temps de réponse gardés pour la mini-courbe.
pub const HISTORY: usize = 60;

/// Statistiques d'un hôte surveillé.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HostStats {
    pub host: String,
    pub ip: Option<IpAddr>,
    pub last_rtt: Option<u32>,
    pub ttl: Option<u8>,
    pub sent: u64,
    pub ok: u64,
    pub failed: u64,
    /// Secondes Unix du dernier succès / échec.
    pub last_ok: Option<u64>,
    pub last_fail: Option<u64>,
    /// Dernier résultat : `Some(true)` succès, `Some(false)` échec.
    pub last_success: Option<bool>,
    pub error: Option<String>,
    total_rtt: u64,
    /// Derniers temps (None = échec), le plus récent à la fin.
    pub history: VecDeque<Option<u32>>,
}

impl HostStats {
    pub fn new(host: impl Into<String>) -> Self {
        Self { host: host.into(), ..Default::default() }
    }

    /// Enregistre le résultat d'un ping à l'instant `now` (secondes Unix).
    pub fn record(&mut self, reply: Option<Echo>, now: u64) {
        self.sent += 1;
        match reply {
            Some(e) => {
                self.ok += 1;
                self.total_rtt += e.rtt_ms as u64;
                self.last_rtt = Some(e.rtt_ms);
                self.ttl = e.ttl;
                self.last_ok = Some(now);
                self.last_success = Some(true);
                self.error = None;
            }
            None => {
                self.failed += 1;
                self.last_rtt = None;
                self.last_fail = Some(now);
                self.last_success = Some(false);
            }
        }
        self.history.push_back(reply.map(|e| e.rtt_ms));
        while self.history.len() > HISTORY {
            self.history.pop_front();
        }
    }

    /// Pourcentage d'échecs (0 si rien envoyé).
    pub fn fail_pct(&self) -> f64 {
        if self.sent == 0 {
            0.0
        } else {
            self.failed as f64 * 100.0 / self.sent as f64
        }
    }

    /// Temps moyen des réponses reçues.
    pub fn avg(&self) -> Option<f64> {
        (self.ok > 0).then_some(self.total_rtt as f64 / self.ok as f64)
    }

    /// Remet les compteurs à zéro (l'hôte et son IP sont gardés).
    pub fn reset(&mut self) {
        *self = Self { host: std::mem::take(&mut self.host), ip: self.ip, ..Default::default() };
    }

    /// Un échec parmi les derniers résultats.
    pub fn recent_failure(&self, n: usize) -> bool {
        self.history.iter().rev().take(n).any(|h| h.is_none())
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Heure locale `AAAA-MM-JJ HH:MM:SS` d'un instant Unix.
pub fn fmt_local(unix: u64) -> String {
    let [y, mo, d, h, mi, s] = local_parts(unix);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Heure locale `HH:MM:SS`.
pub fn fmt_local_time(unix: u64) -> String {
    let [_, _, _, h, mi, s] = local_parts(unix);
    format!("{h:02}:{mi:02}:{s:02}")
}

/// « 22/12/2026 14:05 » en heure locale.
pub fn fmt_local_date(unix: u64) -> String {
    let [y, mo, d, h, mi, _] = local_parts(unix);
    format!("{} {h:02}:{mi:02}", crate::lang::date(y.into(), mo.into(), d.into()))
}

#[cfg(windows)]
pub(crate) fn local_parts(unix: u64) -> [u16; 6] {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToLocalFileTime(ft: *const u64, local: *mut u64) -> i32;
        fn FileTimeToSystemTime(ft: *const u64, st: *mut [u16; 8]) -> i32;
    }
    let ft: u64 = (unix + 11_644_473_600) * 10_000_000;
    let mut local = 0u64;
    let mut st = [0u16; 8];
    let ok = unsafe { FileTimeToLocalFileTime(&ft, &mut local) != 0 && FileTimeToSystemTime(&local, &mut st) != 0 };
    if ok {
        [st[0], st[1], st[3], st[4], st[5], st[6]]
    } else {
        utc_parts(unix)
    }
}

#[cfg(not(windows))]
pub(crate) fn local_parts(unix: u64) -> [u16; 6] {
    utc_parts(unix)
}

/// Date UTC (algorithme des jours civils de H. Hinnant).
fn utc_parts(unix: u64) -> [u16; 6] {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    [y as u16, m as u16, d as u16, (secs / 3600) as u16, (secs % 3600 / 60) as u16, (secs % 60) as u16]
}

/// Export CSV (séparateur `;`).
pub fn stats_csv(stats: &[HostStats]) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    w.write_record([
        tr!("Hôte"),
        "IP",
        tr!("Temps (ms)"),
        "TTL",
        tr!("Envoyés"),
        tr!("Réussis"),
        tr!("Échoués"),
        tr!("% d'échec"),
        tr!("Dernier succès"),
        tr!("Dernier échec"),
        tr!("Moyenne (ms)"),
    ])?;
    let opt = |v: Option<String>| v.unwrap_or_default();
    for s in stats {
        w.write_record([
            csv_text(&s.host),
            opt(s.ip.map(|i| i.to_string())),
            opt(s.last_rtt.map(|r| r.to_string())),
            opt(s.ttl.map(|t| t.to_string())),
            s.sent.to_string(),
            s.ok.to_string(),
            s.failed.to_string(),
            format!("{:.1}", s.fail_pct()),
            opt(s.last_ok.map(fmt_local)),
            opt(s.last_fail.map(fmt_local)),
            opt(s.avg().map(|a| format!("{a:.1}"))),
        ])?;
    }
    Ok(String::from_utf8(w.into_inner()?)?)
}

/// Hôte à pinger d'après l'hôte d'une fiche (`https://nas:5001/x` → `nas`).
pub fn ping_target(host: &str) -> String {
    let h = host.trim();
    let h = h.split_once("://").map(|(_, r)| r).unwrap_or(h);
    let h = h.split(['/', '?', '#']).next().unwrap_or(h);
    let h = h.rsplit_once('@').map(|(_, r)| r).unwrap_or(h);
    if let Some(rest) = h.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest).to_string();
    }
    // Une seule `:` = port ; plusieurs = IPv6 nue.
    match h.matches(':').count() {
        1 => h.split(':').next().unwrap_or(h).to_string(),
        _ => h.to_string(),
    }
}

/// Nombre maximal d'hôtes surveillés (un fil par hôte).
pub const MAX_HOSTS: usize = 256;

/// Échecs de suite après lesquels le nom est résolu à nouveau : l'adresse a pu changer.
const RESOLVE_AFTER: u32 = 3;

/// Liste d'hôtes saisie : une par ligne (virgules acceptées), sans doublon.
pub fn parse_hosts(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in text.lines().flat_map(|l| l.split([',', ';'])).map(str::trim).filter(|h| !h.is_empty() && !h.starts_with('#')) {
        if out.len() >= MAX_HOSTS {
            break;
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(h)) {
            out.push(h.to_string());
        }
    }
    out
}

/// Échecs de suite avant de dire qu'un hôte est tombé : un paquet perdu n'est pas une panne.
const DOWN_AFTER: usize = 3;

/// Hôtes déjà annoncés en panne.
#[derive(Default)]
pub struct Watch(std::collections::HashSet<String>);

/// Ce qui a changé depuis le dernier regard.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub down: Vec<String>,
    pub up: Vec<String>,
}

impl Watch {
    /// Un hôte qui n'a jamais répondu n'est pas tombé : rien à annoncer.
    pub fn changes(&mut self, stats: &[HostStats]) -> Changes {
        let mut out = Changes::default();
        self.0.retain(|h| stats.iter().any(|s| s.host == *h));
        for s in stats {
            let lost = s.history.len() >= DOWN_AFTER && s.history.iter().rev().take(DOWN_AFTER).all(Option::is_none);
            if lost && s.ok > 0 && self.0.insert(s.host.clone()) {
                out.down.push(s.host.clone());
            } else if s.last_success == Some(true) && self.0.remove(&s.host) {
                out.up.push(s.host.clone());
            }
        }
        out
    }
}

/// Titre et texte d'un avis ; `None` si rien n'a changé.
pub fn announce(c: &Changes, now: u64) -> Option<(String, String)> {
    const NAMES: usize = 6;
    let title = |hosts: &[String], one: fn(&str) -> String, many: fn(usize) -> String| match hosts {
        [h] => one(h),
        _ => many(hosts.len()),
    };
    let down = |h: &[String]| title(h, |h| tr!("{host} ne répond plus", host = h), |n| tr!("{} hôtes ne répondent plus", n));
    let up = |h: &[String]| title(h, |h| tr!("{host} répond de nouveau", host = h), |n| tr!("{} hôtes répondent de nouveau", n));
    let (first, rest, head) = match (c.down.is_empty(), c.up.is_empty()) {
        (true, true) => return None,
        (false, true) => (&c.down, None, down(&c.down)),
        (false, false) => (&c.down, Some(up(&c.up)), down(&c.down)),
        (true, false) => (&c.up, None, up(&c.up)),
    };
    let mut lines = Vec::new();
    if first.len() > 1 {
        let more = if first.len() > NAMES { ", …" } else { "" };
        lines.push(first[..first.len().min(NAMES)].join(", ") + more);
    }
    lines.extend(rest);
    lines.push(tr!("Multi-ping, {}", fmt_local_time(now)));
    Some((head, lines.join("\n")))
}

/// Surveillance en cours : un fil par hôte ; arrêtée quand elle est lâchée.
pub struct Monitor {
    stats: Arc<Mutex<Vec<HostStats>>>,
    paused: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    interval_ms: Arc<AtomicU64>,
    timeout_ms: Arc<AtomicU64>,
    running: bool,
}

impl Monitor {
    /// Tableau figé, sans aucun fil (démo, ou avant le premier démarrage).
    pub fn idle(stats: Vec<HostStats>) -> Self {
        Self {
            stats: Arc::new(Mutex::new(stats)),
            paused: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(AtomicBool::new(true)),
            interval_ms: Arc::new(AtomicU64::new(5000)),
            timeout_ms: Arc::new(AtomicU64::new(1000)),
            running: false,
        }
    }

    /// Démarre la surveillance de `hosts`, en reprenant les compteurs de
    /// `previous` pour les hôtes déjà connus.
    pub fn start(hosts: &[String], previous: Vec<HostStats>, interval: Duration, timeout: Duration, notify: Notify) -> Self {
        let stats: Vec<HostStats> = hosts
            .iter()
            .map(|h| previous.iter().find(|s| s.host.eq_ignore_ascii_case(h)).cloned().unwrap_or_else(|| HostStats::new(h.clone())))
            .collect();
        let mut m = Self::idle(stats);
        m.stop.store(false, Ordering::SeqCst);
        m.running = true;
        m.set_interval(interval);
        m.set_timeout(timeout);
        for (i, host) in hosts.iter().enumerate() {
            let (stats, paused, stop, interval, timeout, notify) =
                (m.stats.clone(), m.paused.clone(), m.stop.clone(), m.interval_ms.clone(), m.timeout_ms.clone(), notify.clone());
            let host = host.clone();
            std::thread::spawn(move || {
                let mut ip: Option<IpAddr> = stats.lock().unwrap()[i].ip;
                let mut misses = 0;
                while !stop.load(Ordering::Relaxed) {
                    if paused.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                    let (reply, error) = match ip {
                        Some(a) => probe(a, &timeout),
                        None => match icmp::resolve(&host) {
                            Ok(a) => {
                                ip = Some(a);
                                stats.lock().unwrap()[i].ip = Some(a);
                                probe(a, &timeout)
                            }
                            Err(e) => (None, Some(format!("{e:#}"))),
                        },
                    };
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    misses = if reply.is_some() { 0 } else { misses + 1 };
                    if misses >= RESOLVE_AFTER {
                        misses = 0;
                        ip = None;
                    }
                    {
                        let mut s = stats.lock().unwrap();
                        s[i].record(reply, now_unix());
                        if error.is_some() {
                            s[i].error = error;
                        }
                    }
                    notify();
                    // Attente découpée pour réagir vite à l'arrêt.
                    let mut waited = 0;
                    while waited < interval.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                        waited += 100;
                    }
                }
            });
        }
        m
    }

    pub fn snapshot(&self) -> Vec<HostStats> {
        self.stats.lock().unwrap().clone()
    }

    /// Ce que `watch` n'a pas encore annoncé, sans copier les statistiques.
    pub fn changes(&self, watch: &mut Watch) -> Changes {
        watch.changes(&self.stats.lock().unwrap())
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    pub fn set_interval(&self, d: Duration) {
        self.interval_ms.store(d.as_millis() as u64, Ordering::SeqCst);
    }

    pub fn set_timeout(&self, d: Duration) {
        self.timeout_ms.store(d.as_millis() as u64, Ordering::SeqCst);
    }

    /// Remet tous les compteurs à zéro.
    pub fn reset(&self) {
        for s in self.stats.lock().unwrap().iter_mut() {
            s.reset();
        }
    }

    /// Arrête les fils (les statistiques restent lisibles).
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.running = false;
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn probe(ip: IpAddr, timeout: &AtomicU64) -> (Option<Echo>, Option<String>) {
    match icmp::ping(ip, Duration::from_millis(timeout.load(Ordering::Relaxed))) {
        Ok(r) => (r, None),
        Err(e) => (None, Some(format!("{e:#}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Trois échecs après une réponse : panne. La première réponse ensuite : retour. Chacun une seule fois.
    #[test]
    fn a_fall_and_a_return_are_told_once() {
        let mut stats = vec![HostStats::new("a"), HostStats::new("jamais-vu")];
        let mut w = Watch::default();
        let mut play = |reply: Option<Echo>| {
            stats[0].record(reply, 1);
            stats[1].record(None, 1);
            let c = w.changes(&stats);
            (c.down.join(","), c.up.join(","))
        };
        let (none, down, up) = ((String::new(), String::new()), ("a".to_string(), String::new()), (String::new(), "a".to_string()));
        let seen = [echo(1), None, None, echo(1), None, None, None, None, echo(1), echo(1)].map(|r| play(r));
        assert_eq!(seen, [&none, &none, &none, &none, &none, &none, &down, &none, &up, &none].map(Clone::clone));
    }

    #[test]
    fn several_hosts_make_one_message() {
        let names = |n: usize| (1..=n).map(|i| format!("h{i}")).collect::<Vec<_>>();
        assert_eq!(announce(&Changes::default(), 0), None);
        let (title, text) = announce(&Changes { down: names(1), up: vec![] }, 0).unwrap();
        assert_eq!((title.as_str(), text.lines().count()), ("h1 ne répond plus", 1));
        let (title, text) = announce(&Changes { down: names(8), up: names(2) }, 0).unwrap();
        assert_eq!(title, "8 hôtes ne répondent plus");
        assert!(text.starts_with("h1, h2, h3, h4, h5, h6, …\n2 hôtes répondent de nouveau\nMulti-ping, "), "{text}");
        assert_eq!(announce(&Changes { down: vec![], up: names(1) }, 0).unwrap().0, "h1 répond de nouveau");
    }

    fn echo(ms: u32) -> Option<Echo> {
        Some(Echo { rtt_ms: ms, ttl: Some(128) })
    }

    #[test]
    fn stats_update_math() {
        let mut s = HostStats::new("srv");
        assert_eq!(s.fail_pct(), 0.0);
        assert_eq!(s.avg(), None);
        s.record(echo(10), 100);
        s.record(None, 105);
        s.record(echo(20), 110);
        s.record(None, 115);
        assert_eq!((s.sent, s.ok, s.failed), (4, 2, 2));
        assert_eq!(s.fail_pct(), 50.0);
        assert_eq!(s.avg(), Some(15.0));
        assert_eq!((s.last_ok, s.last_fail), (Some(110), Some(115)));
        assert_eq!(s.last_rtt, None);
        assert_eq!(s.ttl, Some(128));
        assert_eq!(s.last_success, Some(false));
        assert!(s.recent_failure(1));
        assert_eq!(s.history, [Some(10), None, Some(20), None]);
    }

    #[test]
    fn history_is_capped() {
        let mut s = HostStats::new("h");
        for i in 0..(HISTORY as u32 + 15) {
            s.record(echo(i), 0);
        }
        assert_eq!(s.history.len(), HISTORY);
        assert_eq!(s.history.back(), Some(&Some(HISTORY as u32 + 14)));
        assert_eq!(s.history.front(), Some(&Some(15)));
    }

    #[test]
    fn reset_keeps_host_and_ip() {
        let mut s = HostStats::new("h");
        s.ip = Some("10.0.0.1".parse().unwrap());
        s.record(echo(5), 1);
        s.reset();
        assert_eq!((s.host.as_str(), s.sent, s.avg()), ("h", 0, None));
        assert!(s.ip.is_some() && s.history.is_empty());
    }

    #[test]
    fn csv_export_escapes() {
        let mut s = HostStats::new("hôte;\"bizarre\"");
        s.record(echo(4), 0);
        s.record(None, 0);
        let csv = stats_csv(&[s]).unwrap();
        let line = csv.lines().nth(1).unwrap();
        assert!(line.starts_with("\"hôte;\"\"bizarre\"\"\";;;128;2;1;1;50.0;"), "{line}");
        assert!(line.ends_with(";4.0"), "{line}");
    }

    #[test]
    fn utc_date_conversion() {
        assert_eq!(utc_parts(0), [1970, 1, 1, 0, 0, 0]);
        assert_eq!(utc_parts(1_798_459_445), [2026, 12, 28, 12, 4, 5]);
        assert_eq!(fmt_local(0).len(), 19);
    }

    #[test]
    fn targets_from_entry_hosts() {
        assert_eq!(ping_target("https://nas.chantier.lan:5001/web"), "nas.chantier.lan");
        assert_eq!(ping_target("10.20.0.12"), "10.20.0.12");
        assert_eq!(ping_target("srv:3390"), "srv");
        assert_eq!(ping_target("[fe80::1]:22"), "fe80::1");
        assert_eq!(ping_target("fe80::1"), "fe80::1");
        assert_eq!(ping_target("admin@routeur"), "routeur");
    }

    #[test]
    fn hosts_parsing_dedups() {
        assert_eq!(parse_hosts("a\n b, A\n\n# commentaire\nc;b"), ["a", "b", "c"]);
    }

    #[cfg(windows)]
    #[test]
    fn monitor_pings_localhost() {
        let hosts = vec!["127.0.0.1".to_string(), "nom-inexistant.invalid".to_string()];
        let m = Monitor::start(&hosts, Vec::new(), Duration::from_millis(100), Duration::from_millis(500), Arc::new(|| {}));
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(20) {
            let s = m.snapshot();
            if s[0].ok >= 2 && s[1].failed >= 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let s = m.snapshot();
        assert!(s[0].ok >= 2, "{:?}", s[0]);
        assert_eq!(s[0].failed, 0);
        assert!(s[1].failed >= 1 && s[1].error.is_some());
        m.set_paused(true);
        std::thread::sleep(Duration::from_millis(600));
        m.reset();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(m.snapshot()[0].sent, 0);
    }

    #[test]
    fn host_list_is_capped() {
        let text: String = (0..1000).map(|i| format!("10.0.{}.{}\n", i / 250, i % 250)).collect();
        assert_eq!(parse_hosts(&text).len(), MAX_HOSTS);
    }
}
