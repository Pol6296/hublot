//! Performances d'un serveur, sur la page de sa fiche : lues dans un fil à part,
//! et seulement tant que la page est à l'écran.
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use hublot_core::hyper::Error;
use hublot_core::rdp_options::RdpType;
use hublot_core::shared::Effective;
use hublot_core::ssh::{Remote, Target};
use hublot_core::vitals::{share, Linux, Meter, Source, Vitals, Windows};
use hublot_core::{applog, CredentialMode, Entry, EntryStatus, Protocol};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::app::{HublotApp, Shut};
use crate::ssh_ui::human_size;
use crate::theme::{self, ic, Palette};

/// La page reste affichée ce temps avant toute connexion : parcourir l'arbre n'en ouvre aucune.
const SETTLE: Duration = Duration::from_secs(1);
/// Entre les deux premières lectures, puis entre les suivantes.
const FIRST: Duration = Duration::from_secs(1);
const EVERY: Duration = Duration::from_secs(3);
/// Ouverture et réponse par SSH.
const LIMIT: Duration = Duration::from_secs(20);
const TILE_H: f32 = 92.0;

/// Ce qu'il faut pour ouvrir la liaison.
enum Access {
    Windows { host: String, user: String, password: Zeroizing<String> },
    Ssh(Target),
}

impl Access {
    /// Comptes envoyés : utilisateur et mot de passe, rebonds compris.
    fn accounts(&self) -> Vec<(&str, &str)> {
        match self {
            Access::Windows { user, password, .. } => vec![(user, password)],
            Access::Ssh(t) => std::iter::successors(Some(t), |t| t.via.as_deref())
                .filter_map(|t| Some((t.user.as_str(), t.password.as_ref()?.as_str())))
                .collect(),
        }
    }

    fn open(self) -> Result<Box<dyn Source>, Error> {
        Ok(match self {
            Access::Windows { host, user, password } => {
                Box::new(Windows::new(Box::new(crate::wmi::connect_system(&host, &user, &password)?)))
            }
            Access::Ssh(t) => Box::new(Linux::new(Box::new(Remote::open(t, LIMIT)?))),
        })
    }
}

/// Lecture en cours ; la lâcher l'arrête.
struct Watch {
    /// Serveur et compte employés : changés, la lecture repart.
    key: u64,
    accounts: Vec<u64>,
    rx: Receiver<Result<Vitals, Error>>,
    details: Arc<AtomicBool>,
    data: Option<Vitals>,
    _shown: Arc<()>,
}

struct Failure {
    key: u64,
    text: String,
    /// Serveur injoignable : nouvel essai au prochain passage sur la fiche.
    passing: bool,
}

#[derive(Default)]
pub struct VitalsState {
    /// Par fiche : deux pages peuvent être affichées côte à côte.
    watches: HashMap<Uuid, Watch>,
    /// Pages dessinées depuis le dernier passage.
    drawn: HashSet<Uuid>,
    details: bool,
    failed: HashMap<Uuid, Failure>,
    /// Comptes refusés par un serveur : plus jamais envoyés sans un clic.
    refused: HashSet<u64>,
    /// Fiches dont la lecture a été demandée par un clic.
    asked: HashSet<Uuid>,
    hasher: std::hash::RandomState,
}

impl VitalsState {
    /// Détails ouverts, pour la démo.
    pub fn show_details(&mut self) {
        self.details = true;
    }

    /// La première lecture n'est pas encore arrivée.
    #[cfg(test)]
    pub fn waiting(&self, id: Uuid) -> bool {
        self.watches.get(&id).is_some_and(|w| w.data.is_none())
    }

