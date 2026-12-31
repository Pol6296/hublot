//! Traceroute : un écho par durée de vie croissante, trois essais par saut.
//! L'envoi est passé en paramètre, pour mesurer une route simulée.

use std::collections::HashSet;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;

use crate::icmp::{self, Hop, HopState, Unreachable};
use crate::netscan::{csv_text, Notify};

pub const MAX_HOPS: u8 = 30;
pub const TRIES: usize = 3;
pub const TIMEOUT: Duration = Duration::from_secs(1);

/// Un saut, complété essai après essai.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub ttl: u8,
    pub addr: Option<IpAddr>,
    pub name: Option<String>,
    /// `None` : essai perdu, ou pas encore fait.
    pub times: [Option<u32>; TRIES],
    pub sent: u8,
    pub state: Option<HopState>,
}

impl Row {
    /// Pourcentage d'essais restés sans réponse.
    pub fn loss(&self) -> u32 {
        let sent = u32::from(self.sent);
        let lost = sent.saturating_sub(self.times.iter().flatten().count() as u32);
        (lost * 100 + sent / 2).checked_div(sent).unwrap_or(0)
    }

    /// L'état en toutes lettres.
    pub fn state_text(&self) -> String {
        match self.state {
            None if usize::from(self.sent) < TRIES => tr!("en cours").into(),
            None => tr!("ne répond pas").into(),
            Some(HopState::Transit) => tr!("répond").into(),
            Some(HopState::Reached) => tr!("arrivé").into(),
            Some(HopState::Unreachable(why)) => tr!("injoignable : {why}", why = reason(why)),
        }
    }
}

/// Pourquoi la destination est injoignable.
pub fn reason(why: Unreachable) -> String {
    match why {
        Unreachable::Network => tr!("réseau inaccessible").into(),
        Unreachable::Host => tr!("hôte inaccessible").into(),
        Unreachable::Protocol => tr!("protocole refusé").into(),
        Unreachable::Port => tr!("port inaccessible").into(),
        Unreachable::Prohibited => tr!("accès interdit par un filtre").into(),
        Unreachable::Other(code) => tr!("erreur Windows {code}", code = code),
    }
}

/// Pourquoi la mesure s'est terminée.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Reached,
    Unreachable(Unreachable),
    /// L'adresse `addr`, déjà vue au saut `first`, revient au saut `again`.
    Loop {
        addr: IpAddr,
        first: u8,
        again: u8,
    },
    MaxHops,
    Stopped,
}

/// Mesure la route avec `probe(ttl)` ; `tell` reçoit le saut après chaque essai.
pub fn measure(mut probe: impl FnMut(u8) -> Result<Option<Hop>>, cancel: &AtomicBool, mut tell: impl FnMut(&Row)) -> Result<End> {
    // Adresse de chaque saut déjà mesuré, pour repérer une boucle.
    let mut seen: Vec<Option<IpAddr>> = Vec::new();
    let mut back_before = false;
    for ttl in 1..=MAX_HOPS {
        let mut row = Row { ttl, ..Default::default() };
        for i in 0..TRIES {
            if cancel.load(Ordering::SeqCst) {
                return Ok(End::Stopped);
            }
            let reply = probe(ttl)?;
            // Arrêtée pendant l'attente : ce résultat n'intéresse plus personne.
            if cancel.load(Ordering::SeqCst) {
                return Ok(End::Stopped);
            }
            row.sent += 1;
            if let Some(hop) = reply {
                row.times[i] = Some(hop.rtt_ms);
                row.addr.get_or_insert(hop.addr);
                // Une arrivée ou un refus l'emporte sur un saut intermédiaire.
                if matches!(row.state, None | Some(HopState::Transit)) {
                    row.state = Some(hop.state);
                }
            }
            tell(&row);
        }
        match row.state {
            Some(HopState::Reached) => return Ok(End::Reached),
            Some(HopState::Unreachable(why)) => return Ok(End::Unreachable(why)),
            _ => {}
        }
        if let Some(addr) = row.addr {
            // De retour : déjà vue, avec autre chose entre-temps. Un seul retour peut venir
            // d'un partage de charge ; deux sauts de suite qui reviennent font une boucle.
            let first = seen.iter().position(|a| *a == Some(addr)).filter(|&i| seen[i..].iter().any(|a| *a != Some(addr)));
            if let Some(first) = first {
                if back_before {
                    return Ok(End::Loop { addr, first: first as u8 + 1, again: ttl });
                }
            }
            back_before = first.is_some();
        }
        seen.push(row.addr);
    }
    Ok(End::MaxHops)
}

/// Ce que la mesure en cours envoie à l'écran.
#[derive(Debug)]
pub enum Event {
    Target(IpAddr),
    Row(Row),
    Name(IpAddr, String),
    End(Result<End, String>),
}

/// Une mesure dans son fil ; lâchée, elle s'arrête.
pub struct Trace {
    pub rx: Receiver<Event>,
    cancel: Arc<AtomicBool>,
}

