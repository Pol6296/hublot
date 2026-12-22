//! État de l'application et actions ; l'affichage vit dans les modules voisins
//! (sidebar, tabs, palette, statusbar…), chacun en `impl HublotApp`.
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::external::safe_target;
use hublot_core::{launch, CredentialMode, Database, Entry, EntryStatus, OpenMode, Protocol, Vault};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::editor::Editor;
use crate::sysmon::SysMon;
use crate::toast::Toasts;
use crate::tools_ui::ToolsState;
use crate::vault_ui::{Mode, Outcome, VaultDialog};
use crate::welcome::{Page, Welcome};
use crate::{capture, demo, theme};

/// Verrouillage automatique du coffre après cette durée sans activité.
const AUTO_LOCK: Duration = Duration::from_secs(15 * 60);

/// Un onglet de la zone centrale.
pub enum Tab {
    Entry(Uuid),
    Editor(Box<Editor>),
    Tools,
    Settings,
    Import(Box<crate::import_ui::ImportState>),
    MultiPing(Box<crate::netui::MultiPingState>),
    Scanner(Box<crate::netui::ScannerState>),
    /// Session affichée dans Hublot (RDP, SSH, VNC, PowerShell, Web).
    Session(Box<crate::session::Session>),
    /// Problèmes, dashboards et mode TV.
    Supervision,
}

impl Tab {
    /// Session intégrée : dessinée sans marge ni défilement.
    pub fn is_session(&self) -> bool {
        matches!(self, Tab::Session(_))
    }

    /// Entrée affichée par cet onglet, en fiche ou en session.
    pub fn entry_id(&self) -> Option<Uuid> {
        match self {
            Tab::Entry(id) => Some(*id),
            Tab::Session(s) => Some(s.entry_id),
            _ => None,
        }
    }

    pub fn same_kind(&self, other: &Tab) -> bool {
        match (self, other) {
            (Tab::Entry(a), Tab::Entry(b)) => a == b,
            (Tab::Editor(a), Tab::Editor(b)) => a.entry.id == b.entry.id,
            (Tab::Tools, Tab::Tools) | (Tab::Settings, Tab::Settings) | (Tab::Supervision, Tab::Supervision) => true,
            (Tab::MultiPing(_), Tab::MultiPing(_)) | (Tab::Scanner(_), Tab::Scanner(_)) => true,
            _ => false,
        }
    }
}

/// Résultat d'un lancement fait dans un thread.
pub struct Launched {
    pub name: String,
    pub result: Result<(), String>,
}

pub struct HublotApp {
    pub db: Database,
    pub db_path: PathBuf,
    pub vault: Option<Vault>,
    pub vault_path: PathBuf,
    pub vault_dialog: Option<VaultDialog>,
    /// Connexion demandée pendant que le coffre était verrouillé.
    pub pending_connect: Option<Uuid>,
    /// Récupération des mots de passe RDM demandée avant l'ouverture du coffre.
    pub pending_rdm: bool,
    pub rdm: Option<crate::rdm_ui::RdmDialog>,
    /// Mot de passe à copier une fois le coffre ouvert.
    pub pending_copy: Option<Uuid>,
    pub last_activity: Instant,
    /// Mode démo : rien n'est écrit sur disque ni lancé.
    pub demo: bool,
    pub capture: Option<capture::Capture>,

    pub tabs: Vec<Tab>,
    /// Clé de chaque onglet dans le dock (même ordre que `tabs`).
    pub tab_keys: Vec<u64>,
    pub next_key: u64,
    pub active: usize,
    /// Disposition des volets et des onglets.
    pub dock: egui_dock::DockState<crate::dock::Pane>,
    /// Dernier onglet mis au premier plan dans le dock.
    pub dock_synced: Option<u64>,
    pub show_status_bar: bool,
    /// Accueil du premier démarrage ou assistant de migration, à la place de l'interface.
    pub welcome: Option<Welcome>,
    /// Fenêtre principale, parente des bureaux RDP intégrés.
    pub hwnd: Option<isize>,
    /// Dernière disposition écrite dans `layout.json`.
    pub layout_saved: String,
    pub layout_check: Instant,
    /// Coffre Bitwarden (clé de session en mémoire seulement).
    pub bw: crate::bw_ui::BwState,
    /// Profil WebView2 partagé par les onglets web (`webview/` à côté de l'exe).
    pub web_context: Option<wry::WebContext>,
    /// Dossiers dépliés dans l'arbre ; les autres sont repliés (enregistré dans la disposition).
    pub open_folders: std::collections::BTreeSet<String>,
    pub selected: Option<Uuid>,
    pub filter: String,
    pub focus_filter: bool,
    pub palette: Option<crate::palette::PaletteState>,
    pub renaming: Option<(Uuid, String)>,
    /// Tailles choisies pour les volets latéraux.
    pub side_sizes: crate::dock::SideSizes,
    pub folder_rename: Option<(String, String)>,
    pub group_editor: Option<crate::groups::GroupEditor>,
    pub launch_queue: crate::groups::LaunchQueue,
    /// Dossier dont on modifie l'icône et la couleur.
    pub folder_look: Option<(String, hublot_core::FolderMeta)>,
    /// Fiche dont l'enregistrement ferait perdre la signature du `.rdp`, et clés en cause.
    pub signature_prompt: Option<(Uuid, Vec<String>)>,
    /// Sauvegardes planifiées en cours et dernier contrôle.
    pub backups: crate::backup_ui::BackupState,
    /// Images d'icônes importées, chargées en textures.
    pub icon_cache: crate::icon_ui::IconCache,
    pub confirm_delete: Option<Uuid>,
    pub toasts: Toasts,
    pub tools: ToolsState,
    pub sysmon: SysMon,
    pub logo: Option<egui::TextureHandle>,
    pub ctx: egui::Context,
    /// Base illisible au démarrage : on n'écrit rien pour ne pas l'écraser.
    pub read_only: bool,
    /// Mot de passe copié : effacé du presse-papiers à cette heure, s'il y est encore.
    pub clipboard_clear: Option<(Instant, Zeroizing<String>)>,
    /// Lignes de l'arbre, recalculées seulement quand le carnet ou le filtre change.
    pub tree: crate::sidebar::TreeCache,
    /// Fiche à amener à l'écran dans l'arbre.
    pub tree_scroll: Option<Uuid>,
    pub bench: crate::bench_ui::BenchState,
    pub settings_page: crate::settings_ui::SettingsPage,
    /// Carte graphique choisie au démarrage : elle ne change pas en cours de route.
    pub gpu_at_start: bool,
    pub updates: crate::update_ui::UpdateState,
    pub supervision: crate::supervision::state::Supervision,
    launch_tx: Sender<Launched>,
    launch_rx: Receiver<Launched>,
}

