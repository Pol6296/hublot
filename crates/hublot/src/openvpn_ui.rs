//! Fiches OpenVPN : ordres donnés à OpenVPN GUI, et état lu dans son journal.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, RichText};
use hublot_core::openvpn::{self, Order, Profile, Setup, State};
use hublot_core::{applog, Entry, Protocol};
use uuid::Uuid;

use crate::app::HublotApp;
use crate::live_ui::Health;
use crate::theme::{self, ic, Palette};

/// Relecture des journaux, plus rapprochée pendant une connexion.
const REFRESH: Duration = Duration::from_secs(3);
const REFRESH_FAST: Duration = Duration::from_millis(500);
/// Sans refus dans ce délai, OpenVPN GUI vient de s'ouvrir et reste en marche. Aussi long
/// que l'attente du journal : un PC chargé peut répondre tard.
const SETTLE: Duration = Duration::from_secs(20);

/// Fiche, profil, ordre donné et réponse d'OpenVPN GUI.
type Answer = (String, String, Order, Result<(), String>);
type Finder = Arc<dyn Fn() -> Setup + Send + Sync>;

/// Ce qui vient d'être lu sur ce PC.
#[derive(Default)]
struct Reading {
    setup: Setup,
    profiles: Vec<Profile>,
    /// Par nom de profil, en minuscules.
    states: HashMap<String, State>,
}

pub struct OpenVpnState {
    finder: Finder,
    read: Option<Reading>,
    reading: Option<Receiver<Reading>>,
    last: Option<Instant>,
    /// Derniers ordres donnés d'ici, par profil.
    asked: HashMap<String, (Order, SystemTime)>,
    /// Ordres refusés par OpenVPN GUI, ou impossibles à donner.
    refused: HashMap<String, String>,
    answers: (Sender<Answer>, Receiver<Answer>),
    /// Une page a besoin des profils, même sans fiche OpenVPN.
    wanted: bool,
}

fn key(profile: &str) -> String {
    profile.trim().to_lowercase()
}

impl Default for OpenVpnState {
    fn default() -> Self {
        Self {
            finder: Arc::new(find),
            read: None,
            reading: None,
            last: None,
            asked: HashMap::new(),
            refused: HashMap::new(),
            answers: channel(),
            wanted: false,
        }
    }
}

impl OpenVpnState {
    /// État d'une fiche OpenVPN ; inconnu tant que rien n'a été lu.
    pub fn state(&self, e: &Entry) -> State {
        let k = key(&e.host);
        if let Some(why) = self.refused.get(&k) {
            return State::Failed(why.clone());
        }
        let read = self.read.as_ref().and_then(|r| r.states.get(&k).cloned());
        match (read, self.asked.get(&k)) {
            // L'ordre vient de partir : le journal n'a pas encore été relu.
            (Some(State::Disconnected | State::Failed(_)) | None, Some((Order::Connect, at))) if just(at) => State::Connecting,
            (Some(State::Connected), Some((Order::Disconnect, at))) if just(at) => State::Disconnecting,
            (Some(s), _) => s,
            (None, _) => State::Unknown(tr!("lecture en cours").into()),
        }
    }

    /// Ligne d'infobulle d'une fiche OpenVPN.
    pub fn note(&self, e: &Entry) -> Option<String> {
        (e.protocol == Protocol::OpenVpn).then(|| tr!("VPN : {}", self.state(e).label().to_lowercase()))
    }

    /// Pastille de l'arbre : rien quand le VPN est fermé.
    pub fn health(&self, e: &Entry) -> Option<Health> {
        match self.state(e) {
            State::Connected => Some(Health::Up),
            State::Failed(_) => Some(Health::Down),
            State::Connecting | State::Disconnecting => Some(Health::Unknown),
            State::Disconnected | State::Unknown(_) => None,
        }
    }

    pub fn want(&mut self) {
        self.wanted = true;
    }

    /// Une session peut-elle partir, ou ce VPN s'établit-il encore ?
    pub fn connecting(&self, e: &Entry) -> bool {
        e.protocol == Protocol::OpenVpn && self.state(e) == State::Connecting
    }
}

fn just(at: &SystemTime) -> bool {
    at.elapsed().unwrap_or_default() < REFRESH
}