    /// À chaque image : reçoit les lectures, et arrête celle d'une page qui n'est plus affichée.
    pub fn poll(&mut self) {
        let drawn = std::mem::take(&mut self.drawn);
        self.watches.retain(|id, _| drawn.contains(id));
        self.asked.retain(|id| drawn.contains(id));
        self.failed.retain(|id, f| !f.passing || drawn.contains(id));
        let Self { watches, failed, refused, .. } = self;
        watches.retain(|id, w| {
            while let Ok(r) = w.rx.try_recv() {
                let e = match r {
                    Ok(v) => {
                        w.data = Some(v);
                        continue;
                    }
                    Err(e) => e,
                };
                if matches!(e, Error::Login(_)) {
                    refused.extend(&w.accounts);
                }
                let passing = matches!(e, Error::Timeout | Error::Unreachable(_));
                failed.insert(*id, Failure { key: w.key, text: e.to_string(), passing });
                return false;
            }
            true
        });
    }

    fn start(&mut self, ctx: &egui::Context, id: Uuid, key: u64, accounts: Vec<u64>, open: impl FnOnce() -> Opened + Send + 'static) {
        let (tx, rx) = channel();
        let (shown, details) = (Arc::new(()), Arc::new(AtomicBool::new(self.details)));
        let (page, more, ctx) = (Arc::downgrade(&shown), details.clone(), ctx.clone());
        std::thread::spawn(move || follow(open, &page, &more, &tx, &|| ctx.request_repaint()));
        self.watches.insert(id, Watch { key, accounts, rx, details, data: None, _shown: shown });
    }
}

type Opened = Result<Box<dyn Source>, Error>;

/// Attend, et rend `false` si la page n'est plus affichée. Un changement des détails écourte l'attente.
fn pause(page: &Weak<()>, more: &AtomicBool, time: Duration) -> bool {
    let (until, before) = (Instant::now() + time, more.load(Ordering::Relaxed));
    while page.strong_count() > 0 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || more.load(Ordering::Relaxed) != before {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(100)));
    }
    false
}