impl Trace {
    pub fn start(host: String, notify: Notify) -> Self {
        Self::spawn(move || icmp::resolve(&host), |ip, ttl| icmp::hop(ip, ttl, TIMEOUT), icmp::reverse_dns, notify)
    }

    fn spawn(
        resolve: impl FnOnce() -> Result<IpAddr> + Send + 'static,
        mut probe: impl FnMut(IpAddr, u8) -> Result<Option<Hop>> + Send + 'static,
        lookup: impl Fn(IpAddr) -> Option<String> + Send + 'static,
        notify: Notify,
    ) -> Self {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        std::thread::spawn(move || {
            let ip = match resolve() {
                Ok(ip) => ip,
                Err(e) => {
                    let _ = tx.send(Event::End(Err(format!("{e:#}"))));
                    return notify();
                }
            };
            let _ = tx.send(Event::Target(ip));
            // Les noms se cherchent à part : une résolution lente ne retarde pas la mesure.
            let (addresses, to_name) = channel::<IpAddr>();
            let (names, told, cancelled) = (tx.clone(), notify.clone(), stop.clone());
            std::thread::spawn(move || {
                for addr in to_name {
                    if cancelled.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Some(name) = lookup(addr) {
                        if names.send(Event::Name(addr, name)).is_err() {
                            break;
                        }
                        told();
                    }
                }
            });
            let mut known = HashSet::new();
            let end = measure(
                |ttl| probe(ip, ttl),
                &stop,
                |row| {
                    let _ = tx.send(Event::Row(row.clone()));
                    if let Some(addr) = row.addr.filter(|a| known.insert(*a)) {
                        let _ = addresses.send(addr);
                    }
                    notify();
                },
            );
            let _ = tx.send(Event::End(end.map_err(|e| format!("{e:#}"))));
            notify();
        });
        Self { rx, cancel }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Tableau pour le presse-papiers (tabulations) ou le fichier CSV (`;`).
pub fn table(rows: &[Row], delimiter: u8) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(delimiter).from_writer(Vec::new());
    w.write_record([
        tr!("Saut"),
        tr!("Adresse"),
        tr!("Nom"),
        tr!("Temps 1 (ms)"),
        tr!("Temps 2 (ms)"),
        tr!("Temps 3 (ms)"),
        tr!("Pertes (%)"),
        tr!("État"),
    ])?;
    for r in rows {
        let [a, b, c] = r.times.map(|t| t.map(|ms| ms.to_string()).unwrap_or_default());
        w.write_record([
            r.ttl.to_string(),
            r.addr.map(|a| a.to_string()).unwrap_or_default(),
            csv_text(r.name.as_deref().unwrap_or_default()),
            a,
            b,
            c,
            r.loss().to_string(),
            r.state_text(),
        ])?;
    }
    Ok(String::from_utf8(w.into_inner()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;
    use std::sync::Mutex;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, n])
    }

    /// Route simulée : `Some(n)` répond depuis 10.0.0.n, `None` reste muet ; le dernier est la destination.
    fn route(hops: &'static [Option<u8>], last: HopState) -> impl FnMut(u8) -> Result<Option<Hop>> {
        move |ttl| {
            let i = (ttl as usize).min(hops.len()) - 1;
            let state = if i == hops.len() - 1 { last } else { HopState::Transit };
            Ok(hops[i].map(|n| Hop { addr: ip(n), rtt_ms: ttl as u32, state }))
        }
    }

    fn follow(probe: impl FnMut(u8) -> Result<Option<Hop>>) -> (Vec<Row>, End) {
        let mut rows: Vec<Row> = Vec::new();
        let end = measure(probe, &AtomicBool::new(false), |r| {
            rows.retain(|x| x.ttl != r.ttl);
            rows.push(r.clone());
        });
        (rows, end.unwrap())
    }