impl HublotApp {
    pub fn poll_openvpn(&mut self, ctx: &egui::Context) {
        while let Ok((name, profile, order, result)) = self.openvpn.answers.1.try_recv() {
            if let Err(why) = result {
                applog::error(&format!("{name} : ordre OpenVPN refusé, {why}"));
                self.toasts.error(tr!("{name} : {why}", name = name, why = why));
                // Un ordre plus récent a pu partir entre-temps : lui seul compte.
                let k = key(&profile);
                if self.openvpn.asked.get(&k).is_some_and(|(o, _)| *o == order) {
                    self.openvpn.asked.remove(&k);
                    if order == Order::Connect {
                        self.openvpn.refused.insert(k, why);
                    }
                }
            }
            self.openvpn.last = None;
        }
        if let Some(r) = self.openvpn.reading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.openvpn.reading = None;
            let done = |k: &str| r.states.get(k) == Some(&State::Disconnected);
            self.openvpn.asked.retain(|k, (order, _)| *order == Order::Connect || !done(k));
            // Ouvert depuis OpenVPN GUI entre-temps : le refus passé ne compte plus.
            self.openvpn.refused.retain(|k, _| r.states.get(k) != Some(&State::Connected));
            self.openvpn.read = Some(r);
        }
        let wanted = std::mem::take(&mut self.openvpn.wanted);
        let names: Vec<String> = self.db.entries.iter().filter(|e| e.protocol == Protocol::OpenVpn).map(|e| key(&e.host)).collect();
        if names.is_empty() && !wanted {
            return;
        }
        if self.demo {
            self.openvpn.read.get_or_insert_with(|| demo(&names));
            return;
        }
        if ctx.input(|i| i.viewport().minimized) == Some(true) || self.openvpn.reading.is_some() {
            return;
        }
        let moving = self.openvpn.read.as_ref().is_some_and(|r| r.states.values().any(|s| !s.settled()))
            || self.openvpn.asked.values().any(|(_, at)| just(at));
        let period = if moving { REFRESH_FAST } else { REFRESH };
        let age = self.openvpn.last.map_or(period, |t| t.elapsed());
        if age < period {
            ctx.request_repaint_after(period - age);
            return;
        }
        self.openvpn.last = Some(Instant::now());
        let (tx, rx) = channel();
        self.openvpn.reading = Some(rx);
        let (finder, asked, ctx) = (self.openvpn.finder.clone(), self.openvpn.asked.clone(), ctx.clone());
        std::thread::spawn(move || {
            let setup = finder();
            let profiles = setup.profiles();
            let states = names
                .into_iter()
                .map(|n| {
                    let known = profiles.iter().find(|p| key(&p.name) == n);
                    let state = match known {
                        Some(p) => setup.state(&p.name, asked.get(&n).copied(), SystemTime::now()),
                        None => State::Unknown(tr!("ce profil n'est pas dans les dossiers d'OpenVPN GUI").into()),
                    };
                    (n, state)
                })
                .collect();
            let _ = tx.send(Reading { setup, profiles, states });
            ctx.request_repaint();
        });
    }

    /// Demande à OpenVPN GUI d'ouvrir ou de couper le profil de cette fiche, et lui seul.
    pub fn openvpn_order(&mut self, id: Uuid, order: Order) {
        let Some(e) = self.db.get(id).cloned() else { return };
        let k = key(&e.host);
        if k.is_empty() {
            self.toasts.error(tr!("{} : choisis d'abord un profil OpenVPN dans la fiche", e.name));
            return;
        }
        // La page de la fiche montre la suite.
        self.show_entry(id);
        match (order, self.openvpn.state(&e)) {
            (Order::Connect, State::Connected) => return self.toasts.info(tr!("{} est déjà connecté", e.name)),
            (Order::Connect, State::Connecting) => return self.toasts.info(tr!("{} : connexion déjà en cours", e.name)),
            (Order::Disconnect, State::Disconnecting) => return,
            _ => {}
        }
        self.openvpn.refused.remove(&k);
        self.openvpn.asked.insert(k, (order, SystemTime::now()));
        self.openvpn.last = None;
        if order == Order::Connect {
            self.db.touch(id);
            self.save();
        }
        let (finder, chosen) = (self.openvpn.finder.clone(), self.db.settings.openvpn_gui.clone());
        let (tx, ctx) = (self.openvpn.answers.0.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let result = give(&finder(), &chosen, &e.host, order);
            let _ = tx.send((e.name, e.host, order, result));
            ctx.request_repaint();
        });
    }

    /// Page d'une fiche OpenVPN : état, boutons et détails.
    pub fn openvpn_card(&mut self, ui: &mut egui::Ui, p: &Palette, e: &Entry) {
        let state = self.openvpn.state(e);
        let (glyph, color) = match &state {
            State::Connected => (ic::CHECK, p.ok),
            State::Failed(_) => (ic::CLOSE, p.danger),
            State::Unknown(_) => (ic::INFO, p.warn),
            State::Disconnected => (ic::INFO, p.muted),
            State::Connecting | State::Disconnecting => (ic::REFRESH, p.accent),
        };
        ui.horizontal(|ui| {
            if state.settled() {
                ui.label(theme::icon(glyph, 14.0).color(color));
            } else {
                ui.add(egui::Spinner::new().size(14.0));
            }
            ui.label(RichText::new(state.label()).strong().color(color));
        });
        if let Some(why) = state.why() {
            ui.add(egui::Label::new(theme::sentence(why)).wrap());
        }
        ui.add_space(theme::SPACE_L);
        let mut order = None;
        ui.horizontal_wrapped(|ui| {
            let open = matches!(state, State::Disconnected | State::Failed(_) | State::Unknown(_));
            if open && theme::primary_button(ui, ic::PLAY, tr!("Se connecter")).on_hover_text(tr!("Entrée")).clicked() {
                order = Some(Order::Connect);
            }
            let close = matches!(state, State::Connected | State::Connecting | State::Unknown(_));
            let tip = tr!("Coupe ce profil seulement : les autres VPN restent ouverts");
            if close && theme::icon_button(ui, ic::CLOSE, tr!("Se déconnecter")).on_hover_text(tip).clicked() {
                order = Some(Order::Disconnect);
            }
            if theme::icon_button(ui, ic::EDIT, tr!("Modifier")).on_hover_text("Ctrl+E").clicked() {
                self.edit(e.id);
            }
            if theme::icon_button(ui, ic::HELP, tr!("Diagnostiquer"))
                .on_hover_text(tr!("Client, profil et état : trouver ce qui bloque"))
                .clicked()
            {
                self.diagnose(e.id);
            }
        });
        ui.add_space(theme::SPACE_M);
        let help = tr!(
            "OpenVPN GUI ouvre la connexion et demande lui-même l'identifiant : Hublot ne le connaît pas. L'état vient de son journal."
        );
        ui.add(egui::Label::new(RichText::new(help).color(p.muted)).wrap());
        match (order, self.demo) {
            (Some(_), true) => self.toasts.info(tr!("Démo : aucun VPN n'est ouvert")),
            (Some(o), false) => self.openvpn_order(e.id, o),
            _ => {}
        }
    }

    /// Fichier du profil, pour les détails de la fiche.
    pub fn openvpn_file(&self, e: &Entry) -> String {
        let read = self.openvpn.read.as_ref();
        let found = read.and_then(|r| r.profiles.iter().find(|p| key(&p.name) == key(&e.host)));
        found.map(|p| p.path.display().to_string()).unwrap_or_default()
    }

    pub fn openvpn_diagnosis(&self, e: &Entry) -> impl FnOnce(&mut dyn FnMut(hublot_core::diag::Step) -> bool) + Send + 'static {
        let (finder, chosen, name) = (self.openvpn.finder.clone(), self.db.settings.openvpn_gui.clone(), e.host.clone());
        let asked = self.openvpn.asked.get(&key(&e.host)).copied();
        move |tell| openvpn::diagnose(&finder(), &chosen, &name, asked, tell)
    }

    /// Client utilisé, dans les réglages.
    pub fn openvpn_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        self.openvpn.want();
        let mut changed = false;
        let path = &mut self.db.settings.openvpn_gui;
        ui.horizontal(|ui| {
            ui.label("OpenVPN GUI");
            let width = (ui.available_width() - 120.0).clamp(140.0, 420.0);
            changed |= ui.add(egui::TextEdit::singleline(path).hint_text(tr!("Trouvé automatiquement")).desired_width(width)).changed();
            if ui.button(tr!("Parcourir…")).clicked() {
                let pick = rfd::FileDialog::new().set_title("openvpn-gui.exe").add_filter(tr!("Programme"), &["exe"]).pick_file();
                if let Some(f) = pick {
                    *path = f.display().to_string();
                    changed = true;
                }
            }
        });
        let Some(r) = &self.openvpn.read else { return changed };
        let (text, color) = match r.setup.client(path) {
            Ok(exe) => (tr!("Utilisé : {} · {}", exe.display(), trn!("{} profil(s)", r.profiles.len())), p.muted),
            Err(why) => (why, p.warn),
        };
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
        if path.trim().is_empty() && r.setup.clients.len() > 1 {
            for c in &r.setup.clients {
                if ui.radio(false, c.display().to_string()).clicked() {
                    *path = c.display().to_string();
                    changed = true;
                }
            }
        }
        changed
    }
}

