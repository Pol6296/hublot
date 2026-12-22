//! État de la supervision : relevés, santé de chaque fiche, page Problèmes et jetons de la TV.
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::supervision::grafana::{self, Dashboard};
use hublot_core::supervision::matching::{self, HostRef, Match};
use hublot_core::supervision::zabbix::{self, Snapshot};
use hublot_core::supervision::{Config, Failure, Server, ServerKind, Token, Transport, TvContent};
use hublot_core::{Database, Entry, Protocol, Vault};
use uuid::Uuid;

use super::tv::{Page, Tv};
use super::{now, Board, Row, ServerView};
use crate::app::{HublotApp, Tab};

const EVERY: Duration = Duration::from_secs(60);
pub const LOCKED: &str = "coffre verrouillé";
const WAITING: &str = "premier relevé en cours";

/// Santé d'une fiche. Dans le doute, `Unknown` : jamais un faux vert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Unknown,
    /// Hôte Zabbix à choisir à la main.
    Choose,
    Ok,
    Maintenance,
    /// Gravité du pire problème.
    Problem(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryState {
    pub health: Health,
    pub host: Option<HostRef>,
    pub choices: Vec<HostRef>,
    /// L'hôte choisi à la main n'existe plus.
    pub lost: bool,
    /// Pourquoi l'état est inconnu.
    pub reason: String,
}

/// Dernier relevé d'un serveur.
#[derive(Debug, Default)]
pub struct Poll {
    /// Augmente à chaque modification du serveur : un relevé parti avant est jeté.
    generation: u64,
    busy: bool,
    started: Option<Instant>,
    /// Un premier résultat, bon ou mauvais, est arrivé.
    done: bool,
    /// Augmente à chaque résultat, pour recalculer ce qui en dépend.
    revision: u64,
    pub failure: Option<String>,
    pub last_ok: Option<i64>,
    pub snapshot: Option<Snapshot>,
    pub dashboards: Vec<Dashboard>,
}

impl Poll {
    pub fn view(&self, name: &str) -> ServerView {
        ServerView { name: name.into(), failure: self.failure.clone(), last_ok: self.last_ok }
    }

    /// Relevé réussi, récent, et non suivi d'un échec.
    pub fn known(&self, now: i64) -> bool {
        self.view("").known(now)
    }

    fn reason(&self) -> String {
        match (&self.failure, self.last_ok) {
            (Some(f), _) => f.clone(),
            (None, None) => WAITING.into(),
            (None, Some(_)) => "relevé trop ancien".into(),
        }
    }
}

pub enum Data {
    Zabbix(Snapshot),
    Grafana(Vec<Dashboard>),
}

/// Relevé à faire.
pub struct Job {
    server: Server,
    generation: u64,
    token: Token,
}

/// Relevé fini, à l'heure `at`.
struct Done {
    server: Uuid,
    generation: u64,
    at: i64,
    result: Result<Data, Failure>,
}

/// Lit un serveur : tout ou rien.
pub fn read(transport: &dyn Transport, server: &Server, token: &Token) -> Result<Data, Failure> {
    match server.kind {
        ServerKind::Zabbix => zabbix::fetch(transport, server, token).map(Data::Zabbix),
        ServerKind::Grafana => grafana::dashboards(transport, server, token).map(Data::Grafana),
    }
}

/// Action reprise une fois le coffre ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    SaveServer,
    LaunchTv,
}

/// Capture de la TV, demandée en ligne de commande.
pub struct TvShot {
    pub size: [i32; 2],
    pub page: usize,
    pub path: PathBuf,
}

/// Ce dont dépendent la santé des fiches et la page Problèmes.
type Seen = (bool, bool, Vec<(Uuid, bool, u64)>);

pub struct Supervision {
    pub config: Config,
    /// `supervision.json` illisible : jamais écrasé, et aucun jeton purgé.
    pub unreadable: bool,
    pub polls: HashMap<Uuid, Poll>,
    pub states: HashMap<Uuid, EntryState>,
    /// Page Problèmes de la fenêtre principale.
    pub board: Board,
    pub settings: super::settings::SettingsState,
    pub view: super::view::ViewState,
    pub resume: Option<Resume>,
    /// Le carnet ou la configuration a changé.
    pub dirty: bool,
    pub shot: Option<TvShot>,
    seen: Option<Seen>,
    pub tv: Option<Tv>,
    /// Page Problèmes de la TV : elle survit au verrouillage automatique du coffre.
    tv_board: Arc<Mutex<Board>>,
    tv_tokens: HashMap<Uuid, Token>,
    /// Coffre verrouillé à la main : la TV ne montre plus un état connu.
    tv_locked: bool,
    /// Onglets de dashboard : identifiant, adresse, titre.
    opened: Vec<(Uuid, String, String)>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl Default for Supervision {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            config: Config::default(),
            unreadable: false,
            polls: HashMap::new(),
            states: HashMap::new(),
            board: Board::default(),
            settings: Default::default(),
            view: Default::default(),
            resume: None,
            dirty: false,
            shot: None,
            seen: None,
            tv: None,
            tv_board: Default::default(),
            tv_tokens: HashMap::new(),
            tv_locked: false,
            opened: Vec::new(),
            tx,
            rx,
        }
    }
}

impl Supervision {
    pub fn servers(&self, kind: ServerKind) -> impl Iterator<Item = &Server> {
        self.config.servers.iter().filter(move |s| s.kind == kind)
    }