impl HublotApp {
    pub fn load(ctx: &egui::Context, args: capture::Args) -> Self {
        let mut app = if args.demo {
            Self::open(ctx, demo::database(), PathBuf::new(), None, PathBuf::new())
        } else {
            let (db, db_path, error) = match Database::default_path() {
                Ok(path) => match Database::load(&path) {
                    Ok(db) => (db, path, None),
                    Err(e) => (Database::default(), path, Some(format!("Base illisible : {e:#}"))),
                },
                Err(e) => (Database::default(), PathBuf::from("data.json"), Some(format!("{e:#}"))),
            };
            let first_start = error.is_none() && !db_path.exists();
            let vault_path = Vault::default_path().unwrap_or_else(|_| PathBuf::from("vault.bin"));
            let read_only = error.is_some();
            let mut app = Self::open(ctx, db, db_path, error, vault_path);
            app.read_only = read_only;
            app.load_layout();
            app.load_supervision();
            if args.unlock_stdin {
                app.unlock_from_stdin();
            }
            app.welcome = first_start.then(|| Welcome::new(Page::Intro));
            app
        };
        app.demo = args.demo;
        if app.db.settings.perf != Default::default() {
            crate::perf_ui::apply_process(&app.db.settings.perf);
            app.sysmon.set_slow(app.db.settings.perf.slow_monitor);
        }
        if app.db.settings.keep_awake && !app.demo {
            keep_awake(true);
        }
        if app.demo {
            app.bw.vault = demo::bitwarden();
            app.expand_all();
        }
        app.capture = match (args.tv, args.screenshot) {
            // Capture de la TV : la fenêtre principale n'est pas photographiée.
            (Some(size), Some(path)) if !app.demo => {
                app.supervision.shot = Some(crate::supervision::state::TvShot { size, page: args.tv_page, path });
                None
            }
            (_, path) => path.map(capture::Capture::new),
        };
        if let Some(path) = args.import {
            app.open_tab(Tab::Import(Box::new(crate::import_ui::ImportState::start(ctx, path))));
        }
        if args.bench {
            // Captures du README : réglages ouverts, benchmark court lancé.
            app.open_tab(Tab::Settings);
            app.settings_page = crate::settings_ui::SettingsPage::Performance;
            app.bench.reveal = true;
            app.bench.start(ctx, hublot_core::bench::Sizes::QUICK);
        }
        if let Some(page) = args.page {
            app.settings_page = page;
        }
        if args.settings {
            app.open_tab(Tab::Settings);
        }
        // Boîtes de dialogue ouvertes d'office, pour l'audit de l'interface (démo seulement).
        match args.dialog.as_deref().filter(|_| app.demo) {
            Some("coffre") => app.vault_dialog = Some(VaultDialog::new(Mode::Create)),
            Some("bitwarden") => {
                app.bw.prompt =
                    Some(crate::bw_ui::BwPrompt { password: Default::default(), error: Some("Mot de passe maître incorrect".into()) })
            }
            Some("accueil") => app.welcome = Some(Welcome::new(Page::Intro)),
            Some("migration") => app.open_migration(),
            Some("maj") => {
                let notes = "Hublot 9.9 : exemple de nouveautés.\n\n• Avis de mise à jour\n• Corrections".into();
                app.updates.found = Some(hublot_core::update::Release { version: "9.9.0".into(), notes });
                app.updates.open = true;
            }
            Some("groupe") => {
                if let Some(g) = app.db.groups.first().map(|g| g.id) {
                    app.edit_group(g);
                }
            }
            Some("serveur") => app.open_supervision_settings(),
            Some("supprimer") => app.confirm_delete = app.db.entries.first().map(|e| e.id),
            Some("renommer") => app.folder_rename = Some(("Clients/Armateur du Nord".into(), "Armateur du Nord".into())),
            _ => {}
        }
        if let Some(name) = args.connect.filter(|_| !app.demo) {
            if let Some(id) = app.db.entries.iter().find(|e| e.name == name).map(|e| e.id) {
                app.connect(id);
            } else if let Some(id) = app.db.groups.iter().find(|g| g.name == name).map(|g| g.id) {
                app.launch_group(id);
            }
        }
        if args.multiping {
            app.open_multiping();
        }
        if args.tools {
            app.open_tab(Tab::Tools);
            if app.demo {
                app.tools.show_example();
            }
        }
        if args.scanner {
            app.open_scanner();
        }
        if let Some(section) = args.supervision {
            app.open_supervision(section);
        }
        if let Some(name) = args.edit.filter(|_| app.demo) {
            if let Some(e) = app.db.entries.iter().find(|e| e.name == name).cloned() {
                let mut ed = Editor::new(e, false);
                // Mot de passe fictif, pour montrer la jauge sur les captures.
                ed.password = zeroize::Zeroizing::new("Bonjour123!".into());
                ed.password_touched = true;
                if args.look {
                    ed.show_interface_page();
                }
                app.open_tab(Tab::Editor(Box::new(ed)));
            }
        }
        if args.look && app.demo && app.tabs.is_empty() {
            // Sans `--edit` : fenêtre « Icône et couleur » d'un dossier.
            let f = "Clients/Armateur du Nord".to_string();
            app.folder_look = Some((f.clone(), app.db.folder_meta(&f)));
        }
        if let Some(q) = args.palette {
            app.palette = Some(crate::palette::PaletteState { query: q, sel: 0 });
        }
        if app.demo {
            if args.dialog.as_deref() != Some("coffre") {
                app.vault_dialog = None;
            }
            let first = app.db.entries.first().map(|e| e.id);
            if let Some(id) = first {
                app.selected = Some(id);
                if app.tabs.is_empty() {
                    app.open_tab(Tab::Entry(id));
                }
            }
        }
        theme::apply(ctx, args.theme.unwrap_or(app.db.settings.theme));
        app
    }

    fn open(ctx: &egui::Context, db: Database, db_path: PathBuf, error: Option<String>, vault_path: PathBuf) -> Self {
        let gpu_at_start = db.settings.perf.fast_gpu;
        let vault_dialog = Vault::exists(&vault_path).then(|| VaultDialog::new(Mode::Unlock));
        let (bw_exe, bw_minutes) = (db.settings.bitwarden_exe.clone(), db.settings.bitwarden_lock_minutes);
        let (launch_tx, launch_rx) = channel();
        let mut toasts = Toasts::default();
        if let Some(e) = error {
            toasts.error(e);
        }
        Self {
            db,
            db_path,
            vault: None,
            vault_path,
            vault_dialog,
            pending_connect: None,
            pending_rdm: false,
            rdm: None,
            pending_copy: None,
            last_activity: Instant::now(),
            demo: false,
            capture: None,
            tabs: Vec::new(),
            tab_keys: Vec::new(),
            next_key: 0,
            active: 0,
            dock: crate::dock::default_layout(),
            dock_synced: None,
            show_status_bar: true,
            welcome: None,
            hwnd: None,
            layout_saved: String::new(),
            layout_check: Instant::now(),
            bw: crate::bw_ui::BwState::new(crate::bw_ui::resolve_exe(&bw_exe), bw_minutes),
            web_context: None,
            open_folders: Default::default(),
            selected: None,
            filter: String::new(),
            focus_filter: false,
            palette: None,
            renaming: None,
            side_sizes: Default::default(),
            folder_rename: None,
            group_editor: None,
            launch_queue: Default::default(),
            folder_look: None,
            signature_prompt: None,
            backups: Default::default(),
            icon_cache: Default::default(),
            confirm_delete: None,
            toasts,
            tools: ToolsState::default(),
            sysmon: SysMon::start(ctx),
            logo: None,
            ctx: ctx.clone(),
            read_only: false,
            clipboard_clear: None,
            tree: Default::default(),
            tree_scroll: None,
            bench: Default::default(),
            settings_page: Default::default(),
            gpu_at_start,
            updates: Default::default(),
            supervision: Default::default(),
            launch_tx,
            launch_rx,
        }
    }

    // ---------- Données ----------

    pub fn save(&mut self) {
        self.supervision.dirty = true;
        if self.demo {
            return;
        }
        if self.read_only {
            self.toasts.error("Carnet illisible au démarrage : modifications non enregistrées pour ne pas l'écraser");
            return;
        }
        if let Err(e) = self.db.save(&self.db_path) {
            self.toasts.error(format!("Échec de l'enregistrement : {e:#}"));
        }
    }

    pub fn vault_exists(&self) -> bool {
        !self.demo && Vault::exists(&self.vault_path)
    }

    /// Ouvre la fenêtre adaptée : déverrouiller si le coffre existe, sinon le créer.
    pub fn ask_vault(&mut self) {
        if self.demo {
            self.toasts.info("Coffre indisponible en mode démo");
            return;
        }
        let mode = if Vault::exists(&self.vault_path) { Mode::Unlock } else { Mode::Create };
        self.vault_dialog = Some(VaultDialog::new(mode));
    }

    pub fn lock(&mut self) {
        let tv = self.supervision.lock_tv();
        if self.vault.take().is_some() || tv {
            self.toasts.info("Coffre verrouillé");
        }
        self.refresh_supervision();
    }

    // ---------- Onglets ----------