fn follow(open: impl FnOnce() -> Opened, page: &Weak<()>, more: &AtomicBool, tx: &Sender<Result<Vitals, Error>>, wake: &dyn Fn()) {
    let fail = |e| {
        let _ = tx.send(Err(e));
        wake();
    };
    if !pause(page, more, SETTLE) {
        return;
    }
    let mut source = match open() {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let (mut meter, mut listed) = (Meter::default(), None);
    while page.strong_count() > 0 {
        let details = more.load(Ordering::Relaxed);
        // La liste des programmes demande deux lectures, comme la toute première fois.
        let wait = if listed.replace(details) == Some(details) { EVERY } else { FIRST };
        match source.read(details) {
            Ok(s) => {
                if let Some(v) = meter.add(s) {
                    if tx.send(Ok(v)).is_err() {
                        return;
                    }
                    wake();
                }
            }
            Err(e) => return fail(e),
        }
        if !pause(page, more, wait) {
            return;
        }
    }
}

/// Fiche dont le serveur a des performances à lire.
fn concerned(e: &Entry) -> bool {
    let kind = match e.protocol {
        // La console d'une machine Hyper-V s'adresse à l'hôte, pas à la machine.
        Protocol::Rdp => e.rdp.rdp_type != RdpType::HyperV,
        Protocol::Ssh | Protocol::PowerShell => true,
        _ => false,
    };
    kind && !e.host.trim().is_empty() && e.status != EntryStatus::Locked
}

impl HublotApp {
    /// Compte de la fiche, sans rien demander ni rien ouvrir à la place de l'utilisateur.
    fn vitals_access(&self, eff: &Effective) -> Result<Access, Shut> {
        let why = |t: &str| Err(Shut::Why(t.into()));
        let e = &eff.entry;
        if !hublot_core::external::safe_target(e) {
            return why(tr!("L'hôte ou l'utilisateur de la fiche contient des caractères interdits."));
        }
        let ssh = e.protocol == Protocol::Ssh;
        if !ssh && e.jump().is_some() {
            return why(tr!("Les performances d'un serveur Windows ne se lisent pas à travers un rebond SSH."));
        }
        if e.uses_gateway() {
            return why(tr!("Les performances ne se lisent pas à travers une passerelle Bureau à distance."));
        }
        if !self.vpn_in_use(&e.folder) {
            return why(tr!("Ce serveur est derrière un VPN : ses performances s'affichent quand une session l'utilise."));
        }
        if e.credentials == CredentialMode::AskEachTime {
            return why(tr!("Le mot de passe de cette fiche n'est pas enregistré : ses performances ne se lisent pas."));
        }
        let (e, password) = self.quiet_account(eff)?;
        if ssh {
            return Ok(Access::Ssh(Target::new(&e.host, e.port, &e.username, password).through(self.hops(&e)?)));
        }
        let user = e.full_username();
        match password.filter(|p| !p.is_empty() && !e.username.is_empty()) {
            Some(password) => Ok(Access::Windows { host: e.host.clone(), user, password }),
            None => why(tr!("Enregistre un utilisateur et un mot de passe dans la fiche pour lire ses performances.")),
        }
    }

    pub fn vitals_ui(&mut self, ui: &mut egui::Ui, p: &Palette, eff: &Effective) {
        let e = &eff.entry;
        if !concerned(e) {
            return;
        }
        self.vitals.drawn.insert(e.id);
        let demo = self.demo.then(|| crate::demo::vitals(e));
        let access = if demo.is_some() { Err(Shut::Why(String::new())) } else { self.vitals_access(eff) };
        let v = &mut self.vitals;
        let (mut retry, mut unlock) = (false, None);
        let mut note = String::new();
        match access {
            Err(shut) => {
                v.watches.remove(&e.id);
                match shut {
                    Shut::Why(t) => note = t,
                    Shut::Vault => unlock = Some(false),
                    Shut::Bitwarden => unlock = Some(true),
                }
            }
            Ok(access) => {
                let accounts: Vec<u64> = access.accounts().iter().map(|a| v.hasher.hash_one(a)).collect();
                let key = v.hasher.hash_one((&e.host, e.port, &accounts));
                if v.watches.get(&e.id).is_some_and(|w| w.key != key) {
                    v.watches.remove(&e.id);
                }
                if v.failed.get(&e.id).is_some_and(|f| f.key != key) {
                    v.failed.remove(&e.id);
                }
                let wanted = self.db.settings.server_vitals || v.asked.contains(&e.id);
                if let Some(f) = v.failed.get(&e.id) {
                    note = f.text.clone();
                    retry = true;
                } else if accounts.iter().any(|a| v.refused.contains(a)) {
                    note = tr!("Un serveur a refusé ce compte : il n'est plus envoyé tout seul, pour ne pas le verrouiller.").into();
                    retry = true;
                } else if !wanted {
                    retry = true;
                } else if !v.watches.contains_key(&e.id) {
                    applog::info(&format!("{} ({}) : lecture des performances", e.name, e.host));
                    v.start(ui.ctx(), e.id, key, accounts.clone(), move || access.open());
                }
                if retry {
                    let label = if note.is_empty() { tr!("Lire les performances") } else { tr!("Réessayer") };
                    if message(ui, p, &note, Some((ic::REFRESH, label))) {
                        v.failed.remove(&e.id);
                        v.refused.retain(|a| !accounts.contains(a));
                        v.asked.insert(e.id);
                    }
                    return;
                }
            }
        }
        if let Some(bitwarden) = unlock {
            let (text, label) = match bitwarden {
                true => (tr!("Ouvre Bitwarden pour voir les performances de ce serveur."), tr!("Ouvrir Bitwarden")),
                false => (tr!("Ouvre le coffre pour voir les performances de ce serveur."), tr!("Ouvrir le coffre")),
            };
            if message(ui, p, text, Some((ic::UNLOCK, label))) {
                match bitwarden {
                    true => self.ask_bitwarden(crate::bw_ui::BwPending::Nothing),
                    false => self.ask_vault(),
                }
            }
            return;
        }
        if !note.is_empty() {
            message(ui, p, &note, None);
            return;
        }
        let v = &mut self.vitals;
        let data = demo.as_ref().or_else(|| v.watches.get(&e.id)?.data.as_ref());
        frame(ui, p, |ui| {
            tiles(ui, p, data);
            ui.add_space(theme::SPACE_M);
            let text = data.map_or_else(|| tr!("Lecture en cours…").into(), summary);
            ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
            let arrow = if v.details { ic::CHEVRON_DOWN } else { ic::CHEVRON_RIGHT };
            if ui.add(egui::Button::new((theme::icon(arrow, 11.0), tr!("Détails techniques"))).frame_when_inactive(false)).clicked() {
                v.details = !v.details;
            }
            if let (true, Some(d)) = (v.details, data) {
                details(ui, p, d);
            }
        });
        if let Some(w) = v.watches.get(&e.id) {
            w.details.store(v.details, Ordering::Relaxed);
        }
    }
}

fn frame<R>(ui: &mut egui::Ui, p: &Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let out = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(720.0));
            ui.label(RichText::new(tr!("Performances")).strong());
            ui.add_space(theme::SPACE_M);
            add(ui)
        });
    ui.add_space(theme::SPACE_L);
    out.inner
}