    /// Le serveur a changé : ses données et un relevé en cours ne valent plus rien.
    pub fn reset(&mut self, id: Uuid) {
        let p = self.polls.entry(id).or_default();
        *p = Poll { generation: p.generation + 1, revision: p.revision + 1, busy: p.busy, ..Poll::default() };
        self.dirty = true;
    }

    pub fn forget(&mut self, id: Uuid) {
        self.polls.remove(&id);
        self.tv_tokens.remove(&id);
        self.dirty = true;
    }

    /// Relance tous les relevés sans attendre la minute.
    pub fn refresh_now(&mut self) {
        self.polls.values_mut().for_each(|p| p.started = None);
    }

    /// Relevés à lancer maintenant. Jeton pris dans le coffre, sinon dans la mémoire de la TV.
    pub fn jobs(&mut self, vault: Option<&Vault>, at: Instant) -> Vec<Job> {
        let mut jobs = Vec::new();
        for s in &self.config.servers {
            let p = self.polls.entry(s.id).or_default();
            if p.busy || p.started.is_some_and(|t| at.saturating_duration_since(t) < EVERY) {
                continue;
            }
            let token = match vault {
                Some(v) => v.get(s.id).and_then(Token::new),
                None => self.tv_tokens.get(&s.id).cloned(),
            };
            match token {
                Some(token) => {
                    p.busy = true;
                    p.started = Some(at);
                    jobs.push(Job { server: s.clone(), generation: p.generation, token });
                }
                // Coffre verrouillé : rien à faire avant son ouverture.
                None if vault.is_none() => {}
                None => {
                    p.started = Some(at);
                    p.done = true;
                    p.revision += 1;
                    p.failure = Some("aucun jeton dans le coffre : ajoute-le dans Réglages › Supervision".into());
                }
            }
        }
        jobs
    }

    fn apply(&mut self, done: Done) {
        // Serveur supprimé entre-temps.
        let Some(p) = self.polls.get_mut(&done.server) else { return };
        p.busy = false;
        if p.generation != done.generation {
            return;
        }
        p.done = true;
        p.revision += 1;
        match done.result {
            Ok(data) => {
                p.failure = None;
                p.last_ok = Some(done.at);
                match data {
                    Data::Zabbix(s) => p.snapshot = Some(s),
                    Data::Grafana(d) => p.dashboards = d,
                }
            }
            Err(e) => p.failure = Some(e.to_string()),
        }
    }

    /// Plus aucun premier relevé à attendre (les captures l'attendent).
    pub fn settled(&self, vault_open: bool) -> bool {
        let done = |id| self.polls.get(id).is_some_and(|p| p.done);
        self.config.servers.iter().all(|s| done(&s.id) || !(vault_open || self.tv_tokens.contains_key(&s.id)))
    }

    /// Recalcule la santé des fiches et les pages Problèmes si quelque chose a changé, l'heure comprise.
    pub fn refresh(&mut self, db: &Database, vault_open: bool, now: i64) {
        let servers = self.config.servers.iter().map(|s| {
            let p = self.polls.get(&s.id);
            (s.id, p.is_some_and(|p| p.known(now)), p.map_or(0, |p| p.revision))
        });
        let seen = (vault_open, self.tv_locked, servers.collect());
        if !self.dirty && self.seen.as_ref() == Some(&seen) {
            return;
        }
        self.dirty = false;
        self.seen = Some(seen);
        self.states = evaluate(&self.config, &db.entries, &self.polls, vault_open, now);
        let rows = rows(&self.config, &db.entries, &self.polls, &self.states);
        let views = |locked: bool| -> Vec<ServerView> {
            let view = |s: &Server| {
                let mut v = self.polls.get(&s.id).map_or_else(|| Poll::default().view(&s.name), |p| p.view(&s.name));
                if locked {
                    v.failure = Some(LOCKED.into());
                } else if v.failure.is_none() && v.last_ok.is_none() {
                    v.failure = Some(WAITING.into());
                }
                v
            };
            self.servers(ServerKind::Zabbix).map(view).collect()
        };
        let tv = Board { servers: views(self.tv_locked), rows: rows.clone() };
        self.board = Board { servers: views(!vault_open), rows };
        *self.tv_board.lock().unwrap_or_else(|e| e.into_inner()) = tv;
    }

    /// Copie pour la TV des seuls jetons de supervision.
    pub fn keep_tokens(&mut self, vault: &Vault) {
        self.tv_tokens = self.config.servers.iter().filter_map(|s| Some((s.id, Token::new(vault.get(s.id)?)?))).collect();
        self.tv_locked = false;
    }

    /// Verrouillage à la main : la TV perd aussi ses jetons. `true` si elle en avait.
    pub fn lock_tv(&mut self) -> bool {
        let had = !self.tv_tokens.is_empty();
        self.tv_tokens.clear();
        self.tv_locked = true;
        had
    }

    /// TV fermée : ses jetons sont effacés aussitôt. Renvoie son message d'erreur.
    fn close_tv(&mut self) -> Option<String> {
        self.tv_tokens.clear();
        self.tv.take().and_then(|tv| tv.error())
    }

    /// Identifiant stable de l'onglet d'un dashboard.
    fn dashboard_tab(&mut self, url: &str, title: &str) -> Uuid {
        if let Some(o) = self.opened.iter().find(|o| o.1 == url) {
            return o.0;
        }
        let id = Uuid::new_v4();
        self.opened.push((id, url.into(), title.into()));
        id
    }

    /// Titre d'un onglet de dashboard.
    pub fn dashboard_title(&self, id: Uuid) -> Option<String> {
        self.opened.iter().find(|o| o.0 == id).map(|o| o.2.clone())
    }