    pub fn open_tab(&mut self, tab: Tab) {
        if let Some(i) = self.tabs.iter().position(|t| t.same_kind(&tab)) {
            self.active = i;
        } else {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
    }

    /// Onglet d'une entrée : sa fiche ou sa session (jamais les deux).
    pub fn entry_tab(&self, id: Uuid) -> Option<usize> {
        self.tabs.iter().position(|t| t.entry_id() == Some(id))
    }

    /// Remplace le contenu d'un onglet sans changer sa place, et l'affiche.
    pub fn put_tab(&mut self, i: usize, tab: Tab) {
        self.tabs[i] = tab;
        self.active = i;
    }

    /// Affiche l'onglet d'une entrée s'il existe. Une session finie laisse la place à la fiche.
    pub fn focus_entry(&mut self, id: Uuid) -> bool {
        let Some(i) = self.entry_tab(id) else { return false };
        self.active = i;
        if matches!(&self.tabs[i], Tab::Session(s) if s.ended()) {
            self.put_tab(i, Tab::Entry(id));
        }
        true
    }

    pub fn close_tab(&mut self, i: usize) {
        if i < self.tabs.len() {
            self.take_tab(i);
        }
    }

    /// Déplie tous les dossiers de l'arbre.
    pub fn expand_all(&mut self) {
        self.open_folders = self.db.folder_tree().into_iter().collect();
    }

    /// Replie tous les dossiers de l'arbre.
    pub fn collapse_all(&mut self) {
        self.open_folders.clear();
    }

    /// Déplie un dossier et ses parents, pour que sa fiche soit visible dans l'arbre.
    pub fn reveal(&mut self, folder: &str) {
        let mut path = String::new();
        for seg in folder.split('/').filter(|s| !s.is_empty()) {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(seg);
            self.open_folders.insert(path.clone());
        }
    }

    /// Ouvre (ou ramène au premier plan) la fiche d'une entrée.
    pub fn show_entry(&mut self, id: Uuid) {
        if let Some(folder) = self.db.get(id).map(|e| e.folder.clone()) {
            self.reveal(&folder);
        }
        self.selected = Some(id);
        self.tree_scroll = Some(id);
        if !self.focus_entry(id) {
            self.open_tab(Tab::Entry(id));
        }
    }

    // ---------- Actions sur les entrées ----------

    /// « Ouvrir en externe » : client de Windows, quel que soit le réglage
    /// d'ouverture de la fiche.
    pub fn connect_external(&mut self, id: Uuid) {
        self.connect_with(id, true);
    }

    /// Une fenêtre, un menu ou la palette passe au-dessus des onglets : les
    /// bureaux RDP (fenêtres Windows) se masquent pour ne pas les recouvrir.
    pub fn overlay_open(&self) -> bool {
        self.palette.is_some()
            || self.vault_dialog.is_some()
            || self.confirm_delete.is_some()
            || self.folder_rename.is_some()
            || self.group_editor.is_some()
            || self.folder_look.is_some()
            || self.signature_prompt.is_some()
            || self.bw.prompt.is_some()
            || self.rdm.is_some()
            || self.supervision.settings.confirm.is_some()
            || self.ctx.any_popup_open()
            || self.ctx.dragged_id().is_some()
    }

    /// Ouvre une session dans l'onglet de la fiche, ou dans un nouvel onglet.
    fn open_session(&mut self, entry: Entry, password: Option<Zeroizing<String>>) {
        use crate::session::{Session, SessionKind};
        let kind = match entry.protocol {
            Protocol::Ssh => {
                let target = hublot_core::ssh::Target::new(&entry.host, entry.port, &entry.username, password);
                SessionKind::Ssh(Box::new(crate::ssh_ui::SshHost::new(&self.ctx, target)))
            }
            Protocol::Vnc => SessionKind::Vnc(Box::new(crate::vnc_ui::VncHost::new(&self.ctx, &entry.host, entry.port, password))),
            Protocol::PowerShell => {
                let args = vec!["-NoLogo".into(), "-NoExit".into(), "-Command".into(), launch::pssession(&entry)];
                match crate::term_embed::Terminal::spawn(&self.ctx, "powershell.exe".into(), args) {
                    Ok(t) => SessionKind::Shell(Box::new(t)),
                    Err(e) => {
                        self.toasts.error(format!("{} : terminal impossible ({e:#})", entry.name));
                        return;
                    }
                }
            }
            Protocol::Web => SessionKind::Web(Box::new(crate::web_embed::WebHost::new(launch::web_url(&entry)))),
            _ => SessionKind::Rdp(Box::new(crate::rdp_embed::RdpHost::new(entry.clone(), password))),
        };
        self.db.touch(entry.id);
        self.save();
        let tab = Tab::Session(Box::new(Session { entry_id: entry.id, kind }));
        match self.entry_tab(entry.id) {
            Some(i) => self.put_tab(i, tab),
            None => self.open_tab(tab),
        }
        self.toasts.ok(format!("Connexion à {}", entry.name));
    }

    /// Masque les bureaux RDP dont l'onglet n'a pas été dessiné cette image.
    pub fn hide_hidden_sessions(&mut self) {
        let frame = self.ctx.cumulative_frame_nr();
        for t in &self.tabs {
            if let Tab::Session(s) = t {
                match &s.kind {
                    crate::session::SessionKind::Rdp(r) if r.shown_frame != frame => r.hide(),
                    crate::session::SessionKind::Web(w) if w.shown_frame != frame => w.hide(),
                    _ => {}
                }
            }
        }
    }

    /// Enregistre le `.rdp` de la fiche : fichier d'origine (signé intact) ou
    /// fichier produit par Hublot, au format de mstsc.
    pub fn export_rdp(&mut self, id: Uuid) {
        let Some(e) = self.db.get(id).cloned() else { return };
        if self.demo {
            self.toasts.info("Mode démo : export désactivé");
            return;
        }
        let bytes = match hublot_core::rdpfile::file_bytes(&e) {
            Ok(b) => b,
            Err(err) => {
                self.toasts.error(format!("Export impossible : {err:#}"));
                return;
            }
        };
        let name = format!("{}.rdp", hublot_core::launch::safe_title(&e.name));
        let Some(path) =
            rfd::FileDialog::new().set_title("Exporter en .rdp").set_file_name(name).add_filter("Bureau à distance", &["rdp"]).save_file()
        else {
            return;
        };
        let tmp = path.with_extension("rdp.tmp");
        match std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &path)) {
            Ok(()) => {
                let signed = if hublot_core::rdpfile::is_signed(&e) { " (fichier signé d'origine)" } else { "" };
                self.toasts.ok(format!("{} exportée{signed}", e.name));
            }
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                self.toasts.error(format!("Export impossible : {err}"));
            }
        }
    }

    pub fn connect(&mut self, id: Uuid) {
        self.connect_with(id, false);
    }

    fn connect_with(&mut self, id: Uuid, force_external: bool) {
        let Some(mut entry) = self.db.get(id).cloned() else { return };
        if entry.status == EntryStatus::Locked {
            let why = if entry.status_message.trim().is_empty() { String::new() } else { format!(" : {}", entry.status_message.trim()) };
            self.toasts.error(format!("{} est verrouillée{why}", entry.name));
            return;
        }
        if entry.is_expired(&hublot_core::model::today()) {
            let date = entry.expires.clone().unwrap_or_default();
            let why = if entry.expire_message.trim().is_empty() { String::new() } else { format!(" — {}", entry.expire_message.trim()) };
            self.toasts.warn(format!("{} a expiré le {date}{why}", entry.name));
        }
        if self.demo {
            self.toasts.info(format!("Démo : connexion à {} simulée", entry.name));
            return;
        }
        // Session déjà ouverte : on y revient, sans se reconnecter.
        if !force_external {
            if let Some(i) = self.tabs.iter().position(|t| matches!(t, Tab::Session(s) if s.entry_id == id && !s.ended())) {
                self.active = i;
                return;
            }
        }
        // Élément Bitwarden lié : utilisateur et mot de passe viennent du coffre Bitwarden.
        let mut bw_password: Option<Zeroizing<String>> = None;
        if let Some(item_id) = entry.bitwarden_item.clone().filter(|_| entry.protocol != Protocol::Web) {
            if !self.bw.vault.is_unlocked() {
                self.ask_bitwarden(crate::bw_ui::BwPending::Connect(id));
                return;
            }
            match self.bw.vault.get(&item_id) {
                Some(it) => {
                    if !it.username.is_empty() {
                        entry.username = it.username.clone();
                    }
                    bw_password = Some(Zeroizing::new(it.password.to_string()));
                }
                None => {
                    self.toasts.error(format!("{} : élément Bitwarden lié introuvable", entry.name));
                    return;
                }
            }
        }
        if entry.protocol != Protocol::Web && !safe_target(&entry) {
            self.toasts.error(format!("{} : hôte ou utilisateur contenant des caractères interdits", entry.name));
            return;
        }
        // Une page web liée à Bitwarden est remplie par Bitwarden, sans ouvrir le coffre.
        let web_bitwarden = entry.protocol == Protocol::Web && entry.bitwarden_item.is_some();
        let wants_password = entry.credentials == CredentialMode::Stored && bw_password.is_none() && !web_bitwarden;
        if wants_password && self.vault.is_none() && Vault::exists(&self.vault_path) {
            self.pending_connect = Some(id);
            self.ask_vault();
            return;
        }
        let password: Option<Zeroizing<String>> = bw_password
            .or_else(|| self.vault.as_ref().filter(|_| wants_password).and_then(|v| v.get(id)).map(|p| Zeroizing::new(p.to_string())));
        let integrated = !force_external && entry.open_mode == OpenMode::Integrated;
        // Navigateur externe : Hublot ne peut pas y remplir la page, le mot de passe est mis au presse-papiers.
        if !integrated && entry.protocol == Protocol::Web {
            let linked =
                entry.bitwarden_item.as_deref().and_then(|b| self.bw.vault.get(b)).map(|it| Zeroizing::new(it.password.to_string()));
            if let Some(pw) = password.as_ref().or(linked.as_ref()).filter(|p| !p.is_empty()) {
                let pw = pw.clone();
                self.copy_secret(&pw);
                self.toasts.ok("Mot de passe copié : colle-le dans la page, effacé dans 30 s");
            }
        }
        // Client externe SSH ou modèle : le mot de passe Bitwarden est mis au presse-papiers.
        if !integrated && entry.protocol == Protocol::Ssh && entry.bitwarden_item.is_some() {
            if let Some(pw) = password.as_ref().filter(|p| !p.is_empty()) {
                let pw = pw.clone();
                self.copy_secret(&pw);
                self.toasts.ok("Mot de passe Bitwarden copié, effacé du presse-papiers dans 30 s");
            }
        }
        match entry.protocol {
            Protocol::Web if integrated => return self.open_session(entry, None),
            Protocol::Ssh | Protocol::Vnc | Protocol::PowerShell if integrated => return self.open_session(entry, password),
            Protocol::Rdp if integrated => match crate::rdp_embed::external_only(&entry) {
                None => return self.open_session(entry, password),
                Some(why) => self.toasts.info(format!("{} : {why}", entry.name)),
            },
            _ => {}
        }
        let settings = self.db.settings.clone();
        let tx = self.launch_tx.clone();
        std::thread::spawn(move || {
            let result = launch::launch(&entry, &settings, password.as_deref().map(|s| s.as_str())).map_err(|e| format!("{e:#}"));
            let (result, child) = match result {
                Ok(child) => (Ok(()), child),
                Err(e) => (Err(e), None),
            };
            let _ = tx.send(Launched { name: entry.name.clone(), result });
            // Agitateur de souris : tourne dans ce thread tant que mstsc vit.
            if let (Some(child), true) = (child, entry.rdp.jiggler) {
                crate::jiggler::run(child, entry.rdp.jiggler_interval());
            }
        });
        self.db.touch(id);
        self.save();
        self.toasts.info(format!("Ouverture de {}…", self.db.get(id).map(|e| e.name.as_str()).unwrap_or("")));
    }

    /// Met un mot de passe au presse-papiers pour 30 s.
    fn copy_secret(&mut self, secret: &str) {
        if !crate::clip::copy_secret(secret) {
            self.toasts.error("Presse-papiers occupé par un autre programme : rien n'a été copié");
            return;
        }
        self.clipboard_clear = Some((Instant::now() + Duration::from_secs(30), Zeroizing::new(secret.to_string())));
    }

    /// Efface le mot de passe copié, à l'heure prévue ou tout de suite (fermeture).
    fn poll_clipboard(&mut self, now: bool) {
        let Some((at, _)) = &self.clipboard_clear else { return };
        if now || Instant::now() >= *at {
            if let Some((_, secret)) = self.clipboard_clear.take() {
                crate::clip::clear_secret(&secret);
            }
        } else {
            self.ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
    }

    pub fn copy_password(&mut self, id: Uuid) {
        match self.vault.as_ref().map(|v| v.get(id)) {
            Some(Some(p)) => {
                let p = Zeroizing::new(p.to_string());
                self.copy_secret(&p);
                self.toasts.ok("Mot de passe copié, effacé du presse-papiers dans 30 s");
            }
            Some(None) => self.toasts.info("Aucun mot de passe enregistré pour cette connexion"),
            None => {
                self.pending_copy = Some(id);
                self.ask_vault();
            }
        }
    }

    pub fn edit(&mut self, id: Uuid) {
        if let Some(e) = self.db.get(id).cloned() {
            self.open_tab(Tab::Editor(Box::new(Editor::new(e, false))));
        }
    }

    pub fn new_entry(&mut self, protocol: Protocol, kind: hublot_core::WebKind, folder: Option<String>) {
        let mut e = Entry::new("Nouvelle connexion", protocol);
        e.web_kind = kind;
        e.folder = folder.unwrap_or_else(|| self.selected.and_then(|id| self.db.get(id)).map(|s| s.folder.clone()).unwrap_or_default());
        self.open_tab(Tab::Editor(Box::new(Editor::new(e, true))));
    }

    pub fn duplicate(&mut self, id: Uuid) {
        if let Some(e) = self.db.get(id) {
            let d = e.duplicate();
            let (did, name) = (d.id, d.name.clone());
            self.db.upsert(d);
            self.save();
            self.show_entry(did);
            self.toasts.ok(format!("{name} créée"));
        }
    }

    pub fn toggle_favorite(&mut self, id: Uuid) {
        let Some(e) = self.db.entries.iter_mut().find(|e| e.id == id) else { return };
        e.favorite = !e.favorite;
        let msg = if e.favorite { format!("{} ajoutée aux favoris", e.name) } else { format!("{} retirée des favoris", e.name) };
        self.save();
        self.toasts.ok(msg);
    }

    pub fn delete(&mut self, id: Uuid) {
        if let Some(e) = self.db.remove(id) {
            // Coffre verrouillé : le mot de passe orphelin sera purgé au prochain déverrouillage.
            if let Some(v) = self.vault.as_mut() {
                let _ = v.remove(id);
            }
            if self.selected == Some(id) {
                self.selected = None;
            }
            while let Some(i) = self.tabs.iter().position(|t| t.entry_id() == Some(id) || matches!(t, Tab::Editor(ed) if ed.entry.id == id))
            {
                self.close_tab(i);
            }
            self.save();
            self.toasts.ok(format!("{} supprimée", e.name));
        }
    }

    pub fn move_entry(&mut self, id: Uuid, folder: &str) {
        let same = self.db.get(id).is_some_and(|e| e.folder == folder);
        if !same && self.db.move_to_folder(id, folder) {
            self.save();
            let shown = if folder.is_empty() { "la racine".to_string() } else { format!("« {folder} »") };
            self.toasts.ok(format!("Déplacée vers {shown}"));
        }
    }

    /// Renomme un dossier et ses sous-dossiers ; ils restent dépliés s'ils l'étaient.
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        use hublot_core::store::normalize_folder;
        let n = self.db.rename_folder(from, to);
        if n == 0 {
            return;
        }
        let (from, to) = (normalize_folder(from), normalize_folder(to));
        let below = format!("{from}/");
        self.open_folders = std::mem::take(&mut self.open_folders)
            .into_iter()
            .map(|f| match f.strip_prefix(&below) {
                Some(rest) => normalize_folder(&format!("{to}/{rest}")),
                None if f == from => to.clone(),
                None => f,
            })
            .filter(|f| !f.is_empty())
            .collect();
        if let Some((parent, _)) = to.rsplit_once('/') {
            self.reveal(parent);
        }
        self.supervision_renamed(&from, &to);
        self.save();
        self.toasts.ok("Dossier renommé");
    }

    /// Renommage sur place (F2) : la ligne doit être visible dans l'arbre.
    pub fn start_rename(&mut self, id: Uuid) {
        let Some((name, folder, key)) = self.db.get(id).map(|e| (e.name.clone(), e.folder.clone(), e.search_key())) else { return };
        if !self.side_visible(crate::sidebar::SidePane::Tree) {
            self.toggle_side(crate::sidebar::SidePane::Tree);
        }
        if hublot_core::fuzzy::score(&self.filter, &key).is_none() {
            self.filter.clear();
        }
        self.reveal(&folder);
        self.tree_scroll = Some(id);
        self.renaming = Some((id, name));
    }

    pub fn commit_rename(&mut self) {
        if let Some((id, name)) = self.renaming.take() {
            if self.db.rename(id, &name) {
                self.save();
                self.toasts.ok("Renommée");
            } else {
                self.toasts.error("Le nom ne peut pas être vide");
            }
        }
    }

    pub fn toggle_theme(&mut self, ctx: &egui::Context) {
        use hublot_core::ThemeChoice;
        let dark = ctx.theme() == egui::Theme::Dark;
        self.db.settings.theme = if dark { ThemeChoice::Light } else { ThemeChoice::Dark };
        theme::apply(ctx, self.db.settings.theme);
        self.save();
    }

    pub fn export_json(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_file_name("hublot-export.json").save_file() else { return };
        match self.db.export(&p) {
            Ok(()) => self.toasts.ok(format!("Exporté vers {}", p.display())),
            Err(e) => self.toasts.error(format!("Export impossible : {e:#}")),
        }
    }

    // ---------- Boucle ----------

    fn poll_launches(&mut self) {
        while let Ok(l) = self.launch_rx.try_recv() {
            match l.result {
                Ok(()) => self.toasts.ok(format!("{} lancée", l.name)),
                Err(e) => self.toasts.error(format!("{} : {e}", l.name)),
            }
        }
    }

    /// Verrouille le coffre après 15 min sans activité.
    fn auto_lock(&mut self, ctx: &egui::Context) {
        if self.vault.is_some() {
            if self.last_activity.elapsed() >= AUTO_LOCK {
                self.vault = None;
                self.toasts.info("Coffre verrouillé après 15 min d'inactivité");
            } else {
                ctx.request_repaint_after(Duration::from_secs(30));
            }
        }
    }

    fn vault_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.vault_dialog.as_mut() else { return };
        match dialog.show(ctx, &self.vault_path, self.vault.as_mut()) {
            None => {}
            Some(Outcome::Closed) => {
                self.vault_dialog = None;
                self.pending_connect = None;
                self.pending_copy = None;
                self.pending_rdm = false;
                self.supervision.resume = None;
                self.cancel_launch();
            }
            Some(Outcome::Changed) => {
                self.vault_dialog = None;
                self.toasts.ok("Mot de passe maître changé");
            }
            Some(Outcome::Opened(mut vault)) => {
                self.vault_dialog = None;
                self.last_activity = Instant::now();
                let db = &self.db;
                // Base illisible ou absente : ne surtout pas purger les mots de passe « orphelins ».
                // Même prudence pour les jetons de supervision, rangés à l'identifiant de leur serveur.
                let purged = match self.supervised_ids() {
                    Some(kept) if !self.read_only && !db.entries.is_empty() => {
                        vault.retain(|id| db.get(id).is_some() || kept.contains(&id)).unwrap_or(0)
                    }
                    _ => 0,
                };
                self.vault = Some(vault);
                match purged {
                    0 => self.toasts.ok("Coffre ouvert"),
                    n => self.toasts.ok(format!("Coffre ouvert, {n} mot(s) de passe orphelin(s) supprimé(s)")),
                }
                self.supervision_unlocked();
                if let Some(id) = self.pending_connect.take() {
                    self.connect(id);
                }
                if std::mem::take(&mut self.pending_rdm) {
                    self.ask_rdm();
                }
                if let Some(id) = self.pending_copy.take() {
                    self.copy_password(id);
                }
            }
        }
    }

    fn confirm_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_delete else { return };
        let Some(name) = self.db.get(id).map(|e| e.name.clone()) else {
            self.confirm_delete = None;
            return;
        };
        let p = theme::palette(ctx);
        let mut decision = None;
        let resp = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(egui::RichText::new(format!("Supprimer « {name} » ?")).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(
                egui::RichText::new("La fiche et son mot de passe enregistré seront effacés. Cette action est définitive.").color(p.muted),
            );
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let del = ui.add(
                    egui::Button::new(egui::RichText::new("Supprimer").color(p.on_accent)).fill(p.danger).min_size(egui::vec2(0.0, 32.0)),
                );
                if del.clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    decision = Some(true);
                }
                if ui.button("Annuler").clicked() {
                    decision = Some(false);
                }
            });
        });
        if resp.should_close() {
            decision.get_or_insert(false);
        }
        match decision {
            Some(true) => {
                self.confirm_delete = None;
                self.delete(id);
            }
            Some(false) => self.confirm_delete = None,
            None => {}
        }
    }
}