    #[test]
    fn un_saut_muet_ne_coupe_pas_la_route() {
        let (rows, end) = follow(route(&[Some(1), None, Some(3)], HopState::Reached));
        assert_eq!(end, End::Reached);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[1].addr, rows[1].sent, rows[1].loss()), (None, 3, 100));
        assert_eq!(rows[1].state_text(), "ne répond pas");
        assert_eq!((rows[2].addr, rows[2].times, rows[2].loss()), (Some(ip(3)), [Some(3); 3], 0));
        assert_eq!(rows[0].state_text(), "répond");
        assert_eq!(rows[2].state_text(), "arrivé");
    }

    #[test]
    fn les_pertes_comptent_les_essais_sans_reponse() {
        let mut n = 0;
        let (rows, _) = follow(move |_| {
            n += 1;
            Ok((n == 2).then_some(Hop { addr: ip(9), rtt_ms: 4, state: HopState::Reached }))
        });
        assert_eq!((rows[0].times, rows[0].loss(), rows[0].addr), ([None, Some(4), None], 67, Some(ip(9))));
    }

    #[test]
    fn une_destination_injoignable_arrete_la_mesure() {
        let no = HopState::Unreachable(Unreachable::Host);
        let (rows, end) = follow(route(&[Some(1), Some(2)], no));
        assert_eq!(end, End::Unreachable(Unreachable::Host));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].state_text(), "injoignable : hôte inaccessible");
    }

    #[test]
    fn une_boucle_de_routage_est_reperee() {
        let (rows, end) =
            follow(|ttl| Ok(Some(Hop { addr: ip(if ttl == 1 { 1 } else { 2 + ttl % 2 }), rtt_ms: 1, state: HopState::Transit })));
        assert_eq!(end, End::Loop { addr: ip(3), first: 3, again: 5 }.clone(), "{rows:?}");
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn un_routeur_vu_deux_fois_de_suite_ou_une_seule_reprise_ne_font_pas_une_boucle() {
        let (rows, end) = follow(route(&[Some(1), Some(2), Some(2), Some(3), Some(2), Some(4)], HopState::Reached));
        assert_eq!((rows.len(), end), (6, End::Reached));
    }

    #[test]
    fn jamais_plus_de_trente_sauts() {
        let (rows, end) = follow(|_| Ok(None));
        assert_eq!((rows.len(), end), (30, End::MaxHops));
    }

    #[test]
    fn l_arret_coupe_apres_l_essai_en_cours() {
        let cancel = AtomicBool::new(false);
        let mut calls = 0;
        let end = measure(
            |_| {
                calls += 1;
                if calls == 5 {
                    cancel.store(true, Ordering::SeqCst);
                }
                Ok(None)
            },
            &cancel,
            |_| {},
        );
        assert_eq!((end.unwrap(), calls), (End::Stopped, 5));
    }

    /// Lâcher la mesure pendant une attente : plus aucun essai, et les deux fils rendent la main.
    #[test]
    fn lacher_la_mesure_libere_les_fils() {
        let (waiting_tx, waiting) = channel();
        let (release, released) = channel::<()>();
        let released = Mutex::new(released);
        let alive = Arc::new(());
        let (a, b) = (alive.clone(), alive.clone());
        let trace = Trace::spawn(
            || Ok(ip(9)),
            move |_, _| {
                let _ = &a;
                waiting_tx.send(()).unwrap();
                released.lock().unwrap().recv().unwrap();
                Ok(None)
            },
            move |_| {
                let _ = &b;
                None
            },
            Arc::new(|| {}),
        );
        waiting.recv().unwrap();
        drop(trace);
        release.send(()).unwrap();
        // La fermeture d'envoi est lâchée avec son fil : aucun essai de plus n'est demandé.
        assert!(waiting.recv_timeout(Duration::from_secs(20)) == Err(RecvTimeoutError::Disconnected));
        while Arc::strong_count(&alive) > 1 {
            std::thread::yield_now();
        }
    }

    /// Un nom lent ne retarde pas la mesure : il arrive après la fin.
    #[test]
    fn les_noms_arrivent_a_part() {
        let (release, released) = channel::<()>();
        let released = Mutex::new(released);
        let trace = Trace::spawn(
            || Ok(ip(2)),
            |_, ttl| Ok(route(&[Some(1), Some(2)], HopState::Reached)(ttl)?),
            move |a| {
                released.lock().unwrap().recv().ok()?;
                Some(format!("hote-{a}.exemple.lan"))
            },
            Arc::new(|| {}),
        );
        let next = || trace.rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(next(), Event::Target(a) if a == ip(2)));
        let end = std::iter::repeat_with(next).find_map(|e| match e {
            Event::End(r) => Some(r),
            Event::Name(..) => panic!("le nom a retardé la mesure"),
            _ => None,
        });
        assert_eq!(end, Some(Ok(End::Reached)));
        release.send(()).unwrap();
        release.send(()).unwrap();
        for n in [1, 2] {
            assert!(matches!(next(), Event::Name(a, s) if a == ip(n) && s == format!("hote-10.0.0.{n}.exemple.lan")));
        }
    }

    #[test]
    fn un_nom_introuvable_finit_par_une_erreur() {
        let trace = Trace::start("nom-inexistant.invalid".into(), Arc::new(|| {}));
        let e = trace.rx.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(&e, Event::End(Err(m)) if m.contains("nom-inexistant.invalid")), "{e:?}");
    }

    #[test]
    fn export_protege_contre_les_formules() {
        let row = Row {
            ttl: 1,
            addr: Some(ip(1)),
            name: Some("=cmd|'/c calc'!A1".into()),
            times: [Some(2), None, Some(3)],
            sent: 3,
            state: Some(HopState::Transit),
        };
        let csv = table(&[row.clone(), Row { ttl: 2, sent: 3, ..Default::default() }], b';').unwrap();
        let mut lines = csv.lines().skip(1);
        assert_eq!(lines.next(), Some("1;10.0.0.1;'=cmd|'/c calc'!A1;2;;3;33;répond"));
        assert_eq!(lines.next(), Some("2;;;;;;100;ne répond pas"));
        assert!(table(&[row], b'\t').unwrap().contains("\t'=cmd"));
    }
}
