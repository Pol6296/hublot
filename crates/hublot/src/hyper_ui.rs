//! Onglet d'un hyperviseur (Proxmox, vCenter, ESXi, Hyper-V) : machines, interface
//! web et consoles. Les appels au serveur vivent dans un fil ; l'interface n'attend jamais.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};
use hublot_core::hyper::hyperv::{self, HyperV};
use hublot_core::hyper::{self, Details, Error, Hypervisor, Inventory, Matches, Page, Power, PowerOp, Snapshot, Task, Vm};
use hublot_core::lang::percent;
use hublot_core::{Database, Entry, Protocol, WebKind};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::journal_ui::table_row;
use crate::rdp_embed::RdpHost;
use crate::sysmon::fmt_bytes;
use crate::theme::{self, ic, Palette};
use crate::web_embed::{WebAction, WebHost};

/// Rafraîchissement de la liste quand l'onglet est à l'écran.
const REFRESH: Duration = Duration::from_secs(15);
const TASK_POLL: Duration = Duration::from_millis(900);
/// Au-delà, Hublot cesse de suivre l'opération, qui continue sur le serveur.
const TASK_LIMIT: Duration = Duration::from_secs(600);
const TIMEOUT_MS: i32 = 10_000;
const ROW_H: f32 = 32.0;

/// Ce que l'onglet demande à l'application.
pub enum HyperAction {
    Open(Uuid),
    Create(Vec<Entry>),
    /// Certificat accepté pour cette fiche.
    Trust(String),
    Web(WebAction),
    Copy(String),
    Ok(String),
    Error(String),
    /// État lu, ou raison de l'échec : pour le tableau de bord.
    Reading(Result<hublot_core::overview::Content, String>),
}

#[derive(Clone, PartialEq)]
enum Act {
    Power(PowerOp),
    SnapCreate { name: String, description: String, memory: bool },
    SnapRestore(Snapshot),
    SnapDelete(Snapshot),
}

impl Act {
    fn label(&self) -> String {
        match self {
            Act::Power(op) => op.label().into(),
            Act::SnapCreate { name, .. } => tr!("Snapshot « {name} »", name = name),
            Act::SnapRestore(s) => tr!("Restauration de « {} »", s.name),
            Act::SnapDelete(s) => tr!("Suppression de « {} »", s.name),
        }
    }
    fn snapshot(&self) -> bool {
        !matches!(self, Act::Power(_))
    }
}

enum Cmd {
    Refresh,
    Code(Zeroizing<String>),
    Do(Vm, Act),
    Snapshots(Vm),
    Console(Vm),
    Web,
}

enum Event {
    Ready,
    NeedCode,
    Failed(Error),
    Inventory(Result<Inventory, Error>),
    Details(String, Details),
    Done { vm: Vm, act: Act, result: Result<(), Error> },
    Snapshots(String, Result<Vec<Snapshot>, Error>),
    Console(Vm, Result<Page, Error>),
    Web(Page),
}

/// Fil de travail : une commande à la fois, et le suivi des opérations en cours.
struct Worker {
    client: Box<dyn Hypervisor>,
    rx: Receiver<Cmd>,
    tx: Sender<Event>,
    ctx: egui::Context,
    visible: Arc<AtomicBool>,
}

impl Worker {
    fn send(&self, ev: Event) {
        let _ = self.tx.send(ev);
        self.ctx.request_repaint();
    }

    /// Refait la connexion une fois si la session a expiré.
    fn call<T>(&mut self, f: impl Fn(&mut dyn Hypervisor) -> Result<T, Error>) -> Result<T, Error> {
        match f(self.client.as_mut()) {
            Err(Error::Expired) => {
                self.client.login(None)?;
                f(self.client.as_mut())
            }
            other => other,
        }
    }

    fn login(&mut self) -> bool {
        let mut code: Option<Zeroizing<String>> = None;
        loop {
            match self.client.login(code.as_ref().map(|c| c.as_str())) {
                Ok(()) => return true,
                Err(Error::Code) => {
                    self.send(Event::NeedCode);
                    code = loop {
                        match self.rx.recv() {
                            Ok(Cmd::Code(c)) => break Some(c),
                            Ok(_) => {}
                            Err(_) => return false,
                        }
                    };
                }
                Err(e) => {
                    self.send(Event::Failed(e));
                    return false;
                }
            }
        }
    }

    fn run(mut self) {
        if !self.login() {
            return;
        }
        self.send(Event::Ready);
        let mut next = Instant::now();
        let mut details: Vec<Vm> = Vec::new();
        let mut tasks: Vec<(Task, Vm, Act, Instant)> = Vec::new();
        let mut polled = Instant::now();
        loop {
            let wait = if !details.is_empty() {
                Duration::ZERO
            } else if !tasks.is_empty() {
                TASK_POLL.saturating_sub(polled.elapsed())
            } else {
                next.saturating_duration_since(Instant::now()).min(Duration::from_secs(1))
            };
            match self.rx.recv_timeout(wait) {
                Ok(Cmd::Refresh) => next = Instant::now(),
                Ok(Cmd::Code(_)) => {}
                Ok(Cmd::Do(vm, act)) => {
                    let started = self.call(|c| match &act {
                        Act::Power(op) => c.power(&vm, *op),
                        Act::SnapCreate { name, description, memory } => c.snapshot_create(&vm, name, description, *memory),
                        Act::SnapRestore(s) => c.snapshot_restore(&vm, s),
                        Act::SnapDelete(s) => c.snapshot_delete(&vm, s),
                    });
                    match started {
                        Ok(Some(t)) => tasks.push((t, vm, act, Instant::now())),
                        Ok(None) => self.send(Event::Done { vm, act, result: Ok(()) }),
                        Err(e) => self.send(Event::Done { vm, act, result: Err(e) }),
                    }
                    next = Instant::now() + Duration::from_secs(1);
                }
                Ok(Cmd::Snapshots(vm)) => {
                    let r = self.call(|c| c.snapshots(&vm));
                    self.send(Event::Snapshots(vm.id, r));
                }
                Ok(Cmd::Console(vm)) => {
                    let r = self.call(|c| c.console(&vm));
                    self.send(Event::Console(vm, r));
                }
                Ok(Cmd::Web) => {
                    let page = self.client.web();
                    self.send(Event::Web(page));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.client.logout();
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !tasks.is_empty() && polled.elapsed() >= TASK_POLL {
                        polled = Instant::now();
                        for (t, vm, act, since) in std::mem::take(&mut tasks) {
                            let result = match self.call(|c| c.finished(&t)) {
                                Ok(true) => Ok(()),
                                // Une coupure passagère ne dit rien de l'opération.
                                Ok(false) | Err(Error::Timeout | Error::Unreachable(_)) if since.elapsed() < TASK_LIMIT => {
                                    tasks.push((t, vm, act, since));
                                    continue;
                                }
                                Ok(false) => Err(Error::Other(tr!("toujours en cours après 10 minutes : à suivre sur le serveur").into())),
                                Err(e) => Err(e),
                            };
                            self.send(Event::Done { vm, act, result });
                            next = Instant::now();
                        }
                    } else if let Some(vm) = details.pop() {
                        match self.call(|c| c.details(&vm).transpose()) {
                            Ok(Some(d)) => self.send(Event::Details(vm.id, d)),
                            // Serveur coupé : inutile d'insister pour chaque machine.
                            Err(Error::Timeout | Error::Unreachable(_)) => details.clear(),
                            _ => {}
                        }
                    }
                }
            }
            if Instant::now() >= next && self.visible.load(Ordering::Relaxed) {
                next = Instant::now() + REFRESH;
                let inv = self.call(|c| c.inventory());
                if let Ok(inv) = &inv {
                    // Dépilées par la fin : les machines allumées passent d'abord.
                    details = inv.vms.iter().filter(|v| !v.template).cloned().collect();
                    details.sort_by_key(|v| v.power == Power::On);
                }
                match inv {
                    // Mot de passe changé depuis : ne pas insister, le compte serait bloqué.
                    Err(e @ Error::Login(_)) => return self.send(Event::Failed(e)),
                    Err(Error::Code) => {
                        if !self.login() {
                            return;
                        }
                        self.send(Event::Ready);
                        next = Instant::now();
                    }
                    inv => self.send(Event::Inventory(inv)),
                }
            }
        }
    }
}