impl eframe::App for HublotApp {
    /// Ce qui dépend de l'heure. Contrairement à `ui`, appelé aussi quand la fenêtre est réduite.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.background(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.poll_clipboard(true);
        self.write_layout();
    }
}

impl HublotApp {
    fn background(&mut self, ctx: &egui::Context) {
        self.poll_launches();
        self.poll_backups(ctx);
        self.poll_updates(ctx);
        self.poll_clipboard(false);
        self.auto_lock(ctx);
        self.auto_lock_bitwarden(ctx);
        self.poll_supervision(ctx);
    }

    /// Une image complète de l'interface.
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()) {
            self.last_activity = Instant::now();
        }
        crate::perf_ui::apply_animations(&ctx, &self.db.settings.perf);
        self.load_icons(&ctx);
        self.poll_bench();
        if self.hwnd.is_none() {
            self.hwnd = crate::rdp_embed::main_window();
        }
        if self.welcome.is_some() {
            self.welcome_ui(ui);
        } else {
            self.shortcuts(&ctx);
            self.poll_launch_queue();
            self.top_bar(ui);
            if self.show_status_bar {
                self.status_bar(ui);
            }
            self.center(ui);
        }
        self.hide_hidden_sessions();
        self.persist_layout();
        self.side_modals(&ctx);
        self.palette_ui(&ctx);
        self.vault_window(&ctx);
        self.rdm_window(&ctx);
        self.poll_bitwarden(&ctx);
        self.confirm_delete_modal(&ctx);
        self.update_modal(&ctx);
        self.supervision_modal(&ctx);
        self.toasts.show(&ctx);
        if let Some(c) = self.capture.as_mut() {
            // Un onglet masqué n'est plus suivi : seul celui à l'écran compte.
            let connecting = self.launch_queue.busy()
                || self.tabs.get(self.active).is_some_and(|t| match t {
                    Tab::Session(s) => match &s.kind {
                        crate::session::SessionKind::Rdp(r) => r.connecting(),
                        crate::session::SessionKind::Web(w) => w.loading(),
                        crate::session::SessionKind::Ssh(h) => h.connecting(),
                        crate::session::SessionKind::Vnc(v) => v.connecting(),
                        crate::session::SessionKind::Shell(_) => false,
                    },
                    _ => false,
                });
            let settled = self.demo || self.supervision.settled(self.vault.is_some());
            c.tick(&ctx, !self.bench.running() && !connecting && settled);
        }
    }
}

