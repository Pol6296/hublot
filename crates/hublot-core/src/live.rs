//! État en direct des fiches : leur port répond-il ?
//! Les tests partent par vagues dans quelques fils, qui s'arrêtent dès que la
//! file est vide ; l'interface ne fait que lire le dernier résultat.
use std::collections::{HashMap, VecDeque};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::icmp;
use crate::netscan::Notify;

/// Tests simultanés au plus.
pub const THREADS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Up,
    Down,
    /// Jamais testé, ou résultat trop vieux pour être cru.
    Unknown,
}

type Check = dyn Fn(&str, u16) -> bool + Send + Sync;

/// Durées et test, remplaçables dans les tests.
struct Config {
    period: Duration,
    stale: Duration,
    check: Box<Check>,
}

impl Default for Config {
    fn default() -> Self {
        Self { period: Duration::from_secs(30), stale: Duration::from_secs(90), check: Box::new(answers) }
    }
}

/// Le port accepte-t-il une connexion ? Un nom introuvable vaut « non ».
fn answers(host: &str, port: u16) -> bool {
    icmp::resolve(host).is_ok_and(|ip| TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(2)).is_ok())
}

struct Slot {
    port: u16,
    /// Distingue une cible retirée puis remise : l'ancien résultat est jeté.
    generation: u64,
    /// Mise en file du dernier test.
    asked: Option<Instant>,
    pending: bool,
    result: Option<(bool, Instant)>,
}

impl Slot {
    fn health(&self, now: Instant, stale: Duration) -> Health {
        match self.result {
            Some((up, at)) if now.saturating_duration_since(at) < stale => {
                if up {
                    Health::Up
                } else {
                    Health::Down
                }
            }
            _ => Health::Unknown,
        }
    }
}

struct Job {
    host: String,
    port: u16,
    generation: u64,
}

#[derive(Default)]
struct State {
    slots: HashMap<String, Vec<Slot>>,
    queue: VecDeque<Job>,
    workers: usize,
}

struct Shared {
    state: Mutex<State>,
    cfg: Config,
    notify: Notify,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Un fil : vide la file, puis s'arrête.
    fn work(&self) {
        loop {
            let job = {
                let mut st = self.lock();
                match st.queue.pop_front() {
                    Some(j) => j,
                    None => {
                        st.workers -= 1;
                        return;
                    }
                }
            };
            let up = (self.cfg.check)(&job.host, job.port);
            let now = Instant::now();
            let changed = {
                let mut st = self.lock();
                let slot = st.slots.get_mut(&job.host).and_then(|v| v.iter_mut().find(|s| s.generation == job.generation));
                slot.is_some_and(|s| {
                    let before = s.health(now, self.cfg.stale);
                    s.pending = false;
                    s.result = Some((up, now));
                    before != s.health(now, self.cfg.stale)
                })
            };
            if changed {
                (self.notify)();
            }
        }
    }
}

/// Surveille une liste de ports TCP. À l'arrêt tant qu'il n'y a pas de cible.
pub struct Monitor {
    shared: Arc<Shared>,
    /// Dernière liste reçue, pour ne rien faire si elle n'a pas changé.
    targets: Vec<(String, u16)>,
    generation: u64,
    active: bool,
    /// Prochain instant où `tick` a quelque chose à faire.
    next: Option<Instant>,
}

impl Monitor {
    pub fn new(notify: Notify) -> Self {
        Self::with_config(notify, Config::default())
    }

    fn with_config(notify: Notify, cfg: Config) -> Self {
        let shared = Arc::new(Shared { state: Mutex::default(), cfg, notify });
        Self { shared, targets: Vec::new(), generation: 0, active: false, next: None }
    }