    /// Pages à montrer sur la TV ; `only` : une seule page de la playlist.
    fn tv_pages(&self, only: Option<usize>) -> Vec<(Page, Duration)> {
        if self.config.tv.is_empty() {
            return vec![(Page::Wall, Duration::from_secs(30))];
        }
        let shown = self.config.tv.iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i));
        shown
            .map(|(_, p)| {
                let page = match &p.content {
                    TvContent::Problems => Page::Wall,
                    TvContent::Dashboard { url, .. } => Page::Web(grafana::kiosk_url(url)),
                };
                (page, Duration::from_secs(p.seconds.clamp(5, 3600).into()))
            })
            .collect()
    }

    /// Suit le renommage d'un dossier. Un serveur dont le dossier rejoint la racine garde son
    /// ancien dossier : vide, il couvrirait les fiches de tous les clients. Renvoie ces serveurs.
    pub fn follow_rename(config: &mut Config, from: &str, to: &str) -> Vec<String> {
        let before: Vec<String> = config.servers.iter().map(|s| s.folder.clone()).collect();
        config.rename_folder(from, to);
        let mut orphans = Vec::new();
        for (s, old) in config.servers.iter_mut().zip(before) {
            if s.folder.is_empty() && !old.is_empty() {
                s.folder = old;
                orphans.push(s.name.clone());
            }
        }
        orphans
    }
}

/// Association d'une fiche ; `Err` : la dire serait deviner, faute de relevé.
fn associate(config: &Config, e: &Entry, polls: &HashMap<Uuid, Poll>, now: i64) -> Result<Match, String> {
    let covering: Vec<&Server> = config.servers.iter().filter(|s| s.kind == ServerKind::Zabbix && s.covers(&e.folder)).collect();
    let reason = |s: &Server| polls.get(&s.id).map_or_else(|| WAITING.to_string(), Poll::reason);
    // Choix fait à la main : jamais remplacé par l'hôte d'un autre serveur.
    let linked = covering.iter().find(|s| config.links.iter().any(|l| l.entry == e.id && l.server == s.id));
    if let Some(s) = linked {
        if !polls.get(&s.id).is_some_and(|p| p.known(now)) {
            return Err(reason(s));
        }
    } else if let Some(s) = covering.iter().find(|s| polls.get(&s.id).is_none_or(|p| p.snapshot.is_none())) {
        return Err(reason(s));
    }
    let snapshots: Vec<(&Server, &Snapshot)> = covering.iter().filter_map(|s| Some((*s, polls.get(&s.id)?.snapshot.as_ref()?))).collect();
    Ok(matching::find(config, e, &snapshots))
}

/// Santé de chaque fiche couverte par un serveur Zabbix. Absente : aucun hôte ne lui correspond.
pub fn evaluate(config: &Config, entries: &[Entry], polls: &HashMap<Uuid, Poll>, vault_open: bool, now: i64) -> HashMap<Uuid, EntryState> {
    let mut worst: HashMap<(Uuid, &str), u8> = HashMap::new();
    for (server, p) in polls {
        for problem in p.snapshot.iter().flat_map(|s| &s.problems) {
            for (host, _) in &problem.hosts {
                let w = worst.entry((*server, host)).or_default();
                *w = (*w).max(problem.severity);
            }
        }
    }
    let mut out = HashMap::new();
    for e in entries {
        let mut state = EntryState { health: Health::Unknown, host: None, choices: vec![], lost: false, reason: String::new() };
        let used = match associate(config, e, polls, now) {
            Err(reason) => {
                state.reason = reason;
                vec![]
            }
            Ok(Match::None) => continue,
            Ok(Match::One(h)) => {
                let host = polls.get(&h.server).and_then(|p| p.snapshot.as_ref()?.hosts.iter().find(|x| x.hostid == h.hostid));
                state.health = match worst.get(&(h.server, h.hostid.as_str())) {
                    Some(severity) => Health::Problem(*severity),
                    None if host.is_some_and(|x| x.maintenance) => Health::Maintenance,
                    None => Health::Ok,
                };
                let server = h.server;
                state.host = Some(h);
                vec![server]
            }
            Ok(Match::Many(choices)) => {
                state.health = Health::Choose;
                let servers = choices.iter().map(|h| h.server).collect();
                state.choices = choices;
                servers
            }
            Ok(Match::Lost) => {
                state.health = Health::Choose;
                state.lost = true;
                // Ce que l'association automatique proposerait à la place.
                let mut auto = config.clone();
                auto.links.retain(|l| l.entry != e.id);
                state.choices = match associate(&auto, e, polls, now) {
                    Ok(Match::One(h)) => vec![h],
                    Ok(Match::Many(v)) => v,
                    _ => vec![],
                };
                vec![]
            }
        };
        if let Some(p) = used.iter().filter_map(|id| polls.get(id)).find(|p| !p.known(now)) {
            state.health = Health::Unknown;
            state.reason = p.reason();
        }
        if !vault_open {
            state.health = Health::Unknown;
            state.reason = LOCKED.into();
        }
        out.insert(e.id, state);
    }
    out
}

fn last_segment(folder: &str) -> Option<&str> {
    folder.rsplit('/').next().filter(|s| !s.is_empty())
}