/// Empêche (ou rétablit) la mise en veille automatique du PC. L'état est porté
/// par le fil de l'interface, qui vit autant que Hublot : Windows le retire de
/// lui-même à la fermeture. L'écran, lui, peut toujours s'éteindre.
pub fn keep_awake(on: bool) {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    // SAFETY : simple appel Win32 sans pointeur.
    unsafe { SetThreadExecutionState(flags) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};

    /// Windows renvoie l'état précédent du fil : on y lit ce que `keep_awake` a posé.
    #[test]
    fn veille_empechee_puis_retablie() {
        super::keep_awake(true);
        // SAFETY : simple appel Win32 sans pointeur.
        let pose = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        assert_eq!(pose, ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        super::keep_awake(false);
        let apres = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        assert_eq!(apres, ES_CONTINUOUS);
    }

    /// Application hors démo, sur une base temporaire ; rien ne s'affiche ni ne se connecte.
    fn app(dir: &std::path::Path) -> HublotApp {
        let mut app = HublotApp::open(&egui::Context::default(), Database::default(), dir.join("data.json"), None, dir.join("vault.bin"));
        for (name, proto) in [("SRV-HV-01", Protocol::Rdp), ("Portail", Protocol::Web)] {
            let mut e = Entry::new(name, proto);
            e.host = "192.0.2.1".into();
            app.db.upsert(e);
        }
        app
    }

    /// Dessine une image avec ces événements, comme le ferait la fenêtre.
    fn step(app: &mut HublotApp, events: Vec<egui::Event>) -> egui::FullOutput {
        let ctx = app.ctx.clone();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, focused: true, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
        out
    }

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    /// Application prête à dessiner (polices et thème chargés).
    fn drawn_app(dir: &std::path::Path) -> HublotApp {
        let mut app = app(dir);
        theme::install_fonts(&app.ctx.clone());
        theme::apply(&app.ctx.clone(), app.db.settings.theme);
        app.demo = true;
        step(&mut app, vec![]);
        app
    }

    #[test]
    fn f2_renomme_dans_l_arbre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let id = app.db.entries[0].id;
        app.selected = Some(id);
        step(&mut app, vec![key(egui::Key::F2, egui::Modifiers::NONE)]);
        step(&mut app, vec![]);
        step(&mut app, vec![egui::Event::Text("-bis".into())]);
        step(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        step(&mut app, vec![]);
        assert!(app.renaming.is_none(), "Entrée valide le renommage");
        assert_eq!(app.db.get(id).unwrap().name, "SRV-HV-01-bis");
        assert!(app.tabs.iter().all(|t| !t.is_session()), "Entrée ne lance pas la connexion");
    }

    #[test]
    fn renommer_un_dossier_le_garde_ouvert() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.db.entries[0].folder = "Clients/Acme/Paris".into();
        app.open_folders = ["Clients", "Clients/Acme", "Clients/Acme/Paris"].map(String::from).into();
        app.rename_folder("Clients/Acme", "Clients/Beta");
        assert_eq!(app.db.entries[0].folder, "Clients/Beta/Paris");
        assert_eq!(app.open_folders, ["Clients", "Clients/Beta", "Clients/Beta/Paris"].map(String::from).into());
    }

    /// Ctrl+L vide l'écran d'un terminal : le coffre et la palette n'y touchent pas.
    #[test]
    fn raccourcis_laisses_a_la_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let id = egui::Id::unique("session-test");
        app.ctx.memory_mut(|m| m.request_focus(id));
        crate::session::take_keyboard(&app.ctx, id);
        assert!(crate::session::keyboard_taken(&app.ctx));
        step(&mut app, vec![key(egui::Key::K, egui::Modifiers::CTRL)]);
        assert!(app.palette.is_none(), "Ctrl+K va au serveur");
        app.ctx.memory_mut(|m| m.surrender_focus(id));
        assert!(!crate::session::keyboard_taken(&app.ctx), "sans focus, les raccourcis reviennent");
        step(&mut app, vec![key(egui::Key::K, egui::Modifiers::CTRL)]);
        assert!(app.palette.is_some());
    }

    /// Milieu du texte affiché, pour cliquer dessus.
    fn text_at(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().trim_start_matches(|c: char| !c.is_ascii() && !c.is_alphabetic()) == text => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("« {text} » n'est pas à l'écran"))
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }

    #[test]
    fn glisser_une_fiche_dans_un_dossier() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.db.entries[1].folder = "Clients".into();
        let out = step(&mut app, vec![]);
        let (from, to) = (text_at(&out, "SRV-HV-01"), text_at(&out, "Clients"));
        step(&mut app, vec![egui::Event::PointerMoved(from)]);
        step(&mut app, vec![button(from, true)]);
        step(&mut app, vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
        step(&mut app, vec![egui::Event::PointerMoved(to)]);
        step(&mut app, vec![button(to, false)]);
        assert_eq!(app.db.entries[0].folder, "Clients");
    }

    /// Déplacer ou mettre en favori pendant l'édition ne doit pas être annulé à l'enregistrement.
    #[test]
    fn editeur_garde_les_changements_de_l_arbre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let id = app.db.entries[0].id;
        app.edit(id);
        let i = app.active;
        app.db.entries[0].favorite = true;
        app.db.entries[0].folder = "Clients".into();
        let Some(Tab::Editor(ed)) = app.tabs.get_mut(i) else { panic!("éditeur attendu") };
        ed.entry.host = "192.0.2.9".into();
        app.save_editor(i);
        let e = app.db.get(id).unwrap();
        assert_eq!((e.favorite, e.folder.as_str(), e.host.as_str()), (true, "Clients", "192.0.2.9"));
    }

    fn click(app: &mut HublotApp, text: &str) {
        let out = step(app, vec![]);
        let pos = text_at(&out, text);
        step(app, vec![egui::Event::PointerMoved(pos)]);
        step(app, vec![button(pos, true)]);
        step(app, vec![button(pos, false)]);
    }

    #[test]
    fn accueil_puis_hublot() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.welcome = Some(Welcome::new(Page::Intro));
        click(&mut app, "Continuer");
        assert_eq!(app.welcome.as_ref().map(|w| w.page), Some(Page::Rdm));
        click(&mut app, "Passer cette étape");
        assert!(app.welcome.is_none());
        // Le carnet est écrit : l'accueil ne revient pas au démarrage suivant.
        app.demo = false;
        app.db_path = dir.path().join("neuf.json");
        app.finish_welcome();
        assert!(app.db_path.exists());
    }

    /// Export avec un mot de passe lisible et un autre chiffré par RDM.
    #[test]
    fn assistant_reprend_connexions_et_mots_de_passe() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.db = Database::default();
        app.vault = Some(Vault::create(&dir.path().join("coffre-test.bin"), "maitre-fictif").unwrap());
        let file = dir.path().join("export.rdm");
        let rdm = r#"<ArrayOfConnection>
            <Connection><ConnectionType>RDPConfigured</ConnectionType><Name>A</Name><Group>Clients\Acme</Group><Url>192.0.2.1</Url><Password>fictif-1</Password></Connection>
            <Connection><ConnectionType>RDPConfigured</ConnectionType><Name>B</Name><Url>192.0.2.2</Url><SafePassword>xxxx</SafePassword></Connection>
        </ArrayOfConnection>"#;
        std::fs::write(&file, rdm).unwrap();
        app.open_migration();
        app.welcome.as_mut().unwrap().import = Some(crate::import_ui::ImportState::start(&app.ctx, file));
        let limit = Instant::now() + Duration::from_secs(10);
        while app.welcome.as_ref().unwrap().import.as_ref().unwrap().result.is_none() {
            assert!(Instant::now() < limit, "export jamais lu");
            std::thread::sleep(Duration::from_millis(10));
            step(&mut app, vec![]);
        }
        click(&mut app, "Importer");
        assert_eq!(app.db.entries.len(), 2);
        let v = app.vault.as_ref().unwrap();
        assert_eq!(v.get(app.db.entries[0].id), Some("fictif-1"));
        assert_eq!(hublot_core::rdm::wanted(&app.db, v), [app.db.entries[1].id]);
        // L'étape 3 devient disponible pour la fiche restante.
        text_at(&step(&mut app, vec![]), "Récupérer dans RDM");
    }

    #[test]
    fn groupe_cree_puis_lance() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        for e in &mut app.db.entries {
            e.folder = "Clients".into();
        }
        app.new_group("Clients", vec![]);
        // Une fenêtre se mesure puis se recentre pendant ses premières images.
        for _ in 0..4 {
            step(&mut app, vec![]);
        }
        // La seconde cochée s'ouvre en second.
        let rows = ["Portail", "SRV-HV-01"];
        for name in rows {
            let out = step(&mut app, vec![]);
            // Dernier texte trouvé : celui de la fenêtre, dessinée par-dessus l'arbre.
            let pos = out.shapes.iter().rev().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == name => Some(t.visual_bounding_rect().center()),
                _ => None,
            });
            let pos = pos.expect("fiche proposée");
            step(&mut app, vec![egui::Event::PointerMoved(pos)]);
            step(&mut app, vec![button(pos, true)]);
            step(&mut app, vec![button(pos, false)]);
        }
        click(&mut app, "Enregistrer");
        let ids: Vec<Uuid> = rows.iter().map(|n| app.db.entries.iter().find(|e| e.name == *n).unwrap().id).collect();
        assert_eq!(app.db.groups.len(), 1);
        assert_eq!((app.db.groups[0].name.as_str(), &app.db.groups[0].entries), ("Régie Clients", &ids));
        // Assez d'images pour que le clic précédent ne compte pas dans le double-clic.
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        let pos = text_at(&step(&mut app, vec![]), "Régie Clients");
        step(&mut app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            step(&mut app, vec![button(pos, pressed)]);
        }
        // Mode démo : chaque connexion est simulée et annoncée.
        let mut seen = String::new();
        for _ in 0..6 {
            for s in step(&mut app, vec![]).shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    seen.push_str(t.galley.text());
                }
            }
        }
        for n in rows {
            assert!(seen.contains(&format!("connexion à {n} simulée")), "{n} : {seen}");
        }
    }

    /// Coffre verrouillé : demandé une seule fois, et un refus arrête tout le groupe.
    #[test]
    fn groupe_attend_le_coffre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.vault_path = dir.path().join("coffre-test.bin");
        Vault::create(&app.vault_path, "maitre-fictif").unwrap();
        for e in &mut app.db.entries {
            e.credentials = CredentialMode::Stored;
        }
        let g = hublot_core::LaunchGroup {
            id: Uuid::new_v4(),
            name: "G".into(),
            folder: String::new(),
            entries: app.db.entries.iter().map(|e| e.id).collect(),
        };
        app.db.upsert_group(g.clone());
        app.demo = false;
        app.launch_group(g.id);
        app.poll_launch_queue();
        assert!(app.vault_dialog.is_some());
        app.poll_launch_queue();
        assert_eq!(app.pending_connect, Some(g.entries[0]), "la seconde fiche attend");
        app.vault_dialog = None;
        app.cancel_launch();
        app.poll_launch_queue();
        assert!(app.vault_dialog.is_none() && app.tabs.is_empty());
    }

    /// Les modèles s'enregistrent depuis les champs, se relancent d'un clic et survivent au redémarrage.
    #[test]
    fn modele_de_scan_enregistre_puis_relance() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.open_scanner();
        step(&mut app, vec![]);
        click(&mut app, "+ Enregistrer ces champs comme modèle");
        for _ in 0..4 {
            step(&mut app, vec![]);
        }
        step(&mut app, vec![egui::Event::Text("Client A".into())]);
        click(&mut app, "Enregistrer");
        let saved = app.db.settings.scan_templates.clone();
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].name.as_str(), saved[0].ranges.as_str()), ("Client A", "192.168.10.0/24"));
        app.db.settings.scan_templates[0].ranges = "10.9.8.0/30".into();
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Client A");
        let out = step(&mut app, vec![]);
        text_at(&out, "10.9.8.0/30");
        assert!(out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().starts_with("Démo : résultats fictifs"))));
    }

    /// Position du bord entre la barre latérale et les documents, en points.
    fn side_edge(app: &HublotApp) -> f32 {
        let f = app.dock.main_surface().iter().find_map(|n| {
            if let egui_dock::Node::Horizontal(s) = n {
                Some(s.fraction * s.rect.width())
            } else {
                None
            }
        });
        f.expect("barre latérale séparée")
    }

    /// La barre latérale garde sa place et sa largeur, quoi qu'on ouvre ou ferme.
    #[test]
    fn barre_laterale_fixe() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        // Séparateur tiré de 120 points vers la droite.
        let from = egui::pos2(side_edge(&app), 400.0);
        let to = from + egui::vec2(120.0, 0.0);
        step(&mut app, vec![egui::Event::PointerMoved(from)]);
        step(&mut app, vec![button(from, true)]);
        for i in 1..=6 {
            step(&mut app, vec![egui::Event::PointerMoved(from + egui::vec2(20.0 * i as f32, 0.0))]);
        }
        step(&mut app, vec![button(to, false)]);
        step(&mut app, vec![]);
        let chosen = side_edge(&app);
        assert!((chosen - to.x).abs() < 6.0, "{chosen} au lieu de {}", to.x);
        // Ouvrir puis fermer toutes les pages, y compris par la croix de l'onglet.
        app.open_tab(Tab::Settings);
        app.open_tab(Tab::Tools);
        step(&mut app, vec![]);
        app.close_tab(0);
        step(&mut app, vec![]);
        app.close_tab(0);
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        assert!((side_edge(&app) - chosen).abs() < 2.0, "après fermeture : {}", side_edge(&app));
        // Deux zones de documents, puis une seule.
        app.open_tab(Tab::Settings);
        app.open_tab(Tab::Tools);
        step(&mut app, vec![]);
        let key = app.tab_keys[1];
        crate::dock::remove_pane(&mut app.dock, &crate::dock::Pane::Doc(key));
        app.dock.main_surface_mut().split_right(egui_dock::NodeIndex::root(), 0.6, vec![crate::dock::Pane::Doc(key)]);
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        app.close_tab(1);
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        assert!((side_edge(&app) - chosen).abs() < 2.0, "après une zone fermée : {}", side_edge(&app));
        // Placée à droite, elle y reste quand la dernière page se ferme.
        use crate::dock::Pane;
        let mut d = egui_dock::DockState::new(vec![Pane::Doc(app.tab_keys[0])]);
        d.main_surface_mut().split_right(egui_dock::NodeIndex::root(), 0.7, vec![Pane::Side(crate::sidebar::SidePane::Tree)]);
        app.dock = d;
        step(&mut app, vec![]);
        app.close_tab(0);
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        let leaves: Vec<_> = app.dock.iter_leaves().map(|(_, l)| l.tabs()[0]).collect();
        assert_eq!(leaves, [Pane::Home, Pane::Side(crate::sidebar::SidePane::Tree)]);
        assert!((1280.0 - side_edge(&app) - chosen).abs() < 4.0, "à droite : {}", 1280.0 - side_edge(&app));
    }

    #[test]
    fn reglages_par_categories() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.open_tab(Tab::Settings);
        step(&mut app, vec![]);
        for (page, inside) in [
            ("Connexions", "Commandes d'ouverture externe"),
            ("Mots de passe", "Bitwarden"),
            ("Sauvegardes", "Ajouter une destination"),
            ("Système", "Veille"),
            ("Supervision", "Ajouter un serveur"),
            ("Performances", "Lancer le benchmark"),
            ("Apparence", "Thème"),
        ] {
            // « Connexions » est aussi le titre du volet : on vise la dernière, dans la page.
            let out = step(&mut app, vec![]);
            let pos = out.shapes.iter().rev().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == page && t.pos.x > 320.0 => Some(t.visual_bounding_rect().center()),
                _ => None,
            });
            let pos = pos.expect(page);
            step(&mut app, vec![egui::Event::PointerMoved(pos)]);
            step(&mut app, vec![button(pos, true)]);
            step(&mut app, vec![button(pos, false)]);
            text_at(&step(&mut app, vec![]), inside);
        }
    }

    /// Seules les lignes visibles sont dessinées, même avec un gros carnet.
    #[test]
    fn arbre_dessine_seulement_le_visible() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let few = step(&mut app, vec![]).shapes.len();
        for i in 0..3000 {
            app.db.entries.push(Entry::new(format!("SRV-{i:05}"), Protocol::Rdp));
        }
        let many = step(&mut app, vec![]).shapes.len();
        assert!(many < few + 400, "{few} puis {many} formes");
    }

    /// Temps d'une image, arbre entièrement déplié. À lancer en version optimisée :
    /// `cargo test --release -- --ignored --nocapture mesure`.
    #[test]
    #[ignore = "mesure, sans critère de réussite"]
    fn mesure_image_arbre() {
        for n in [150, 5000] {
            let dir = tempfile::tempdir().unwrap();
            let mut app = drawn_app(dir.path());
            for i in 0..n {
                let mut e = Entry::new(format!("SRV-{i:05}"), Protocol::Rdp);
                e.folder = format!("Clients/Client {:02}/Site {}", i % 40, i % 5);
                e.host = format!("10.0.{}.{}", i / 250, i % 250);
                app.db.entries.push(e);
            }
            app.expand_all();
            for filter in ["", "srv 12"] {
                app.filter = filter.into();
                step(&mut app, vec![]);
                let t = Instant::now();
                for _ in 0..20 {
                    let out = step(&mut app, vec![]);
                    app.ctx.tessellate(out.shapes, 1.0);
                }
                println!("{n} fiches, filtre « {filter} » : {:.2} ms par image", t.elapsed().as_secs_f64() * 50.0);
            }
        }
    }

    #[test]
    fn un_seul_onglet_par_entree() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let (rdp, web) = (app.db.entries[0].id, app.db.entries[1].id);
        // Double-clic = un clic (fiche) puis la connexion.
        app.preview(rdp);
        app.connect(rdp);
        assert_eq!(app.tabs.len(), 1, "la session remplace la fiche");
        assert!(app.tabs[0].is_session());
        // Recliquer ou se reconnecter ramène à la session ouverte.
        app.preview(rdp);
        app.connect(rdp);
        app.show_entry(rdp);
        assert_eq!(app.tabs.len(), 1);
        assert!(app.tabs[0].is_session());
        // Une autre entrée a son propre onglet, sans toucher à la session.
        app.preview(web);
        assert_eq!((app.tabs.len(), app.active), (2, 1));
        app.connect(web);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs.iter().all(Tab::is_session));
        app.preview(rdp);
        assert_eq!(app.active, 0);
        // Supprimer l'entrée ferme aussi sa session.
        app.delete(rdp);
        assert_eq!(app.tabs.len(), 1);
    }

    // ---------- Supervision ----------

    use crate::supervision::state::{tests as sup, Data, Health};
    use crate::supervision::{now, view::Section};
    use hublot_core::supervision::{Config, ServerKind};

    fn shown(out: &egui::FullOutput) -> String {
        let text =
            |s: &egui::epaint::ClippedShape| if let egui::Shape::Text(t) = &s.shape { t.galley.text().to_string() } else { String::new() };
        out.shapes.iter().map(text).collect::<Vec<_>>().join("\n")
    }

    /// Un Zabbix qui vient de répondre : SRV-HV-01 (192.0.2.1) y a un problème haut.
    fn supervised(dir: &std::path::Path) -> (HublotApp, Uuid) {
        let mut app = drawn_app(dir);
        app.db.entries[1].host = "192.0.2.50".into();
        let z = sup::server("zbx", "");
        let id = z.id;
        app.supervision.config.servers.push(z);
        app.vault = Some(sup::coffre(&[id]).1);
        let problems = vec![sup::problem("1", 4, now() - 600), sup::problem("8", 2, now() - 60)];
        app.supervision.feed(id, Data::Zabbix(sup::snap(vec![sup::host("1", "192.0.2.1")], problems)), now());
        app.supervision.dirty = true;
        app.background(&app.ctx.clone());
        (app, id)
    }

    fn double_click(app: &mut HublotApp, text: &str) -> String {
        for _ in 0..60 {
            step(app, vec![]);
        }
        let pos = text_at(&step(app, vec![]), text);
        step(app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            step(app, vec![button(pos, pressed)]);
        }
        (0..6).map(|_| shown(&step(app, vec![]))).collect()
    }

    #[test]
    fn supervision_invisible_sans_serveur() {
        let dir = tempfile::tempdir().unwrap();
        for (mut app, expected) in [(drawn_app(dir.path()), false), (supervised(dir.path()).0, true)] {
            let out = step(&mut app, vec![]);
            let menu = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == theme::ic::MENU => Some(t.visual_bounding_rect().center()),
                _ => None,
            });
            let pos = menu.expect("menu");
            step(&mut app, vec![egui::Event::PointerMoved(pos)]);
            step(&mut app, vec![button(pos, true)]);
            step(&mut app, vec![button(pos, false)]);
            let text = shown(&step(&mut app, vec![]));
            assert!(text.contains("Multi-ping") && text.contains("Supervision") == expected, "{text}");
        }
    }

    #[test]
    fn supervision_problemes_et_double_clic() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = supervised(dir.path());
        app.open_supervision(Section::Problems);
        let text = shown(&step(&mut app, vec![]));
        assert!(text.contains("2 problèmes") && text.contains("Panne 4") && text.contains("Haut"), "{text}");
        assert!(double_click(&mut app, "Panne 4").contains("connexion à SRV-HV-01 simulée"));
        assert!(double_click(&mut app, "Panne 2").contains("Aucune fiche ne correspond"));
        // Liste vide : « Aucun problème » seulement si tous les serveurs sont connus.
        app.supervision.feed(id, Data::Zabbix(sup::snap(vec![], vec![])), now());
        app.background(&app.ctx.clone());
        assert!(shown(&step(&mut app, vec![])).contains("Aucun problème"));
        let silent = sup::server("muet", "");
        app.supervision.config.servers.push(silent);
        app.supervision.dirty = true;
        app.background(&app.ctx.clone());
        let text = shown(&step(&mut app, vec![]));
        assert!(!text.contains("Aucun problème") && text.contains("muet : état inconnu"), "{text}");
    }

    #[test]
    fn verrouiller_rend_tout_inconnu() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = supervised(dir.path());
        let e = app.db.entries[0].id;
        assert_eq!(app.supervision.states[&e].health, Health::Problem(4));
        app.open_supervision(Section::Problems);
        step(&mut app, vec![key(egui::Key::L, egui::Modifiers::CTRL)]);
        assert_eq!(app.supervision.states[&e].health, Health::Unknown);
        let text = shown(&step(&mut app, vec![]));
        assert!(text.contains("coffre verrouillé") && !text.contains("à jour"), "{text}");
        // Verrouillage automatique : même règle.
        let (mut app, _) = supervised(dir.path());
        let Some(old) = Instant::now().checked_sub(AUTO_LOCK) else { return };
        app.last_activity = old;
        app.background(&app.ctx.clone());
        assert!(app.vault.is_none());
        assert_eq!(app.supervision.states[&app.db.entries[0].id].health, Health::Unknown);
    }

    #[test]
    fn supervision_grosse_liste_fluide() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = supervised(dir.path());
        app.open_supervision(Section::Problems);
        let few = step(&mut app, vec![]).shapes.len();
        let problems = (0..500).map(|i| sup::problem("1", (i % 6) as u8, i)).collect();
        app.supervision.feed(id, Data::Zabbix(sup::snap(vec![sup::host("1", "192.0.2.1")], problems)), now());
        app.background(&app.ctx.clone());
        let out = step(&mut app, vec![]);
        assert!(shown(&out).contains("500 problèmes"));
        assert!(out.shapes.len() < few + 700, "{few} puis {} formes", out.shapes.len());
    }

    /// Fenêtre à sa taille minimale : la dernière colonne reste à l'écran.
    #[test]
    fn supervision_fenetre_etroite() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = supervised(dir.path());
        let problems = (0..60).map(|i| sup::problem("1", (i % 6) as u8, i)).collect();
        app.supervision.feed(id, Data::Zabbix(sup::snap(vec![sup::host("1", "192.0.2.1")], problems)), now());
        app.background(&app.ctx.clone());
        app.open_supervision(Section::Problems);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 440.0));
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = app.ctx.clone().run_ui(input, |ui| app.draw(ui));
            out.textures_delta.clear();
            let x = text_at(&out, "Depuis").x;
            assert!(x < 740.0, "colonne « Depuis » hors de l'écran : {x}");
        }
    }

    /// Un dashboard a un onglet sans fiche : rien ne doit s'y tromper.
    #[test]
    fn dashboard_dans_un_onglet() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = supervised(dir.path());
        let url = "https://grafana.exemple.test/d/a/reseau";
        app.open_dashboard(url, "Réseau du siège");
        app.open_tab(Tab::Tools);
        app.open_dashboard(url, "Réseau du siège");
        let Some(Tab::Session(page)) = app.tabs.get(app.active) else { panic!("onglet") };
        assert!(matches!(&page.kind, crate::session::SessionKind::Web(w) if w.restricted), "presse-papiers interdit au dashboard");
        assert_eq!((app.tabs.len(), app.active), (2, 0));
        assert_eq!(crate::tabs::tab_title(&app, &app.tabs[0]).1, "Réseau du siège");
        let id = app.tabs[0].entry_id().unwrap();
        app.open_supervision(Section::Dashboards);
        step(&mut app, vec![]);
        app.active = 0;
        for k in [egui::Key::Enter, egui::Key::F2, egui::Key::Delete] {
            app.selected = Some(id);
            step(&mut app, vec![key(k, egui::Modifiers::NONE)]);
        }
        app.connect(id);
        app.focus_entry(id);
        assert!(app.renaming.is_none() && app.confirm_delete.is_none() && app.tabs[0].is_session());
        // Ni le dashboard ni l'onglet Supervision ne sont enregistrés dans la disposition.
        app.demo = false;
        app.write_layout();
        let saved = std::fs::read_to_string(crate::layout::path_for(&app.db_path)).unwrap();
        assert!(!saved.contains(&id.to_string()) && !saved.contains("Supervision") && saved.contains("Tools"));
        app.load_layout();
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        assert!(app.tabs.iter().any(|t| matches!(t, Tab::Tools)) && !app.tabs.iter().any(Tab::is_session));
    }

    /// Ouvre le coffre par la fenêtre, comme à la main.
    fn unlock(app: &mut HublotApp) {
        app.vault = None;
        app.vault_dialog = Some(VaultDialog::new(Mode::Unlock));
        for _ in 0..4 {
            step(app, vec![]);
        }
        step(app, vec![egui::Event::Text("maitre-fictif".into())]);
        click(app, "Valider");
        let limit = Instant::now() + Duration::from_secs(20);
        while app.vault.is_none() {
            assert!(Instant::now() < limit, "coffre jamais ouvert");
            std::thread::sleep(Duration::from_millis(10));
            step(app, vec![]);
        }
    }

    #[test]
    fn jetons_gardes_a_l_ouverture_du_coffre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let z = sup::server("zbx", "");
        let (server, orphan) = (z.id, Uuid::new_v4());
        let mut v = Vault::create(&app.vault_path, "maitre-fictif").unwrap();
        for id in [server, orphan, app.db.entries[0].id] {
            v.set(id, sup::JETON).unwrap();
        }
        drop(v);
        // Configuration illisible : on ne sait pas ce qui est orphelin.
        std::fs::write(dir.path().join("supervision.json"), "{abîmé").unwrap();
        app.load_supervision();
        app.demo = false;
        unlock(&mut app);
        assert_eq!(app.vault.as_ref().unwrap().len(), 3);
        assert!(!app.commit_supervision(Config::default()));
        assert_eq!(std::fs::read_to_string(dir.path().join("supervision.json")).unwrap(), "{abîmé", "jamais écrasé");
        // Lisible : seul le vrai orphelin part.
        app.supervision.unreadable = false;
        app.supervision.config.servers.push(z);
        unlock(&mut app);
        let v = app.vault.as_ref().unwrap();
        assert!(v.len() == 2 && v.get(server).is_some() && v.get(orphan).is_none());
    }

    #[test]
    fn serveur_ajoute_puis_supprime() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        Vault::create(&app.vault_path, "maitre-fictif").unwrap();
        app.settings_page = crate::settings_ui::SettingsPage::Supervision;
        app.open_tab(Tab::Settings);
        step(&mut app, vec![]);
        click(&mut app, "Ajouter un serveur");
        click(&mut app, "Enregistrer");
        assert!(shown(&step(&mut app, vec![])).contains("Donne un nom à ce serveur."), "erreur à côté du champ");
        app.supervision.settings.form =
            Some(crate::supervision::settings::Form::filled("Zabbix Acme", "http://zbx.exemple.test/", sup::JETON));
        let text = shown(&step(&mut app, vec![]));
        assert!(text.contains("Le jeton circule en clair : utilise https:// dès que possible."));
        assert!(!text.contains(sup::JETON), "jeton masqué");
        click(&mut app, "Enregistrer");
        assert!(app.vault_dialog.is_some() && app.supervision.settings.form.is_some(), "coffre demandé, saisie gardée");
        unlock(&mut app);
        assert!(app.supervision.settings.form.is_none() && app.supervision.config.servers.len() == 1);
        let id = app.supervision.config.servers[0].id;
        assert_eq!(app.vault.as_ref().unwrap().get(id), Some(sup::JETON));
        for f in std::fs::read_dir(dir.path()).unwrap().flatten().filter(|f| f.path().is_file()) {
            let bytes = std::fs::read(f.path()).unwrap();
            assert!(!bytes.windows(sup::JETON.len()).any(|w| w == sup::JETON.as_bytes()), "jeton dans {:?}", f.file_name());
        }
        assert_eq!(Config::load(&dir.path().join("supervision.json")).unwrap(), app.supervision.config);
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Supprimer…");
        for _ in 0..4 {
            step(&mut app, vec![]);
        }
        assert_eq!(app.supervision.config.servers.len(), 1, "confirmation demandée");
        click(&mut app, "Supprimer le serveur");
        assert!(app.supervision.config.servers.is_empty() && app.vault.as_ref().unwrap().get(id).is_none());
    }

    #[test]
    fn dossier_renomme_suivi_par_le_serveur() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = supervised(dir.path());
        app.demo = false;
        app.supervision.config.servers[0].folder = "Clients/Acme".into();
        app.db.entries[0].folder = "Clients/Acme".into();
        app.rename_folder("Clients/Acme", " Clients / Beta ");
        let saved = Config::load(&dir.path().join("supervision.json")).unwrap();
        assert_eq!(saved.servers[0].folder, "Clients/Beta");
        app.refresh_supervision();
        assert_eq!(app.supervision.states[&app.db.entries[0].id].health, Health::Problem(4));
    }

    #[test]
    fn hote_choisi_dans_la_fiche() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, id) = supervised(dir.path());
        let hosts = vec![sup::host("1", "192.0.2.1"), sup::host("2", "192.0.2.1")];
        app.supervision.feed(id, Data::Zabbix(sup::snap(hosts, vec![])), now());
        app.background(&app.ctx.clone());
        let e = app.db.entries[0].id;
        app.show_entry(e);
        click(&mut app, "Hôte 2 · zbx");
        assert_eq!(app.supervision.config.links[0].hostid, "2");
        assert_eq!(app.supervision.states[&e].health, Health::Ok);
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Oublier l'hôte choisi");
        assert!(app.supervision.config.links.is_empty() && app.supervision.states[&e].health == Health::Choose);
    }

    #[test]
    fn supervision_grafana_et_playlist() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = supervised(dir.path());
        let mut g = sup::server("graf", "");
        g.kind = ServerKind::Grafana;
        let id = g.id;
        app.supervision.config.servers.push(g);
        let board = |t: &str| hublot_core::supervision::grafana::Dashboard {
            uid: t.into(),
            title: t.into(),
            folder: "Siège".into(),
            url: format!("https://graf.exemple.test/d/{t}"),
        };
        app.supervision.feed(id, Data::Grafana(vec![board("Disques"), board("Liens")]), now());
        app.background(&app.ctx.clone());
        app.open_supervision(Section::Tv);
        step(&mut app, vec![]);
        click(&mut app, "Ajouter Problèmes");
        click(&mut app, "Ajouter un dashboard");
        for _ in 0..4 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Liens");
        use hublot_core::supervision::TvContent;
        assert!(matches!(&app.supervision.config.tv[..], [a, b]
            if a.content == TvContent::Problems && matches!(&b.content, TvContent::Dashboard { title, .. } if title == "Liens")));
        app.open_supervision(Section::Dashboards);
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Disques");
        step(&mut app, vec![]);
        assert!(app.tabs[app.active].is_session());
        // Le rouvrir depuis la liste ramène au même onglet.
        app.open_supervision(Section::Dashboards);
        for _ in 0..60 {
            step(&mut app, vec![]);
        }
        let tabs = app.tabs.len();
        click(&mut app, "Disques");
        step(&mut app, vec![]);
        assert!(app.tabs[app.active].is_session() && app.tabs.len() == tabs);
    }
}