/// Champ « Profil » de l'éditeur ; `error` garde le refus du dernier fichier choisi.
pub fn profile_field(ui: &mut egui::Ui, p: &Palette, st: &mut OpenVpnState, profile: &mut String, error: &mut Option<String>) {
    st.want();
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let shown = if profile.is_empty() { tr!("Choisir un profil…") } else { profile.as_str() }.to_string();
            let known = st.read.as_ref().map(|r| r.profiles.as_slice()).unwrap_or_default();
            egui::ComboBox::from_id_salt("openvpn-profil").selected_text(shown).width(260.0).truncate().show_ui(ui, |ui| {
                for k in known {
                    if ui.selectable_label(key(&k.name) == key(profile), &k.name).on_hover_text(k.path.display().to_string()).clicked() {
                        *profile = k.name.clone();
                        *error = None;
                    }
                }
                if known.is_empty() {
                    ui.label(tr!("Aucun profil trouvé"));
                }
            });
            if ui.button(tr!("Fichier…")).on_hover_text(tr!("Un fichier .ovpn déjà importé dans OpenVPN GUI")).clicked() {
                let file = rfd::FileDialog::new().set_title(tr!("Profil OpenVPN")).add_filter(tr!("Profil OpenVPN"), &["ovpn"]).pick_file();
                if let (Some(f), Some(r)) = (file, &st.read) {
                    match r.setup.profile_of(&f) {
                        Ok(k) => (*profile, *error) = (k.name, None),
                        Err(why) => *error = Some(why),
                    }
                }
            }
        });
        let missing = st.read.as_ref().filter(|_| !profile.is_empty()).and_then(|r| r.setup.profile(profile).err());
        if let Some(why) = error.clone().or(missing) {
            ui.add(egui::Label::new(RichText::new(why).small().color(p.danger)).wrap());
        } else {
            let help = tr!("Hublot n'enregistre que le nom du profil. Il ne lit ni ne modifie le fichier.");
            ui.label(RichText::new(help).small().color(p.muted));
        }
    });
}