/// Problèmes de tous les serveurs Zabbix, prêts à afficher.
fn rows(config: &Config, entries: &[Entry], polls: &HashMap<Uuid, Poll>, states: &HashMap<Uuid, EntryState>) -> Vec<Row> {
    let rank = |e: &Entry| match e.protocol {
        Protocol::Rdp => 0,
        Protocol::Ssh => 1,
        _ => 2,
    };
    // Fiche de chaque hôte : RDP puis SSH d'abord, sinon l'ordre du carnet.
    let mut by_host: HashMap<(Uuid, &str), &Entry> = HashMap::new();
    for e in entries {
        if let Some(h) = states.get(&e.id).and_then(|s| s.host.as_ref()) {
            let best = by_host.entry((h.server, &h.hostid)).or_insert(e);
            if rank(e) < rank(best) {
                *best = e;
            }
        }
    }
    let mut rows = Vec::new();
    for (i, s) in config.servers.iter().filter(|s| s.kind == ServerKind::Zabbix).enumerate() {
        for p in polls.get(&s.id).and_then(|p| p.snapshot.as_ref()).iter().flat_map(|s| &s.problems) {
            let entry = p.hosts.iter().find_map(|(id, _)| by_host.get(&(s.id, id.as_str())));
            let client = last_segment(&s.folder).or_else(|| last_segment(&entry?.folder)).unwrap_or(&s.name);
            rows.push(Row {
                server: i,
                severity: p.severity,
                host: p.hosts.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join(", "),
                client: client.into(),
                name: p.name.clone(),
                since: p.since,
                acknowledged: p.acknowledged,
                entry: entry.map(|e| e.id),
            });
        }
    }
    rows.sort_by_key(|r| Reverse((r.severity, r.since)));
    rows
}

impl HublotApp {
    fn supervision_path(&self) -> PathBuf {
        self.db_path.with_file_name("supervision.json")
    }

    /// Au démarrage, hors démo.
    pub fn load_supervision(&mut self) {
        match Config::load(&self.supervision_path()) {
            Ok(c) => self.supervision.config = c,
            Err(e) => {
                self.supervision.unreadable = true;
                self.toasts.error(format!("Supervision désactivée, fichier gardé tel quel : {e:#}"));
            }
        }
        self.supervision.dirty = true;
    }

    /// Essais en ligne de commande : ouvre le coffre existant, sans rien purger.
    pub fn unlock_from_stdin(&mut self) {
        let opened = crate::capture::secret_line().filter(|_| self.vault_exists()).map(|line| Vault::open(&self.vault_path, &line));
        match opened {
            Some(Ok(v)) => {
                self.vault = Some(v);
                self.vault_dialog = None;
            }
            Some(Err(e)) => self.toasts.error(format!("Coffre non ouvert : {e:#}")),
            None => self.toasts.error("Aucun coffre à ouvrir"),
        }
    }

    /// Enregistre une nouvelle configuration, puis l'adopte. `false` : rien n'a changé.
    pub fn commit_supervision(&mut self, config: Config) -> bool {
        if self.supervision.unreadable {
            self.toasts.error("supervision.json est illisible : rien n'est enregistré pour ne pas l'écraser");
            return false;
        }
        if !self.demo {
            if let Err(e) = config.save(&self.supervision_path()) {
                self.toasts.error(format!("Échec de l'enregistrement : {e:#}"));
                return false;
            }
        }
        self.supervision.config = config;
        self.supervision.dirty = true;
        true
    }

    pub fn refresh_supervision(&mut self) {
        self.supervision.refresh(&self.db, self.vault.is_some(), now());
    }