pub enum State {
    Connecting,
    Ready,
    /// Empreinte à accepter ; `true` : elle remplace une empreinte déjà acceptée.
    Certificate(String, bool),
    Code,
    /// Identifiants à saisir, avec la raison du refus.
    Login(String),
    Failed(String),
}

impl State {
    pub fn failure(&self) -> Option<String> {
        match self {
            State::Failed(why) | State::Login(why) if !why.is_empty() => Some(why.clone()),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq)]
enum View {
    Machines,
    Web,
    Console(String),
}

/// Console d'une machine : page de l'hyperviseur, ou RDP servi par l'hôte Hyper-V.
enum Screen {
    Web(Box<WebHost>),
    Rdp(Box<RdpHost>),
}

struct SnapDialog {
    vm: Vm,
    list: Option<Result<Vec<Snapshot>, String>>,
    name: String,
    description: String,
    memory: bool,
}

struct CreateDialog {
    folder: String,
    /// Machine, cochée, type de fiche, dossier d'une fiche qui lui ressemble ailleurs.
    rows: Vec<(Vm, bool, Protocol, Option<String>)>,
    /// Fiche Hyper-V : une machine sans adresse connue s'ouvre par la console de cet hôte.
    host: Option<Entry>,
}

pub struct HyperHost {
    entry: Entry,
    password: Zeroizing<String>,
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
    visible: Arc<AtomicBool>,
    /// Clé publique du certificat accepté, seule tolérée par le navigateur intégré.
    spki: Arc<Mutex<Option<String>>>,
    state: State,
    inv: Inventory,
    loaded: bool,
    /// Dernière actualisation en échec : la liste affichée date.
    stale: Option<String>,
    details: std::collections::HashMap<String, Details>,
    matches: std::collections::HashMap<String, Matches>,
    matched: Option<Instant>,
    busy: Vec<(String, Act)>,
    filter: String,
    only_on: bool,
    selected: Option<String>,
    view: View,
    web: Option<WebHost>,
    consoles: Vec<(Vm, Screen)>,
    web_context: Option<wry::WebContext>,
    confirm: Option<(Vm, Act)>,
    snaps: Option<SnapDialog>,
    create: Option<CreateDialog>,
    code: Zeroizing<String>,
    demo: bool,
}

/// `https://hôte:port` de la fiche, sans chemin.
pub fn base(e: &Entry) -> String {
    let url = hublot_core::launch::web_url(e);
    match url.split_once("://") {
        Some((s, r)) => format!("{s}://{}", r.split(['/', '?', '#']).next().unwrap_or(r)),
        None => url,
    }
}

/// Ce que demande l'écran affiché avant la connexion.
pub enum Door {
    Trust(String),
    Code,
    Restart,
}

/// Avant la connexion : attente, certificat, code, identifiants ou erreur.
pub fn door(
    ui: &mut egui::Ui,
    p: &Palette,
    state: &State,
    entry: &mut Entry,
    password: &mut Zeroizing<String>,
    code: &mut Zeroizing<String>,
) -> Option<Door> {
    let mut act = None;
    ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).clamp(16.0, 160.0));
            ui.set_max_width(520.0);
            let title = |ui: &mut egui::Ui, t: &str| {
                ui.label(RichText::new(t).heading());
                ui.add_space(theme::SPACE_M);
            };
            match state {
                State::Ready => {}
                State::Connecting => {
                    ui.spinner();
                    ui.add_space(theme::SPACE_M);
                    ui.label(RichText::new(tr!("Connexion à {}…", entry.name)).color(p.muted));
                }
                State::Certificate(sha, changed) => {
                    let sha = sha.clone();
                    title(ui, if *changed { tr!("Le certificat de ce serveur a changé") } else { tr!("Certificat non reconnu") });
                    let text = if *changed {
                        tr!("Ce n'est plus celui que tu avais accepté. C'est normal après un renouvellement ou une réinstallation ; sinon, quelqu'un se fait peut-être passer pour le serveur.")
                    } else {
                        tr!("Windows ne reconnaît pas ce certificat, ce qui est courant sur un serveur interne (certificat auto-signé). Compare l'empreinte avec celle du serveur si tu as un doute.")
                    };
                    ui.label(if *changed { RichText::new(text).color(p.danger) } else { RichText::new(text) });
                    ui.add_space(theme::SPACE_ML);
                    ui.label(RichText::new(tr!("Empreinte SHA-256")).small().color(p.muted));
                    let pairs: Vec<&str> = (0..sha.len()).step_by(2).filter_map(|i| sha.get(i..i + 2)).collect();
                    for line in pairs.chunks(16) {
                        ui.label(RichText::new(line.join(":").to_uppercase()).monospace());
                    }
                    ui.add_space(theme::SPACE_M);
                    ui.label(RichText::new(tr!("Le mot de passe n'a pas été envoyé.")).color(p.muted));
                    ui.add_space(theme::SPACE_ML);
                    if theme::primary_button(ui, ic::CHECK, tr!("Accepter ce certificat")).clicked() {
                        act = Some(Door::Trust(sha));
                    }
                }
                State::Code => {
                    title(ui, tr!("Double authentification"));
                    ui.label(tr!("Saisis le code de ton application (TOTP)."));
                    ui.add_space(theme::SPACE_M);
                    let r = ui.add(egui::TextEdit::singleline(&mut **code).hint_text("123456").desired_width(140.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.add_space(theme::SPACE_ML);
                    if (theme::primary_button(ui, ic::CHECK, tr!("Valider")).clicked() || enter) && !code.trim().is_empty() {
                        act = Some(Door::Code);
                    }
                }
                State::Login(why) => {
                    title(ui, &tr!("Connexion à {}", entry.name));
                    if !why.is_empty() {
                        theme::error_text(ui, why);
                        ui.add_space(theme::SPACE_M);
                    }
                    let hint = match entry.web_kind {
 WebKind::Proxmox => "root@pam",
 WebKind::Veeam | WebKind::HyperV => "SERVEUR\\administrateur",
 WebKind::Ilo => "Administrator",
 WebKind::Idrac => "root",
 _ => "administrator@vsphere.local",
};
                    ui.add(egui::TextEdit::singleline(&mut entry.username).hint_text(hint).desired_width(300.0));
                    ui.add_space(theme::SPACE_S);
                    let r = ui.add(egui::TextEdit::singleline(&mut **password).password(true).hint_text(tr!("Mot de passe")).desired_width(300.0));
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if !entry.username.is_empty() && ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.add_space(theme::SPACE_S);
                    ui.label(RichText::new(tr!("Pour ne plus le saisir, enregistre-le dans la fiche.")).small().color(p.muted));
                    let windows = entry.is_hyperv() && entry.username.trim().is_empty();
                    if entry.is_hyperv() {
                        ui.label(RichText::new(tr!("Utilisateur vide : ton compte Windows est utilisé.")).small().color(p.muted));
                    }
                    ui.add_space(theme::SPACE_ML);
                    let full = windows || !password.is_empty() && !entry.username.trim().is_empty();
                    if (theme::primary_button(ui, ic::PLAY, tr!("Se connecter")).clicked() || enter) && full {
 act = Some(Door::Restart);
}
                }
                State::Failed(why) => {
                    title(ui, tr!("Connexion impossible"));
                    ui.label(theme::sentence(why));
                    ui.add_space(theme::SPACE_ML);
                    if theme::primary_button(ui, ic::REFRESH, tr!("Réessayer")).clicked() {
 act = Some(Door::Restart);
}
                }
            }
        });
    act
}

impl HyperHost {
    pub fn new(ctx: &egui::Context, entry: Entry, password: Option<Zeroizing<String>>) -> Self {
        let mut h = Self::idle(entry, password.unwrap_or_default());
        let user = !h.entry.username.trim().is_empty();
        // Hyper-V sans utilisateur : compte Windows courant.
        if h.password.is_empty() && (user || !h.entry.is_hyperv()) || !user && !h.entry.is_hyperv() {
            h.state = State::Login(String::new());
        } else {
            h.start(ctx);
        }
        h
    }