/// Une explication, et le bouton qui permet d'avancer.
fn message(ui: &mut egui::Ui, p: &Palette, text: &str, button: Option<(&str, &str)>) -> bool {
    frame(ui, p, |ui| {
        if !text.is_empty() {
            ui.add(egui::Label::new(RichText::new(theme::sentence(text)).color(p.muted)).wrap());
            ui.add_space(theme::SPACE_S);
        }
        button.is_some_and(|(icon, label)| theme::icon_button(ui, icon, label).clicked())
    })
}

fn percent(part: f32) -> String {
    format!("{:.0} %", part * 100.0)
}

fn speed(n: f64) -> String {
    tr!("{}/s", human_size(n as u64))
}

/// Gauge et couleur d'alerte ; le chiffre à côté dit la même chose.
fn level(p: &Palette, part: f32, warn: f32, danger: f32) -> Color32 {
    match part {
        x if x >= danger => p.danger,
        x if x >= warn => p.warn,
        _ => p.accent,
    }
}

fn bar(ui: &mut egui::Ui, p: &Palette, width: f32, part: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, p.border);
    let full = egui::Rect::from_min_size(rect.min, egui::vec2(width * part.clamp(0.0, 1.0), 4.0));
    ui.painter().rect_filled(full, 2.0, color);
}

struct Tile<'a> {
    icon: &'a str,
    label: &'a str,
    value: String,
    /// Part occupée et couleur de la jauge.
    gauge: Option<(f32, Color32)>,
    below: String,
}