    /// Relevés, TV et état des fiches. Appelé aussi quand la fenêtre est réduite.
    pub fn poll_supervision(&mut self, ctx: &egui::Context) {
        while let Ok(done) = self.supervision.rx.try_recv() {
            self.supervision.apply(done);
        }
        if self.supervision.tv.as_ref().is_some_and(|tv| !tv.running()) {
            if let Some(e) = self.supervision.close_tv() {
                self.toasts.error(format!("Mode TV : {e}"));
            }
            if self.supervision.shot.take().is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        // Aucun réseau en démo ni dans les tests.
        if !self.demo && !cfg!(test) {
            for job in self.supervision.jobs(self.vault.as_ref(), Instant::now()) {
                let (tx, ctx) = (self.supervision.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let result = read(&super::http::WinHttp, &job.server, &job.token);
                    let _ = tx.send(Done { server: job.server.id, generation: job.generation, at: now(), result });
                    ctx.request_repaint();
                });
            }
        }
        self.refresh_supervision();
        if let Some(shot) = &self.supervision.shot {
            ctx.request_repaint_after(Duration::from_millis(100));
            if self.supervision.tv.is_none() && self.supervision.settled(self.vault.is_some()) {
                let rect = [0, 0, shot.size[0], shot.size[1]];
                let (page, path) = (shot.page, shot.path.clone());
                self.start_tv(rect, Some(page), Some(path));
            }
        } else if self.supervision.tv.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        } else if !self.supervision.config.servers.is_empty() {
            // Prochain relevé, et âge des données.
            ctx.request_repaint_after(Duration::from_secs(5));
        }
    }

    /// Coffre ouvert : la TV reprend ses jetons, et l'action en attente continue.
    pub fn supervision_unlocked(&mut self) {
        if self.supervision.tv.is_some() {
            if let Some(v) = &self.vault {
                self.supervision.keep_tokens(v);
            }
        }
        self.refresh_supervision();
        match self.supervision.resume.take() {
            Some(Resume::SaveServer) => self.save_server(),
            Some(Resume::LaunchTv) => self.launch_tv(),
            None => {}
        }
    }

    /// Secrets du coffre à garder en plus des fiches ; `None` : liste inconnue, ne rien purger.
    pub fn supervised_ids(&self) -> Option<Vec<Uuid>> {
        (!self.supervision.unreadable).then(|| self.supervision.config.servers.iter().map(|s| s.id).collect())
    }

    /// Un dossier du carnet a été renommé (noms déjà normalisés).
    pub fn supervision_renamed(&mut self, from: &str, to: &str) {
        let mut config = self.supervision.config.clone();
        let orphans = Supervision::follow_rename(&mut config, from, to);
        if config != self.supervision.config {
            self.commit_supervision(config);
        }
        for name in orphans {
            self.toasts.warn(format!("{name} n'a plus de dossier client : choisis-en un dans Réglages › Supervision"));
        }
    }

    /// Ouvre un dashboard dans un onglet, ou revient au sien.
    pub fn open_dashboard(&mut self, url: &str, title: &str) {
        use crate::session::{Session, SessionKind};
        let id = self.supervision.dashboard_tab(url, title);
        match self.entry_tab(id) {
            Some(i) => self.active = i,
            None => {
                let mut page = crate::web_embed::WebHost::new(url.into());
                page.restricted = true;
                let kind = SessionKind::Web(Box::new(page));
                self.open_tab(Tab::Session(Box::new(Session { entry_id: id, kind })));
            }
        }
    }

    pub fn launch_tv(&mut self) {
        if self.demo {
            self.toasts.info("Mode démo : TV désactivée");
            return;
        }
        if self.vault.is_none() && !self.supervision.config.servers.is_empty() {
            self.ask_vault();
            self.supervision.resume = Some(Resume::LaunchTv);
            return;
        }
        match self.supervision.view.screen() {
            Some(rect) => self.start_tv(rect, None, None),
            None => self.toasts.error("Cet écran n'est plus branché : choisis-en un autre"),
        }
    }

    fn start_tv(&mut self, rect: [i32; 4], only: Option<usize>, capture: Option<PathBuf>) {
        if let Some(v) = &self.vault {
            self.supervision.keep_tokens(v);
        }
        self.supervision.dirty = true;
        self.refresh_supervision();
        let pages = self.supervision.tv_pages(only);
        if pages.is_empty() {
            eprintln!("--tv-page : cette page n'existe pas dans la playlist");
            self.supervision.shot = None;
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let dir = self.db_path.with_file_name("webview");
        let board = self.supervision.tv_board.clone();
        self.supervision.tv = Some(Tv::start(rect, pages, dir, board, capture));
    }

    pub fn stop_tv(&mut self) {
        if let Some(tv) = &self.supervision.tv {
            tv.stop();
        }
        self.supervision.close_tv();
    }
}

#[cfg(test)]
pub mod tests {
    use hublot_core::supervision::zabbix::{Host, Problem};
    use hublot_core::supervision::{Link, Request, Response, TvPage};

    use super::*;

    pub const JETON: &str = "jeton-fictif-0123";

    pub fn server(name: &str, folder: &str) -> Server {
        let (id, url) = (Uuid::new_v4(), format!("https://{name}.exemple.test"));
        Server { id, kind: ServerKind::Zabbix, name: name.into(), url, folder: folder.into(), accept_invalid_cert: false }
    }

    pub fn host(id: &str, ip: &str) -> Host {
        Host { hostid: id.into(), host: format!("h{id}"), name: format!("Hôte {id}"), ips: vec![ip.into()], ..Host::default() }
    }

    pub fn problem(host: &str, severity: u8, since: i64) -> Problem {
        let hosts = vec![(host.to_string(), format!("Hôte {host}"))];
        Problem { eventid: "1".into(), name: format!("Panne {severity}"), severity, since, acknowledged: false, hosts }
    }

    pub fn snap(hosts: Vec<Host>, problems: Vec<Problem>) -> Snapshot {
        Snapshot { version: "7.0.5".into(), hosts, problems }
    }

    pub fn entry(name: &str, folder: &str, ip: &str, protocol: Protocol) -> Entry {
        let mut e = Entry::new(name, protocol);
        e.folder = folder.into();
        e.host = ip.into();
        e
    }

    impl Supervision {
        /// Relevé réussi, comme s'il venait d'un fil.
        pub fn feed(&mut self, id: Uuid, data: Data, at: i64) {
            let generation = self.polls.entry(id).or_default().generation;
            self.apply(Done { server: id, generation, at, result: Ok(data) });
        }

        fn fail(&mut self, id: Uuid, e: Failure) {
            let generation = self.polls.entry(id).or_default().generation;
            self.apply(Done { server: id, generation, at: 0, result: Err(e) });
        }

        fn tv_view(&self) -> Board {
            self.tv_board.lock().unwrap().clone()
        }
    }

    /// Un serveur et une fiche associée par son IP.
    fn simple() -> (Supervision, Database, Uuid, Uuid) {
        let mut s = Supervision::default();
        let z = server("zbx", "");
        let mut db = Database::default();
        db.upsert(entry("SRV", "Clients/Acme", "192.0.2.1", Protocol::Rdp));
        let ids = (z.id, db.entries[0].id);
        s.config.servers.push(z);
        (s, db, ids.0, ids.1)
    }

    fn health(s: &mut Supervision, db: &Database, open: bool, now: i64, e: Uuid) -> Option<Health> {
        s.refresh(db, open, now);
        s.states.get(&e).map(|s| s.health)
    }