    /// Remplace les cibles ; celles qui restent gardent leur résultat.
    pub fn set_targets(&mut self, targets: Vec<(String, u16)>) {
        if self.targets == targets {
            return;
        }
        let mut st = self.shared.lock();
        let mut old = std::mem::take(&mut st.slots);
        for (host, port) in &targets {
            // Un nom vide désignerait ce PC.
            if host.trim().is_empty() || *port == 0 {
                continue;
            }
            if !st.slots.contains_key(host) {
                st.slots.insert(host.clone(), Vec::new());
            }
            let slots = st.slots.get_mut(host).expect("hôte ajouté juste avant");
            if slots.iter().any(|s| s.port == *port) {
                continue;
            }
            let kept = old.get_mut(host).and_then(|v| v.iter().position(|s| s.port == *port).map(|i| v.swap_remove(i)));
            slots.push(kept.unwrap_or_else(|| {
                self.generation += 1;
                Slot { port: *port, generation: self.generation, asked: None, pending: false, result: None }
            }));
        }
        let State { slots, queue, .. } = &mut *st;
        queue.retain(|j| slots.get(&j.host).is_some_and(|v| v.iter().any(|s| s.generation == j.generation)));
        self.next = (self.active && !slots.is_empty()).then(Instant::now);
        drop(st);
        self.targets = targets;
    }

    /// À appeler à chaque image : lance les tests dus. Inactif (fenêtre
    /// réduite), rien ne part et ce qui attendait est abandonné.
    pub fn tick(&mut self, active: bool) {
        let now = Instant::now();
        if active == self.active && self.next.is_none_or(|t| now < t) {
            return;
        }
        self.active = active;
        self.next = None;
        let Config { period, stale, .. } = self.shared.cfg;
        let mut st = self.shared.lock();
        let State { slots, queue, workers } = &mut *st;
        if !active {
            for j in queue.drain(..) {
                if let Some(s) = slots.get_mut(&j.host).and_then(|v| v.iter_mut().find(|s| s.generation == j.generation)) {
                    s.pending = false;
                    s.asked = None;
                }
            }
            return;
        }
        for (host, list) in slots.iter_mut() {
            for s in list {
                if !s.pending && s.asked.is_none_or(|t| now.saturating_duration_since(t) >= period) {
                    s.pending = true;
                    s.asked = Some(now);
                    queue.push_back(Job { host: host.clone(), port: s.port, generation: s.generation });
                }
                // Prochain test, ou péremption du résultat affiché. Un test qui traîne est revu sans boucler.
                let due = s.asked.map_or(now, |t| t + period).max(now + period / 30);
                let expiry = s.result.map(|(_, at)| at + stale).filter(|t| *t > now);
                self.next = self.next.into_iter().chain(expiry).chain([due]).min();
            }
        }
        let missing = THREADS.min(*workers + queue.len()) - *workers;
        for _ in 0..missing {
            let shared = self.shared.clone();
            if std::thread::Builder::new().name("etat-direct".into()).spawn(move || shared.work()).is_ok() {
                *workers += 1;
            }
        }
    }

    /// Dernier état connu ; ne fait aucun réseau.
    pub fn health(&self, host: &str, port: u16) -> Health {
        if self.targets.is_empty() {
            return Health::Unknown;
        }
        let st = self.shared.lock();
        let slot = st.slots.get(host).and_then(|v| v.iter().find(|s| s.port == port));
        slot.map_or(Health::Unknown, |s| s.health(Instant::now(), self.shared.cfg.stale))
    }