fn tiles(ui: &mut egui::Ui, p: &Palette, v: Option<&Vitals>) {
    let wait = || "…".to_string();
    let used = |(used, total): (u64, u64)| tr!("{used} sur {total}", used = human_size(used), total = human_size(total));
    let fullest = v.and_then(|v| v.volumes.first());
    let flow = v.and_then(|v| v.flows.first());
    let memory = v.map(|v| share(v.memory.0, v.memory.1));
    let tiles = [
        Tile {
            icon: ic::CPU,
            label: tr!("Processeur"),
            value: v.map_or_else(wait, |v| percent(v.cpu)),
            gauge: v.map(|v| (v.cpu, level(p, v.cpu, 0.8, 0.95))),
            below: v.map(|v| trn!("{n} cœur(s)", n = v.machine.cores)).unwrap_or_default(),
        },
        Tile {
            icon: ic::RAM,
            label: tr!("Mémoire"),
            value: memory.map_or_else(wait, percent),
            gauge: memory.map(|m| (m, level(p, m, 0.85, 0.95))),
            below: v.map(|v| used(v.memory)).unwrap_or_default(),
        },
        Tile {
            icon: ic::DISK,
            label: tr!("Disque"),
            value: match (v, fullest) {
                (None, _) => wait(),
                (_, None) => "—".into(),
                (_, Some(d)) => percent(d.share()),
            },
            gauge: fullest.map(|d| (d.share(), level(p, d.share(), 0.85, 0.95))),
            below: fullest
                .map(|d| tr!("{name} : {free} libres", name = d.name.trim_end_matches(':'), free = human_size(d.total - d.used)))
                .unwrap_or_default(),
        },
        Tile {
            icon: ic::NETWORK,
            label: tr!("Réseau"),
            value: match (v, flow) {
                (None, _) => wait(),
                (_, None) => "—".into(),
                (_, Some(f)) => format!("↓ {}", speed(f.received)),
            },
            gauge: None,
            below: flow.map(|f| format!("↑ {}", speed(f.sent))).unwrap_or_default(),
        },
    ];
    let gap = theme::SPACE_L;
    let columns = if ui.available_width() >= 560.0 { 4 } else { 2 };
    let width = ((ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32).floor();
    for (n, line) in tiles.chunks(columns).enumerate() {
        if n > 0 {
            ui.add_space(theme::SPACE_M);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for t in line {
                let layout = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(egui::vec2(width, TILE_H), layout, |ui| {
                    ui.set_min_size(egui::vec2(width, TILE_H));
                    ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_M, theme::SPACE_S);
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(t.icon, 13.0).color(p.muted));
                        ui.add(egui::Label::new(RichText::new(t.label).color(p.muted)).truncate());
                    });
                    ui.add(egui::Label::new(RichText::new(&t.value).size(20.0).family(theme::semibold())).truncate());
                    if let Some((part, color)) = t.gauge {
                        bar(ui, p, width, part, color);
                    }
                    ui.add(egui::Label::new(RichText::new(&t.below).color(p.muted).size(12.0)).truncate());
                });
            }
        });
    }
}

fn uptime(seconds: u64) -> String {
    match seconds {
        s if s < 3600 => tr!("allumé depuis {} min", s / 60),
        s if s < 2 * 86_400 => tr!("allumé depuis {} h", s / 3600),
        s => trn!("allumé depuis {} jours", s / 86_400),
    }
}

fn summary(v: &Vitals) -> String {
    format!("{}, {}", v.machine.system, uptime(v.machine.uptime))
}