    fn idle(entry: Entry, password: Zeroizing<String>) -> Self {
        let (tx, _) = channel();
        let (_, rx) = channel();
        Self {
            entry,
            password,
            tx,
            rx,
            visible: Arc::new(AtomicBool::new(true)),
            spki: Default::default(),
            state: State::Connecting,
            inv: Default::default(),
            loaded: false,
            stale: None,
            details: Default::default(),
            matches: Default::default(),
            matched: None,
            busy: Vec::new(),
            filter: String::new(),
            only_on: false,
            selected: None,
            view: View::Machines,
            web: None,
            consoles: Vec::new(),
            web_context: None,
            confirm: None,
            snaps: None,
            create: None,
            code: Default::default(),
            demo: false,
        }
    }

    /// Machines fictives, sans aucun appel réseau.
    pub fn demo(entry: Entry, inv: Inventory) -> Self {
        let mut h = Self::idle(entry, Default::default());
        h.selected = inv.vms.first().map(|v| v.id.clone());
        (h.inv, h.loaded, h.state, h.demo) = (inv, true, State::Ready, true);
        h
    }

    /// Démo : ouvre la fenêtre des snapshots ou de la création de fiches.
    pub fn demo_dialog(&mut self, db: &Database, snaps: Option<Vec<Snapshot>>) {
        self.update_matches(db);
        match (snaps, self.inv.vms.first().cloned()) {
            (Some(list), Some(vm)) => {
                self.snaps =
                    Some(SnapDialog { vm, list: Some(Ok(list)), name: "avant-maj".into(), description: String::new(), memory: false })
            }
            _ => self.open_create(db),
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (etx, erx) = channel();
        (self.tx, self.rx, self.state) = (tx, erx, State::Connecting);
        self.busy.clear();
        if self.entry.is_hyperv() {
            return self.start_hyperv(ctx, rx, etx);
        }
        let http = crate::http::WinHttp::new(&base(&self.entry), self.entry.cert_sha256.as_deref(), TIMEOUT_MS, self.spki.clone());
        let client = http.map(|h| hyper::client(&self.entry, self.password.clone(), Box::new(h)));
        match client {
            Ok(Some(client)) => {
                let w = Worker { client, rx, tx: etx, ctx: ctx.clone(), visible: self.visible.clone() };
                std::thread::spawn(move || w.run());
            }
            Ok(None) => self.state = State::Failed(tr!("Type d'hyperviseur inconnu").into()),
            Err(e) => self.state = State::Failed(e.to_string()),
        }
    }

    /// La connexion WMI attend l'hôte : elle se fait dans le fil de travail.
    fn start_hyperv(&self, ctx: &egui::Context, rx: Receiver<Cmd>, tx: Sender<Event>) {
        let user = if self.entry.username.trim().is_empty() { String::new() } else { self.entry.full_username() };
        let (host, password) = (self.entry.host.clone(), self.password.clone());
        let (ctx, visible) = (ctx.clone(), self.visible.clone());
        std::thread::spawn(move || match crate::wmi::connect(&host, &user, &password) {
            Ok(link) => Worker { client: Box::new(HyperV::new(Box::new(link))), rx, tx, ctx, visible }.run(),
            Err(e) => {
                let _ = tx.send(Event::Failed(e));
                ctx.request_repaint();
            }
        });
    }

    pub fn connecting(&self) -> bool {
        if let (State::Ready, Some(Screen::Rdp(r))) = (&self.state, self.console()) {
            return r.connecting();
        }
        match self.view {
            _ if matches!(self.state, State::Connecting) => true,
            _ if !matches!(self.state, State::Ready) => false,
            View::Machines => !self.loaded || self.details.is_empty() && self.entry.web_kind == WebKind::Proxmox && !self.demo,
            _ => self.web().is_none_or(|w| w.loading()),
        }
    }

    pub fn ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }

    pub fn ended(&self) -> bool {
        matches!(self.state, State::Failed(_))
    }

    /// Dernier refus ou échec affiché.
    pub fn failure(&self) -> Option<String> {
        self.state.failure()
    }

    /// Page web affichée en ce moment.
    pub fn web(&self) -> Option<&WebHost> {
        match &self.view {
            View::Machines => None,
            View::Web => self.web.as_ref(),
            View::Console(_) => match self.console() {
                Some(Screen::Web(w)) => Some(w),
                _ => None,
            },
        }
    }

    /// Console affichée en ce moment.
    fn console(&self) -> Option<&Screen> {
        let View::Console(id) = &self.view else { return None };
        self.consoles.iter().find(|(v, _)| v.id == *id).map(|(_, s)| s)
    }

    fn console_entry(&self, vm: &Vm) -> Entry {
        let mut e = hyperv::console_entry(&self.entry, vm, &self.entry.folder);
        e.rdp.auth_level = self.entry.rdp.auth_level;
        e
    }

    /// Ouvre la console, ou la rouvre.
    fn open_console(&mut self, vm: Vm, out: &mut Vec<HyperAction>) {
        if self.demo || !self.entry.is_hyperv() {
            return self.send(Cmd::Console(vm), out);
        }
        let entry = self.console_entry(&vm);
        // Sans mot de passe, le bureau le demande lui-même.
        let password = Some(self.password.clone()).filter(|p| !p.is_empty());
        self.view = View::Console(vm.id.clone());
        self.consoles.retain(|(v, _)| v.id != vm.id);
        self.consoles.push((vm, Screen::Rdp(Box::new(RdpHost::new(entry, password)))));
    }

    /// Une fenêtre de l'onglet est ouverte : les sessions voisines passent dessous.
    pub fn modal(&self) -> bool {
        self.confirm.is_some() || self.snaps.is_some() || self.create.is_some()
    }

    /// Masque les pages non dessinées pendant l'image `frame` ; onglet caché, la liste n'est plus relue.
    pub fn hide_unseen(&self, frame: u64, tab_drawn: bool) {
        self.visible.store(tab_drawn, Ordering::Relaxed);
        if let Some(w) = self.web.as_ref().filter(|w| w.shown_frame != frame) {
            w.hide();
        }
        for (_, s) in &self.consoles {
            match s {
                Screen::Web(w) if w.shown_frame != frame => w.hide(),
                Screen::Rdp(r) if r.shown_frame != frame => r.hide(),
                _ => {}
            }
        }
    }

    /// Certificat accepté : enregistré par l'application, puis nouvelle tentative.
    pub fn trust(&mut self, ctx: &egui::Context, sha: &str) {
        self.entry.cert_sha256 = Some(sha.to_string());
        self.start(ctx);
    }

    fn page(&self, p: Page, bare: bool) -> WebHost {
        let spki = self.spki.lock().ok().and_then(|s| s.clone());
        let mut w = WebHost::new(format!("{}{}", base(&self.entry), p.path));
        w.cookie = p.cookie;
        w.bare = bare;
        // Le navigateur accepte ce certificat-là, et aucun autre certificat invalide.
        w.args = Some(crate::web_embed::browser_args(spki, None));
        w
    }