    /// Délai avant le prochain `tick` utile ; `None` s'il n'y a rien à faire.
    pub fn next_wake(&self) -> Option<Duration> {
        self.next.map(|t| t.saturating_duration_since(Instant::now()))
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // Les fils finissent leur test en cours, ne trouvent plus rien et s'arrêtent.
        let mut st = self.shared.lock();
        st.queue.clear();
        st.slots.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

    const MS: Duration = Duration::from_millis(1);

    fn quiet() -> Notify {
        Arc::new(|| {})
    }

    fn fake(period: Duration, stale: Duration, check: impl Fn(&str, u16) -> bool + Send + Sync + 'static) -> Config {
        Config { period, stale, check: Box::new(check) }
    }

    fn wait(what: &str, mut ok: impl FnMut() -> bool) {
        let t = Instant::now();
        while !ok() {
            assert!(t.elapsed() < Duration::from_secs(20), "jamais : {what}");
            std::thread::sleep(2 * MS);
        }
    }

    fn workers(m: &Monitor) -> usize {
        m.shared.lock().workers
    }

    fn hosts(n: usize) -> Vec<(String, u16)> {
        (0..n).map(|i| (format!("h{i}"), 1)).collect()
    }

    #[test]
    fn port_ouvert_refuse_et_nom_inconnu() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = l.local_addr().unwrap().port();
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut m = Monitor::new(quiet());
        assert_eq!(m.next_wake(), None);
        m.set_targets(vec![("127.0.0.1".into(), open), ("127.0.0.1".into(), closed), ("nom..invalide".into(), 80)]);
        assert_eq!(m.health("127.0.0.1", open), Health::Unknown);
        m.tick(true);
        wait("trois résultats", || {
            m.health("127.0.0.1", open) == Health::Up
                && m.health("127.0.0.1", closed) == Health::Down
                && m.health("nom..invalide", 80) == Health::Down
        });
        assert_eq!(m.health("127.0.0.1", 1), Health::Unknown);
        assert!(m.next_wake().unwrap() <= Duration::from_secs(30));
    }

    #[test]
    fn resultat_perime_redevient_inconnu() {
        let mut m = Monitor::with_config(quiet(), fake(Duration::from_secs(60), 150 * MS, |_, _| true));
        m.set_targets(hosts(1));
        m.tick(true);
        wait("joignable", || m.health("h0", 1) == Health::Up);
        // Un seul test : le suivant est dans une minute.
        std::thread::sleep(200 * MS);
        assert_eq!(m.health("h0", 1), Health::Unknown);
    }