fn details(ui: &mut egui::Ui, p: &Palette, v: &Vitals) {
    let title = |ui: &mut egui::Ui, text: &str| {
        ui.add_space(theme::SPACE_ML);
        ui.label(RichText::new(text).strong());
        ui.add_space(theme::SPACE_S);
    };
    let grid = |ui: &mut egui::Ui, id: &str, rows: Vec<Vec<String>>| {
        let columns = rows.first().map_or(1, Vec::len);
        // La première colonne cède la place : les chiffres restent lisibles.
        let first = (ui.available_width() - 130.0 * (columns as f32 - 1.0)).clamp(110.0, 320.0);
        egui::Grid::new(id).num_columns(columns).spacing([theme::SPACE_L, theme::SPACE_S]).show(ui, |ui| {
            for row in rows {
                for (i, cell) in row.into_iter().enumerate() {
                    if i == 0 {
                        ui.scope(|ui| {
                            ui.set_max_width(first);
                            ui.add(egui::Label::new(RichText::new(cell).color(p.muted)).truncate());
                        });
                    } else {
                        ui.add(egui::Label::new(cell).wrap());
                    }
                }
                ui.end_row();
            }
        });
    };
    let m = &v.machine;
    let pair = |used: u64, total: u64| format!("{} / {}", human_size(used), human_size(total));
    let mut system =
        vec![vec![tr!("Version du système").to_string(), m.build.clone()], vec![tr!("Processeur").into(), m.processor.clone()]];
    if v.swap.1 > 0 {
        system.push(vec![tr!("Mémoire d'échange").into(), pair(v.swap.0, v.swap.1)]);
    }
    if let Some((read, write)) = v.disk {
        system.push(vec![
            tr!("Activité des disques").into(),
            tr!("lecture {read}, écriture {write}", read = speed(read), write = speed(write)),
        ]);
    }
    title(ui, tr!("Système"));
    grid(ui, "perf-systeme", system);

    title(ui, tr!("Disques"));
    let name = |d: &hublot_core::vitals::Volume| match d.label.as_str() {
        "" => d.name.clone(),
        l => format!("{} ({l})", d.name),
    };
    grid(ui, "perf-disques", v.volumes.iter().map(|d| vec![name(d), percent(d.share()), pair(d.used, d.total)]).collect());

    // Un serveur a souvent dix cartes virtuelles muettes : celles qui servent, ou la première.
    let busy = v.flows.iter().filter(|f| f.received + f.sent > 0.0).count().max(1);
    title(ui, tr!("Cartes réseau actives"));
    let cards = v.flows.iter().take(busy);
    grid(
        ui,
        "perf-cartes",
        cards.map(|f| vec![f.name.clone(), format!("↓ {}", speed(f.received)), format!("↑ {}", speed(f.sent))]).collect(),
    );

    title(ui, tr!("Programmes les plus actifs"));
    if v.processes.is_empty() {
        ui.label(RichText::new(tr!("Lecture en cours…")).color(p.muted));
    }
    grid(
        ui,
        "perf-programmes",
        v.processes
            .iter()
            .map(|x| vec![x.name.clone(), hublot_core::lang::decimal(format!("{:.1} %", x.cpu * 100.0)), human_size(x.memory)])
            .collect(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::vitals::Sample;
    use std::sync::Mutex;

    struct Fake(Arc<Mutex<Vec<bool>>>, Result<(), Error>);

    impl Source for Fake {
        fn read(&mut self, details: bool) -> Result<Sample, Error> {
            self.0.lock().unwrap().push(details);
            self.1.clone().map(|()| Sample::default())
        }
    }

    fn until(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(20), "délai dépassé : {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// La page partie, plus rien n'est lu ; et une page à peine aperçue n'ouvre aucune liaison.
    #[test]
    fn lu_seulement_tant_que_la_page_est_affichee() {
        let ctx = egui::Context::default();
        let (reads, opened) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicBool::new(false)));
        let mut v = VitalsState::default();
        let flag = opened.clone();
        v.start(&ctx, Uuid::nil(), 1, vec![], move || {
            flag.store(true, Ordering::SeqCst);
            Err(Error::Timeout)
        });
        let page = Arc::downgrade(&v.watches[&Uuid::nil()]._shown);
        v.poll();
        assert!(v.watches.is_empty() && page.strong_count() == 0, "page jamais dessinée");

        let log = reads.clone();
        v.start(&ctx, Uuid::nil(), 1, vec![], move || Ok(Box::new(Fake(log, Ok(())))));
        until("première lecture", || !reads.lock().unwrap().is_empty());
        assert!(!opened.load(Ordering::SeqCst), "la première page n'a rien ouvert");
        v.drawn.insert(Uuid::nil());
        v.poll();
        assert!(!v.watches.is_empty());
        // Ouvrir les détails écourte l'attente.
        v.watches[&Uuid::nil()].details.store(true, Ordering::Relaxed);
        until("lecture détaillée", || reads.lock().unwrap().last() == Some(&true));
        v.poll();
        until("arrêt", || Arc::strong_count(&reads) == 1);
    }

    /// Un compte refusé n'est plus envoyé tout seul, ni pour cette fiche ni pour une autre.
    #[test]
    fn compte_refuse_jamais_renvoye() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::drawn_app(dir.path());
        app.demo = false;
        let mut vault = hublot_core::vault::Vault::create(&dir.path().join("vault.bin"), "maitre-fictif").unwrap();
        let mut ids = vec![];
        for name in ["SRV-A", "SRV-B"] {
            let mut e = Entry::new(name, Protocol::Rdp);
            (e.host, e.username) = ("hote.invalid".into(), "compte".into());
            vault.set(e.id, "secret-fictif").unwrap();
            ids.push(e.id);
            app.db.upsert(e);
        }
        app.vault = Some(vault);
        let show = |app: &mut HublotApp, id| {
            app.tabs = vec![crate::app::Tab::Entry(id)];
            app.active = 0;
            let out = crate::app::tests::step(app, vec![]);
            format!(
                "{:?}",
                out.shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            )
        };
        show(&mut app, ids[0]);
        assert!(app.vitals.waiting(ids[0]));
        // Le serveur répond « refusé ».
        let (tx, rx) = channel();
        app.vitals.watches.get_mut(&ids[0]).unwrap().rx = rx;
        tx.send(Err(Error::Login(String::new()))).unwrap();
        app.vitals.poll();
        assert!(show(&mut app, ids[0]).contains("refusé") && app.vitals.watches.is_empty());
        app.vitals.poll();
        let text = show(&mut app, ids[1]);
        assert!(app.vitals.watches.is_empty() && text.contains("n'est plus envoyé tout seul"), "{text}");
        // Un nouveau mot de passe redonne sa chance à la fiche.
        app.vault.as_mut().unwrap().set(ids[1], "autre-secret").unwrap();
        show(&mut app, ids[1]);
        assert!(app.vitals.waiting(ids[1]));
        // Coffre verrouillé : la lecture s'arrête aussitôt.
        app.lock();
        assert!(show(&mut app, ids[1]).contains("Ouvre le coffre") && app.vitals.watches.is_empty());
    }

    /// Deux fiches côte à côte : chacune garde sa lecture d'une image à l'autre.
    #[test]
    fn deux_pages_affichees_ensemble() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::drawn_app(dir.path());
        app.demo = false;
        let mut vault = hublot_core::vault::Vault::create(&dir.path().join("vault.bin"), "maitre-fictif").unwrap();
        let pages: Vec<Effective> = ["SRV-A", "SRV-B"]
            .into_iter()
            .map(|name| {
                let mut e = Entry::new(name, Protocol::Rdp);
                (e.host, e.username) = ("hote.invalid".into(), "compte".into());
                vault.set(e.id, "secret-fictif").unwrap();
                app.db.upsert(e.clone());
                app.effective(&e)
            })
            .collect();
        app.vault = Some(vault);
        let ctx = egui::Context::default();
        let p = theme::palette(&ctx);
        let frame = |app: &mut HublotApp, shown: &[Effective]| {
            ctx.run_ui(Default::default(), |ui| shown.iter().for_each(|e| app.vitals_ui(ui, &p, e))).textures_delta.clear();
            app.vitals.poll();
            pages.iter().map(|e| app.vitals.watches.get(&e.entry.id).map(|w| Arc::as_ptr(&w.details))).collect::<Vec<_>>()
        };
        let first = frame(&mut app, &pages);
        assert!(first.iter().all(Option::is_some));
        assert_eq!(frame(&mut app, &pages), first, "aucune lecture relancée");
        assert_eq!(frame(&mut app, &pages[..1]), [first[0], None], "l'autre page fermée, la sienne s'arrête seule");
    }

    #[test]
    fn fiches_concernees() {
        let entry = |p| Entry { host: "192.0.2.1".into(), ..Entry::new("x", p) };
        assert!([Protocol::Rdp, Protocol::Ssh, Protocol::PowerShell].into_iter().all(|p| concerned(&entry(p))));
        assert!(![Protocol::Web, Protocol::Vnc, Protocol::Telnet, Protocol::Serial].into_iter().any(|p| concerned(&entry(p))));
        let mut console = entry(Protocol::Rdp);
        console.rdp.rdp_type = RdpType::HyperV;
        assert!(!concerned(&console) && !concerned(&Entry::new("sans hôte", Protocol::Rdp)));
        assert!(!concerned(&Entry { status: EntryStatus::Locked, ..entry(Protocol::Ssh) }));
    }

    #[test]
    fn durees_et_parts() {
        assert_eq!([59 * 60, 47 * 3600, 2 * 86_400].map(uptime), ["allumé depuis 59 min", "allumé depuis 47 h", "allumé depuis 2 jours"]);
        assert_eq!((percent(0.995), speed(1536.0).as_str()), ("100 %".into(), "1,5 Kio/s"));
    }
}