    fn poll(&mut self, out: &mut Vec<HyperAction>) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Ready => self.state = State::Ready,
                Event::NeedCode => {
                    self.code = Default::default();
                    self.state = State::Code;
                }
                Event::Failed(e) => {
                    out.push(HyperAction::Reading(Err(e.to_string())));
                    self.state = match e {
                        Error::Certificate(sha) => State::Certificate(sha, false),
                        Error::CertificateChanged(sha) => State::Certificate(sha, true),
                        Error::Login(_) => {
                            // Un champ encore plein ferait taper le nouveau à la suite. Un code
                            // refusé ne met pas le mot de passe en cause.
                            if self.code.is_empty() {
                                self.password = Default::default();
                            }
                            State::Login(e.to_string())
                        }
                        e => State::Failed(e.to_string()),
                    }
                }
                Event::Inventory(Ok(inv)) => {
                    out.push(HyperAction::Reading(Ok((&inv).into())));
                    self.inv = inv;
                    self.loaded = true;
                    self.stale = None;
                    self.apply_details();
                }
                Event::Inventory(Err(e)) => {
                    out.push(HyperAction::Reading(Err(e.to_string())));
                    self.loaded = true;
                    self.stale = Some(e.to_string());
                }
                Event::Details(id, d) => {
                    self.details.insert(id, d);
                    self.apply_details();
                }
                Event::Done { vm, act, result } => {
                    self.busy.retain(|(id, l)| !(*id == vm.id && *l == act));
                    match result {
                        Ok(()) => out.push(HyperAction::Ok(tr!("{} : {}, c'est fait", vm.name, act.label().to_lowercase()))),
                        Err(e) => out.push(HyperAction::Error(tr!("{} : {}. {e}", vm.name, act.label().to_lowercase(), e = e))),
                    }
                    if act.snapshot() && self.snaps.as_ref().is_some_and(|s| s.vm.id == vm.id) {
                        let _ = self.tx.send(Cmd::Snapshots(vm));
                    }
                }
                Event::Snapshots(id, r) => {
                    if let Some(s) = self.snaps.as_mut().filter(|s| s.vm.id == id) {
                        s.list = Some(r.map_err(|e| e.to_string()));
                    }
                }
                Event::Console(vm, Ok(page)) => {
                    let w = self.page(page, true);
                    self.view = View::Console(vm.id.clone());
                    self.consoles.retain(|(v, _)| v.id != vm.id);
                    self.consoles.push((vm, Screen::Web(Box::new(w))));
                }
                Event::Console(vm, Err(e)) => out.push(HyperAction::Error(tr!("Console de {} : {e}", vm.name, e = e))),
                Event::Web(page) => self.web = Some(self.page(page, false)),
            }
        }
    }

    fn apply_details(&mut self) {
        for v in &mut self.inv.vms {
            if let Some(d) = self.details.get(&v.id) {
                (v.ips, v.hostname, v.os) = (d.ips.clone(), d.hostname.clone(), d.os);
            }
        }
        self.matched = None;
    }

    fn update_matches(&mut self, db: &Database) {
        if self.matched.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        // La fiche a pu être déplacée depuis l'ouverture de l'onglet.
        let hyper = db.get(self.entry.id).unwrap_or(&self.entry);
        self.matches = self.inv.vms.iter().filter(|v| !v.template).map(|v| (v.id.clone(), hyper::matches(db, hyper, v))).collect();
        self.matched = Some(Instant::now());
    }

    fn send(&self, cmd: Cmd, out: &mut Vec<HyperAction>) {
        if self.demo {
            out.push(HyperAction::Ok(tr!("Démo : action simulée").into()));
        } else {
            let _ = self.tx.send(cmd);
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        db: &Database,
        parent: Option<isize>,
        blocked: bool,
        can_fill: bool,
        profile: PathBuf,
    ) -> Vec<HyperAction> {
        let mut out = Vec::new();
        self.poll(&mut out);
        let p = theme::palette(ui.ctx());
        if self.entry.is_hyperv() && self.entry.via.is_some() {
            egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::icon(ic::WARNING, 13.0).color(p.warn));
                    let text =
                        tr!("Le rebond SSH de cette fiche n'est pas utilisé : il ne transporte pas DCOM. Hublot joint l'hôte directement.");
                    ui.label(RichText::new(text).color(p.muted));
                });
            });
        }
        if !matches!(self.state, State::Ready) {
            self.door_ui(ui, &p, &mut out);
            return out;
        }
        if !self.demo {
            // La liste se relit seule tant que l'onglet est à l'écran.
            ui.ctx().request_repaint_after(REFRESH);
        }
        self.tabs_ui(ui, &p, &mut out);
        if self.view == View::Machines {
            self.update_matches(db);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| self.machines_ui(ui, &p, db, &mut out));
            self.snaps_ui(ui.ctx(), &p);
            self.create_ui(ui.ctx(), &p, &mut out);
            self.confirm_ui(ui.ctx(), &p, &mut out);
            return out;
        }
        if let View::Console(id) = &self.view {
            if let Some((_, Screen::Rdp(r))) = self.consoles.iter_mut().find(|(v, _)| v.id == *id) {
                r.ui(ui, parent, blocked);
                return out;
            }
        }
        if self.web_context.is_none() {
            // Profil à part : deux clients peuvent avoir la même adresse IP.
            self.web_context = Some(wry::WebContext::new(Some(profile)));
        }
        let web = match &self.view {
            View::Web => self.web.as_mut(),
            View::Console(id) => self.consoles.iter_mut().find(|(v, _)| v.id == *id).and_then(|(_, s)| match s {
                Screen::Web(w) => Some(&mut **w),
                Screen::Rdp(_) => None,
            }),
            View::Machines => None,
        };
        match web {
            Some(w) => {
                w.can_fill = can_fill;
                out.extend(w.ui(ui, parent, blocked, &mut self.web_context).into_iter().map(HyperAction::Web));
            }
            None => {
                ui.centered_and_justified(|ui| ui.spinner());
            }
        }
        out
    }

    fn door_ui(&mut self, ui: &mut egui::Ui, p: &Palette, out: &mut Vec<HyperAction>) {
        match door(ui, p, &self.state, &mut self.entry, &mut self.password, &mut self.code) {
            Some(Door::Trust(sha)) => out.push(HyperAction::Trust(sha)),
            Some(Door::Code) => {
                let _ = self.tx.send(Cmd::Code(std::mem::take(&mut self.code)));
                self.state = State::Connecting;
            }
            Some(Door::Restart) => self.start(&ui.ctx().clone()),
            None => {}
        }
    }

    /// Machines, interface web et consoles ouvertes.
    fn tabs_ui(&mut self, ui: &mut egui::Ui, p: &Palette, out: &mut Vec<HyperAction>) {
        let mut close = None;
        let mut again = None;
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(8, 8)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.view, View::Machines, tr!("Machines"));
                if !self.entry.is_hyperv() && ui.selectable_label(self.view == View::Web, tr!("Interface web")).clicked() {
                    self.view = View::Web;
                    if self.web.is_none() {
                        self.send(Cmd::Web, out);
                    }
                }
                for (vm, _) in &self.consoles {
                    let on = self.view == View::Console(vm.id.clone());
                    if ui.selectable_label(on, tr!("Console {}", vm.name)).clicked() {
                        self.view = View::Console(vm.id.clone());
                    }
                    if on {
                        if theme::ghost_icon(ui, ic::REFRESH, tr!("Rouvrir la console")).clicked() {
                            again = Some(vm.clone());
                        }
                        if theme::ghost_icon(ui, ic::CLOSE, tr!("Fermer la console")).clicked() {
                            close = Some(vm.id.clone());
                        }
                    }
                }
            });
        });
        if let Some(vm) = again {
            self.open_console(vm, out);
        }
        if let Some(id) = close {
            self.consoles.retain(|(v, _)| v.id != id);
            self.view = View::Machines;
        }
    }

    fn list_tools(&mut self, ui: &mut egui::Ui, db: &Database, out: &mut Vec<HyperAction>) {
        if theme::ghost_icon(ui, ic::REFRESH, tr!("Actualiser maintenant")).clicked() {
            self.send(Cmd::Refresh, out);
        }
        if ui.button(tr!("Créer les fiches…")).on_hover_text(tr!("Ajoute à Hublot les machines qui n'y sont pas encore")).clicked() {
            self.open_create(db);
        }
        ui.checkbox(&mut self.only_on, tr!("Allumées"));
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr!("Filtrer")).desired_width(150.0));
    }

    fn machines_ui(&mut self, ui: &mut egui::Ui, p: &Palette, db: &Database, out: &mut Vec<HyperAction>) {
        // Volet étroit : le filtre et les boutons passent sous le titre.
        let narrow = ui.available_width() < 640.0;
        let right = egui::Layout::right_to_left(egui::Align::Center);
        let on = self.inv.vms.iter().filter(|v| v.power == Power::On && !v.template).count();
        let total = self.inv.vms.iter().filter(|v| !v.template).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(if self.inv.product.is_empty() { &self.entry.name } else { &self.inv.product }).heading());
            ui.label(RichText::new(trn!("{on} allumée(s) sur {total}", on = on, total = total)).color(p.muted));
            if !narrow {
                ui.with_layout(right, |ui| self.list_tools(ui, db, out));
            }
        });
        if narrow {
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), right, |ui| self.list_tools(ui, db, out));
        }
        if let Some(why) = &self.stale {
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::WARNING, 13.0).color(p.danger));
                theme::error_text(ui, tr!("Liste non actualisée : {why}", why = why));
            });
        }
        ui.add_space(theme::SPACE_M);
        if !self.loaded {
            ui.spinner();
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_L, theme::SPACE_S);
            for n in &self.inv.nodes {
                let cpu = n.cpu.map_or("—".into(), |c| percent(c * 100.0));
                let mem = if n.mem_max > 0 { percent(n.mem as f64 / n.mem_max as f64 * 100.0) } else { "—".into() };
                let text = match n.online {
                    false => tr!("{} : hors ligne", n.name),
                    // Hyper-V ne donne pas la charge de l'hôte.
                    true if n.cpu.is_none() && n.mem_max == 0 => n.name.clone(),
                    true => format!("{}  CPU {cpu}  RAM {mem}", n.name),
                };
                ui.label(RichText::new(text).small().color(if n.online { p.muted } else { p.danger }));
            }
            for s in &self.inv.storages {
                let r = if s.total > 0 { s.used as f64 / s.total as f64 } else { 0.0 };
                let text = tr!("{}  {} de {}", s.name, percent(r * 100.0), fmt_bytes(s.total));
                ui.label(RichText::new(text).small().color(if r > 0.9 { p.danger } else { p.muted }));
            }
        });
        ui.add_space(theme::SPACE_M);
        let selected = self.selected.as_ref().and_then(|id| self.inv.vms.iter().find(|v| v.id == *id)).cloned();
        self.selected_bar(ui, p, db, selected.as_ref(), out);
        ui.add_space(theme::SPACE_M);

        let q = self.filter.trim().to_lowercase();
        let mut rows: Vec<Vm> = self
            .inv
            .vms
            .iter()
            .filter(|v| !v.template && (!self.only_on || v.power == Power::On))
            .filter(|v| {
                let text = format!("{} {} {} {} {}", v.name, v.number(), v.node, v.hostname, v.ips.join(" ")).to_lowercase();
                q.is_empty() || text.contains(&q)
            })
            .cloned()
            .collect();
        rows.sort_by_cached_key(|v| (v.power != Power::On, v.name.to_lowercase()));
        let wide = if narrow { [0.22, 0.12, 0.11, 0.08, 0.2, 0.15, 0.12] } else { [0.24, 0.12, 0.12, 0.09, 0.15, 0.13, 0.15] };
        let c = p.muted;
        let head = [tr!("Machine"), tr!("État"), tr!("Serveur"), "CPU", tr!("Mémoire"), tr!("Adresse"), tr!("Fiche")];
        table_row(ui, p, &std::array::from_fn::<_, 7, _>(|i| (head[i], wide[i], c)), true);
        if rows.is_empty() {
            ui.add_space(theme::SPACE_L);
            ui.label(
                RichText::new(if self.stale.is_some() && total == 0 {
                    tr!("Liste indisponible.")
                } else if total == 0 {
                    tr!("Aucune machine visible avec ce compte.")
                } else {
                    tr!("Aucune machine ne correspond au filtre.")
                })
                .color(c),
            );
            return;
        }
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW_H, rows.len(), |ui, range| {
            for vm in &rows[range] {
                let busy = self.busy.iter().find(|(id, _)| *id == vm.id).map(|(_, l)| format!("{}…", l.label()));
                let lock = (!vm.lock.is_empty()).then(|| tr!("Verrou : {}", vm.lock));
                let state = busy.or(lock).unwrap_or_else(|| vm.power.label().into());
                let state_color = if vm.power == Power::On { p.ok } else { p.muted };
                // Le GUID d'une machine Hyper-V n'aide personne à la reconnaître.
                let name = if self.entry.is_hyperv() { vm.name.clone() } else { format!("{}  {}", vm.name, vm.number()) };
                let cpu = vm.cpu.map_or("—".into(), |c| percent(c * 100.0));
                let mem = vm.mem.map_or(fmt_bytes(vm.mem_max), |m| format!("{} / {}", fmt_bytes(m), fmt_bytes(vm.mem_max)));
                let addr = vm.ips.first().cloned().unwrap_or_else(|| "—".into());
                let m = self.matches.get(&vm.id).cloned().unwrap_or_default();
                let link = match (&m.near[..], &m.far[..]) {
                    ([one], _) => db.get(*one).map(|e| e.name.clone()).unwrap_or_default(),
                    ([], []) => "—".into(),
                    ([], _) => tr!("Dans un autre dossier").into(),
                    (many, _) => tr!("{} fiches", many.len()),
                };
                let cells: [(&str, f32, Color32); 7] = [
                    (&name, wide[0], p.text),
                    (&state, wide[1], state_color),
                    (&vm.node, wide[2], p.muted),
                    (&cpu, wide[3], p.text),
                    (&mem, wide[4], p.text),
                    (&addr, wide[5], p.text),
                    (&link, wide[6], p.muted),
                ];
                let r = table_row(ui, p, &cells, false);
                if self.selected.as_ref() == Some(&vm.id) {
                    ui.painter().rect_stroke(r.rect, theme::RADIUS as f32, egui::Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
                }
                if r.clicked() || r.secondary_clicked() {
                    self.selected = Some(vm.id.clone());
                }
                if r.double_clicked() {
                    match &m.near[..] {
                        [one] => out.push(HyperAction::Open(*one)),
                        [] => out.push(HyperAction::Error(tr!(
                            "{} n'a pas de fiche dans ce dossier : clic droit pour en créer une ou en choisir une autre",
                            vm.name
                        ))),
                        _ => out.push(HyperAction::Error(tr!("{} a plusieurs fiches : clic droit pour choisir", vm.name))),
                    }
                }
                r.context_menu(|ui| self.vm_menu(ui, db, vm, &m, out));
            }
        });
    }

    /// Actions de la machine sélectionnée, sans passer par le clic droit.
    fn selected_bar(&mut self, ui: &mut egui::Ui, p: &Palette, db: &Database, vm: Option<&Vm>, out: &mut Vec<HyperAction>) {
        ui.horizontal_wrapped(|ui| {
            let Some(vm) = vm else {
                ui.label(RichText::new(tr!("Sélectionne une machine. Un double-clic ouvre sa fiche.")).color(p.muted));
                return;
            };
            let m = self.matches.get(&vm.id).cloned().unwrap_or_default();
            ui.label(RichText::new(&vm.name).strong());
            ui.menu_button(tr!("Connexion"), |ui| self.links_menu(ui, db, vm, &m, out));
            if ui.add_enabled(vm.power == Power::On, egui::Button::new(tr!("Console"))).clicked() {
                self.open_console(vm.clone(), out);
            }
            let free = !self.busy.iter().any(|(id, _)| *id == vm.id);
            for op in PowerOp::ALL {
                if ui.add_enabled(free && op.allowed(vm.power), egui::Button::new(op.label())).clicked() {
                    self.confirm = Some((vm.clone(), Act::Power(op)));
                }
            }
            if ui.button(tr!("Snapshots")).clicked() {
                self.open_snaps(vm, out);
            }
        });
    }

    fn links_menu(&mut self, ui: &mut egui::Ui, db: &Database, vm: &Vm, m: &Matches, out: &mut Vec<HyperAction>) {
        for id in &m.near {
            if let Some(e) = db.get(*id) {
                if ui.button(tr!("Ouvrir {} ({})", e.name, e.type_label())).clicked() {
                    ui.close();
                    out.push(HyperAction::Open(*id));
                }
            }
        }
        for id in &m.far {
            if let Some(e) = db.get(*id) {
                let r = ui.button(tr!("Ouvrir {} ({})", e.name, if e.folder.is_empty() { tr!("racine") } else { &e.folder }));
                if r.on_hover_text(tr!("Rangée ailleurs : vérifie que c'est bien le même client")).clicked() {
                    ui.close();
                    out.push(HyperAction::Open(*id));
                }
            }
        }
        if !m.near.is_empty() || !m.far.is_empty() {
            ui.separator();
        }
        if ui.button(tr!("Créer une fiche…")).clicked() {
            ui.close();
            self.open_create(db);
            if let Some(c) = &mut self.create {
                if !c.rows.iter().any(|r| r.0.id == vm.id) {
                    c.rows.push((vm.clone(), true, vm.protocol(), None));
                }
                for r in &mut c.rows {
                    r.1 = r.0.id == vm.id;
                }
            }
        }
        if let Some(ip) = vm.ips.first() {
            if ui.button(tr!("Copier {ip}", ip = ip)).clicked() {
                ui.close();
                out.push(HyperAction::Copy(ip.clone()));
            }
        }
    }

    fn vm_menu(&mut self, ui: &mut egui::Ui, db: &Database, vm: &Vm, m: &Matches, out: &mut Vec<HyperAction>) {
        self.links_menu(ui, db, vm, m, out);
        ui.separator();
        if ui.add_enabled(vm.power == Power::On, egui::Button::new(tr!("Console"))).clicked() {
            ui.close();
            self.open_console(vm.clone(), out);
        }
        let free = !self.busy.iter().any(|(id, _)| *id == vm.id);
        for op in PowerOp::ALL {
            if ui.add_enabled(free && op.allowed(vm.power), egui::Button::new(op.label())).clicked() {
                ui.close();
                self.confirm = Some((vm.clone(), Act::Power(op)));
            }
        }
        if ui.button(tr!("Snapshots…")).clicked() {
            ui.close();
            self.open_snaps(vm, out);
        }
    }

    fn open_snaps(&mut self, vm: &Vm, out: &mut Vec<HyperAction>) {
        self.snaps = Some(SnapDialog {
            vm: vm.clone(),
            list: self.demo.then(|| Ok(Vec::new())),
            name: String::new(),
            description: String::new(),
            memory: false,
        });
        if !self.demo {
            self.send(Cmd::Snapshots(vm.clone()), out);
        }
    }

    fn open_create(&mut self, db: &Database) {
        self.matched = None;
        self.update_matches(db);
        let folder = db.get(self.entry.id).unwrap_or(&self.entry).folder.clone();
        let mut rows: Vec<_> = self
            .inv
            .vms
            .iter()
            .filter(|v| !v.template)
            .filter_map(|v| {
                let m = self.matches.get(&v.id)?;
                if !m.near.is_empty() {
                    return None;
                }
                let far = m.far.first().and_then(|id| db.get(*id)).map(|e| e.folder.clone());
                Some((v.clone(), true, v.protocol(), far))
            })
            .collect();
        rows.sort_by_cached_key(|r| r.0.name.to_lowercase());
        self.create = Some(CreateDialog { folder, rows, host: self.entry.is_hyperv().then(|| self.entry.clone()) });
    }

    fn create_ui(&mut self, ctx: &egui::Context, p: &Palette, out: &mut Vec<HyperAction>) {
        let Some(d) = &mut self.create else { return };
        let mut close = false;
        let resp = egui::Modal::new(egui::Id::unique("hyper-create")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(RichText::new(tr!("Créer les fiches")).heading());
            ui.add_space(theme::SPACE_S);
            if d.rows.is_empty() {
                ui.label(tr!("Toutes les machines ont déjà une fiche dans ce dossier."));
            } else {
                ui.label(RichText::new(tr!("Windows s'ouvre en RDP, le reste en SSH : change le type si besoin.")).color(p.muted));
                ui.add_space(theme::SPACE_M);
                ui.horizontal(|ui| {
                    ui.label(tr!("Dossier"));
                    ui.add(egui::TextEdit::singleline(&mut d.folder).hint_text(tr!("(racine)")).desired_width(320.0));
                    let all = d.rows.iter().all(|r| r.1);
                    if ui.button(if all { tr!("Tout décocher") } else { tr!("Tout cocher") }).clicked() {
                        d.rows.iter_mut().for_each(|r| r.1 = !all);
                    }
                });
                ui.add_space(theme::SPACE_M);
                egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(320.0).show(ui, |ui| {
                    egui::Grid::new("hyper-create-rows").num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
                        for (vm, on, proto, far) in &mut d.rows {
                            ui.checkbox(on, vm.name.as_str());
                            let by = d.host.as_ref().filter(|_| vm.ips.is_empty());
                            if by.is_some() {
                                ui.label(tr!("Console"));
                            } else {
                                ui.horizontal(|ui| {
                                    ui.selectable_value(proto, Protocol::Rdp, "RDP");
                                    ui.selectable_value(proto, Protocol::Ssh, "SSH");
                                });
                            }
                            ui.label(RichText::new(by.map_or(vm.address(), |h| h.host.trim())).monospace());
                            match far {
                                Some(f) => ui.label(
                                    RichText::new(tr!("ressemble à une fiche de {}", if f.is_empty() { "la racine" } else { f }))
                                        .small()
                                        .color(p.muted),
                                ),
                                None if by.is_some() => {
                                    ui.label(RichText::new(tr!("adresse inconnue : console par l'hôte")).small().color(p.muted))
                                }
                                None if vm.ips.is_empty() => ui.label(RichText::new(tr!("adresse inconnue")).small().color(p.muted)),
                                None => ui.label(""),
                            };
                            ui.end_row();
                        }
                    });
                });
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let n = d.rows.iter().filter(|r| r.1).count();
                let label = trn!("Créer {} fiche(s)", n);
                if n > 0 && theme::primary_button(ui, ic::ADD, &label).clicked() {
                    let made = d.rows.iter().filter(|r| r.1).map(|r| match &d.host {
                        Some(h) if r.0.ips.is_empty() => hyperv::console_entry(h, &r.0, &d.folder),
                        _ => hyper::entry_for(&r.0, r.2, &d.folder),
                    });
                    let made = made.collect();
                    out.push(HyperAction::Create(made));
                    close = true;
                }
                close |= ui.button(if d.rows.is_empty() { tr!("Fermer") } else { tr!("Annuler") }).clicked();
            });
        });
        if close || resp.should_close() {
            self.create = None;
            self.matched = None;
        }
    }

    fn snaps_ui(&mut self, ctx: &egui::Context, p: &Palette) {
        let kind = self.entry.web_kind;
        let Some(d) = &mut self.snaps else { return };
        let busy = self.busy.iter().find(|(id, _)| *id == d.vm.id).map(|(_, l)| l.label());
        let mut close = false;
        let mut ask = None;
        let resp = egui::Modal::new(egui::Id::unique("hyper-snaps")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(RichText::new(tr!("Snapshots de {}", d.vm.name)).heading());
            ui.add_space(theme::SPACE_M);
            match &d.list {
                None => {
                    ui.spinner();
                }
                Some(Err(e)) => {
                    theme::error_text(ui, e);
                }
                Some(Ok(list)) if list.is_empty() => {
                    ui.label(RichText::new(tr!("Aucun snapshot.")).color(p.muted));
                }
                Some(Ok(list)) => {
                    egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(240.0).show(ui, |ui| {
                        egui::Grid::new("hyper-snap-rows").num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
                            for s in list {
                                ui.horizontal(|ui| {
                                    ui.add_space(s.depth.min(8) as f32 * 12.0);
                                    let r = ui.label(if s.current { RichText::new(&s.name).strong() } else { RichText::new(&s.name) });
                                    if !s.description.is_empty() {
                                        r.on_hover_text(&s.description);
                                    }
                                });
                                ui.label(RichText::new(&s.created).color(p.muted));
                                ui.label(RichText::new(if s.current { tr!("état actuel") } else { "" }).small().color(p.muted));
                                ui.add_enabled_ui(busy.is_none(), |ui| {
                                    ui.horizontal(|ui| {
                                        if ui.button(tr!("Restaurer")).clicked() {
                                            ask = Some(Act::SnapRestore(s.clone()));
                                        }
                                        if ui.button(tr!("Supprimer")).clicked() {
                                            ask = Some(Act::SnapDelete(s.clone()));
                                        }
                                    });
                                });
                                ui.end_row();
                            }
                        });
                    });
                }
            }
            ui.add_space(theme::SPACE_M);
            ui.separator();
            ui.add_space(theme::SPACE_M);
            if let Some(b) = &busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr!("{b} en cours…", b = b));
                });
            } else {
                egui::Grid::new("hyper-snap-new").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    ui.label(tr!("Nouveau"));
                    let hint =
                        if kind == WebKind::Proxmox { tr!("avant-maj (lettres, chiffres, - et _)") } else { tr!("Avant mise à jour") };
                    ui.add(egui::TextEdit::singleline(&mut d.name).hint_text(hint).desired_width(320.0));
                    ui.end_row();
                    ui.label(tr!("Description"));
                    ui.add(egui::TextEdit::singleline(&mut d.description).desired_width(320.0));
                    ui.end_row();
                    // Hyper-V : chaque machine porte son type de snapshot, avec ou sans mémoire.
                    if !d.vm.container && d.vm.power == Power::On && kind != WebKind::HyperV {
                        ui.label("");
                        ui.checkbox(&mut d.memory, tr!("Inclure la mémoire (plus long, plus gros)"));
                        ui.end_row();
                    }
                });
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let valid = busy.is_none() && hyper::valid_snapshot_name(kind, &d.name);
                ui.add_enabled_ui(valid, |ui| {
                    if theme::primary_button(ui, ic::ADD, tr!("Créer le snapshot")).clicked() {
                        let act = Act::SnapCreate {
                            name: d.name.trim().into(),
                            description: d.description.trim().into(),
                            memory: d.memory && d.vm.power == Power::On,
                        };
                        ask = Some(act);
                    }
                });
                close |= ui.button(tr!("Fermer")).clicked();
            });
        });
        let vm = d.vm.clone();
        if let Some(act) = ask {
            self.confirm = Some((vm, act));
        } else if close || (resp.should_close() && self.confirm.is_none()) {
            self.snaps = None;
        }
    }

    fn confirm_ui(&mut self, ctx: &egui::Context, p: &Palette, out: &mut Vec<HyperAction>) {
        let Some((vm, act)) = &self.confirm else { return };
        let (title, text, danger) = match act {
            Act::Power(PowerOp::Start) => (tr!("Démarrer {} ?", vm.name), tr!("La machine s'allume sur le serveur.").to_string(), false),
            Act::Power(PowerOp::Shutdown) => {
                (tr!("Arrêter {} ?", vm.name), tr!("Son système reçoit une demande d'arrêt propre. Les utilisateurs connectés seront coupés.").into(), true)
            }
            Act::Power(PowerOp::Reboot) => {
                (tr!("Redémarrer {} ?", vm.name), tr!("Son système redémarre proprement. Les utilisateurs connectés seront coupés.").into(), true)
            }
            Act::Power(PowerOp::Stop) => (
                tr!("Forcer l'arrêt de {} ?", vm.name),
                tr!("Comme débrancher la prise : le travail non enregistré est perdu et des fichiers peuvent être abîmés. À garder pour une machine bloquée.").into(),
                true,
            ),
            Act::SnapCreate { name, .. } => (
                tr!("Créer le snapshot « {name} » de {} ?", vm.name, name = name),
                tr!("Il garde l'état actuel des disques et grossit avec le temps : supprime-le quand il ne sert plus. Ce n'est pas une sauvegarde.").into(),
                false,
            ),
            Act::SnapRestore(s) => (
                tr!("Revenir au snapshot « {} » ?", s.name),
                tr!("{} retrouve son état de ce moment-là. Tout ce qui a changé depuis est perdu définitivement.", vm.name),
                true,
            ),
            Act::SnapDelete(s) => (
                tr!("Supprimer le snapshot « {} » ?", s.name),
                tr!("{} garde son état actuel, mais tu ne pourras plus revenir à ce snapshot.", vm.name),
                true,
            ),
        };
        let mut decision = None;
        let resp = egui::Modal::new(egui::Id::unique("hyper-confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("Serveur : {}", self.entry.name)).small().color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let verb = match act {
                    Act::Power(op) => op.label(),
                    Act::SnapCreate { .. } => tr!("Créer"),
                    Act::SnapRestore(_) => tr!("Restaurer"),
                    Act::SnapDelete(_) => tr!("Supprimer"),
                };
                let fill = if danger { p.danger } else { p.accent };
                let b = egui::Button::new(RichText::new(verb).color(p.on_accent)).fill(fill).min_size(egui::vec2(0.0, 32.0));
                if ui.add(b).clicked() {
                    decision = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    decision = Some(false);
                }
            });
        });
        if resp.should_close() {
            decision.get_or_insert(false);
        }
        match decision {
            Some(true) => {
                if let Some((vm, act)) = self.confirm.take() {
                    if !self.demo {
                        self.busy.push((vm.id.clone(), act.clone()));
                    }
                    self.send(Cmd::Do(vm, act), out);
                }
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::hyper::{Started, Storage};

    struct Stub {
        logins: Arc<Mutex<u32>>,
        polls: u32,
        refuse: bool,
    }

    impl Hypervisor for Stub {
        fn login(&mut self, _: Option<&str>) -> Result<(), Error> {
            *self.logins.lock().unwrap() += 1;
            // Deuxième connexion refusée : le mot de passe a changé sur le serveur.
            if self.refuse && *self.logins.lock().unwrap() > 1 {
                return Err(Error::Login(String::new()));
            }
            Ok(())
        }
        fn inventory(&mut self) -> Result<Inventory, Error> {
            // La première session est déjà expirée.
            if *self.logins.lock().unwrap() < 2 {
                return Err(Error::Expired);
            }
            Ok(Inventory { storages: vec![Storage { name: "s".into(), used: 1, total: 2 }], ..crate::demo::machines(WebKind::Proxmox) })
        }
        fn details(&mut self, _: &Vm) -> Option<Result<Details, Error>> {
            None
        }
        fn power(&mut self, _: &Vm, _: PowerOp) -> Started {
            Ok(Some(Task { node: String::new(), id: "t".into() }))
        }
        fn finished(&mut self, _: &Task) -> Result<bool, Error> {
            self.polls += 1;
            match self.polls {
                1 => Ok(false),
                2 => Err(Error::Timeout),
                _ => Ok(true),
            }
        }
        fn snapshots(&mut self, _: &Vm) -> Result<Vec<Snapshot>, Error> {
            Err(Error::Forbidden(String::new()))
        }
        fn snapshot_create(&mut self, _: &Vm, _: &str, _: &str, _: bool) -> Started {
            Ok(None)
        }
        fn snapshot_restore(&mut self, _: &Vm, _: &Snapshot) -> Started {
            Ok(None)
        }
        fn snapshot_delete(&mut self, _: &Vm, _: &Snapshot) -> Started {
            Ok(None)
        }
        fn console(&mut self, _: &Vm) -> Result<Page, Error> {
            Err(Error::Timeout)
        }
        fn web(&mut self) -> Page {
            Page { path: "/".into(), cookie: None }
        }
        fn logout(&mut self) {
            *self.logins.lock().unwrap() = 100;
        }
    }

    #[test]
    fn fil_de_travail() {
        let logins = Arc::new(Mutex::new(0));
        let (tx, rx) = channel();
        let (etx, erx) = channel();
        let client = Box::new(Stub { logins: logins.clone(), polls: 0, refuse: false });
        let w = Worker { client, rx, tx: etx, ctx: Default::default(), visible: Arc::new(AtomicBool::new(true)) };
        let t = std::thread::spawn(move || w.run());
        let next = || erx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(next(), Event::Ready));
        let Event::Inventory(Ok(inv)) = next() else { panic!("la session expirée est rouverte") };
        assert_eq!(*logins.lock().unwrap(), 2);
        tx.send(Cmd::Do(inv.vms[0].clone(), Act::Power(PowerOp::Shutdown))).unwrap();
        // Coupure réseau pendant le suivi : l'arrêt n'est pas annoncé comme raté.
        let done = std::iter::repeat_with(next).find(|e| matches!(e, Event::Done { .. }));
        assert!(matches!(done, Some(Event::Done { result: Ok(()), .. })));
        drop(tx);
        t.join().unwrap();
        assert_eq!(*logins.lock().unwrap(), 100, "session fermée avec l'onglet");
    }

    /// Mot de passe changé pendant que l'onglet est ouvert : un seul refus, pas un toutes les 15 s.
    #[test]
    fn mot_de_passe_refuse_en_cours_de_route() {
        let logins = Arc::new(Mutex::new(0));
        let (_tx, rx) = channel();
        let (etx, erx) = channel();
        let client = Box::new(Stub { logins: logins.clone(), polls: 0, refuse: true });
        Worker { client, rx, tx: etx, ctx: Default::default(), visible: Arc::new(AtomicBool::new(true)) }.run();
        assert!(matches!(erx.recv().unwrap(), Event::Ready));
        assert!(matches!(erx.recv().unwrap(), Event::Failed(Error::Login(_))), "l'onglet redemande les identifiants");
        assert_eq!(*logins.lock().unwrap(), 2);
    }

    /// Dessine l'onglet seul et rend les textes affichés avec leur position.
    fn draw(ctx: &egui::Context, h: &mut HyperHost, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let db = Database::default();
        let mut out = ctx.run_ui(input, |ui| {
            h.ui(ui, &db, None, false, false, PathBuf::new());
        });
        out.textures_delta.clear();
        let text = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect()
    }

    fn click(ctx: &egui::Context, h: &mut HyperHost, label: &str) {
        for _ in 0..3 {
            draw(ctx, h, vec![]);
        }
        // Le dernier trouvé est celui de la fenêtre du dessus.
        let pos = draw(ctx, h, vec![]).into_iter().rfind(|(t, _)| t == label).unwrap_or_else(|| panic!("« {label} » absent")).1;
        let button =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(ctx, h, vec![egui::Event::PointerMoved(pos)]);
        draw(ctx, h, vec![button(true)]);
        draw(ctx, h, vec![button(false)]);
    }

    #[test]
    fn rien_sans_confirmation() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, hublot_core::ThemeChoice::Dark);
        let entry = Entry { web_kind: WebKind::Proxmox, ..Entry::new("pve", Protocol::Web) };
        let mut h = HyperHost::demo(entry, crate::demo::machines(WebKind::Proxmox));
        let (tx, rx) = channel();
        (h.tx, h.demo) = (tx, false);
        click(&ctx, &mut h, "Forcer l'arrêt");
        assert!(h.modal() && rx.try_recv().is_err(), "le clic demande d'abord confirmation");
        click(&ctx, &mut h, "Annuler");
        assert!(!h.modal() && rx.try_recv().is_err());
        click(&ctx, &mut h, "Forcer l'arrêt");
        click(&ctx, &mut h, "Forcer l'arrêt");
        assert!(matches!(rx.try_recv(), Ok(Cmd::Do(vm, Act::Power(PowerOp::Stop))) if vm.name == "SRV-AD01"));
        assert!(rx.try_recv().is_err(), "une seule fois");
    }

    fn hyperv() -> Entry {
        let (host, username) = ("127.77.8.1".into(), "HV01\\admin".into());
        Entry { web_kind: WebKind::HyperV, host, username, ..Entry::new("HV01", Protocol::Web) }
    }

    fn themed() -> egui::Context {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, hublot_core::ThemeChoice::Dark);
        ctx
    }

    fn texts(ctx: &egui::Context, h: &mut HyperHost) -> Vec<String> {
        (0..3).for_each(|_| drop(draw(ctx, h, vec![])));
        draw(ctx, h, vec![]).into_iter().map(|(t, _)| t).collect()
    }

    /// Hyper-V n'a ni page web ni certificat, et sa console est un bureau de l'hôte.
    #[test]
    fn hyperv_sans_interface_web() {
        let ctx = themed();
        let mut inv = crate::demo::machines(WebKind::Proxmox);
        inv.vms[0].id = "11111111-AAAA-4000-8000-000000000001".into();
        let mut h = HyperHost::demo(hyperv(), inv);
        let shown = texts(&ctx, &mut h);
        assert!(shown.iter().any(|t| t == "Machines") && !shown.iter().any(|t| t == "Interface web"));
        assert!(!shown.iter().any(|t| t.contains("rebond SSH")));
        h.entry.via = Some(Uuid::new_v4());
        assert!(texts(&ctx, &mut h).iter().any(|t| t.contains("ne transporte pas DCOM")));
        h.demo = false;
        click(&ctx, &mut h, "Console");
        assert!(matches!(h.console(), Some(Screen::Rdp(_))) && h.web().is_none());
        // Sans fenêtre où se poser, le bureau ne se connecte pas.
        assert!(h.connecting());
        let shown = texts(&ctx, &mut h);
        assert!(shown.iter().any(|t| t == "Console SRV-AD01") && shown.iter().any(|t| t.contains("127.77.8.1")), "{shown:?}");
        h.hide_unseen(0, false);
        // Avertissement d'identité demandé derrière un VPN : la console en hérite.
        h.entry.rdp.auth_level = hublot_core::rdp_options::AuthLevel::Warn;
        let vm = h.consoles[0].0.clone();
        assert_eq!(h.console_entry(&vm).rdp.auth_level, hublot_core::rdp_options::AuthLevel::Warn);
    }

    #[test]
    fn hyperv_sans_mot_de_passe() {
        let ctx = themed();
        // Un utilisateur sans mot de passe : rien ne part avant la saisie.
        let mut h = HyperHost::new(&ctx, hyperv(), None);
        assert!(matches!(h.state, State::Login(_)));
        let shown = texts(&ctx, &mut h);
        assert!(shown.iter().any(|t| t.contains("ton compte Windows")), "{shown:?}");
        // Sans utilisateur, le compte Windows suffit. L'adresse vide échoue avant tout échange.
        let e = Entry { username: String::new(), domain: "HV01".into(), host: String::new(), ..hyperv() };
        let mut h = HyperHost::new(&ctx, e, None);
        assert!(matches!(h.state, State::Connecting));
        let Ok(ev) = h.rx.recv_timeout(Duration::from_secs(20)) else { panic!("le fil rend toujours sa réponse") };
        assert!(matches!(&ev, Event::Failed(Error::Other(m)) if m.contains("Adresse de l'hôte")));
        let (tx, rx) = channel();
        tx.send(ev).unwrap();
        h.rx = rx;
        h.poll(&mut Vec::new());
        assert!(h.ended());
    }

    #[test]
    fn hyperv_cree_les_fiches() {
        let ctx = themed();
        let inv = crate::demo::machines(WebKind::Proxmox);
        let mut h = HyperHost::demo(hyperv(), inv);
        h.open_create(&Database::default());
        let shown = texts(&ctx, &mut h);
        assert!(shown.iter().any(|t| t.contains("console par l'hôte")), "{shown:?}");
        let label = shown.iter().find(|t| t.contains("Créer 6")).unwrap().clone();
        let pos = draw(&ctx, &mut h, vec![]).into_iter().rfind(|(t, _)| *t == label).unwrap().1;
        let press =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut made = Vec::new();
        for ev in [egui::Event::PointerMoved(pos), press(true), press(false)] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
            let input = egui::RawInput { screen_rect: Some(screen), events: vec![ev], ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| made.extend(h.ui(ui, &Database::default(), None, false, false, PathBuf::new())));
            out.textures_delta.clear();
        }
        let list = made.into_iter().find_map(|a| if let HyperAction::Create(l) = a { Some(l) } else { None }).unwrap();
        let of = |name: &str| list.iter().find(|e| e.name == name).unwrap();
        assert_eq!((of("SRV-AD01").host.as_str(), of("SRV-AD01").port, of("SRV-AD01").rdp.vm_id.as_str()), ("10.20.0.11", 3389, ""));
        let console = of("test-migration");
        assert_eq!((console.host.as_str(), console.port, console.rdp.vm_id.as_str()), ("127.77.8.1", 2179, "qemu/120"));
        assert_eq!(console.username, "HV01\\admin");
        // Relue, la liste ne propose plus rien.
        let mut db = Database::default();
        list.into_iter().for_each(|e| db.upsert(e));
        h.open_create(&db);
        assert!(h.create.as_ref().unwrap().rows.is_empty());
    }

    #[test]
    fn action_finie_apres_un_changement_de_langue() {
        let entry = Entry { web_kind: WebKind::Proxmox, ..Entry::new("pve", Protocol::Web) };
        let machines = crate::demo::machines(WebKind::Proxmox);
        let vm = machines.vms[0].clone();
        let mut h = HyperHost::demo(entry, machines);
        let (tx, rx) = channel();
        h.rx = rx;
        h.busy.push((vm.id.clone(), Act::Power(PowerOp::Shutdown)));
        tx.send(Event::Done { vm, act: Act::Power(PowerOp::Shutdown), result: Ok(()) }).unwrap();
        hublot_core::lang::with(hublot_core::lang::Lang::En, || h.poll(&mut Vec::new()));
        assert!(h.busy.is_empty(), "la machine redevient disponible");
    }

    #[test]
    fn adresse_de_base() {
        let mut e = Entry::new("a", Protocol::Web);
        e.web_kind = WebKind::Proxmox;
        for (host, want) in [("pve.lan", "https://pve.lan:8006"), ("https://pve.lan:443/#v1", "https://pve.lan:443")] {
            e.host = host.into();
            assert_eq!(base(&e), want);
        }
    }
}