/// Donne l'ordre, puis attend sa réponse sans jamais la prendre pour une connexion établie.
fn give(setup: &Setup, chosen: &str, profile: &str, order: Order) -> Result<(), String> {
    let client = setup.client(chosen)?;
    let profile = setup.profile(profile)?;
    let mut child = openvpn::send(&client, order, &profile.name)?;
    let start = Instant::now();
    loop {
        let exit = child.try_wait().unwrap_or_default().map(|status| status.code());
        if let Some(answer) = reply(order, exit, start.elapsed()) {
            return answer;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Réponse d'OpenVPN GUI après `waited` ; `None` tant qu'il peut encore refuser.
fn reply(order: Order, exit: Option<Option<i32>>, waited: Duration) -> Option<Result<(), String>> {
    match exit {
        Some(code) => Some(openvpn::answer(order, code)),
        None if waited < SETTLE => None,
        // Toujours là : c'est OpenVPN GUI, ouvert pour l'occasion.
        None => Some(Ok(())),
    }
}

fn demo(names: &[String]) -> Reading {
    let bin = PathBuf::from(r"C:\Program Files\OpenVPN\bin\openvpn-gui.exe");
    let profiles = ["Armateur", "Chantier Naval"]
        .map(|n| Profile { name: n.into(), path: format!(r"C:\Users\demo\OpenVPN\config\{n}\{n}.ovpn").into() })
        .to_vec();
    let setup = Setup { clients: vec![bin], ..Default::default() };
    let states = names.iter().cloned().zip([State::Connected, State::Disconnected].into_iter().cycle()).collect();
    Reading { setup, profiles, states }
}

/// OpenVPN GUI et ses dossiers, d'après le registre (lu seulement) et ses emplacements habituels.
fn find() -> Setup {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let machine = |v: &str| registry(HKEY_LOCAL_MACHINE, "SOFTWARE\\OpenVPN", v).map(PathBuf::from);
    let user = |v: &str| registry(HKEY_CURRENT_USER, "SOFTWARE\\OpenVPN-GUI", v).map(PathBuf::from);
    let programs = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_default();
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default().join("OpenVPN");
    let bins = [machine("exe_path").and_then(|p| p.parent().map(PathBuf::from)), machine("bin_dir"), Some(programs.join(r"OpenVPN\bin"))];
    let mut clients: Vec<PathBuf> = Vec::new();
    for exe in bins.into_iter().flatten().map(|d| d.join("openvpn-gui.exe")).filter(|e| e.is_file()) {
        let same = |c: &PathBuf| std::fs::canonicalize(c).ok() == std::fs::canonicalize(&exe).ok();
        if !clients.iter().any(same) {
            clients.push(exe);
        }
    }
    let mut config_dirs = vec![user("config_dir").unwrap_or_else(|| home.join("config"))];
    config_dirs.extend(machine("config_dir"));
    Setup {
        clients,
        config_dirs,
        log_dir: user("log_dir").unwrap_or_else(|| home.join("log")),
        connect_only: programs.join(r"OpenVPN Connect\OpenVPNConnect.exe").is_file(),
    }
}

fn registry(root: windows::Win32::System::Registry::HKEY, path: &str, value: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY};
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_SUBKEY_WOW6464KEY;
    let (path, value) = (HSTRING::from(path), HSTRING::from(value));
    // SAFETY : le tampon et sa taille en octets vont ensemble.
    let r = unsafe { RegGetValueW(root, &path, &value, flags, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) };
    let len = buf.iter().position(|c| *c == 0)?;
    (r.is_ok() && len > 0).then(|| String::from_utf16_lossy(&buf[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};

    /// Faux OpenVPN GUI : note ses arguments, et ne se dit jamais connecté.
    fn fake_client(dir: &std::path::Path, code: i32) -> PathBuf {
        let exe = dir.join("faux client.cmd");
        fs::write(&exe, format!("@echo off\r\n>>\"%~dp0recu.txt\" echo %1 %2 %3\r\nexit /b {code}\r\n")).unwrap();
        exe
    }

    fn setup(dir: &std::path::Path, profile: &str, code: i32) -> Setup {
        let (config, log) = (dir.join("config"), dir.join("log"));
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&log).unwrap();
        fs::write(config.join(format!("{profile}.ovpn")), "").unwrap();
        Setup { clients: vec![fake_client(dir, code)], config_dirs: vec![config], log_dir: log, connect_only: false }
    }

    fn app(dir: &std::path::Path, profile: &str, code: i32) -> (HublotApp, Uuid) {
        let mut app = crate::app::tests::app(dir);
        let s = setup(dir, profile, code);
        app.openvpn.finder = Arc::new(move || s.clone());
        let mut e = Entry::new("VPN d'essai", Protocol::OpenVpn);
        e.host = profile.into();
        let id = e.id;
        app.db.upsert(e);
        (app, id)
    }

    fn until(app: &mut HublotApp, id: Uuid, wanted: impl Fn(&State) -> bool) {
        // Borne d'un essai bloqué, pas une durée attendue : le PC de GitHub peut être très chargé.
        let limit = Instant::now() + Duration::from_secs(120);
        let ctx = app.ctx.clone();
        loop {
            app.poll_openvpn(&ctx);
            let state = app.openvpn.state(app.db.get(id).unwrap());
            if wanted(&state) {
                return;
            }
            assert!(Instant::now() < limit, "état resté à {state:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn received(dir: &std::path::Path) -> Vec<String> {
        let text = fs::read_to_string(dir.join("recu.txt")).unwrap_or_default();
        text.lines().map(|l| l.trim().to_string()).collect()
    }

    fn wait_orders(dir: &std::path::Path, count: usize) {
        let limit = Instant::now() + Duration::from_secs(120);
        while received(dir).len() < count && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn cycle_de_vie_avec_un_faux_client() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = app(dir.path(), "Client & Fils (nord)", 0);
        until(&mut app, id, |s| *s == State::Disconnected);
        app.connect(id);
        assert_eq!(app.openvpn.state(app.db.get(id).unwrap()), State::Connecting);
        // Deux clics de plus : un seul ordre part.
        app.connect(id);
        app.connect(id);
        assert!(app.entry_tab(id).is_some(), "la fiche montre l'état");
        wait_orders(dir.path(), 1);
        until(&mut app, id, |s| *s == State::Connecting);
        assert_eq!(received(dir.path()), ["--command connect \"Client & Fils (nord)\""], "accepté n'est pas connecté");

        // openvpn.exe démarre, puis établit le tunnel.
        use std::os::windows::fs::OpenOptionsExt;
        let log = dir.path().join("log").join("Client & Fils (nord).log");
        let mut held = fs::OpenOptions::new().create(true).append(true).share_mode(1).open(&log).unwrap();
        std::io::Write::write_all(&mut held, b"OpenVPN 2.7\n").unwrap();
        until(&mut app, id, |s| *s == State::Connecting);
        std::io::Write::write_all(&mut held, b"Initialization Sequence Completed\n").unwrap();
        until(&mut app, id, |s| *s == State::Connected);
        app.connect(id);
        app.openvpn_order(id, Order::Disconnect);
        until(&mut app, id, |s| *s == State::Disconnecting);
        wait_orders(dir.path(), 2);
        drop(held);
        until(&mut app, id, |s| *s == State::Disconnected);
        assert_eq!(received(dir.path()).len(), 2, "déjà connecté : rien de relancé");
        assert!(received(dir.path())[1].starts_with("--command disconnect"));
        let _: File = File::open(&log).unwrap();
    }

    /// Journal d'un tunnel établi, gardé ouvert comme le fait openvpn.exe. Créé et tenu d'un
    /// seul geste : rouvert ensuite, il pourrait être pris par la relecture de l'application.
    fn tunnel_up(log: &std::path::Path) -> File {
        use std::os::windows::fs::OpenOptionsExt;
        let mut held = fs::OpenOptions::new().create_new(true).append(true).share_mode(1).open(log).unwrap();
        std::io::Write::write_all(&mut held, b"Initialization Sequence Completed\n").unwrap();
        held
    }

    #[test]
    fn un_refus_se_voit_et_se_retente() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = app(dir.path(), "Client", 1);
        until(&mut app, id, |s| *s == State::Disconnected);
        app.connect(id);
        until(&mut app, id, |s| s.why().is_some_and(|w| w.contains("refusé d'ouvrir")));
        // Ouvert ensuite à la main dans OpenVPN GUI : la fiche le voit.
        let held = tunnel_up(&dir.path().join("log").join("Client.log"));
        until(&mut app, id, |s| *s == State::Connected);
        drop(held);
        until(&mut app, id, |s| *s == State::Disconnected);
        fs::remove_file(dir.path().join("config").join("Client.ovpn")).unwrap();
        app.connect(id);
        until(&mut app, id, |s| s.why().is_some_and(|w| w.contains("Importe-le")));
        app.openvpn.finder = Arc::new(Setup::default);
        app.connect(id);
        until(&mut app, id, |s| s.why().is_some_and(|w| w.contains("n'est pas installé")));
    }

    /// PC chargé : la réponse met plus de trois secondes, le refus ne doit pas se perdre.
    /// Le temps est donné, pas vécu : l'essai ne dépend pas de la vitesse du PC.
    #[test]
    fn un_refus_tardif_se_voit() {
        let late = Duration::from_secs(6);
        assert_eq!(reply(Order::Connect, None, late), None, "encore le temps de refuser");
        let refusal = reply(Order::Connect, Some(Some(1)), late).unwrap();
        assert!(refusal.is_err());
        assert_eq!(reply(Order::Connect, None, SETTLE), Some(Ok(())), "resté ouvert : accepté");

        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = app(dir.path(), "Client", 0);
        app.openvpn.asked.insert(key("Client"), (Order::Connect, SystemTime::now() - late));
        app.openvpn.answers.0.send(("VPN d'essai".into(), "Client".into(), Order::Connect, refusal)).unwrap();
        until(&mut app, id, |s| s.why().is_some_and(|w| w.contains("refusé d'ouvrir")));
    }

    #[test]
    fn deux_profils_ne_se_confondent_pas() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = app(dir.path(), "Client A", 0);
        fs::write(dir.path().join("config").join("Client B.ovpn"), "").unwrap();
        let mut b = Entry::new("Autre", Protocol::OpenVpn);
        b.host = "Client B".into();
        let other = b.id;
        app.db.upsert(b);
        let _held = tunnel_up(&dir.path().join("log").join("Client B.log"));
        until(&mut app, other, |s| *s == State::Connected);
        until(&mut app, id, |s| *s == State::Disconnected);
        app.openvpn_order(id, Order::Connect);
        until(&mut app, other, |s| *s == State::Connected);
    }
}