    #[test]
    fn inactif_ne_lance_rien_et_abandonne_la_file() {
        let (runs, hold) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(true)));
        let (r, h) = (runs.clone(), hold.clone());
        let check = move |_: &str, _| {
            r.fetch_add(1, SeqCst);
            while h.load(SeqCst) {
                std::thread::sleep(MS);
            }
            true
        };
        let mut m = Monitor::with_config(quiet(), fake(MS, Duration::from_secs(60), check));
        m.set_targets(hosts(40));
        m.tick(false);
        std::thread::sleep(30 * MS);
        assert_eq!((runs.load(SeqCst), workers(&m), m.next_wake()), (0, 0, None));
        m.tick(true);
        wait("tous les fils occupés", || runs.load(SeqCst) == THREADS);
        m.tick(false);
        hold.store(false, SeqCst);
        wait("fils arrêtés", || workers(&m) == 0);
        assert_eq!(runs.load(SeqCst), THREADS, "la file d'attente n'est pas testée");
        // De retour à l'écran, les cibles abandonnées partent aussitôt.
        m.tick(true);
        wait("toutes testées", || (0..40).all(|i| m.health(&format!("h{i}"), 1) == Health::Up));
    }

    #[test]
    fn mille_cibles_seize_fils() {
        let (now, max) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (n, x) = (now.clone(), max.clone());
        let check = move |_: &str, _| {
            x.fetch_max(n.fetch_add(1, SeqCst) + 1, SeqCst);
            // Les premiers s'attendent : un PC chargé lancerait sinon les fils trop tard pour se croiser.
            let t = Instant::now();
            while x.load(SeqCst) < THREADS && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(MS);
            }
            std::thread::sleep(MS);
            n.fetch_sub(1, SeqCst);
            true
        };
        let mut m = Monitor::with_config(quiet(), fake(Duration::from_secs(60), Duration::from_secs(90), check));
        m.set_targets(hosts(1000));
        m.tick(true);
        wait("toutes testées", || {
            m.tick(true);
            assert!(workers(&m) <= THREADS);
            m.health("h999", 1) == Health::Up && workers(&m) == 0
        });
        assert!((0..1000).all(|i| m.health(&format!("h{i}"), 1) == Health::Up));
        assert_eq!(max.load(SeqCst), THREADS);
    }

    /// Le résultat tardif d'une cible retirée est jeté, même si elle est revenue entre-temps.
    #[test]
    fn cible_retiree() {
        let (hold, notes) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
        let (h, n) = (hold.clone(), notes.clone());
        let notify: Notify = Arc::new(move || {
            n.fetch_add(1, SeqCst);
        });
        let check = move |_: &str, _| {
            while h.load(SeqCst) {
                std::thread::sleep(MS);
            }
            true
        };
        let mut m = Monitor::with_config(notify, fake(Duration::from_secs(60), Duration::from_secs(90), check));
        m.set_targets(hosts(1));
        m.tick(true);
        wait("test en cours", || m.shared.lock().queue.is_empty());
        m.set_targets(vec![]);
        assert_eq!(m.next_wake(), None);
        m.set_targets(hosts(1));
        hold.store(false, SeqCst);
        wait("fil arrêté", || workers(&m) == 0);
        assert_eq!((m.health("h0", 1), notes.load(SeqCst)), (Health::Unknown, 0));
        m.tick(true);
        wait("nouveau test", || m.health("h0", 1) == Health::Up);
    }

    #[test]
    fn previent_seulement_quand_l_etat_change() {
        let (up, runs, notes) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (u, r, n) = (up.clone(), runs.clone(), notes.clone());
        let notify: Notify = Arc::new(move || {
            n.fetch_add(1, SeqCst);
        });
        let check = move |_: &str, _| {
            r.fetch_add(1, SeqCst);
            u.load(SeqCst)
        };
        let mut m = Monitor::with_config(notify, fake(5 * MS, Duration::from_secs(90), check));
        m.set_targets(hosts(1));
        wait("cinq tests", || {
            m.tick(true);
            runs.load(SeqCst) >= 5
        });
        assert_eq!(notes.load(SeqCst), 1);
        up.store(false, SeqCst);
        wait("injoignable", || {
            m.tick(true);
            m.health("h0", 1) == Health::Down && notes.load(SeqCst) == 2
        });
    }

    #[test]
    fn cibles_gardees_en_double_ou_vides() {
        let mut m = Monitor::with_config(quiet(), fake(Duration::from_secs(60), Duration::from_secs(90), |_, _| true));
        m.set_targets(vec![("a".into(), 1), ("a".into(), 1), ("a".into(), 2), (" ".into(), 1), ("b".into(), 0)]);
        assert_eq!(m.shared.lock().slots.values().map(Vec::len).sum::<usize>(), 2);
        m.tick(true);
        wait("testées", || m.health("a", 1) == Health::Up && m.health("a", 2) == Health::Up);
        // Une cible qui reste garde son résultat.
        m.set_targets(vec![("a".into(), 2), ("c".into(), 1)]);
        assert_eq!((m.health("a", 2), m.health("a", 1), m.health("c", 1)), (Health::Up, Health::Unknown, Health::Unknown));
    }

    #[test]
    fn abandon_arrete_les_fils() {
        let (runs, hold) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(true)));
        let (r, h) = (runs.clone(), hold.clone());
        let check = move |_: &str, _| {
            r.fetch_add(1, SeqCst);
            while h.load(SeqCst) {
                std::thread::sleep(MS);
            }
            true
        };
        let mut m = Monitor::with_config(quiet(), fake(MS, Duration::from_secs(90), check));
        m.set_targets(hosts(100));
        m.tick(true);
        wait("tous les fils occupés", || runs.load(SeqCst) == THREADS);
        let shared = m.shared.clone();
        drop(m);
        hold.store(false, SeqCst);
        wait("fils arrêtés", || shared.lock().workers == 0);
        assert_eq!(runs.load(SeqCst), THREADS);
    }
}