    #[test]
    fn sante_d_une_fiche() {
        let (mut s, db, z, e) = simple();
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Unknown), "aucun relevé réussi");
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1")], vec![])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Ok));
        assert_eq!(health(&mut s, &db, true, 1150, e), Some(Health::Ok));
        assert_eq!(health(&mut s, &db, true, 1151, e), Some(Health::Unknown), "relevé de plus de 150 s");
        assert_eq!(health(&mut s, &db, false, 1000, e), Some(Health::Unknown), "coffre verrouillé");
        assert_eq!(s.states[&e].reason, LOCKED);
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1")], vec![problem("1", 2, 5), problem("1", 4, 1)])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Problem(4)), "le pire problème");
        let mut m = host("1", "192.0.2.1");
        m.maintenance = true;
        s.feed(z, Data::Zabbix(snap(vec![m], vec![])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Maintenance));
        s.fail(z, Failure::Timeout);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Unknown), "échec, même juste après un succès");
        s.feed(z, Data::Zabbix(snap(vec![host("9", "192.0.2.9")], vec![])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), None, "aucun hôte : pas de pastille");
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1"), host("2", "192.0.2.1")], vec![])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Choose));
        assert_eq!(s.states[&e].choices.len(), 2);
    }

    #[test]
    fn choix_a_la_main_jamais_remplace() {
        let (mut s, db, z, e) = simple();
        let other = server("autre", "");
        let o = other.id;
        s.config.servers.push(other);
        s.config.links.push(Link { entry: e, server: z, hostid: "1".into() });
        // L'autre serveur a un hôte sain à la même adresse : il ne doit pas répondre à la place.
        s.feed(o, Data::Zabbix(snap(vec![host("7", "192.0.2.1")], vec![])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Unknown), "serveur choisi jamais lu");
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.5")], vec![problem("1", 3, 1)])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), Some(Health::Problem(3)));
        s.feed(o, Data::Zabbix(snap(vec![host("7", "192.0.2.1")], vec![])), 1300);
        assert_eq!(health(&mut s, &db, true, 1300, e), Some(Health::Unknown), "relevé du serveur choisi trop ancien");
        s.feed(z, Data::Zabbix(snap(vec![], vec![])), 1300);
        assert_eq!(health(&mut s, &db, true, 1300, e), Some(Health::Choose), "hôte disparu");
        assert!(s.states[&e].lost && s.states[&e].choices[0].hostid == "7");
    }

    #[test]
    fn autre_client_ignore() {
        let (mut s, mut db, z, e) = simple();
        s.config.servers[0].folder = "Clients/Beta".into();
        db.upsert(entry("B", "Clients/Beta", "192.0.2.1", Protocol::Ssh));
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1")], vec![problem("1", 5, 1)])), 1000);
        assert_eq!(health(&mut s, &db, true, 1000, e), None);
        assert_eq!(s.board.rows[0].entry, Some(db.entries[1].id));
        assert_eq!(s.board.rows[0].client, "Beta");
    }

    #[test]
    fn page_problemes_et_fiche_preferee() {
        let (mut s, mut db, z, _) = simple();
        db.entries[0].protocol = Protocol::Web;
        for p in [Protocol::Ssh, Protocol::Rdp, Protocol::Rdp] {
            db.upsert(entry("X", "Clients/Acme", "192.0.2.1", p));
        }
        let problems = vec![problem("1", 2, 50), problem("1", 4, 10), problem("1", 4, 20), problem("8", 1, 1)];
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1")], problems)), 1000);
        s.refresh(&db, true, 1000);
        let order: Vec<_> = s.board.rows.iter().map(|r| (r.severity, r.since)).collect();
        assert_eq!(order, [(4, 20), (4, 10), (2, 50), (1, 1)]);
        assert_eq!(s.board.rows[0].entry, Some(db.entries[2].id), "première fiche RDP");
        assert_eq!((s.board.rows[0].client.as_str(), s.board.rows[3].client.as_str()), ("Acme", "zbx"));
        assert_eq!(s.board.rows[3].entry, None);
    }

    #[test]
    fn resultat_en_retard_jete() {
        let (mut s, _, z, _) = simple();
        let vault = coffre(&[z]);
        let at = Instant::now();
        let old = s.jobs(Some(&vault.1), at).remove(0);
        assert!(s.jobs(Some(&vault.1), at + EVERY * 2).is_empty(), "un seul relevé à la fois");
        let late = |job: &Job| Done { server: z, generation: job.generation, at: 1000, result: Ok(Data::Zabbix(snap(vec![], vec![]))) };
        s.reset(z);
        assert!(s.jobs(Some(&vault.1), at).is_empty(), "l'ancien relevé n'est pas fini");
        s.apply(late(&old));
        assert!(s.polls[&z].last_ok.is_none() && !s.polls[&z].done, "jeté après une modification");
        let new = s.jobs(Some(&vault.1), at).remove(0);
        s.apply(late(&new));
        assert_eq!(s.polls[&z].last_ok, Some(1000));
        assert!(s.jobs(Some(&vault.1), at + EVERY / 2).is_empty() && s.jobs(Some(&vault.1), at + EVERY).len() == 1);
        s.config.remove_server(z);
        s.forget(z);
        s.apply(late(&new));
        assert!(s.polls.is_empty(), "jeté après une suppression");
    }

    /// Coffre temporaire contenant le jeton fictif de ces serveurs.
    pub fn coffre(ids: &[Uuid]) -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::create(&dir.path().join("coffre-test.bin"), "maitre-fictif").unwrap();
        for id in ids {
            v.set(*id, JETON).unwrap();
        }
        (dir, v)
    }

    /// Coffre verrouillé après 15 min : la TV continue, la fenêtre passe à « inconnu ».
    #[test]
    fn tv_apres_verrouillage() {
        let (mut s, db, z, e) = simple();
        let (_dir, vault) = coffre(&[z]);
        s.keep_tokens(&vault);
        s.feed(z, Data::Zabbix(snap(vec![host("1", "192.0.2.1")], vec![problem("1", 4, 1)])), 1000);
        assert_eq!(health(&mut s, &db, false, 1000, e), Some(Health::Unknown));
        assert!(!s.board.servers[0].known(1000) && s.board.servers[0].failure.as_deref() == Some(LOCKED));
        assert!(s.tv_view().servers[0].known(1000) && s.tv_view().rows.len() == 1);
        assert_eq!(s.jobs(None, Instant::now())[0].token.expose(), JETON, "jeton gardé par la TV");
        // Verrouillage à la main : la TV perd ses jetons, et un relevé en cours n'y change rien.
        assert!(s.lock_tv());
        s.feed(z, Data::Zabbix(snap(vec![], vec![])), 1001);
        s.refresh(&db, false, 1001);
        assert_eq!(s.tv_view().servers[0].failure.as_deref(), Some(LOCKED));
        assert!(s.tv_tokens.is_empty() && s.jobs(None, Instant::now() + EVERY).is_empty());
        // Coffre rouvert : la TV reprend.
        s.keep_tokens(&vault);
        s.refresh(&db, true, 1001);
        assert!(s.tv_view().servers[0].known(1001));
        s.close_tv();
        assert!(s.tv_tokens.is_empty());
    }

    #[test]
    fn dossier_renomme() {
        let mut c =
            Config { servers: vec![server("a", "Clients/Acme"), server("b", "Clients/Acme/Paris"), server("c", "")], ..Config::default() };
        assert!(Supervision::follow_rename(&mut c, "Clients/Acme", "Clients/Beta").is_empty());
        let folders = |c: &Config| c.servers.iter().map(|s| s.folder.clone()).collect::<Vec<_>>();
        assert_eq!(folders(&c), ["Clients/Beta", "Clients/Beta/Paris", ""]);
        // Vers la racine : le serveur ne doit pas se mettre à couvrir tous les clients.
        assert_eq!(Supervision::follow_rename(&mut c, "Clients/Beta", ""), ["a"]);
        assert_eq!(folders(&c), ["Clients/Beta", "Paris", ""]);
    }

    #[test]
    fn playlist_de_la_tv() {
        let mut s = Supervision::default();
        assert_eq!(s.tv_pages(None), [(Page::Wall, Duration::from_secs(30))]);
        let url = "https://g.exemple.test/d/a/reseau".to_string();
        let dash = TvContent::Dashboard { server: Uuid::new_v4(), title: "Réseau".into(), url };
        s.config.tv = vec![TvPage { content: TvContent::Problems, seconds: 1 }, TvPage { content: dash, seconds: 60 }];
        let web = Page::Web("https://g.exemple.test/d/a/reseau?kiosk&refresh=1m".into());
        assert_eq!(s.tv_pages(None), [(Page::Wall, Duration::from_secs(5)), (web.clone(), Duration::from_secs(60))]);
        assert_eq!(s.tv_pages(Some(1)), [(web, Duration::from_secs(60))]);
    }

    /// Serveur bavard qui recopie le jeton dans ses erreurs : il n'atteint jamais l'écran.
    #[test]
    fn jeton_jamais_dans_un_message() {
        struct Echo;
        impl Transport for Echo {
            fn send(&self, r: &Request) -> Result<Response, Failure> {
                let t = r.token.map_or("7.0.5", |t| t.expose());
                let body = if r.token.is_some() {
                    format!(r#"{{"error":{{"code":-32602,"message":"{t}","data":"Not authorized {t}"}}}}"#)
                } else {
                    r#"{"result":"7.0.5"}"#.into()
                };
                Ok(Response { status: 200, body: body.into_bytes() })
            }
        }
        let (mut s, db, z, e) = simple();
        let token = Token::new(JETON).unwrap();
        let mut grafana = s.config.servers[0].clone();
        grafana.kind = ServerKind::Grafana;
        for server in [s.config.servers[0].clone(), grafana] {
            let error = read(&Echo, &server, &token).err().expect("refus attendu");
            s.fail(z, error);
            s.refresh(&db, true, 1000);
            let shown = format!("{:?} {:?} {:?} {:?}", s.board, s.states[&e], s.polls, s.tv_view());
            assert!(!shown.contains(JETON), "{shown}");
        }
    }

    #[test]
    fn capture_attend_le_premier_releve() {
        let (mut s, _, z, _) = simple();
        assert!(!s.settled(true) && s.settled(false), "coffre verrouillé : rien à attendre");
        s.fail(z, Failure::Timeout);
        assert!(s.settled(true));
    }

    /// Les cas imposés, par le vrai envoi HTTP. Lancer d'abord :
    /// `python tools/faux-serveurs/faux.py --zabbix 28080 --grafana 23000 --tls 28443`
    #[test]
    #[ignore = "demande les faux serveurs"]
    fn scenarios_contre_les_faux_serveurs() {
        use hublot_core::supervision::{Request, Verb};
        const SECRETS: [&str; 2] = ["jeton-fictif-zabbix", "jeton-fictif-grafana"];
        let http = crate::supervision::http::WinHttp;
        let get = |path: &str| {
            let url = format!("http://127.0.0.1:28080{path}");
            let r = http.send(&Request { verb: Verb::Get, url, token: None, body: vec![], accept_invalid_cert: false }).unwrap();
            String::from_utf8(r.body).unwrap()
        };
        let mut z = server("zbx", "");
        z.url = "http://127.0.0.1:28080".into();
        let g = Server { kind: ServerKind::Grafana, url: "http://127.0.0.1:23000".into(), ..server("graf", "") };
        let (zid, gid) = (z.id, g.id);
        let mut db = Database::default();
        for (name, host) in [("AD", "192.0.2.10"), ("Wi-Fi", "192.0.2.41"), ("Hyperviseur", "192.0.2.40"), ("Hors", "192.0.2.99")] {
            db.upsert(entry(name, "", host, Protocol::Rdp));
        }
        let id = |n: &str| db.entries.iter().find(|e| e.name == n).unwrap().id;
        let (ad, wifi, hv, out) = (id("AD"), id("Wi-Fi"), id("Hyperviseur"), id("Hors"));
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::create(&dir.path().join("vault.bin"), "maitre-fictif").unwrap();
        v.set(zid, SECRETS[0]).unwrap();
        v.set(gid, SECRETS[1]).unwrap();
        let mut sup = Supervision { config: Config { servers: vec![z, g], ..Config::default() }, ..Supervision::default() };
        let mut messages = String::new();
        let mut poll = |sup: &mut Supervision, scenario: &str| {
            get(&format!("/_scenario/{scenario}"));
            sup.refresh_now();
            for j in sup.jobs(Some(&v), Instant::now()) {
                let result = read(&http, &j.server, &j.token);
                sup.apply(Done { server: j.server.id, generation: j.generation, at: now(), result });
            }
            sup.refresh(&db, true, now());
            let failure = sup.polls[&zid].failure.clone();
            messages += &format!("{failure:?} {:?} {:?}\n", sup.states, sup.polls[&gid].failure);
            eprintln!("{scenario} : {} ; {} problèmes", failure.as_deref().unwrap_or("à jour"), sup.board.rows.len());
            failure
        };
        // Réponse normale.
        assert_eq!(poll(&mut sup, "normal"), None);
        assert_eq!((sup.board.rows.len(), sup.polls[&gid].dashboards.len()), (10, 5));
        assert_eq!((sup.states[&ad].health, sup.states[&wifi].health), (Health::Problem(5), Health::Ok));
        assert_eq!(sup.states[&hv].health, Health::Maintenance);
        assert!(!sup.states.contains_key(&out));
        // Liste vide, puis 500 problèmes.
        assert_eq!(poll(&mut sup, "vide"), None);
        assert_eq!((sup.board.rows.len(), sup.states[&ad].health), (0, Health::Ok));
        assert_eq!(poll(&mut sup, "gros"), None);
        assert_eq!((sup.board.rows.len(), sup.polls[&gid].dashboards.len()), (500, 500));
        // Chaque panne arrive après un état vert : rien ne doit le rester.
        for (scenario, message) in [
            ("refuse", "jeton refusé"),
            ("invalide", "réponse illisible : vérifie l'URL"),
            ("version", "Zabbix 7.2.1 n'est pas pris en charge : cet essai demande Zabbix 7.0"),
            ("coupe", "serveur injoignable"),
            ("lent", "le serveur ne répond pas à temps"),
        ] {
            assert_eq!(poll(&mut sup, "vide"), None);
            assert_eq!(sup.states[&wifi].health, Health::Ok);
            assert_eq!(poll(&mut sup, scenario).as_deref(), Some(message));
            assert!(sup.states.values().all(|s| s.health == Health::Unknown), "{scenario} : {:?}", sup.states);
            assert!(!sup.board.servers[0].known(now()));
        }
        // Retour du réseau.
        assert_eq!(poll(&mut sup, "normal"), None);
        assert_eq!((sup.states[&ad].health, sup.states[&wifi].health), (Health::Problem(5), Health::Ok));
        // Deux hôtes avec la même IP : à choisir, puis choisi.
        assert_eq!(poll(&mut sup, "memeip"), None);
        assert_eq!((sup.states[&ad].health, sup.states[&ad].choices.len()), (Health::Choose, 2));
        sup.config.links.push(Link { entry: ad, server: zid, hostid: "10104".into() });
        sup.dirty = true;
        sup.refresh(&db, true, now());
        assert_eq!(sup.states[&ad].health, Health::Problem(2));
        // Coffre verrouillé : inconnu, et plus aucun relevé.
        sup.refresh(&db, false, now());
        assert!(sup.states.values().all(|s| s.health == Health::Unknown && s.reason == LOCKED));
        sup.refresh_now();
        assert!(sup.jobs(None, Instant::now()).is_empty());
        // Certificat auto-signé : refusé, puis accepté pour ce serveur.
        sup.config.servers[0].url = "https://127.0.0.1:28443".into();
        assert_eq!(poll(&mut sup, "normal").as_deref(), Some("certificat non reconnu : connexion refusée"));
        sup.config.servers[0].accept_invalid_cert = true;
        assert_eq!(poll(&mut sup, "normal"), None);
        // Lecture seule, et aucun jeton hors du coffre.
        let journal: Vec<serde_json::Value> = serde_json::from_str(&get("/_journal")).unwrap();
        let allowed = ["apiinfo.version", "host.get", "problem.get", "trigger.get", "GET /api/search"];
        assert!(journal.len() > 40 && journal.iter().all(|r| allowed.contains(&r["methode"].as_str().unwrap()) && r["refusee"] == false));
        let path = dir.path().join("supervision.json");
        sup.config.save(&path).unwrap();
        messages += &std::fs::read_to_string(&path).unwrap();
        messages += &String::from_utf8_lossy(&std::fs::read(dir.path().join("vault.bin")).unwrap());
        assert!(SECRETS.iter().all(|s| !messages.contains(s)));
    }
}
