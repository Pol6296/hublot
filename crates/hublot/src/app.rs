//! État de l'application et actions ; l'affichage vit dans les modules voisins
//! (sidebar, tabs, palette, statusbar…), chacun en `impl HublotApp`.
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::applog;
use hublot_core::external::safe_target;
use hublot_core::shared::Effective;
use hublot_core::ssh::Target;
use hublot_core::{launch, store, CredentialMode, Database, Entry, EntryStatus, Item, OpenMode, Protocol, Spot, Vault};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::editor::Editor;
use crate::sysmon::SysMon;
use crate::toast::Toasts;
use crate::tools_ui::ToolsState;
use crate::vault_ui::{Mode, Outcome, VaultDialog};
use crate::welcome::{Page, Welcome};
use crate::{capture, demo, theme};

/// Durée d'affichage d'un mot de passe en clair, comme pour sa copie.
pub const SECRET_SHOWN: std::time::Duration = std::time::Duration::from_secs(30);

/// Un onglet de la zone centrale.
pub enum Tab {
    Entry(Uuid),
    Editor(Box<Editor>),
    Tools,
    Settings,
    Import(Box<crate::import_ui::ImportState>),
    MultiPing(Box<crate::netui::MultiPingState>),
    Scanner(Box<crate::netui::ScannerState>),
    Journal(Box<crate::journal_ui::JournalState>),
    Log(Box<crate::log_ui::LogState>),
    Report(Box<crate::report_ui::ReportState>),
    Dashboard,
    /// Contacts, contrat et consignes d'un client.
    Client(Box<crate::client_ui::ClientPage>),
    Wiki,
    /// Notes de chaque version.
    Versions,
    /// Santé d'une iLO ou d'une iDRAC.
    Health(Box<crate::health_ui::HealthHost>),
    /// Session affichée dans Hublot (RDP, SSH, VNC, PowerShell, Web).
    Session(Box<crate::session::Session>),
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

    /// Fiche du serveur avec lequel cet onglet dialogue.
    pub fn server(&self) -> Option<Uuid> {
        match self {
            Tab::Session(s) => Some(s.entry_id),
            Tab::Health(h) => Some(h.entry_id()),
            _ => None,
        }
    }

    pub fn same_kind(&self, other: &Tab) -> bool {
        match (self, other) {
            (Tab::Entry(a), Tab::Entry(b)) => a == b,
            (Tab::Editor(a), Tab::Editor(b)) => a.entry.id == b.entry.id,
            (Tab::Tools, Tab::Tools)
            | (Tab::Settings, Tab::Settings)
            | (Tab::Wiki, Tab::Wiki)
            | (Tab::Versions, Tab::Versions)
            | (Tab::Dashboard, Tab::Dashboard) => true,
            (Tab::Client(a), Tab::Client(b)) => a.folder == b.folder,
            (Tab::Health(a), Tab::Health(b)) => a.entry_id() == b.entry_id(),
            (Tab::MultiPing(_), Tab::MultiPing(_)) | (Tab::Scanner(_), Tab::Scanner(_)) => true,
            (Tab::Journal(_), Tab::Journal(_)) | (Tab::Log(_), Tab::Log(_)) | (Tab::Report(_), Tab::Report(_)) => true,
            _ => false,
        }
    }
}

/// Ce qu'une demande de connexion ouvre ; retenu pendant l'attente du coffre, de Bitwarden ou du VPN.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Selon le réglage de la fiche.
    Usual,
    /// Dans le client de Windows.
    External,
    /// Relevé de santé d'une carte de gestion.
    Health,
}

/// Ce qui empêche de prendre un compte sans rien demander.
pub enum Shut {
    Vault,
    Bitwarden,
    Why(String),
}

/// Résultat d'un lancement fait dans un thread.
pub struct Launched {
    pub name: String,
    pub result: Result<(), String>,
}

/// Ce que la fenêtre « Supprimer » propose d'effacer.
#[derive(Clone)]
pub struct Removal {
    pub entries: Vec<Uuid>,
    /// Dossier supprimé avec tout son contenu ; `entries` est alors la liste de ses fiches.
    pub folder: Option<String>,
}

pub struct HublotApp {
    pub db: Database,
    pub db_path: PathBuf,
    pub vault: Option<Vault>,
    pub vault_path: PathBuf,
    /// Clés Windows Hello ; simulées dans les essais.
    pub hello: std::sync::Arc<dyn hublot_core::hello::Signer>,
    pub hello_state: crate::hello_ui::HelloState,
    pub vault_dialog: Option<VaultDialog>,
    /// Connexion demandée pendant que le coffre était verrouillé.
    pub pending_connect: Option<(Uuid, Way)>,
    /// Récupération des mots de passe RDM demandée avant l'ouverture du coffre.
    pub pending_rdm: bool,
    pub rdm: Option<crate::rdm_ui::RdmDialog>,
    pub rdm_access: crate::rdm_ui::RdmAccess,
    /// Mot de passe à copier une fois le coffre ouvert.
    pub pending_copy: Option<Uuid>,
    pub pending_show: Option<Uuid>,
    /// Fiche dont le mot de passe est affiché en clair, et depuis quand.
    pub shown_secret: Option<(Uuid, std::time::Instant)>,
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
    /// Onglet à faire défiler jusqu'à l'écran, puis sa place dans la barre.
    pub tab_reveal: Option<u64>,
    pub tab_seen: Option<egui::Rect>,
    pub show_status_bar: bool,
    /// Accueil du premier démarrage ou assistant de migration, à la place de l'interface.
    pub welcome: Option<Welcome>,
    /// Premier démarrage : la langue reste à choisir.
    pub ask_language: bool,
    /// Carnet chiffré en attente du mot de passe maître.
    pub locked_notebook: Option<crate::notebook_ui::LockedNotebook>,
    pub protection: crate::notebook_ui::Protection,
    pub diagnosis: Option<crate::diag_ui::Diagnosis>,
    pub dashboard: crate::dashboard_ui::Dashboard,
    pub certs: crate::certs::Certs,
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
    /// Le volet « Outils » est devant : la page des outils ne répète pas son menu.
    pub tools_in_front: bool,
    /// Disposition complète, pendant que la colonne de gauche est masquée.
    pub column_hidden: Option<egui_dock::DockState<crate::dock::Pane>>,
    /// Agrandissement déjà appliqué, en pour cent.
    zoom_seen: u16,
    pub wiki: crate::wiki_ui::WikiState,
    pub folder_rename: Option<(String, String)>,
    pub group_editor: Option<crate::groups::GroupEditor>,
    pub launch_queue: crate::groups::LaunchQueue,
    /// Sessions de la dernière fois, proposées au démarrage.
    pub resume: Option<crate::resume_ui::Resume>,
    /// Dernières sessions notées dans la disposition.
    pub sessions_kept: Vec<Uuid>,
    /// Anciennes copies du carnet proposées à la suppression.
    /// Modification de plusieurs fiches, et de quoi annuler la dernière.
    pub bulk: Option<crate::bulk_ui::BulkEdit>,
    pub bulk_undo: Option<hublot_core::bulk::Undo>,
    pub pending_undo: bool,
    pub former: Option<crate::former_ui::Former>,
    pub discreet: crate::discreet::Discreet,
    /// Dernière suppression, tant qu'elle peut être annulée.
    pub deleted: Option<hublot_core::removal::Removed>,
    pub cleanup: Option<Vec<hublot_core::copies::OldCopy>>,
    pub copies_seen: Option<(Instant, Vec<hublot_core::copies::OldCopy>)>,
    /// Dossier dont on modifie l'icône et la couleur.
    pub folder_look: Option<(String, hublot_core::FolderMeta)>,
    /// Fiche dont l'enregistrement ferait perdre la signature du `.rdp`, et clés en cause.
    pub signature_prompt: Option<(Uuid, Vec<String>)>,
    /// Éditeur à fermer malgré une saisie en cours.
    pub unsaved_prompt: Option<Uuid>,
    /// Fermeture à confirmer, case « Ne plus demander », et départ déjà accepté.
    pub closing: Option<crate::closing::Closing>,
    pub closing_never: bool,
    pub leaving: bool,
    pub updates: crate::update_ui::UpdateState,
    /// Sauvegardes planifiées en cours et dernier contrôle.
    pub backups: crate::backup_ui::BackupState,
    /// Images d'icônes importées, chargées en textures.
    pub icon_cache: crate::icon_ui::IconCache,
    pub confirm_delete: Option<Removal>,
    /// Fiches choisies ensemble dans l'arbre (Maj+clic), dans son ordre.
    pub marks: Vec<Uuid>,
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
    /// Compte partagé en cours d'édition.
    pub account_editor: Option<crate::accounts_ui::AccountEditor>,
    /// Regroupement demandé avant l'ouverture du coffre.
    pub pending_regroup: bool,
    pub regroup: Option<crate::regroup_ui::Regroup>,
    pub restore: Option<crate::restore_ui::Restore>,
    /// Commande à envoyer à plusieurs sessions SSH.
    pub broadcast: Option<crate::broadcast::Broadcast>,
    /// Dossier dont on modifie les réglages repris par ses fiches.
    pub folder_settings: Option<crate::accounts_ui::FolderSettings>,
    /// Sessions en cours, pour le journal.
    pub vpn: crate::vpn_ui::VpnState,
    pub openvpn: crate::openvpn_ui::OpenVpnState,
    /// « Effets d'animation » de Windows, lu au démarrage.
    os_animations: bool,
    /// Dossier qui vient d'être déplié : ses lignes apparaissent en fondu.
    pub unfolding: Option<(String, Instant)>,
    pub health: crate::live_ui::HealthState,
    /// Performances du serveur dont la fiche est affichée.
    pub vitals: crate::vitals_ui::VitalsState,
    /// Windows a été verrouillé depuis la dernière lecture.
    windows_locked: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub live: crate::journal_ui::Live,
    /// Onglets d'hyperviseur dessinés pendant l'image en cours.
    pub drawn_hypers: Vec<Uuid>,
    /// Fenêtre ou menu ouvert à la fin de l'image précédente.
    overlay_seen: bool,
    launch_tx: Sender<Launched>,
    launch_rx: Receiver<Launched>,
}

impl HublotApp {
    pub fn load(ctx: &egui::Context, args: capture::Args) -> Self {
        if let Some(l) = args.lang {
            crate::lang_ui::apply(ctx, l);
        }
        let mut app = if args.demo {
            Self::open(ctx, demo::database(), PathBuf::new(), None, PathBuf::new())
        } else {
            let mut locked = None;
            // Avant la lecture du carnet : son message d'erreur est déjà dans la bonne langue.
            let ask_language = Database::default_path().is_ok_and(|p| crate::lang_ui::start(ctx, &p));
            let (db, db_path, error) = match Database::default_path() {
                Ok(path) if hublot_core::sealed::is_sealed_file(&path) => {
                    locked = Some(crate::notebook_ui::LockedNotebook::default());
                    (Database::default(), path, None)
                }
                Ok(path) => match Database::load(&path) {
                    Ok(db) => (db, path, None),
                    Err(e) => (Database::default(), path, Some(tr!("Base illisible : {e}", e = format_args!("{e:#}")))),
                },
                Err(e) => (Database::default(), PathBuf::from("data.json"), Some(format!("{e:#}"))),
            };
            let first_start = error.is_none() && !db_path.exists();
            let vault_path = Vault::default_path().unwrap_or_else(|_| PathBuf::from("vault.bin"));
            let read_only = error.is_some() || locked.is_some();
            let mut app = Self::open(ctx, db, db_path, error, vault_path);
            app.read_only = read_only;
            app.locked_notebook = locked;
            if app.locked_notebook.is_none() {
                app.load_layout();
            }
            app.ask_language = ask_language && first_start;
            app.welcome = first_start.then(|| Welcome::new(Page::Intro));
            app
        };
        app.demo = args.demo;
        if let Some(f) = args.scale {
            app.zoom_seen = (f * 100.0).round() as u16;
            app.db.settings.text_scale = app.zoom_seen;
        }
        app.follow_text_size(ctx);
        if !app.demo {
            app.windows_locked = Some(crate::winlock::watch(&app.ctx));
        }
        app.after_db_loaded();
        app.ask_at_launch();
        if app.demo {
            app.bw.vault = demo::bitwarden();
            app.dashboard.readings = demo::readings(&app.db);
            app.expand_all();
        }
        app.capture = args.screenshot.map(capture::Capture::new);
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
            Some("hello") => app.vault_dialog = Some(VaultDialog::new(Mode::EnableHello)),
            Some("coffre") => app.vault_dialog = Some(VaultDialog::new(Mode::Create)),
            Some("bitwarden") => {
                app.bw.prompt =
                    Some(crate::bw_ui::BwPrompt { password: Default::default(), error: Some("Mot de passe maître incorrect".into()) })
            }
            Some("langue") => app.ask_language = true,
            Some("accueil") => app.welcome = Some(Welcome::new(Page::Intro)),
            Some("migration") => app.open_migration(),
            // Le fichier n'est lu qu'à l'ouverture de la base.
            Some("keepass") => app.open_tab(Tab::Import(Box::new(crate::import_ui::ImportState::start(&app.ctx, "clients.kdbx".into())))),
            Some(d) if d.starts_with("rdm-") => app.demo_rdm(&d["rdm-".len()..]),
            Some("compte") => {
                if let Some(id) = app.db.credentials.first().map(|c| c.id) {
                    app.edit_account(id);
                }
            }
            Some("regrouper") => app.demo_regroup(),
            Some("restaurer") => app.demo_restore(),
            Some("groupee") => app.demo_broadcast(),
            Some("sante") => {
                if let Some(id) = app.db.entries.iter().find(|e| e.is_board()).map(|e| e.id) {
                    app.open_health(id);
                }
            }
            Some("telnet") => app.demo_line(Protocol::Telnet),
            Some("serie") => app.demo_line(Protocol::Serial),
            Some("route") => {
                app.tools.trace_to("srv-ad01.armateur.lan");
                app.open_tab(Tab::Tools);
                app.show_tools_pane();
            }
            Some("reprise") => app.demo_resume(),
            Some("copies") => app.demo_cleanup(),
            Some("plusieurs") => app.demo_bulk(false),
            Some("plusieurs-apercu") => app.demo_bulk(true),
            Some("dossier") => app.open_folder_settings("Clients/Armateur du Nord"),
            Some("journal") => app.open_journal(),
            Some("scans") => app.open_scans(),
            Some("technique") => app.open_log(),
            Some("reconnexion") => app.demo_retry(),
            Some("vpn") => app.demo_vpn(),
            Some("versions") => app.open_tab(Tab::Versions),
            Some(d) if d.starts_with("wiki") => app.open_wiki(d.trim_start_matches("wiki").trim_start_matches('-')),
            Some(d @ ("hyper" | "hyper-fiches" | "hyper-snapshots")) => app.demo_hyper(hublot_core::WebKind::Proxmox, d),
            Some(d @ ("hyperv" | "hyperv-fiches" | "hyperv-snapshots")) => app.demo_hyper(hublot_core::WebKind::HyperV, d),
            Some(d @ ("veeam" | "veeam-historique" | "veeam-depots" | "veeam-confirmer")) => app.demo_veeam(d),
            // Plusieurs onglets, dont deux sur la même fiche : les repères de la colonne de gauche.
            Some("colonne") => {
                let id = |name: &str| app.db.entries.iter().find(|e| e.name == name).map(|e| e.id);
                for id in ["proxmox-01", "VPN Chantier Naval", "pare-feu"].map(id).into_iter().flatten() {
                    app.open_tab(Tab::Entry(id));
                }
                if let Some(e) = app.db.entries.iter().find(|e| e.name == "proxmox-01").cloned() {
                    app.open_tab(Tab::Editor(Box::new(Editor::new(e, false))));
                }
                app.active = 1;
            }
            Some("openvpn") => {
                if let Some(id) = app.db.entries.iter().find(|e| e.protocol == Protocol::OpenVpn).map(|e| e.id) {
                    app.show_entry(id);
                }
            }
            Some("volet-outils") => app.show_tools_pane(),
            Some("sans-colonne") => app.toggle_column(),
            Some(d) if d.starts_with("reseau") => {
                app.open_tab(Tab::Tools);
                app.tools.show_net(d, &app.db.settings);
                app.show_tools_pane();
            }
            Some("bilan") => app.open_report(),
            Some("discret") => app.toggle_discreet(),
            Some("performances") => app.vitals.show_details(),
            Some("client") => app.open_client("Clients/Armateur du Nord"),
            Some("anciens") => app.open_former(Uuid::nil(), "SRV-AD01"),
            Some("tableau") => app.open_dashboard(),
            Some("panne") => {
                app.open_multiping();
                app.tell_pings(ctx, &hublot_core::multiping::Changes { down: vec!["srv-ad01.armateur.lan".into()], up: vec![] });
            }
            Some(stage @ ("maj" | "maj-cours" | "maj-echec" | "maj-installee")) => app.demo_update(stage),
            Some("chiffrer") => app.protection.demo(),
            Some("verrouille") => app.locked_notebook = Some(Default::default()),
            Some("diagnostic") => {
                if let Some(id) = app.db.entries.iter().find(|e| e.name == "pare-feu").map(|e| e.id) {
                    app.show_entry(id);
                    app.diagnose(id);
                }
            }
            Some("groupe") => {
                if let Some(g) = app.db.groups.first().map(|g| g.id) {
                    app.edit_group(g);
                }
            }
            Some("supprimer") => app.confirm_delete = app.db.entries.first().map(|e| Removal { entries: vec![e.id], folder: None }),
            Some("supprimer-dossier") => {
                let folder = "Clients";
                app.confirm_delete = Some(Removal { entries: app.db.entries_in(folder), folder: Some(folder.into()) });
            }
            Some("renommer") => app.folder_rename = Some(("Clients/Armateur du Nord".into(), "Armateur du Nord".into())),
            _ => {}
        }
        if let Some(name) = args.connect.filter(|_| !app.demo) {
            match app.locked_notebook.as_mut() {
                Some(l) => l.connect = Some(name),
                None => app.connect_by_name(&name),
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
            if !matches!(args.dialog.as_deref(), Some("coffre" | "hello")) {
                app.vault_dialog = None;
            }
            let first = app.db.entries.first().map(|e| e.id);
            if let Some(id) = first {
                app.selected = Some(id);
                if app.tabs.is_empty() && args.dialog.as_deref() != Some("rdm-rappel") {
                    app.open_tab(Tab::Entry(id));
                }
            }
        }
        theme::apply(ctx, args.theme.unwrap_or(app.db.settings.theme));
        if let Some(style) = args.sidebar {
            app.db.settings.sidebar = style;
        }
        app
    }

    pub(crate) fn open(ctx: &egui::Context, db: Database, db_path: PathBuf, error: Option<String>, vault_path: PathBuf) -> Self {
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
            hello: std::sync::Arc::new(crate::hello_ui::WindowsHello),
            hello_state: Default::default(),
            vault_dialog,
            pending_connect: None,
            pending_rdm: false,
            rdm: None,
            rdm_access: Default::default(),
            pending_copy: None,
            pending_show: None,
            shown_secret: None,
            last_activity: Instant::now(),
            demo: false,
            capture: None,
            tabs: Vec::new(),
            tab_keys: Vec::new(),
            next_key: 0,
            active: 0,
            dock: crate::dock::default_layout(),
            dock_synced: None,
            tab_reveal: None,
            tab_seen: None,
            show_status_bar: true,
            welcome: None,
            ask_language: false,
            locked_notebook: None,
            protection: Default::default(),
            diagnosis: None,
            dashboard: Default::default(),
            certs: Default::default(),
            hwnd: None,
            layout_saved: String::new(),
            layout_check: Instant::now(),
            bw: crate::bw_ui::BwState::new(crate::bw_ui::resolve_exe(&bw_exe), bw_minutes),
            web_context: None,
            wiki: Default::default(),
            open_folders: Default::default(),
            selected: None,
            filter: String::new(),
            focus_filter: false,
            palette: None,
            renaming: None,
            side_sizes: Default::default(),
            tools_in_front: false,
            column_hidden: None,
            zoom_seen: 100,
            folder_rename: None,
            group_editor: None,
            launch_queue: Default::default(),
            resume: None,
            sessions_kept: Vec::new(),
            bulk: None,
            bulk_undo: None,
            pending_undo: false,
            former: None,
            discreet: Default::default(),
            deleted: None,
            cleanup: None,
            copies_seen: None,
            folder_look: None,
            signature_prompt: None,
            unsaved_prompt: None,
            closing: None,
            closing_never: false,
            leaving: false,
            updates: Default::default(),
            backups: Default::default(),
            icon_cache: Default::default(),
            confirm_delete: None,
            marks: Vec::new(),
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
            account_editor: None,
            pending_regroup: false,
            regroup: None,
            restore: None,
            broadcast: None,
            folder_settings: None,
            live: Default::default(),
            drawn_hypers: Vec::new(),
            overlay_seen: false,
            windows_locked: None,
            vpn: Default::default(),
            openvpn: Default::default(),
            os_animations: crate::perf_ui::windows_animations(),
            unfolding: None,
            health: crate::live_ui::HealthState::new(ctx),
            vitals: Default::default(),
            launch_tx,
            launch_rx,
        }
    }

    /// Fiche ou groupe demandé en ligne de commande.
    pub fn connect_by_name(&mut self, name: &str) {
        if let Some(id) = self.db.entries.iter().find(|e| e.name == name).map(|e| e.id) {
            self.connect(id);
        } else if let Some(id) = self.db.groups.iter().find(|g| g.name == name).map(|g| g.id) {
            self.launch_group(id);
        }
    }

    /// Applique les réglages du carnet qui vient d'être lu.
    pub fn after_db_loaded(&mut self) {
        let s = &self.db.settings;
        if s.perf != Default::default() {
            crate::perf_ui::apply_process(&s.perf);
            self.sysmon.set_slow(s.perf.slow_monitor);
        }
        self.bw = crate::bw_ui::BwState::new(crate::bw_ui::resolve_exe(&s.bitwarden_exe), s.bitwarden_lock_minutes);
        theme::apply(&self.ctx.clone(), s.theme);
        self.apply_awake();
        self.load_readings();
        self.tell_new_delay();
    }

    /// Ancien délai par défaut du coffre remplacé par le nouveau : dit une seule fois.
    fn tell_new_delay(&mut self) {
        if std::mem::take(&mut self.db.settings.vault_delay_notice) {
            if self.vault_exists() {
                self.toasts.info(tr!(
                    "Le coffre se verrouille maintenant après 3 h sans activité, au lieu de 15 min : Réglages › Mots de passe pour changer"
                ));
            }
            self.save();
        }
    }

    // ---------- Données ----------

    pub fn save(&mut self) {
        hublot_core::rdm::prune_pending(&mut self.db, self.vault.as_ref());
        if self.demo {
            return;
        }
        if self.read_only {
            self.toasts.not_saved(tr!("Carnet illisible au démarrage : modifications non enregistrées pour ne pas l'écraser"));
            return;
        }
        match self.db.save(&self.db_path) {
            Ok(()) => applog::info(&hublot_core::accord!("Carnet enregistré : {} fiche(s)", self.db.entries.len())),
            Err(e) => self.toasts.not_saved(tr!("Échec de l'enregistrement : {e}", e = format_args!("{e:#}"))),
        }
    }

    pub fn vault_exists(&self) -> bool {
        !self.demo && Vault::exists(&self.vault_path)
    }

    /// Ouvre la fenêtre adaptée : déverrouiller si le coffre existe, sinon le créer.
    pub fn ask_vault(&mut self) {
        if self.demo {
            self.toasts.info(tr!("Coffre indisponible en mode démo"));
            return;
        }
        let mode = if Vault::exists(&self.vault_path) { Mode::Unlock } else { Mode::Create };
        self.vault_dialog = Some(VaultDialog::new(mode));
    }

    /// « Seulement au lancement » : le coffre s'ouvre avec Hublot, puis le reste.
    fn ask_at_launch(&mut self) {
        let once = self.db.settings.vault_lock_minutes == 0;
        if once && !self.demo && self.locked_notebook.is_none() && self.vault_exists() {
            self.ask_vault();
        }
    }

    pub fn lock(&mut self) {
        self.shown_secret = None;
        if self.vault.take().is_some() {
            self.toasts.info(tr!("Coffre verrouillé"));
        }
    }

    // ---------- Onglets ----------

    pub fn open_tab(&mut self, tab: Tab) {
        if let Some(i) = self.tabs.iter().position(|t| t.same_kind(&tab)) {
            self.active = i;
        } else {
            applog::info(&format!("Onglet ouvert : {}", crate::tabs::tab_title(self, &tab).1));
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
        if matches!(&self.tabs[i], Tab::Session(s) if s.ended() && !s.retrying()) {
            self.put_tab(i, Tab::Entry(id));
        }
        true
    }

    pub fn close_tab(&mut self, i: usize) {
        if i < self.tabs.len() {
            if matches!(self.tabs[i], Tab::Client(_)) {
                self.save_clients(true);
            }
            self.take_tab(i);
        }
    }

    /// À la fermeture, tant que la fenêtre qui porte les sessions existe. Chaque onglet est noté avant d'être lâché.
    fn close_tabs(&mut self) {
        while let Some(last) = self.tabs.len().checked_sub(1) {
            self.close_tab(last);
        }
        // Après les pages web qui s'en servent.
        self.web_context = None;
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
        self.connect_with(id, Way::External);
    }

    /// Une fenêtre, un menu ou la palette passe au-dessus des onglets : les
    /// bureaux RDP (fenêtres Windows) se masquent pour ne pas les recouvrir.
    pub fn overlay_open(&self) -> bool {
        self.palette.is_some()
            || self.vault_dialog.is_some()
            || self.confirm_delete.is_some()
            || self.folder_rename.is_some()
            || self.group_editor.is_some()
            || self.resume_asking()
            || self.cleanup.is_some()
            || self.bulk.is_some()
            || self.folder_look.is_some()
            || self.folder_settings.is_some()
            || self.account_editor.is_some()
            || self.regroup.is_some()
            || self.restore.is_some()
            || self.protection_open()
            || self.diagnosis.is_some()
            || self.former.is_some()
            || self.broadcast.is_some()
            || self.signature_prompt.is_some()
            || self.unsaved_prompt.is_some()
            || self.closing.is_some()
            || self.updates.open
            || self.bw.prompt.is_some()
            || self.rdm.is_some()
            || self.tools.net.modal_open(&self.ctx)
            || self.vpn.busy()
            || self
                .tabs
                .iter()
                .any(|t| matches!(t, Tab::Session(s) if s.modal()))
            // Et non `ctx.any_popup_open` : il ignore un menu dessiné après la session.
            || egui::Popup::is_any_open(&self.ctx)
            || self.ctx.dragged_id().is_some()
    }

    /// Ouvre une session dans l'onglet de la fiche, ou dans un nouvel onglet.
    /// `via` : serveur de rebond SSH, avec les siens.
    fn open_session(&mut self, mut entry: Entry, password: Option<Zeroizing<String>>, via: Option<Target>) {
        use crate::session::{Session, SessionKind};
        let record = hublot_core::journal::Record::new(&entry, false);
        let web = (entry.protocol == Protocol::Web && !entry.is_native()).then(|| launch::web_url(&entry));
        let (via, tunnel) = match via {
            Some(via) if entry.protocol != Protocol::Ssh => {
                let route = entry.address().map(|(host, port)| {
                    let host = host.trim_matches(['[', ']']).to_string();
                    hublot_core::tunnel::Route { host, port, socks: web.is_some() }
                });
                let started = route.ok_or_else(|| anyhow::anyhow!(tr!("adresse incomplète")));
                match started.and_then(|r| crate::tunnel_ui::TunnelHost::start(&self.ctx, entry.id, via, r)) {
                    Ok(t) => (None, Some(t)),
                    Err(e) => {
                        self.toasts.error(tr!("{} : tunnel impossible ({e})", entry.name, e = format_args!("{e:#}")));
                        return;
                    }
                }
            }
            via => (via, None),
        };
        let shown_host = entry.host.clone();
        if let (Protocol::Rdp, Some(t)) = (entry.protocol, &tunnel) {
            (entry.host, entry.port) = ("127.0.0.1".into(), t.port());
            // Le certificat du serveur ne peut pas porter l'adresse locale du tunnel.
            if entry.rdp.auth_level == hublot_core::rdp_options::AuthLevel::Default {
                entry.rdp.auth_level = hublot_core::rdp_options::AuthLevel::Warn;
            }
        }
        let kind = match entry.protocol {
            Protocol::Ssh => {
                let target = Target::new(&entry.host, entry.port, &entry.username, password).through(via);
                SessionKind::Ssh(Box::new(crate::ssh_ui::SshHost::new(&self.ctx, target)))
            }
            Protocol::Vnc => SessionKind::Vnc(Box::new(crate::vnc_ui::VncHost::new(&self.ctx, &entry.host, entry.port, password))),
            Protocol::Telnet | Protocol::Serial => {
                SessionKind::Line(Box::new(crate::line_ui::LineHost::new(&self.ctx, entry.clone(), password)))
            }
            Protocol::PowerShell => {
                let args = vec!["-NoLogo".into(), "-NoExit".into(), "-Command".into(), launch::pssession(&entry)];
                match crate::term_embed::Terminal::spawn(&self.ctx, "powershell.exe".into(), args) {
                    Ok(t) => SessionKind::Shell(Box::new(t)),
                    Err(e) => {
                        self.toasts.error(tr!("{} : terminal impossible ({e})", entry.name, e = format_args!("{e:#}")));
                        return;
                    }
                }
            }
            Protocol::Web if entry.is_veeam() => {
                SessionKind::Veeam(Box::new(crate::veeam_ui::VeeamHost::new(&self.ctx, entry.clone(), password)))
            }
            Protocol::Web if entry.is_hypervisor() => {
                let mut entry = entry.clone();
                self.check_identity(&mut entry);
                SessionKind::Hyper(Box::new(crate::hyper_ui::HyperHost::new(&self.ctx, entry, password)))
            }
            Protocol::Web => {
                let mut w = crate::web_embed::WebHost::new(web.unwrap_or_default());
                let profile = |kind: &str| self.db_path.with_file_name("webview").join(format!("{kind}-{}", entry.id));
                if let Some(t) = &tunnel {
                    w = w.through(t.port(), profile("via"));
                }
                if entry.accept_cert {
                    w = w.accept_cert(profile("cert"));
                }
                if tunnel.is_none() {
                    w.read_cert(&self.ctx);
                }
                SessionKind::Web(Box::new(w))
            }
            _ => {
                let mut r = crate::rdp_embed::RdpHost::new(entry.clone(), password);
                r.shown_host = shown_host;
                SessionKind::Rdp(Box::new(r))
            }
        };
        self.vpn_used(entry.id, false);
        self.db.touch(entry.id);
        self.save();
        let tab = Tab::Session(Box::new(Session::new(entry.id, kind, record).with_tunnel(tunnel)));
        match self.entry_tab(entry.id) {
            Some(i) => self.put_tab(i, tab),
            None => self.open_tab(tab),
        }
        crate::session::want_keyboard(&self.ctx);
        self.toasts.info(tr!("Connexion à {}…", entry.name));
    }

    /// Session coupée fictive, en attente de son prochain essai.
    fn demo_retry(&mut self) {
        let Some(e) = self.db.entries.iter().find(|e| e.protocol == Protocol::Ssh).cloned() else { return };
        // Port 0 : la connexion échoue sur place, sans toucher au réseau.
        let target = Target::new("127.0.0.1", 0, "demo", None);
        let kind = crate::session::SessionKind::Ssh(Box::new(crate::ssh_ui::SshHost::new(&self.ctx, target)));
        let record = hublot_core::journal::Record::new(&e, false);
        self.open_tab(Tab::Session(Box::new(crate::session::Session::new(e.id, kind, record).waiting())));
    }

    /// Onglet Telnet ou série fictif, pour la démo et les captures.
    fn demo_line(&mut self, protocol: Protocol) {
        // Une session fictive n'a rien à perdre : elle ne retient pas la fenêtre.
        self.leaving = true;
        let command = |name: &str, command: &str| hublot_core::SavedCommand { name: name.into(), command: command.into() };
        self.db.settings.ssh_commands = vec![command("Version", "show version"), command("Interfaces", "show interfaces status")];
        let Some(e) = self.db.entries.iter().find(|e| e.protocol == protocol).cloned() else { return };
        let screen = match protocol {
            Protocol::Serial => "Press any key to continue\n\nSW-ARUBA-01# show version\n Image stamp : ArubaOS-CX 10.13\n Boot Image  : Primary\n\nSW-ARUBA-01# ",
            _ => "atelier login: admin\nPassword:\n\natelier> show interfaces status\nPort  Name        Status\n1     Uplink      connected\n2     Automate    connected\n3                 notconnect\n\natelier> ",
        };
        let kind = crate::session::SessionKind::Line(Box::new(crate::line_ui::LineHost::demo(&self.ctx, e.clone(), screen)));
        let record = hublot_core::journal::Record::new(&e, false);
        self.open_tab(Tab::Session(Box::new(crate::session::Session::new(e.id, kind, record))));
    }

    /// Onglet d'hyperviseur fictif, pour la démo et les captures.
    fn demo_hyper(&mut self, kind: hublot_core::WebKind, dialog: &str) {
        let Some(e) = self.db.entries.iter().find(|e| e.is_hypervisor() && e.web_kind == kind).cloned() else { return };
        let mut h = crate::hyper_ui::HyperHost::demo(e.clone(), demo::machines(kind));
        if dialog.contains('-') {
            h.demo_dialog(&self.db, dialog.ends_with("-snapshots").then(demo::snapshots));
        }
        let record = hublot_core::journal::Record::new(&e, false);
        let kind = crate::session::SessionKind::Hyper(Box::new(h));
        self.open_tab(Tab::Session(Box::new(crate::session::Session::new(e.id, kind, record))));
    }

    /// Onglet Veeam fictif, pour la démo et les captures.
    fn demo_veeam(&mut self, dialog: &str) {
        let Some(e) = self.db.entries.iter().find(|e| e.is_veeam()).cloned() else { return };
        let record = hublot_core::journal::Record::new(&e, false);
        let id = e.id;
        let host = crate::veeam_ui::VeeamHost::demo(e, demo::backups(), dialog);
        let kind = crate::session::SessionKind::Veeam(Box::new(host));
        self.open_tab(Tab::Session(Box::new(crate::session::Session::new(id, kind, record))));
    }

    /// Masque les bureaux RDP dont l'onglet n'a pas été dessiné cette image.
    pub fn hide_hidden_sessions(&mut self) {
        let frame = self.ctx.cumulative_frame_nr();
        let drawn = std::mem::take(&mut self.drawn_hypers);
        for t in &self.tabs {
            if let Tab::Session(s) = t {
                match &s.kind {
                    crate::session::SessionKind::Rdp(r) if r.shown_frame != frame => r.hide(),
                    crate::session::SessionKind::Web(w) if w.shown_frame != frame => w.hide(),
                    crate::session::SessionKind::Veeam(h) => h.set_visible(drawn.contains(&s.entry_id)),
                    crate::session::SessionKind::Hyper(h) => h.hide_unseen(frame, drawn.contains(&s.entry_id)),
                    _ => {}
                }
            }
        }
    }

    /// Enregistre le `.rdp` de la fiche : fichier d'origine (signé intact) ou
    /// fichier produit par Hublot, au format de mstsc.
    pub fn export_rdp(&mut self, id: Uuid) {
        let Some(e) = self.db.get(id) else { return };
        // Un fichier importé repart tel quel ; sinon, avec les réglages du dossier.
        let e = if e.rdp_file.is_some() { e.clone() } else { self.effective(e).entry };
        if self.demo {
            self.toasts.info(tr!("Mode démo : export désactivé"));
            return;
        }
        let bytes = match hublot_core::rdpfile::file_bytes(&e) {
            Ok(b) => b,
            Err(err) => {
                self.toasts.error(tr!("Export impossible : {err}", err = format_args!("{err:#}")));
                return;
            }
        };
        let name = format!("{}.rdp", hublot_core::launch::safe_title(&e.name));
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr!("Exporter en .rdp"))
            .set_file_name(name)
            .add_filter(tr!("Bureau à distance"), &["rdp"])
            .save_file()
        else {
            return;
        };
        let tmp = path.with_extension("rdp.tmp");
        match std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &path)) {
            Ok(()) => {
                let signed = if hublot_core::rdpfile::is_signed(&e) { tr!(" (fichier signé d'origine)") } else { "" };
                self.toasts.ok(tr!("{} exportée{signed}", e.name, signed = signed));
            }
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                self.toasts.error(tr!("Export impossible : {err}", err = err));
            }
        }
    }

    pub fn connect(&mut self, id: Uuid) {
        self.connect_with(id, Way::Usual);
    }

    /// Relève l'état d'une iLO ou d'une iDRAC, dans son onglet.
    pub fn open_health(&mut self, id: Uuid) {
        self.connect_with(id, Way::Health);
    }

    /// Fiche et mot de passe à employer, pris dans Bitwarden ou dans le coffre s'ils sont ouverts.
    pub fn quiet_account(&self, eff: &Effective) -> Result<(Entry, Option<Zeroizing<String>>), Shut> {
        let mut e = eff.entry.clone();
        if let Some(item) = e.bitwarden_item.as_deref() {
            if !self.bw.vault.is_unlocked() {
                return Err(Shut::Bitwarden);
            }
            let Some(it) = self.bw.vault.peek(item) else {
                return Err(Shut::Why(tr!("{} : élément Bitwarden lié introuvable", e.name)));
            };
            let password = Zeroizing::new(it.password.to_string());
            if !it.username.is_empty() {
                e.username = it.username.clone();
            }
            return Ok((e, Some(password)));
        }
        if e.credentials != CredentialMode::Stored {
            return Ok((e, None));
        }
        if self.vault.is_none() && Vault::exists(&self.vault_path) {
            return Err(Shut::Vault);
        }
        let password = self.vault.as_ref().and_then(|v| v.get(eff.secret_id())).map(|p| Zeroizing::new(p.to_string()));
        Ok((e, password))
    }

    /// Serveurs de rebond de la fiche, avec leurs identifiants.
    pub fn hops(&self, e: &Entry) -> Result<Option<Target>, Shut> {
        let why = |t: String| Shut::Why(tr!("{} : {why}", e.name, why = t));
        let chain = self.db.jumps(e).map_err(|err| why(err.to_string()))?;
        if e.uses_gateway() && e.jump().is_some() {
            return Err(why(tr!("une passerelle Bureau à distance et un rebond SSH ne vont pas ensemble").into()));
        }
        if let Some(j) = chain.iter().find(|j| j.status == EntryStatus::Locked || !safe_target(j)) {
            return Err(why(tr!("rebond par « {} » impossible, cette fiche est verrouillée ou invalide", j.name)));
        }
        let mut via = None;
        for j in chain.iter().rev() {
            let (j, password) = self.quiet_account(&self.effective(j))?;
            via = Some(Target::new(&j.host, j.port, &j.username, password).through(via));
        }
        Ok(via)
    }

    /// Comme [`Self::hops`], pour se connecter : une erreur est affichée, un coffre fermé est
    /// demandé, puis la connexion reprend.
    fn jump_target(&mut self, id: Uuid, way: Way) -> Result<Option<Target>, ()> {
        let Some(e) = self.db.get(id) else { return Err(()) };
        let linked: Vec<String> = self.db.jumps(e).into_iter().flatten().filter_map(|j| j.bitwarden_item.clone()).collect();
        let hops = self.hops(e);
        // Une connexion compte comme un usage de Bitwarden.
        for item in &linked {
            let _ = self.bw.vault.get(item);
        }
        hops.map_err(|shut| match shut {
            Shut::Why(why) => self.toasts.error(why),
            Shut::Bitwarden => self.ask_bitwarden(crate::bw_ui::BwPending::Connect(id, way)),
            Shut::Vault => {
                self.pending_connect = Some((id, way));
                self.ask_vault();
            }
        })
    }

    pub fn connect_with(&mut self, id: Uuid, way: Way) {
        let health = way == Way::Health;
        let mut force_external = way == Way::External;
        let Some(eff) = self.db.get(id).map(|e| self.effective(e)) else { return };
        let secret = eff.secret_id();
        let mut entry = eff.entry;
        let jumps = entry.jump().is_some();
        if entry.only_here() {
            (force_external, entry.open_mode) = (false, OpenMode::Integrated);
        }
        if health && jumps {
            self.toasts.error(tr!("{} : la santé ne se lit pas à travers un rebond SSH", entry.name));
            return;
        }
        if jumps && (force_external || entry.open_mode == OpenMode::External) {
            (force_external, entry.open_mode) = (false, OpenMode::Integrated);
            self.toasts.info(tr!("{} passe par un rebond SSH : ouverte dans Hublot", entry.name));
        }
        let how = match way {
            Way::Usual => "",
            Way::External => ", en externe",
            Way::Health => ", relevé de santé",
        };
        applog::info(&format!("{} ({}, {}) : connexion demandée{how}", entry.name, entry.type_label(), entry.host));
        if entry.status == EntryStatus::Locked {
            self.toasts.error(match entry.status_message.trim() {
                "" => tr!("{} est verrouillée", entry.name),
                why => tr!("{} est verrouillée : {}", entry.name, why),
            });
            return;
        }
        if entry.is_expired(&hublot_core::model::today()) {
            let date = entry.expires.clone().unwrap_or_default();
            let why = if entry.expire_message.trim().is_empty() { String::new() } else { format!(" — {}", entry.expire_message.trim()) };
            self.toasts.warn(tr!("{} a expiré le {date}{why}", entry.name, date = date, why = why));
        }
        if self.demo && health {
            let host = crate::health_ui::HealthHost::demo(entry);
            return self.open_tab(Tab::Health(Box::new(host)));
        }
        if self.demo {
            self.toasts.info(tr!("Démo : connexion à {} simulée", entry.name));
            return;
        }
        if entry.protocol == Protocol::OpenVpn {
            return self.openvpn_order(id, hublot_core::openvpn::Order::Connect);
        }
        // Session déjà ouverte : on y revient, sans se reconnecter.
        if !force_external && !health {
            if let Some(i) = self.tabs.iter().position(|t| matches!(t, Tab::Session(s) if s.entry_id == id && !s.ended())) {
                self.active = i;
                crate::session::want_keyboard(&self.ctx);
                return;
            }
        }
        // Élément Bitwarden lié : utilisateur et mot de passe viennent du coffre Bitwarden.
        let mut bw_password: Option<Zeroizing<String>> = None;
        if let Some(item_id) = entry.bitwarden_item.clone().filter(|_| entry.protocol != Protocol::Web || entry.is_native() || health) {
            if !self.bw.vault.is_unlocked() {
                self.ask_bitwarden(crate::bw_ui::BwPending::Connect(id, way));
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
                    self.toasts.error(tr!("{} : élément Bitwarden lié introuvable", entry.name));
                    return;
                }
            }
        }
        if entry.protocol != Protocol::Web && !safe_target(&entry) {
            self.toasts.error(tr!("{} : hôte ou utilisateur contenant des caractères interdits", entry.name));
            return;
        }
        // Une page web liée à Bitwarden est remplie par Bitwarden, sans ouvrir le coffre.
        let web_bitwarden = entry.protocol == Protocol::Web && !entry.is_native() && !health && entry.bitwarden_item.is_some();
        // Une liaison série n'a pas de compte ; Telnet n'envoie le sien que si la fiche le demande.
        let no_login = entry.protocol == Protocol::Serial || (entry.protocol == Protocol::Telnet && !entry.telnet_login);
        let wants_password = entry.credentials == CredentialMode::Stored && bw_password.is_none() && !web_bitwarden && !no_login;
        if wants_password && self.vault.is_none() && Vault::exists(&self.vault_path) {
            self.pending_connect = Some((id, way));
            self.ask_vault();
            return;
        }
        let Ok(via) = self.jump_target(id, way) else { return };
        if jumps {
            // Le rebond choisi dans la fiche passe avant la passerelle du dossier.
            entry.rdp.gateway_host.clear();
        }
        if !self.vpn_ready(id, way) {
            return;
        }
        let password: Option<Zeroizing<String>> = bw_password
            .or_else(|| self.vault.as_ref().filter(|_| wants_password).and_then(|v| v.get(secret)).map(|p| Zeroizing::new(p.to_string())));
        if health {
            self.vpn_used(id, false);
            let host = crate::health_ui::HealthHost::new(&self.ctx, entry, password);
            // Un relevé déjà affiché est refait, pas doublé.
            return match self.tabs.iter().position(|t| matches!(t, Tab::Health(h) if h.entry_id() == id)) {
                Some(i) => self.put_tab(i, Tab::Health(Box::new(host))),
                None => self.open_tab(Tab::Health(Box::new(host))),
            };
        }
        let integrated = !force_external && entry.open_mode == OpenMode::Integrated;
        // Navigateur externe : Hublot ne peut pas y remplir la page, le mot de passe est mis au presse-papiers.
        if !integrated && entry.protocol == Protocol::Web {
            let linked =
                entry.bitwarden_item.as_deref().and_then(|b| self.bw.vault.get(b)).map(|it| Zeroizing::new(it.password.to_string()));
            if let Some(pw) = password.as_ref().or(linked.as_ref()).filter(|p| !p.is_empty()) {
                let pw = pw.clone();
                self.copy_secret(&pw);
                self.toasts.ok(tr!("Mot de passe copié : colle-le dans la page, effacé dans 30 s"));
            }
        }
        // Client externe SSH ou modèle : le mot de passe Bitwarden est mis au presse-papiers.
        if !integrated && entry.protocol == Protocol::Ssh && entry.bitwarden_item.is_some() {
            if let Some(pw) = password.as_ref().filter(|p| !p.is_empty()) {
                let pw = pw.clone();
                self.copy_secret(&pw);
                self.toasts.ok(tr!("Mot de passe Bitwarden copié, effacé du presse-papiers dans 30 s"));
            }
        }
        match entry.protocol {
            Protocol::Web if integrated && !entry.is_native() => return self.open_session(entry, None, via),
            Protocol::Web if integrated => return self.open_session(entry, password, via),
            Protocol::Ssh | Protocol::Vnc | Protocol::PowerShell | Protocol::Telnet | Protocol::Serial if integrated => {
                return self.open_session(entry, password, via)
            }
            Protocol::Rdp if integrated => match crate::rdp_embed::external_only(&entry) {
                None => {
                    self.check_identity(&mut entry);
                    return self.open_session(entry, password, via);
                }
                // mstsc ne connaît pas le tunnel : pas de connexion directe à la place.
                Some(why) if via.is_some() => {
                    self.toasts.error(tr!("{} : rebond SSH impossible ({why})", entry.name, why = why));
                    return;
                }
                Some(why) => self.toasts.info(tr!("{} : {why}", entry.name, why = why)),
            },
            _ => {}
        }
        let settings = self.db.settings.clone();
        let tx = self.launch_tx.clone();
        let record = hublot_core::journal::Record::new(&entry, true);
        let journal = hublot_core::journal::path_for(&self.db_path);
        let (alive, ctx) = (self.vpn_used(id, true), self.ctx.clone());
        std::thread::spawn(move || {
            let ended = || {
                if let Some(a) = &alive {
                    a.store(false, std::sync::atomic::Ordering::Relaxed);
                    ctx.request_repaint();
                }
            };
            let result = launch::launch(&entry, &settings, password.as_deref().map(|s| s.as_str())).map_err(|e| format!("{e:#}"));
            let (result, child) = match result {
                Ok(child) => (Ok(()), child),
                Err(e) => {
                    ended();
                    (Err(e), None)
                }
            };
            let logged = if result.is_ok() { hublot_core::journal::begin(&journal, &record) } else { Ok(()) };
            let _ = tx.send(Launched { name: entry.name.clone(), result });
            if let Err(e) = logged {
                let _ = tx.send(Launched { name: tr!("Journal des connexions").into(), result: Err(format!("{e:#}")) });
            }
            // Seul mstsc est suivi : la fin des autres programmes n'est pas connue.
            if let Some(mut child) = child {
                if entry.rdp.jiggler {
                    // Agitateur de souris : tourne dans ce thread tant que mstsc vit.
                    crate::jiggler::run(child, entry.rdp.jiggler_interval());
                } else {
                    let _ = child.wait();
                }
                let _ = hublot_core::journal::end(&journal, record.id);
                ended();
            }
        });
        self.db.touch(id);
        self.save();
        self.toasts.info(tr!("Ouverture de {}…", self.db.get(id).map(|e| e.name.as_str()).unwrap_or("")));
    }

    /// Met un mot de passe au presse-papiers pour 30 s.
    /// Faux, avec un message, si le presse-papiers n'a pas pu être écrit.
    pub fn copy_secret(&mut self, secret: &str) -> bool {
        if !crate::clip::copy_secret(secret) {
            self.toasts.error(tr!("Presse-papiers occupé par un autre programme : rien n'a été copié"));
            return false;
        }
        self.clipboard_clear = Some((Instant::now() + Duration::from_secs(30), Zeroizing::new(secret.to_string())));
        true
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
        let secret = self.db.get(id).map_or(id, |e| self.effective(e).secret_id());
        match self.vault.as_ref().map(|v| v.get(secret)) {
            Some(Some(p)) => {
                let p = Zeroizing::new(p.to_string());
                self.copy_secret(&p);
                self.toasts.ok(tr!("Mot de passe copié, effacé du presse-papiers dans 30 s"));
            }
            Some(None) => self.toasts.info(tr!("Aucun mot de passe enregistré pour cette connexion")),
            None => {
                self.pending_copy = Some(id);
                self.ask_vault();
            }
        }
    }

    /// Montre le mot de passe d'une fiche, ou le remasque. Le coffre doit être ouvert.
    pub fn toggle_secret(&mut self, id: Uuid) {
        if self.shows_secret(id) {
            self.shown_secret = None;
            return;
        }
        let secret = self.db.get(id).map_or(id, |e| self.effective(e).secret_id());
        match &self.vault {
            Some(v) if v.get(secret).is_some() => self.shown_secret = Some((id, std::time::Instant::now())),
            None if self.vault_exists() => {
                self.pending_show = Some(id);
                self.ask_vault();
            }
            _ => self.toasts.info(tr!("Aucun mot de passe enregistré pour cette connexion")),
        }
    }

    /// Le mot de passe de cette fiche est-il affiché ? Il se remasque seul.
    pub fn shows_secret(&self, id: Uuid) -> bool {
        let Some((_, at)) = self.shown_secret.filter(|(s, at)| *s == id && at.elapsed() < SECRET_SHOWN) else { return false };
        self.ctx.request_repaint_after(SECRET_SHOWN.saturating_sub(at.elapsed()));
        true
    }

    pub fn edit(&mut self, id: Uuid) {
        if let Some(e) = self.db.get(id).cloned() {
            self.open_tab(Tab::Editor(Box::new(Editor::new(e, false))));
        }
    }

    pub fn new_entry(&mut self, protocol: Protocol, kind: hublot_core::WebKind, folder: Option<String>) {
        let mut e = Entry::new(tr!("Nouvelle connexion"), protocol);
        e.web_kind = kind;
        e.folder = folder.unwrap_or_else(|| self.selected.and_then(|id| self.db.get(id)).map(|s| s.folder.clone()).unwrap_or_default());
        self.open_tab(Tab::Editor(Box::new(Editor::new(e, true))));
    }

    /// Crée un dossier vide et l'affiche ; `false` si le nom ne convient pas.
    pub fn create_folder(&mut self, folder: &str) -> bool {
        let folder = hublot_core::store::normalize_folder(folder);
        if !self.db.create_folder(&folder) {
            let why = if folder.is_empty() {
                tr!("Donne un nom au dossier").into()
            } else {
                tr!("Le dossier « {folder} » existe déjà", folder = folder)
            };
            self.toasts.error(why);
            return false;
        }
        self.filter.clear();
        if let Some((parent, _)) = folder.rsplit_once('/') {
            self.reveal(parent);
        }
        self.save();
        self.toasts.ok(tr!("Dossier « {folder} » créé", folder = folder));
        true
    }

    pub fn duplicate(&mut self, id: Uuid) {
        if let Some(e) = self.db.get(id) {
            let d = e.duplicate();
            let (did, name) = (d.id, d.name.clone());
            self.db.upsert(d);
            self.save();
            self.show_entry(did);
            self.toasts.ok(tr!("{name} créée", name = name));
        }
    }

    pub fn toggle_favorite(&mut self, id: Uuid) {
        let Some(e) = self.db.entries.iter_mut().find(|e| e.id == id) else { return };
        e.favorite = !e.favorite;
        let msg = if e.favorite { tr!("{} ajoutée aux favoris", e.name) } else { tr!("{} retirée des favoris", e.name) };
        self.save();
        self.toasts.ok(msg);
    }

    /// Supprime des fiches, ou un dossier et tout son contenu. Leurs mots de passe restent dans le
    /// coffre tant que la suppression peut être annulée.
    pub fn delete(&mut self, removal: &Removal) {
        self.forget_deleted();
        let gone = match &removal.folder {
            Some(folder) => self.db.take_folder(folder),
            None => self.db.take_entries(&removal.entries),
        };
        let is_gone = |id: Uuid| gone.has(id);
        if self.selected.is_some_and(is_gone) {
            self.selected = None;
        }
        self.marks.clear();
        while let Some(i) =
            self.tabs.iter().position(|t| t.entry_id().is_some_and(is_gone) || matches!(t, Tab::Editor(ed) if is_gone(ed.entry.id)))
        {
            self.close_tab(i);
        }
        self.save();
        self.toasts.undoable(match (&removal.folder, gone.entries.as_slice()) {
            (Some(f), all) => tr!("Dossier « {f} » supprimé, {}", trn!("{} connexion(s)", all.len()), f = f),
            (None, [e]) => tr!("{} supprimée", e.name),
            (None, all) => trn!("{} connexion(s) supprimée(s)", all.len()),
        });
        self.deleted = Some(gone);
    }

    /// Remet la dernière suppression à sa place, mots de passe compris.
    pub fn undo_delete(&mut self) {
        if self.read_only {
            return;
        }
        let Some(gone) = self.deleted.take() else { return };
        self.toasts.done();
        let text = match (&gone.folder, gone.entries.as_slice()) {
            (Some(f), _) => tr!("Dossier « {f} » remis à sa place", f = f),
            (None, [e]) => tr!("{} remise à sa place", e.name),
            (None, all) => trn!("{} connexion(s) remise(s) à leur place", all.len()),
        };
        let show = gone.folder.clone().or_else(|| gone.entries.first().map(|e| e.folder.clone())).unwrap_or_default();
        self.db.put_back(gone);
        self.reveal(&show);
        self.save();
        self.toasts.ok(text);
    }

    /// La dernière suppression devient définitive. Coffre verrouillé : ses mots de passe sont purgés
    /// à la prochaine ouverture.
    fn forget_deleted(&mut self) {
        let Some(gone) = self.deleted.take() else { return };
        self.toasts.done();
        if let Some(v) = self.vault.as_mut() {
            if let Err(e) = v.retain(|id| !gone.has(id)) {
                applog::warn(&format!("Mots de passe supprimés encore dans le coffre : {e:#}"));
            }
        }
    }

    /// Range des éléments de l'arbre à l'endroit voulu.
    pub fn place(&mut self, items: &[Item], folder: &str, spot: Spot) {
        let moved = items.iter().any(|i| self.db.parent_folder(i).is_some_and(|f| f != folder));
        match self.db.place(items, folder, spot) {
            Err(why) => self.toasts.error(why),
            Ok(None) => {}
            Ok(Some(renamed)) => {
                for (from, to) in &renamed {
                    self.follow_folder(from, to);
                }
                self.save();
                if moved {
                    let to = if folder.is_empty() { tr!("la racine").to_string() } else { tr!("« {folder} »", folder = folder) };
                    self.toasts.ok(match items {
                        [Item::Folder(_)] => tr!("Dossier déplacé vers {to}", to = to),
                        [Item::Group(_)] => tr!("Groupe déplacé vers {to}", to = to),
                        [_] => tr!("Déplacée vers {to}", to = to),
                        _ => tr!("{} connexions déplacées vers {to}", items.len(), to = to),
                    });
                }
            }
        }
    }

    /// Monte ou descend un élément parmi ses voisins.
    pub fn shift(&mut self, item: &Item, up: bool) {
        if self.db.shift(item, up) {
            self.save();
            if let Item::Entry(id) = item {
                self.tree_scroll = Some(*id);
            }
        }
    }

    /// Renomme un dossier et ses sous-dossiers ; ils restent dépliés s'ils l'étaient.
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        use hublot_core::store::normalize_folder;
        let known = self.db.folder_tree().contains(&normalize_folder(from));
        let n = self.db.rename_folder(from, to);
        if n == 0 && !known {
            return;
        }
        let (from, to) = (normalize_folder(from), normalize_folder(to));
        self.follow_folder(&from, &to);
        if let Some((parent, _)) = to.rsplit_once('/') {
            self.reveal(parent);
        }
        self.save();
        self.toasts.ok(tr!("Dossier renommé"));
    }

    /// Un dossier a changé de chemin : il reste déplié s'il l'était, et garde ses scans.
    fn follow_folder(&mut self, from: &str, to: &str) {
        use hublot_core::store::normalize_folder;
        let below = format!("{from}/");
        let follow = |f: String| match f.strip_prefix(&below) {
            Some(rest) => normalize_folder(&format!("{to}/{rest}")),
            None if f == from => to.to_string(),
            None => f,
        };
        for t in &mut self.tabs {
            if let Tab::Client(c) = t {
                c.folder = follow(std::mem::take(&mut c.folder));
            }
        }
        self.open_folders = std::mem::take(&mut self.open_folders).into_iter().map(follow).filter(|f| !f.is_empty()).collect();
        if !self.demo {
            if let Err(e) = hublot_core::scandiff::rename_client(&hublot_core::scandiff::path_for(&self.db_path), from, to) {
                self.toasts.warn(tr!("Scans enregistrés non rattachés au nouveau nom : {e}", e = format_args!("{e:#}")));
            }
        }
    }

    /// Renommage sur place (F2) : la ligne doit être visible dans l'arbre.
    pub fn start_rename(&mut self, id: Uuid) {
        let Some((name, folder, key)) = self.db.get(id).map(|e| (e.name.clone(), e.folder.clone(), e.search_key())) else { return };
        if !self.side_visible(crate::sidebar::SidePane::Tree) {
            self.toggle_side(crate::sidebar::SidePane::Tree);
        }
        let health = self.health.of(id).unwrap_or(crate::live_ui::Health::Unknown);
        if self.db.get(id).is_some_and(|e| hublot_core::query::Query::parse(&self.filter).score(e, &key, health).is_none()) {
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
                self.toasts.ok(tr!("Renommée"));
            } else {
                self.toasts.error(tr!("Le nom ne peut pas être vide"));
            }
        }
    }

    pub fn toggle_theme(&mut self, ctx: &egui::Context) {
        let s = &mut self.db.settings;
        let next = if ctx.theme() == egui::Theme::Dark { s.light_theme } else { s.dark_theme };
        theme::choose(ctx, s, next);
        self.save();
    }

    pub fn export_json(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_file_name("hublot-export.json").save_file() else { return };
        match self.db.export(&p) {
            Ok(()) => self.toasts.ok(tr!("Exporté vers {}", p.display())),
            Err(e) => self.toasts.error(tr!("Export impossible : {e}", e = format_args!("{e:#}"))),
        }
    }

    // ---------- Boucle ----------

    fn poll_launches(&mut self) {
        while let Ok(l) = self.launch_rx.try_recv() {
            match l.result {
                Ok(()) => self.toasts.ok(tr!("{} lancée", l.name)),
                Err(e) => self.toasts.error(tr!("{} : {e}", l.name, e = e)),
            }
        }
    }

    /// Verrouille le coffre après le délai sans activité, ou dès que Windows est verrouillé.
    /// Sans délai (« Seulement au lancement »), ni l'un ni l'autre.
    fn auto_lock(&mut self, ctx: &egui::Context) {
        let locked = self.windows_locked.as_ref().is_some_and(|f| f.swap(false, std::sync::atomic::Ordering::Relaxed));
        let minutes = self.db.settings.vault_lock_minutes.min(480);
        if self.vault.is_some() && minutes > 0 {
            if locked && self.db.settings.lock_with_windows {
                self.vault = None;
                self.toasts.info(tr!("Coffre verrouillé avec Windows"));
            } else if self.last_activity.elapsed() >= Duration::from_secs(u64::from(minutes) * 60) {
                self.vault = None;
                self.toasts.info(tr!("Coffre verrouillé après {} sans activité", crate::settings_ui::lock_delay(minutes)));
            } else {
                ctx.request_repaint_after(Duration::from_secs(30));
            }
        }
    }

    fn vault_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.vault_dialog.as_mut() else { return };
        if let Some(outcome) = dialog.show(ctx, &self.vault_path, self.vault.as_mut(), &self.hello) {
            self.vault_done(outcome);
        }
    }

    pub fn vault_done(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Closed => {
                self.vault_dialog = None;
                self.resume_after_vault(false);
                self.protection.after_unlock = false;
                self.pending_connect = None;
                (self.pending_copy, self.pending_show) = (None, None);
                self.pending_rdm = false;
                (self.pending_regroup, self.pending_undo) = (false, false);
                self.cancel_launch();
            }
            Outcome::HelloOn => {
                self.vault_dialog = None;
                self.toasts.ok(tr!("Windows Hello activé pour ce coffre"));
            }
            Outcome::Changed => {
                self.vault_dialog = None;
                self.toasts.ok(tr!("Mot de passe maître changé"));
                self.forget_hello();
            }
            Outcome::Opened(mut vault) => {
                self.vault_dialog = None;
                self.last_activity = Instant::now();
                if !self.open_locked(&vault) {
                    return;
                }
                let db = &self.db;
                // Une suppression encore annulable garde les siens.
                let kept = |id| db.owns_secret(id) || self.deleted.as_ref().is_some_and(|d| d.has(id));
                // Base illisible ou absente : ne surtout pas purger les mots de passe « orphelins ».
                let purged = if self.read_only || db.entries.is_empty() { 0 } else { vault.retain(kept).unwrap_or(0) };
                // Des mots de passe attendus ont pu être saisis entre-temps.
                if hublot_core::rdm::prune_pending(&mut self.db, Some(&vault)) {
                    self.save();
                }
                self.vault = Some(vault);
                self.resume_after_vault(true);
                match purged {
                    0 => self.toasts.ok(tr!("Coffre ouvert")),
                    n => self.toasts.ok(trn!("Coffre ouvert, {n} mot(s) de passe orphelin(s) supprimé(s)", n = n)),
                }
                if let Some((id, way)) = self.pending_connect.take() {
                    self.connect_with(id, way);
                }
                if std::mem::take(&mut self.pending_rdm) {
                    self.ask_rdm();
                }
                if std::mem::take(&mut self.protection.after_unlock) {
                    self.ask_protect();
                }
                if std::mem::take(&mut self.pending_regroup) {
                    self.open_regroup();
                }
                if std::mem::take(&mut self.pending_undo) {
                    self.undo_bulk();
                }
                if let Some(id) = self.pending_copy.take() {
                    self.copy_password(id);
                }
                if let Some(id) = self.pending_show.take() {
                    self.toggle_secret(id);
                }
            }
        }
    }

    fn confirm_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(removal) = &self.confirm_delete else { return };
        let ids: std::collections::HashSet<Uuid> = removal.entries.iter().copied().collect();
        let entries: Vec<&Entry> = self.db.entries.iter().filter(|e| ids.contains(&e.id)).collect();
        if entries.is_empty() && removal.folder.is_none() {
            self.confirm_delete = None;
            return;
        }
        let p = theme::palette(ctx);
        let one = entries.len() == 1 && removal.folder.is_none();
        let quoted = |names: &[&str]| {
            let shown = names.iter().take(5).map(|n| tr!("« {n} »", n = n)).collect::<Vec<_>>().join(", ");
            if names.len() > 5 {
                tr!("{shown} et {} de plus", names.len() - 5, shown = shown)
            } else {
                shown
            }
        };
        let within =
            |f: &str| removal.folder.as_ref().is_some_and(|d| f == d || f.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with('/')));
        let (inner, outer): (Vec<_>, Vec<_>) = self.db.groups.iter().partition(|g| within(&g.folder));
        let title = match &removal.folder {
            Some(f) => tr!("Supprimer le dossier « {} » ?", f.rsplit('/').next().unwrap_or(f)),
            None if one => tr!("Supprimer « {} » ?", entries[0].name),
            None => tr!("Supprimer {} connexions ?", entries.len()),
        };
        let what = if one {
            tr!("La fiche et son mot de passe enregistré seront effacés. Tu pourras annuler, jusqu'à la suppression suivante ou la fermeture de Hublot.").to_string()
        } else {
            let subs = self.db.folder_tree().iter().filter(|f| within(f)).count().saturating_sub(1);
            let mut parts = vec![trn!("{} connexion(s)", entries.len())];
            if subs > 0 {
                parts.push(trn!("{} sous-dossier(s)", subs));
            }
            if !inner.is_empty() {
                parts.push(trn!("{} groupe(s) de lancement", inner.len()));
            }
            tr!("Seront effacés, avec les mots de passe enregistrés : {}. Tu pourras annuler, jusqu'à la suppression suivante ou la fermeture de Hublot.", parts.join(", "))
        };
        let jumps: Vec<&str> = self
            .db
            .entries
            .iter()
            .filter(|e| !ids.contains(&e.id) && e.jump().is_some_and(|j| ids.contains(&j)))
            .map(|e| e.name.as_str())
            .collect();
        let groups: Vec<&str> = outer.iter().filter(|g| g.entries.iter().any(|e| ids.contains(e))).map(|g| g.name.as_str()).collect();
        let open = self.tabs.iter().filter(|t| matches!(t, Tab::Session(s) if ids.contains(&s.entry_id) && !s.ended())).count();
        let mut uses = Vec::new();
        if !jumps.is_empty() {
            let names = quoted(&jumps);
            uses.push(match (one, jumps.len()) {
                (true, 1) => tr!("Sert de rebond SSH à {}, qui ne pourra plus se connecter.", names),
                (true, _) => tr!("Sert de rebond SSH à {}, qui ne pourront plus se connecter.", names),
                (false, 1) => tr!("L'une d'elles sert de rebond SSH à {}, qui ne pourra plus se connecter.", names),
                (false, _) => tr!("L'une d'elles sert de rebond SSH à {}, qui ne pourront plus se connecter.", names),
            });
        }
        if !groups.is_empty() {
            let names = quoted(&groups);
            uses.push(match (one, groups.len()) {
                (true, 1) => tr!("Sera retirée du groupe {}.", names),
                (true, _) => tr!("Sera retirée des groupes {}.", names),
                (false, 1) => tr!("Des connexions seront retirées du groupe {}.", names),
                (false, _) => tr!("Des connexions seront retirées des groupes {}.", names),
            });
        }
        match open {
            0 => {}
            1 if one => uses.push(tr!("Sa session en cours sera fermée.").into()),
            1 => uses.push(tr!("1 session en cours sera fermée.").into()),
            n => uses.push(tr!("{n} sessions en cours seront fermées.", n = n)),
        }
        let mut decision = None;
        let resp = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_width(if one { 360.0 } else { 420.0 });
            ui.add(egui::Label::new(egui::RichText::new(title).heading()).wrap());
            ui.add_space(theme::SPACE_S);
            ui.label(egui::RichText::new(what).color(p.muted));
            if !one && !entries.is_empty() {
                ui.add_space(theme::SPACE_M);
                let height = (ctx.content_rect().height() - 330.0).clamp(60.0, 180.0);
                egui::Frame::new().fill(p.field).corner_radius(egui::CornerRadius::same(6)).inner_margin(8).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show_rows(
                        ui,
                        18.0,
                        entries.len(),
                        |ui, range| {
                            for e in &entries[range] {
                                ui.horizontal(|ui| {
                                    ui.label(theme::icon(crate::icon_ui::shown_glyph(e), 12.0).color(HublotApp::entry_tint(&p, e)));
                                    ui.add(egui::Label::new(&e.name).truncate());
                                });
                            }
                        },
                    );
                });
            }
            for u in &uses {
                ui.add_space(theme::SPACE_M);
                ui.label(egui::RichText::new(u).color(p.warn));
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let label = if one { tr!("Supprimer").to_string() } else { trn!("Supprimer {} connexion(s)", entries.len()) };
                let label = if entries.is_empty() { tr!("Supprimer le dossier").to_string() } else { label };
                let del =
                    ui.add(egui::Button::new(egui::RichText::new(label).color(p.on_accent)).fill(p.danger).min_size(egui::vec2(0.0, 32.0)));
                // Plusieurs fiches d'un coup : il faut cliquer, une touche Entrée de trop ne suffit pas.
                if del.clicked() || one && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
                if let Some(removal) = self.confirm_delete.take() {
                    self.delete(&removal);
                }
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
        use crate::quit::step;
        step("enregistrement");
        self.forget_deleted();
        self.poll_clipboard(true);
        self.close_journal();
        self.save_readings(true);
        self.write_layout();
        crate::tray::remove();
        step("onglets");
        self.close_tabs();
        crate::health_ui::wait_sessions(std::time::Duration::from_secs(3));
        step("réseaux VPN");
        self.close_vpns();
        if !self.demo {
            let _ = crate::awake::set(false, &self.db_path);
        }
        step("fenêtre et carte graphique");
        crate::quit::keep_dlls();
    }
}

impl HublotApp {
    /// Applique les tailles de texte choisies, et retient celle que donnent Ctrl + et Ctrl -.
    fn follow_text_size(&mut self, ctx: &egui::Context) {
        let s = &mut self.db.settings;
        theme::set_terminal_size(ctx, s.terminal_size.clamp(*store::TERMINAL_SIZE.start(), *store::TERMINAL_SIZE.end()));
        let (min, max) = (*store::TEXT_SCALE.start(), *store::TEXT_SCALE.end());
        let shown = (ctx.zoom_factor() * 100.0).round() as u16;
        let by_keyboard = s.text_scale == self.zoom_seen && shown != self.zoom_seen;
        if s.text_scale == self.zoom_seen && !by_keyboard {
            return;
        }
        s.text_scale = if by_keyboard { shown } else { s.text_scale }.clamp(min, max);
        self.zoom_seen = s.text_scale;
        ctx.set_zoom_factor(f32::from(self.zoom_seen) / 100.0);
        // shortcut: à 150 %, la fenêtre demande 1140 points de large ; Ctrl 0 revient en arrière sur un écran plus étroit.
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(crate::MIN_SIZE.into()));
        // Carnet chiffré pas encore ouvert, ou illisible : rien à enregistrer. Pendant l'accueil, c'est sa fin qui écrit le carnet.
        if by_keyboard && !self.read_only && !self.ask_language && self.welcome.is_none() {
            self.save();
        }
    }

    /// Applique le réglage « Veille ». La démo ne touche pas aux réglages de Windows.
    pub fn apply_awake(&mut self) {
        if self.demo {
            return;
        }
        if let Err(e) = crate::awake::set(self.db.settings.keep_awake, &self.db_path) {
            self.toasts.error(tr!("Veille : {e}", e = format_args!("{e:#}")));
        }
    }

    fn background(&mut self, ctx: &egui::Context) {
        self.poll_launches();
        self.poll_backups(ctx);
        self.poll_updates(ctx);
        self.poll_journal(ctx);
        self.poll_sessions(ctx);
        self.poll_vpn();
        self.poll_openvpn(ctx);
        self.poll_health(ctx);
        self.vitals.poll();
        self.save_clients(false);
        self.poll_certs(ctx);
        self.poll_pings(ctx);
        self.save_readings(false);
        self.poll_clipboard(false);
        self.auto_lock(ctx);
        self.auto_lock_bitwarden(ctx);
    }

    /// Une image complète de l'interface.
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.follow_text_size(&ctx);
        self.follow_discreet();
        if ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()) {
            self.last_activity = Instant::now();
        }
        // Une capture montre l'état final, sans attendre d'animation.
        crate::perf_ui::apply_animations(&ctx, self.os_animations && !self.db.settings.perf.no_animations && self.capture.is_none());
        self.load_icons(&ctx);
        self.poll_bench();
        if self.hwnd.is_none() {
            self.hwnd = crate::rdp_embed::main_window();
            if let Some(h) = self.hwnd {
                crate::cursor::leave_to_children(h);
            }
        }
        if self.locked_notebook.is_some() {
            self.locked_ui(ui);
        } else if self.ask_language {
            self.ask_language_ui(ui);
        } else if self.welcome.is_some() {
            self.welcome_ui(ui);
        } else {
            self.shortcuts(&ctx);
            self.poll_resume();
            self.offer_cleanup();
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
        self.vpn_window(&ctx);
        self.palette_ui(&ctx);
        self.vault_window(&ctx);
        self.rdm_window(&ctx);
        self.poll_bitwarden(&ctx);
        self.confirm_delete_modal(&ctx);
        self.resume_modal(&ctx);
        self.cleanup_modal(&ctx);
        self.former_modal(&ctx);
        self.update_modal(&ctx);
        // Menu ouvert ou fermé après le dessin des sessions : elles s'y adaptent à l'image suivante.
        let overlay = self.overlay_open();
        if std::mem::replace(&mut self.overlay_seen, overlay) != overlay {
            ctx.request_repaint();
        }
        crate::log_ui::log_clicks(&ctx);
        if self.toasts.show(&ctx) {
            self.undo_delete();
        }
        crate::cursor::calm(&ctx);
        if let Some(c) = self.capture.as_mut() {
            // Un onglet masqué n'est plus suivi : seul celui à l'écran compte.
            let connecting = self.launch_queue.busy()
                || self.tabs.get(self.active).is_some_and(|t| match t {
                    Tab::Session(s) => match &s.kind {
                        _ if s.retrying() => false,
                        _ if s.tunnel.as_ref().is_some_and(|t| !t.ready()) => !s.started(),
                        crate::session::SessionKind::Rdp(r) => r.connecting(),
                        crate::session::SessionKind::Web(w) => w.loading(),
                        crate::session::SessionKind::Hyper(h) => h.connecting(),
                        crate::session::SessionKind::Veeam(h) => h.connecting(),
                        crate::session::SessionKind::Ssh(h) => h.connecting(),
                        crate::session::SessionKind::Vnc(v) => v.connecting(),
                        crate::session::SessionKind::Line(h) => h.connecting(),
                        crate::session::SessionKind::Shell(_) => false,
                    },
                    Tab::Health(h) => h.connecting(),
                    _ => false,
                });
            c.tick(&ctx, !self.bench.running() && !connecting);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Application hors démo, sur une base temporaire ; rien ne s'affiche ni ne se connecte.
    pub(crate) fn app(dir: &std::path::Path) -> HublotApp {
        let mut app = HublotApp::open(&egui::Context::default(), Database::default(), dir.join("data.json"), None, dir.join("vault.bin"));
        for (name, proto) in [("SRV-HV-01", Protocol::Rdp), ("Portail", Protocol::Web)] {
            let mut e = Entry::new(name, proto);
            e.host = "192.0.2.1".into();
            app.db.upsert(e);
        }
        app
    }

    /// Dessine une image avec ces événements, comme le ferait la fenêtre.
    pub(crate) fn step(app: &mut HublotApp, events: Vec<egui::Event>) -> egui::FullOutput {
        let ctx = app.ctx.clone();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let input = egui::RawInput { screen_rect: Some(screen), events, focused: true, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
        out
    }

    pub(crate) fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    /// Application prête à dessiner (polices et thème chargés).
    pub(crate) fn drawn_app(dir: &std::path::Path) -> HublotApp {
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
    pub(crate) fn text_at(out: &egui::FullOutput, text: &str) -> egui::Pos2 {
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

    fn click_at(app: &mut HublotApp, pos: egui::Pos2) {
        step(app, vec![egui::Event::PointerMoved(pos)]);
        step(app, vec![button(pos, true)]);
        step(app, vec![button(pos, false)]);
    }

    /// Le bouton clair / sombre revient au thème sombre choisi, pas au sombre de base.
    #[test]
    fn bouton_de_theme_revient_au_theme_choisi() {
        use hublot_core::ThemeChoice::*;
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let ctx = app.ctx.clone();
        // Base d'avant la 0.14 : seul le thème en cours est connu.
        app.db.settings.theme = Oled;
        theme::apply(&ctx, Oled);
        app.toggle_theme(&ctx);
        assert_eq!(app.db.settings.theme, Light);
        app.toggle_theme(&ctx);
        assert_eq!(app.db.settings.theme, Oled);
        // Choisis dans les réglages, l'un puis l'autre.
        theme::choose(&ctx, &mut app.db.settings, RetroVert);
        theme::choose(&ctx, &mut app.db.settings, Corail);
        app.toggle_theme(&ctx);
        assert_eq!(app.db.settings.theme, RetroVert);
        app.toggle_theme(&ctx);
        assert_eq!(app.db.settings.theme, Corail);
    }

    pub fn right_click(app: &mut HublotApp, pos: egui::Pos2) {
        let b =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
        step(app, vec![egui::Event::PointerMoved(pos)]);
        step(app, vec![b(true)]);
        step(app, vec![b(false)]);
        step(app, vec![]);
    }

    #[test]
    fn clic_droit_dans_le_vide() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        for empty in [false, true] {
            if empty {
                app.db.entries.clear();
                app.db.groups.clear();
                app.db.folders.clear();
            }
            for _ in 0..3 {
                step(&mut app, vec![]);
            }
            // Bas du volet, sous la dernière ligne.
            let below = egui::pos2(side_edge(&app) / 2.0, 700.0);
            right_click(&mut app, below);
            click(&mut app, "Nouveau dossier…");
            assert_eq!(app.folder_rename, Some((String::new(), String::new())), "carnet vide : {empty}");
            step(&mut app, vec![]);
            step(&mut app, vec![egui::Event::Text(format!("Port {empty}"))]);
            click(&mut app, "Créer");
            assert!(app.folder_rename.is_none());
            let out = step(&mut app, vec![]);
            text_at(&out, &format!("Port {empty}"));
        }
        let below = egui::pos2(side_edge(&app) / 2.0, 700.0);
        right_click(&mut app, below);
        click(&mut app, "Nouvelle connexion");
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        click(&mut app, "Synology");
        assert!(matches!(app.tabs.get(app.active), Some(Tab::Editor(ed)) if ed.entry.web_kind == hublot_core::WebKind::Synology));
        app.rename_folder("Port true", "Quai");
        assert_eq!(app.db.folder_tree(), ["Quai"]);
    }

    /// Disposition enregistrée avant la 0.14 : le volet Outils arrive une fois, et reste fermé si on le ferme.
    #[test]
    fn volet_outils_ajoute_une_seule_fois() {
        use crate::sidebar::SidePane;
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.db_path = dir.path().join("data.json");
        app.toggle_side(SidePane::Tools);
        assert!(!app.side_visible(SidePane::Tools));
        app.write_layout();
        let path = crate::layout::path_for(&app.db_path);
        let now = std::fs::read_to_string(&path).unwrap();
        let mut old: serde_json::Value = serde_json::from_str(&now).unwrap();
        old.as_object_mut().unwrap().remove("tools_pane");
        std::fs::write(&path, old.to_string()).unwrap();
        app.load_layout();
        assert!(app.side_visible(SidePane::Tools) && app.side_visible(SidePane::Tree));
        std::fs::write(&path, now).unwrap();
        app.load_layout();
        assert!(!app.side_visible(SidePane::Tools), "fermé par l'utilisateur");
        app.demo = true;
        app.toggle_side(SidePane::Tools);
        step(&mut app, vec![]);
        step(&mut app, vec![]);
        click(&mut app, "DNS");
        assert!(matches!(app.tabs.get(app.active), Some(Tab::Tools)));
        click(&mut app, "Multi-ping");
        assert!(matches!(app.tabs.get(app.active), Some(Tab::MultiPing(_))));
    }

    /// Un seul menu des outils à l'écran, et une page centrée à toutes les largeurs.
    #[test]
    fn page_outils_centree_avec_un_seul_menu() {
        use crate::sidebar::SidePane;
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = true;
        app.open_tab(Tab::Tools);
        let shown = |app: &mut HublotApp, width: f32| {
            let size = egui::vec2(width, 1400.0);
            let ctx = app.ctx.clone();
            let mut out = None;
            // Assez d'images pour finir le fondu d'ouverture, qui change les couleurs.
            for _ in 0..30 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                let mut o = ctx.run_ui(input, |ui| app.draw(ui));
                o.textures_delta.clear();
                out = Some(o);
            }
            out.unwrap()
        };
        let surface = theme::palette(&app.ctx).surface;
        let blocks = |out: &egui::FullOutput| -> Vec<egui::Rect> {
            let rect = |s: &egui::epaint::ClippedShape| match &s.shape {
                egui::Shape::Rect(r) if r.fill == surface && r.rect.width() > 400.0 && r.rect.height() > 60.0 => Some(r.rect),
                _ => None,
            };
            out.shapes.iter().filter_map(rect).collect()
        };
        let count = |out: &egui::FullOutput, name: &str| texts(out).lines().filter(|l| l.ends_with(name)).count();
        // Volet « Connexions » devant : la page montre son propre menu.
        let out = shown(&mut app, 1900.0);
        assert_eq!((count(&out, "Wake-on-LAN"), count(&out, "Scanner réseau")), (1, 1));
        let right = blocks(&out).iter().map(|b| b.right()).fold(0.0, f32::max);
        assert_eq!(
            blocks(&out).iter().filter(|b| (b.right() - right).abs() < 2.0).count(),
            2,
            "carte et bloc alignés : {:?}",
            blocks(&out)
        );
        // Volet « Outils » devant : il suffit.
        app.toggle_side(SidePane::Tools);
        app.toggle_side(SidePane::Tools);
        for width in [1000.0, 1400.0, 1900.0, 2600.0] {
            let out = shown(&mut app, width);
            assert_eq!((count(&out, "Wake-on-LAN"), count(&out, "Scanner réseau")), (1, 0), "{width}");
            let page =
                app.dock.iter_leaves().find(|(_, l)| l.tabs().iter().any(|t| matches!(t, crate::dock::Pane::Doc(_)))).unwrap().1.viewport;
            let blocks = blocks(&out);
            assert!(!blocks.is_empty(), "{width}");
            for b in blocks {
                assert!((b.center().x - page.center().x).abs() < 2.0, "{width} : bloc {b:?} dans {page:?}");
            }
        }
    }

    /// Réglages, tableau de bord et import : autant de place à gauche qu'à droite, quelle que soit la largeur.
    #[test]
    fn les_pages_sont_centrees() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.toggle_column();
        for (tab, width) in [
            (Tab::Settings, crate::settings_ui::PAGE_W + 34.0),
            (Tab::Dashboard, crate::dashboard_ui::WIDTH),
            (Tab::Import(Box::default()), crate::settings_ui::PAGE_W),
        ] {
            app.tabs.clear();
            app.open_tab(tab);
            for window in [1000.0, 1400.0, 2600.0] {
                let ctx = app.ctx.clone();
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(window, 1400.0));
                let mut left = f32::MAX;
                for _ in 0..3 {
                    let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| app.draw(ui));
                    out.textures_delta.clear();
                    let title = crate::tabs::tab_title(&app, &app.tabs[0]).1;
                    left = out
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == title && t.pos.y > 80.0 => Some(t.visual_bounding_rect().left()),
                            _ => None,
                        })
                        .fold(f32::MAX, f32::min);
                }
                // Les réglages ont en plus leur menu, à gauche.
                let rail = if matches!(app.tabs[0], Tab::Settings) { 230.0 } else { 0.0 };
                let want = ((window - width - rail) / 2.0).max(0.0);
                assert!((left - want).abs() < 40.0, "{window} : titre à {left}, attendu vers {want}");
            }
        }
    }

    /// Ctrl+B masque la colonne et la rend telle quelle, avec les documents arrangés entre-temps.
    #[test]
    fn colonne_masquee_puis_rendue() {
        use crate::dock::Pane;
        use crate::sidebar::SidePane;
        let ctrl_b = || vec![key(egui::Key::B, egui::Modifiers::CTRL)];
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.open_tab(Tab::Tools);
        step(&mut app, vec![]);
        app.write_layout();
        let file = crate::layout::path_for(&app.db_path);
        let before = std::fs::read_to_string(&file).unwrap();
        let sides = |app: &HublotApp| app.dock.iter_all_tabs().filter(|(_, p)| matches!(p, Pane::Side(_))).count();
        assert_eq!(sides(&app), 3);

        step(&mut app, ctrl_b());
        assert_eq!(sides(&app), 0);
        step(&mut app, vec![]);
        app.write_layout();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "masquer la colonne n'est pas la perdre");

        // Documents séparés en deux pendant ce temps.
        app.open_tab(Tab::Settings);
        step(&mut app, vec![]);
        let second = Pane::Doc(app.tab_key(1).unwrap());
        crate::dock::remove_pane(&mut app.dock, &second);
        app.dock.main_surface_mut().split_below(egui_dock::NodeIndex::root(), 0.5, vec![second]);
        step(&mut app, ctrl_b());
        step(&mut app, vec![]);
        assert_eq!(sides(&app), 3);
        assert!(crate::layout::is_sound(&app.dock));
        let zone = |p: Pane| app.dock.find_tab(&p).map(|t| t.node).unwrap();
        assert_ne!(zone(Pane::Doc(app.tab_key(0).unwrap())), zone(second), "les deux documents restent séparés");
        assert_eq!(zone(Pane::Side(SidePane::Tree)), zone(Pane::Side(SidePane::Tools)), "volets empilés comme avant");
        assert_ne!(zone(Pane::Side(SidePane::Tree)), zone(Pane::Side(SidePane::Favorites)));

        // La recherche a besoin de la colonne : elle revient.
        step(&mut app, ctrl_b());
        step(&mut app, vec![key(egui::Key::F, egui::Modifiers::CTRL)]);
        assert_eq!(sides(&app), 3);
    }

    /// La taille du texte suit le réglage et le clavier, et se retrouve au lancement suivant.
    #[test]
    fn taille_du_texte_gardee() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        for _ in 0..2 {
            step(&mut app, vec![key(egui::Key::Plus, egui::Modifiers::COMMAND)]);
        }
        step(&mut app, vec![]);
        assert_eq!(app.db.settings.text_scale, 120);
        assert_eq!(Database::load(&app.db_path).unwrap().settings.text_scale, 120);
        app.db.settings.text_scale = 90;
        app.db.settings.terminal_size = 18;
        step(&mut app, vec![]);
        step(&mut app, vec![]);
        assert!((app.ctx.zoom_factor() - 0.9).abs() < 0.001);
        assert_eq!(theme::terminal_font(&app.ctx).size, 18.0);
        // Hors bornes, au clavier comme dans un carnet modifié à la main.
        app.db.settings.text_scale = 900;
        step(&mut app, vec![]);
        step(&mut app, vec![key(egui::Key::Plus, egui::Modifiers::COMMAND)]);
        step(&mut app, vec![]);
        step(&mut app, vec![]);
        assert_eq!(app.db.settings.text_scale, 150);
        assert!((app.ctx.zoom_factor() - 1.5).abs() < 0.001);
    }

    /// Un carnet écrit pendant l'accueil ferait croire, au lancement suivant, que le premier démarrage a déjà eu lieu.
    #[test]
    fn agrandir_au_premier_demarrage_n_ecrit_rien() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.ask_language = true;
        app.welcome = Some(Welcome::new(Page::Intro));
        let bigger = || vec![key(egui::Key::Plus, egui::Modifiers::COMMAND)];
        step(&mut app, bigger());
        step(&mut app, vec![]);
        app.ask_language = false;
        step(&mut app, bigger());
        step(&mut app, vec![]);
        assert!(!app.db_path.exists());
        app.finish_welcome();
        assert_eq!(Database::load(&app.db_path).unwrap().settings.text_scale, 120);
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

    fn drag(app: &mut HublotApp, from: egui::Pos2, to: egui::Pos2) {
        step(app, vec![egui::Event::PointerMoved(from)]);
        step(app, vec![button(from, true)]);
        step(app, vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
        step(app, vec![egui::Event::PointerMoved(to)]);
        step(app, vec![button(to, false)]);
        step(app, vec![]);
    }

    /// Ligne de l'arbre, à gauche, et non l'onglet ou le titre du même nom.
    fn row_at(app: &mut HublotApp, name: &str) -> egui::Pos2 {
        let out = step(app, vec![]);
        let row = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == name => Some(t.visual_bounding_rect().center()),
            _ => None,
        };
        let left = |a: &egui::Pos2, b: &egui::Pos2| a.x.total_cmp(&b.x);
        out.shapes.iter().filter_map(row).min_by(left).unwrap_or_else(|| panic!("« {name} » n'est pas dans l'arbre"))
    }

    fn click_with(app: &mut HublotApp, name: &str, modifiers: egui::Modifiers) {
        let pos = row_at(app, name);
        step(app, vec![egui::Event::PointerMoved(pos), egui::Event::ModifiersChanged(modifiers)]);
        for pressed in [true, false] {
            step(app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers }]);
        }
        step(app, vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
    }

    /// Cinq fiches de « a » à « e », et une dans « Clients ».
    fn tree_app(dir: &std::path::Path) -> HublotApp {
        let mut app = drawn_app(dir);
        app.db = Database::default();
        for (name, folder) in [("fa", ""), ("fb", ""), ("fc", ""), ("fd", ""), ("fe", ""), ("fx", "Clients")] {
            let mut e = Entry::new(name, Protocol::Rdp);
            e.folder = folder.into();
            app.db.upsert(e);
        }
        app.open_folders.clear();
        app
    }

    fn named(app: &HublotApp, ids: &[Uuid]) -> String {
        ids.iter().filter_map(|id| app.db.get(*id)).map(|e| e.name.trim_start_matches('f')).collect()
    }

    fn root(app: &HublotApp) -> String {
        let name = |i: &Item| match i {
            Item::Entry(id) => named(app, &[*id]),
            Item::Folder(f) => format!("[{f}]"),
            Item::Group(_) => "G".into(),
        };
        app.db.tree().children("").iter().map(name).collect()
    }

    #[test]
    fn ranger_a_la_souris_au_dessus_et_au_dessous() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = tree_app(dir.path());
        assert_eq!(root(&app), "[Clients]abcde");
        let at = |app: &mut HublotApp, name: &str, dy: f32| row_at(app, name) + egui::vec2(0.0, dy);
        let (from, to) = (at(&mut app, "fe", 0.0), at(&mut app, "fb", -8.0));
        drag(&mut app, from, to);
        assert_eq!(root(&app), "[Clients]aebcd", "au-dessus de b");
        let (from, to) = (at(&mut app, "fa", 0.0), at(&mut app, "fc", 8.0));
        drag(&mut app, from, to);
        assert_eq!(root(&app), "[Clients]ebcad", "au-dessous de c");
        // Le dossier lui-même, sous une fiche ; puis une fiche au milieu du dossier.
        let (from, to) = (at(&mut app, "Clients", 0.0), at(&mut app, "fb", 8.0));
        drag(&mut app, from, to);
        assert_eq!(root(&app), "eb[Clients]cad");
        let (from, to) = (at(&mut app, "fd", 0.0), at(&mut app, "Clients", 0.0));
        drag(&mut app, from, to);
        assert_eq!((root(&app).as_str(), app.db.entries_in("Clients").len()), ("eb[Clients]ca", 2));
        // Dans le vide sous la liste : à la fin de la racine.
        let (from, to) = (at(&mut app, "fe", 0.0), at(&mut app, "fa", 200.0));
        drag(&mut app, from, to);
        assert_eq!(root(&app), "b[Clients]cae");
        // Au clavier.
        app.selected = app.db.entries.iter().find(|e| e.name == "fe").map(|e| e.id);
        step(&mut app, vec![key(egui::Key::ArrowUp, egui::Modifiers::ALT)]);
        assert_eq!(root(&app), "b[Clients]cea");
        // Sous un filtre, rien ne se range.
        app.filter = "f".into();
        let (from, to) = (at(&mut app, "fb", 0.0), at(&mut app, "fa", 8.0));
        drag(&mut app, from, to);
        app.filter.clear();
        assert_eq!(root(&app), "b[Clients]cea");
    }

    #[test]
    fn choisir_plusieurs_fiches_avec_maj() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = tree_app(dir.path());
        let (shift, both) = (egui::Modifiers::SHIFT, egui::Modifiers::CTRL | egui::Modifiers::SHIFT);
        click_with(&mut app, "fd", egui::Modifiers::NONE);
        click_with(&mut app, "fb", shift);
        assert_eq!(named(&app, &app.marks), "bcd");
        click_with(&mut app, "fe", shift);
        assert_eq!(named(&app, &app.marks), "de", "toujours depuis la première cliquée");
        click_with(&mut app, "fa", both);
        assert_eq!(named(&app, &app.marks), "ade");
        click_with(&mut app, "fd", both);
        assert_eq!(named(&app, &app.marks), "ae");
        assert_eq!(app.tabs.len(), 1, "choisir n'ouvre pas d'onglet");
        // Glisser l'une d'elles les emporte toutes.
        let (from, to) = (row_at(&mut app, "fe"), row_at(&mut app, "Clients"));
        drag(&mut app, from, to);
        assert_eq!((root(&app).as_str(), app.db.entries_in("Clients").len()), ("[Clients]bcd", 3));
        assert!(app.marks.is_empty(), "dossier fermé : on ne les voit plus, elles ne sont plus choisies");
        // Un clic simple oublie le choix, Échap aussi.
        click_with(&mut app, "fb", egui::Modifiers::NONE);
        click_with(&mut app, "fd", shift);
        assert_eq!(app.marks.len(), 3);
        step(&mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.marks.is_empty());
        // Échap ferme d'abord le menu du clic droit, sans oublier le choix.
        click_with(&mut app, "fb", egui::Modifiers::NONE);
        click_with(&mut app, "fc", shift);
        let pos = row_at(&mut app, "fc");
        step(&mut app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let modifiers = egui::Modifiers::NONE;
            step(&mut app, vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers }]);
        }
        assert!(texts(&step(&mut app, vec![])).contains("2 connexions choisies"));
        step(&mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        step(&mut app, vec![]);
        assert!(!texts(&step(&mut app, vec![])).contains("connexions choisies"), "menu resté ouvert");
        assert_eq!(named(&app, &app.marks), "bc");
        // Suppr sur plusieurs : Entrée ne valide pas, le bouton si.
        click_with(&mut app, "fb", egui::Modifiers::NONE);
        click_with(&mut app, "fc", shift);
        step(&mut app, vec![key(egui::Key::Delete, egui::Modifiers::NONE)]);
        step(&mut app, vec![]);
        assert!(texts(&step(&mut app, vec![])).contains("Supprimer 2 connexions ?"));
        step(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(app.confirm_delete.is_some() && app.db.entries.len() == 6);
        click(&mut app, "Supprimer 2 connexions");
        assert_eq!((root(&app).as_str(), app.db.entries.len()), ("[Clients]d", 4));
    }

    #[test]
    fn supprimer_un_dossier_et_ses_mots_de_passe() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = tree_app(dir.path());
        app.demo = false;
        app.vault = Some(vault(dir.path()));
        let id = |app: &HublotApp, name: &str| app.db.entries.iter().find(|e| e.name == name).unwrap().id;
        let (a, b, x) = (id(&app, "fa"), id(&app, "fb"), id(&app, "fx"));
        app.db.move_to_folder(a, "Clients/Nord");
        for i in [a, b, x] {
            app.vault.as_mut().unwrap().set(i, "fictif").unwrap();
        }
        app.db.get_mut(b).unwrap().protocol = Protocol::Ssh;
        app.db.get_mut(b).unwrap().via = Some(x);
        app.edit(a);
        app.confirm_delete = Some(Removal { entries: app.db.entries_in("Clients"), folder: Some("Clients".into()) });
        step(&mut app, vec![]);
        let shown = texts(&step(&mut app, vec![]));
        assert!(
            shown.contains("Supprimer le dossier « Clients » ?")
                && shown.contains("2 connexions, 1 sous-dossier")
                && shown.contains("« fb »"),
            "{shown}"
        );
        click(&mut app, "Supprimer 2 connexions");
        let kept = |app: &HublotApp| [a, x, b].map(|i| app.vault.as_ref().unwrap().get(i).is_some());
        assert!(app.db.folder_tree().is_empty() && app.tabs.iter().all(|t| !matches!(t, Tab::Editor(_))));
        let saved = |app: &HublotApp| Database::load(&app.db_path).unwrap().entries.len();
        assert_eq!(saved(&app), 4, "écrit sur le disque");
        assert_eq!(kept(&app), [true; 3], "gardés tant que l'on peut annuler");
        // Ctrl+Z remet le dossier, ses fiches et leurs mots de passe.
        let (pressed, modifiers) = (true, egui::Modifiers::CTRL);
        step(&mut app, vec![egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed, repeat: false, modifiers }]);
        assert!(app.deleted.is_none() && app.db.get(a).is_some_and(|e| e.folder == "Clients/Nord"));
        assert_eq!((saved(&app), kept(&app)), (6, [true; 3]));
        // Le bouton « Annuler » de la notification, puis la suppression suivante : la première devient définitive.
        let folder = || Removal { entries: vec![], folder: Some("Clients".into()) };
        app.delete(&folder());
        step(&mut app, vec![]);
        click(&mut app, "Annuler la suppression");
        assert_eq!(saved(&app), 6);
        app.delete(&folder());
        app.delete(&Removal { entries: vec![b], folder: None });
        assert_eq!(kept(&app), [false, false, true]);
        app.forget_deleted();
        assert_eq!(kept(&app), [false; 3]);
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

    pub(crate) fn click(app: &mut HublotApp, text: &str) {
        let out = step(app, vec![]);
        let pos = text_at(&out, text);
        step(app, vec![egui::Event::PointerMoved(pos)]);
        step(app, vec![button(pos, true)]);
        step(app, vec![button(pos, false)]);
    }

    /// La page client s'enregistre quand la saisie est finie, suit son dossier et disparaît avec lui.
    #[test]
    fn page_client_enregistree_avec_son_dossier() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = tree_app(dir.path());
        app.demo = false;
        app.save();
        app.open_client("Clients");
        let contract = |app: &HublotApp, folder: &str| Database::load(&app.db_path).unwrap().folder_meta(folder).client.contract;
        step(&mut app, vec![]);
        let below = text_at(&step(&mut app, vec![]), "Numéro de contrat") + egui::vec2(0.0, 26.0);
        click_at(&mut app, below);
        step(&mut app, vec![egui::Event::Text("CT-7".into())]);
        step(&mut app, vec![]);
        assert_eq!(app.db.folder_meta("Clients").client.contract, "CT-7");
        app.save_clients(false);
        assert_eq!(contract(&app, "Clients"), "", "pas d'écriture à chaque lettre");
        // Cliquer ailleurs finit la saisie.
        let title = text_at(&step(&mut app, vec![]), "Contrat et consignes");
        click_at(&mut app, title);
        app.save_clients(false);
        assert_eq!(contract(&app, "Clients"), "CT-7");
        let x = app.db.entries.iter().find(|e| e.name == "fx").unwrap().clone();
        assert_eq!(app.client_of(&x).as_deref(), Some("Clients"));
        app.db.rename_folder("Clients", "Nord");
        app.follow_folder("Clients", "Nord");
        let shown = texts(&step(&mut app, vec![]));
        assert!(shown.contains("CT-7") || app.db.folder_meta("Nord").client.contract == "CT-7", "{shown}");
        assert!(!shown.contains("Ce dossier n'existe plus."), "{shown}");
        app.delete(&Removal { entries: app.db.entries_in("Nord"), folder: Some("Nord".into()) });
        assert!(texts(&step(&mut app, vec![])).contains("Ce dossier n'existe plus."));
        app.undo_delete();
        step(&mut app, vec![]);
        assert_eq!(app.db.folder_meta("Nord").client.contract, "CT-7");
    }

    /// La langue se choisit avant tout le reste, et reste choisie.
    #[test]
    fn langue_demandee_avant_l_accueil() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.db_path = dir.path().join("neuf.json");
        app.ask_language = true;
        app.welcome = Some(Welcome::new(Page::Intro));
        let shown = texts(&step(&mut app, vec![]));
        for l in hublot_core::lang::Lang::ALL {
            assert!(shown.contains(l.name()), "{shown}");
        }
        assert!(!shown.contains("Bienvenue"));
        click(&mut app, "Continuer");
        assert!(!app.ask_language);
        assert_eq!(hublot_core::lang::load(&app.db_path), Some(hublot_core::lang::current()));
        assert!(texts(&step(&mut app, vec![])).contains("Bienvenue"));
    }

    #[test]
    fn accueil_puis_hublot() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.welcome = Some(Welcome::new(Page::Intro));
        click(&mut app, "Continuer");
        assert_eq!(app.welcome.as_ref().map(|w| w.page), Some(Page::Rdm));
        click(&mut app, "Plus tard");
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
        assert_eq!(hublot_core::rdm::wanted(&app.db, Some(v)), [app.db.entries[1].id]);
        // L'étape 3 devient disponible pour la fiche restante.
        assert!(texts(&step(&mut app, vec![])).contains("2 fiches importées, 1 mot de passe à récupérer"));
        text_at(&step(&mut app, vec![]), "Récupérer les mots de passe maintenant");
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
            position: None,
        };
        app.db.upsert_group(g.clone());
        app.demo = false;
        app.launch_group(g.id);
        app.poll_launch_queue();
        assert!(app.vault_dialog.is_some());
        app.poll_launch_queue();
        assert_eq!(app.pending_connect, Some((g.entries[0], Way::Usual)), "la seconde fiche attend");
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
            ("Mots de passe", "Verrouillage du coffre"),
            ("Sauvegardes", "Ajouter une destination"),
            ("Système", "Veille"),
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

    /// Un réglage du coffre est écrit sur le disque, pas seulement gardé en mémoire.
    #[test]
    fn verrouillage_avec_windows_enregistre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.open_tab(Tab::Settings);
        app.settings_page = crate::settings_ui::SettingsPage::Passwords;
        step(&mut app, vec![]);
        let at = text_at(&step(&mut app, vec![]), "Verrouiller aussi quand je verrouille Windows");
        let before = app.db.settings.lock_with_windows;
        click_at(&mut app, at);
        step(&mut app, vec![]);
        assert_eq!(app.db.settings.lock_with_windows, !before);
        assert_eq!(Database::load(&app.db_path).unwrap().settings.lock_with_windows, !before);
    }

    /// Fermer l'onglet d'un éditeur ne jette pas une saisie sans prévenir.
    #[test]
    fn editeur_modifie_ferme_apres_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let id = app.db.entries[0].id;
        app.edit(id);
        let editing = |app: &HublotApp| app.tabs.iter().any(|t| matches!(t, Tab::Editor(_)));
        let cross = |app: &mut HublotApp| {
            let title = format!("Modifier {}", app.db.get(id).unwrap().name);
            step(app, vec![]);
            let out = step(app, vec![]);
            // Clic du milieu sur l'onglet, comme la croix.
            let at = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text().contains(&title) => Some(t.pos + t.galley.size() / 2.0),
                    _ => None,
                })
                .expect("onglet affiché");
            for pressed in [true, false] {
                let button = egui::PointerButton::Middle;
                step(
                    app,
                    vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() },
                    ],
                );
            }
            step(app, vec![]);
        };
        // Rien de modifié : fermé tout de suite.
        cross(&mut app);
        assert!(!editing(&app) && app.unsaved_prompt.is_none());
        app.edit(id);
        if let Some(Tab::Editor(ed)) = app.tabs.get_mut(app.active) {
            ed.entry.host = "10.9.9.9".into();
        }
        cross(&mut app);
        assert!(editing(&app), "la saisie est toujours là");
        assert_eq!(app.unsaved_prompt, Some(id));
        let at = text_at(&step(&mut app, vec![]), "Fermer sans enregistrer");
        click_at(&mut app, at);
        step(&mut app, vec![]);
        assert!(!editing(&app));
        assert_ne!(app.db.get(id).unwrap().host, "10.9.9.9");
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
            app.demo = false;
            let mut meta = app.db.folder_meta("Clients");
            meta.defaults.live = true;
            app.db.set_folder_meta("Clients", meta);
            let (t, ctx) = (Instant::now(), app.ctx.clone());
            // Fenêtre réduite : la liste est lue, aucun test ne part.
            app.poll_health_as(&ctx, true);
            println!("{n} fiches, état en direct relu en {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
            app.db.folders.clear();
            app.demo = true;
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

    pub(crate) fn vault(dir: &std::path::Path) -> Vault {
        let params = hublot_core::vault::KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };
        Vault::create_with(&dir.join("vault.bin"), "maître-fictif", params).unwrap()
    }

    /// Le compte du dossier sert à la fiche ; supprimé, il ne laisse rien derrière lui.
    #[test]
    fn compte_partage_du_dossier() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.vault = Some(vault(dir.path()));
        let account = hublot_core::Credential { name: "Admin".into(), username: "adm".into(), ..hublot_core::Credential::new() };
        let id = account.id;
        app.vault.as_mut().unwrap().set(id, "secret-fictif").unwrap();
        app.db.upsert_credential(account);
        app.db.entries[0].folder = "Clients/Acme".into();
        let defaults = hublot_core::FolderDefaults { credential: Some(id), ..Default::default() };
        app.db.set_folder_meta("Clients", hublot_core::FolderMeta { defaults, ..Default::default() });
        let entry = app.db.entries[0].id;
        app.connect(entry);
        let Tab::Session(s) = &app.tabs[0] else { panic!("pas de session") };
        assert_eq!(s.record.account, "adm");
        assert!(!s.connected(), "rien au journal tant que la connexion n'est pas faite");
        app.poll_journal(&app.ctx.clone());
        assert!(!dir.path().join("journal.jsonl").exists());
        app.close_tab(0);
        app.show_entry(entry);
        let out = step(&mut app, vec![]);
        text_at(&out, "Admin, défini par le dossier Clients");
        // Purge à l'ouverture du coffre : le compte n'est pas un orphelin.
        let db = &app.db;
        assert_eq!(app.vault.as_mut().unwrap().retain(|x| db.owns_secret(x)).unwrap(), 0);
        app.open_folder_settings("Clients");
        step(&mut app, vec![]);
        text_at(&step(&mut app, vec![]), "RD Gateway");
        app.folder_settings = None;
        app.edit_account(id);
        step(&mut app, vec![]);
        let out = step(&mut app, vec![]);
        click_at(&mut app, text_at(&out, "Supprimer…"));
        // La fenêtre grandit puis se recentre.
        step(&mut app, vec![]);
        let out = step(&mut app, vec![]);
        assert!(app.db.credential(id).is_some(), "confirmation demandée");
        click_at(&mut app, text_at(&out, "Supprimer"));
        assert!(app.db.credential(id).is_none() && app.vault.as_ref().unwrap().get(id).is_none());
    }

    #[test]
    fn fiche_transformee_en_compte_partage() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.vault = Some(vault(dir.path()));
        let id = app.db.entries[0].id;
        app.db.entries[0].username = "adm".into();
        app.db.entries[0].folder = "Clients/Acme".into();
        app.vault.as_mut().unwrap().set(id, "secret-fictif").unwrap();
        app.edit(id);
        app.new_account_from(0);
        let out = step(&mut app, vec![]);
        text_at(&out, "Admin Acme");
        // Le dernier « Enregistrer » est celui de la fenêtre, dessinée par-dessus l'éditeur.
        let pos = out.shapes.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().ends_with("Enregistrer") => Some(t.visual_bounding_rect().center()),
            _ => None,
        });
        click_at(&mut app, pos.unwrap());
        assert!(app.account_editor.is_none());
        let account = app.db.credentials[0].id;
        assert_eq!(app.vault.as_ref().unwrap().get(account), Some("secret-fictif"));
        app.save_editor(0);
        assert_eq!(app.db.get(id).unwrap().credential, Some(account));
        let saved = std::fs::read_to_string(dir.path().join("data.json")).unwrap();
        assert!(saved.contains("Admin Acme") && !saved.contains("secret-fictif"));
    }

    #[test]
    fn journal_et_bilan() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let path = dir.path().join("journal.jsonl");
        let mut r = hublot_core::journal::Record::new(&app.db.entries[0], false);
        r.start -= 3_700;
        hublot_core::journal::begin(&path, &r).unwrap();
        hublot_core::journal::end(&path, r.id).unwrap();
        app.open_journal();
        // À quelques secondes près : la machine peut être lente.
        assert!(texts(&step(&mut app, vec![])).contains("1:01:4"));
        app.open_report();
        text_at(&step(&mut app, vec![]), "Le coffre est verrouillé.");
        let mut v = vault(dir.path());
        v.set(app.db.entries[1].id, "azerty").unwrap();
        app.vault = Some(v);
        for _ in 0..200 {
            step(&mut app, vec![]);
            std::thread::sleep(Duration::from_millis(10));
            if matches!(&app.tabs[1], Tab::Report(r) if r.ready()) {
                break;
            }
        }
        let out = step(&mut app, vec![]);
        text_at(&out, "Faibles (1)");
        text_at(&out, "Portail");
        app.lock();
        text_at(&step(&mut app, vec![]), "Le coffre est verrouillé.");
    }

    #[test]
    fn clavier_rendu_au_terminal_sans_clic() {
        use crate::session::{keyboard_taken, Session, SessionKind};
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let ids: Vec<Uuid> = app.db.entries.iter().take(2).map(|e| e.id).collect();
        for id in &ids {
            let shell = crate::term_embed::Terminal::spawn(&app.ctx, "cmd.exe".into(), vec![]).unwrap();
            let record = hublot_core::journal::Record::new(app.db.get(*id).unwrap(), false);
            app.open_tab(Tab::Session(Box::new(Session::new(*id, SessionKind::Shell(Box::new(shell)), record))));
        }
        crate::session::want_keyboard(&app.ctx);
        let settle = |app: &mut HublotApp| (0..4).for_each(|_| drop(step(app, vec![])));
        settle(&mut app);
        assert!(keyboard_taken(&app.ctx), "à l'ouverture");
        let ctrl_tab = [true, false].map(|pressed| egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        });
        // Au terminal, Ctrl+Tab lui appartient : on passe par la fiche de l'autre.
        app.ctx.memory_mut(|m| m.focused().inspect(|id| m.surrender_focus(*id)));
        let before = app.active;
        step(&mut app, ctrl_tab.to_vec());
        settle(&mut app);
        assert_ne!(app.active, before);
        assert!(keyboard_taken(&app.ctx), "après un changement d'onglet");
        // Un clic dans l'arbre montre la session, sans lui donner F2 ni Suppr.
        let other = *ids.iter().find(|id| app.entry_tab(**id) != Some(app.active)).unwrap();
        app.preview(other);
        settle(&mut app);
        assert!(!keyboard_taken(&app.ctx), "après un clic dans l'arbre");
    }

    #[test]
    fn commandes_enregistrees_au_dessus_du_terminal() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let mut e = Entry::new("linux", Protocol::Ssh);
        e.host = "127.0.0.1".into();
        e.port = 1;
        let id = e.id;
        app.db.upsert(e);
        app.db.settings.ssh_commands = vec![hublot_core::SavedCommand { name: "Espace disque".into(), command: "df -h".into() }];
        app.connect(id);
        step(&mut app, vec![]);
        text_at(&step(&mut app, vec![]), "Espace disque");
    }

    /// Port local fermé : la connexion y est refusée tout de suite.
    fn closed_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    /// Rebond injoignable, disparu ou incompatible : jamais de connexion directe à la place.
    #[test]
    fn rebond_jamais_contourne() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let mut jump = Entry::new("bastion", Protocol::Ssh);
        (jump.host, jump.port) = ("127.0.0.1".into(), closed_port());
        let jump_id = jump.id;
        app.db.upsert(jump);
        for proto in [Protocol::Rdp, Protocol::Web, Protocol::Ssh] {
            // Le serveur visé écoute sur ce PC : une connexion directe se verrait.
            // Adresse à lui : un autre test, sur 127.0.0.1, peut viser un port tout juste libéré.
            let trap = std::net::TcpListener::bind("127.77.0.1:0").unwrap();
            trap.set_nonblocking(true).unwrap();
            let mut e = Entry::new("caché", proto);
            (e.host, e.port, e.via) = ("127.77.0.1".into(), trap.local_addr().unwrap().port(), Some(jump_id));
            if proto == Protocol::Web {
                e.host = format!("http://127.77.0.1:{}", e.port);
            }
            e.open_mode = OpenMode::External;
            let id = e.id;
            app.db.upsert(e);
            app.connect(id);
            let start = Instant::now();
            loop {
                step(&mut app, vec![]);
                let Some(Tab::Session(s)) = app.entry_tab(id).map(|i| &app.tabs[i]) else { panic!("ouverte dans Hublot") };
                if s.ended() {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
            text_at(&step(&mut app, vec![]), if proto == Protocol::Ssh { "Connexion impossible" } else { "Tunnel impossible" });
            assert!(trap.accept().is_err(), "aucune connexion directe");
            let i = app.entry_tab(id).unwrap();
            app.close_tab(i);
        }
        // Passerelle dans la fiche, client externe obligatoire, rebond supprimé : refus expliqué.
        let mut e = Entry::new("refusée", Protocol::Rdp);
        (e.host, e.via) = ("192.0.2.1".into(), Some(jump_id));
        let id = e.id;
        e.rdp.multimon = true;
        app.db.upsert(e.clone());
        app.connect(id);
        assert!(app.entry_tab(id).is_none());
        e.rdp.multimon = false;
        e.rdp.gateway_host = "passerelle".into();
        e.rdp.gateway_usage = hublot_core::rdp_options::GatewayUsage::Use;
        app.db.upsert(e.clone());
        app.connect(id);
        assert!(app.entry_tab(id).is_none());
        e.rdp.gateway_host.clear();
        app.db.upsert(e);
        app.db.remove(jump_id);
        app.connect(id);
        assert!(app.entry_tab(id).is_none());
    }

    /// Clic dans une fenêtre, une fois qu'elle a trouvé sa place.
    fn modal_click(app: &mut HublotApp, text: &str) {
        (0..3).for_each(|_| drop(step(app, vec![])));
        click(app, text);
    }

    /// Un menu de l'arbre masque le bureau RDP, même si l'arbre est dessiné après lui.
    #[test]
    fn menu_vu_avant_de_dessiner_les_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let pos = text_at(&step(&mut app, vec![]), "SRV-HV-01");
        let right =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
        step(&mut app, vec![egui::Event::PointerMoved(pos)]);
        step(&mut app, vec![right(true)]);
        step(&mut app, vec![right(false)]);
        text_at(&step(&mut app, vec![]), "Ouvrir en externe");
        let ctx = app.ctx.clone();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let mut seen = false;
        let input = egui::RawInput { screen_rect: Some(screen), focused: true, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            seen = app.overlay_open();
            app.draw(ui);
        });
        assert!(seen);
    }

    /// Regroupement validé à la main, coffre d'abord fermé.
    #[test]
    fn comptes_regroupes_apres_validation() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let mut v = vault(dir.path());
        for e in &mut app.db.entries {
            (e.folder, e.username) = ("Acme".into(), "adm".into());
            v.set(e.id, "secret-fictif").unwrap();
        }
        app.open_regroup();
        assert!(app.regroup.is_none() && app.vault_dialog.is_some() && app.pending_regroup, "coffre demandé");
        app.vault_dialog = None;
        app.vault = Some(v);
        app.open_regroup();
        modal_click(&mut app, "Regrouper");
        assert!(app.db.credentials.is_empty(), "rien de coché : rien ne change");
        modal_click(&mut app, "Acme : 2 fiches");
        modal_click(&mut app, "Regrouper");
        assert!(app.regroup.is_none());
        let account = app.db.credentials[0].id;
        assert!(app.db.entries.iter().all(|e| e.credential == Some(account)));
        assert_eq!(Database::load(&app.db_path).unwrap(), app.db, "enregistré");
        assert!(!std::fs::read_to_string(&app.db_path).unwrap().contains("secret-fictif"));
    }

    /// Restauration de bout en bout : liste, confirmation, remplacement, coffre à rouvrir.
    #[test]
    fn sauvegarde_restauree_depuis_la_fenetre() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.vault = Some(vault(dir.path()));
        app.save();
        let snap = hublot_core::backup::Snapshot::of(&app.db, &app.vault_path, None).unwrap();
        let dest = dir.path().join("dest");
        hublot_core::backup::run(&dest, &snap, None, 3, 1_766_000_000).unwrap();
        app.db.settings.backups.push(hublot_core::backup::Destination { path: dest.display().to_string(), ..Default::default() });
        app.db.entries.truncate(1);
        app.save();
        let id = app.db.entries[0].id;
        app.show_entry(id);
        app.open_restore();
        let start = Instant::now();
        let date = crate::backup_ui::fmt_local(1_766_000_000);
        while !step(&mut app, vec![]).shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == date)) {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
        }
        modal_click(&mut app, &date);
        // Essai seul : tout est lu, coffre compris, et rien ne change.
        modal_click(&mut app, "Faire un essai");
        while !texts(&step(&mut app, vec![])).contains("Carnet lu en entier, 2 fiches ; coffre ouvert") {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(Database::load(&app.db_path).unwrap().entries.len(), 1);
        modal_click(&mut app, "Continuer");
        assert_eq!(app.db.entries.len(), 1, "rien avant la confirmation");
        modal_click(&mut app, "Restaurer");
        while app.restore.is_some() {
            step(&mut app, vec![]);
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!((app.db.entries.len(), app.db.settings.backups.len()), (2, 1));
        assert_eq!(Database::load(&app.db_path).unwrap().entries.len(), 2);
        assert!(app.vault.is_none() && app.vault_dialog.is_some(), "mot de passe maître demandé");
        assert!(app.tabs.is_empty());
        assert_eq!(hublot_core::restore::find(&dir.path().join("avant-restauration"))[0].info.entries, Some(1));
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
        app.delete(&Removal { entries: vec![rdp], folder: None });
        assert_eq!(app.tabs.len(), 1);
    }

    /// VPN par commande : établi avant la session, gardé tant qu'un onglet du client est ouvert, puis coupé.
    #[test]
    fn vpn_du_dossier_suit_les_sessions() {
        use hublot_core::vpn::Vpn;
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let (up, down) = (dir.path().join("up"), dir.path().join("down"));
        let cmd = |f: &std::path::Path| format!("cmd.exe /c \"echo x>{}\"", f.display());
        // Adresse à lui : sur 127.0.0.1, un autre test pourrait écouter sur ce port.
        let port = std::net::TcpListener::bind("127.77.0.2:0").unwrap().local_addr().unwrap().port();
        let ids: Vec<Uuid> = ["un", "deux"]
            .into_iter()
            .map(|n| {
                let mut e = Entry::new(n, Protocol::Ssh);
                (e.host, e.port, e.folder, e.username) = ("127.77.0.2".into(), port, "Client/Site".into(), "essai".into());
                let id = e.id;
                app.db.upsert(e);
                id
            })
            .collect();
        let mut meta = app.db.folder_meta("Client");
        meta.defaults.vpn = Some(Vpn::Command { connect: cmd(&up), disconnect: cmd(&down) });
        app.db.set_folder_meta("Client", meta);

        let ctx = app.ctx.clone();
        // Plus long que le délai de Hublot (45 s) : c'est lui qui dit pourquoi le VPN n'est pas là.
        let wait = |app: &mut HublotApp, what: &str, done: &dyn Fn(&HublotApp) -> bool| {
            let t = Instant::now();
            while !done(app) {
                assert!(t.elapsed() < Duration::from_secs(60), "délai dépassé : {what}, messages : {:?}", app.toasts.texts());
                app.background(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        app.connect(ids[0]);
        app.connect(ids[1]);
        assert!(app.tabs.iter().all(|t| !matches!(t, Tab::Session(_))), "rien ne s'ouvre avant le VPN");
        wait(&mut app, "commande de connexion", &|_| up.exists());
        // Le serveur ne répond qu'une fois le VPN établi.
        let _server = std::net::TcpListener::bind(("127.77.0.2", port)).unwrap();
        wait(&mut app, "sessions", &|a| ids.iter().all(|id| a.tabs.iter().any(|t| matches!(t, Tab::Session(s) if s.entry_id == *id))));
        app.close_tab(app.entry_tab(ids[0]).unwrap());
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(6) {
            app.background(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!down.exists(), "VPN coupé alors qu'une session reste ouverte");
        app.close_tab(app.entry_tab(ids[1]).unwrap());
        wait(&mut app, "commande de déconnexion", &|_| down.exists());
    }

    /// Une commande qui contient un mot de passe du coffre n'est ni enregistrée ni lancée.
    #[test]
    fn identite_rdp_verifiee_derriere_un_vpn() {
        use hublot_core::rdp_options::AuthLevel;
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let mut meta = app.db.folder_meta("Clients/Acme");
        meta.defaults.vpn = Some(hublot_core::vpn::Vpn::Windows { name: "VPN".into() });
        app.db.set_folder_meta("Clients/Acme", meta);
        let level = |folder: &str, set| {
            let mut e = Entry::new(folder, Protocol::Rdp);
            e.folder = folder.into();
            e.rdp.auth_level = set;
            app.check_identity(&mut e);
            e.rdp.auth_level
        };
        assert_eq!(level("Clients/Acme/Site", AuthLevel::Default), AuthLevel::Warn);
        assert_eq!(level("Clients/Acme", AuthLevel::Connect), AuthLevel::Connect, "choix explicite respecté");
        assert_eq!(level("Ailleurs", AuthLevel::Default), AuthLevel::Default);
    }

    #[test]
    fn vpn_refuse_un_mot_de_passe_du_coffre() {
        use hublot_core::vpn::Vpn;
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let id = app.db.entries[0].id;
        let mut v = vault(dir.path());
        v.set(id, "secret-fictif").unwrap();
        let bad = Vpn::Command { connect: "vpn.exe -p secret-fictif".into(), disconnect: String::new() };
        let good = Vpn::Command { connect: "vpn.exe -c client".into(), disconnect: String::new() };
        assert!(!app.vpn_accepted(Some(&good)), "coffre fermé : impossible de vérifier");
        app.vault = Some(v);
        assert!(!app.vpn_accepted(Some(&bad)));
        let broken = Vpn::Command { connect: "vpn.exe".into(), disconnect: "vpn.exe \"stop".into() };
        assert!(!app.vpn_accepted(Some(&broken)), "déconnexion mal écrite");
        assert!(app.vpn_accepted(Some(&good)));
        let mut meta = app.db.folder_meta("");
        meta.defaults.vpn = Some(bad);
        app.db.set_folder_meta("C", meta);
        app.db.entries[0].folder = "C".into();
        app.connect(id);
        assert!(!app.vpn.busy() && app.entry_tab(id).is_none());
    }

    /// État en direct : muet par défaut, puis juste, dossier par dossier.
    #[test]
    fn etat_en_direct_par_dossier() {
        use hublot_core::live::Health;
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut add = |name: &str, folder: &str, port: u16| {
            let mut e = Entry::new(name, Protocol::Ssh);
            (e.host, e.port, e.folder) = ("127.0.0.1".into(), port, folder.into());
            let id = e.id;
            app.db.upsert(e);
            id
        };
        let port = server.local_addr().unwrap().port();
        let (up, down, other) = (add("a", "C/Site", port), add("b", "C", free), add("c", "D", port));
        let ctx = app.ctx.clone();
        app.poll_health(&ctx);
        assert_eq!(app.health.of(up), None, "rien n'est testé sans l'avoir demandé");
        let mut meta = app.db.folder_meta("C");
        meta.defaults.live = true;
        app.db.set_folder_meta("C", meta);
        let t = Instant::now();
        while app.health.of(up) != Some(Health::Up) || app.health.of(down) != Some(Health::Down) {
            assert!(t.elapsed() < Duration::from_secs(20), "{:?} {:?}", app.health.of(up), app.health.of(down));
            app.poll_health(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(app.health.of(other), None, "l'autre dossier n'est pas suivi");
    }

    /// Une fois le dossier déplié et la page affichée, plus aucune image n'est demandée d'office.
    #[test]
    fn aucune_animation_sans_fin() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        app.db.entries[0].folder = "C".into();
        app.open_folders.insert("C".into());
        app.unfolding = Some(("C".into(), Instant::now()));
        app.open_tab(Tab::Settings);
        let delay = |o: &egui::FullOutput| o.viewport_output.values().map(|v| v.repaint_delay).min().unwrap();
        assert_eq!(delay(&step(&mut app, vec![])), Duration::ZERO, "l'animation demande ses images");
        // Le temps d'egui avance d'une image à l'autre, même sans horloge : il faut assez
        // d'images, et pas seulement assez de temps, sur une machine lente.
        let (t, mut images) = (Instant::now(), 0);
        while t.elapsed() < Duration::from_millis(400) || images < 60 {
            step(&mut app, vec![]);
            images += 1;
        }
        // La mesure du PC réveille l'écran toutes les 2 s, pour une ou deux images : une
        // animation sans fin, elle, les demande toutes.
        let rest = (0..5).map(|_| delay(&step(&mut app, vec![]))).max().unwrap();
        assert!(rest > Duration::from_millis(100), "redessin continu : {rest:?}");
    }

    /// Tout ce que l'écran montre comme texte.
    pub(crate) fn texts(out: &egui::FullOutput) -> String {
        let text = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect::<Vec<_>>().join("\n")
    }

    /// Chiffrer, fermer, rouvrir : rien n'est lisible ni écrasé avant le mot de passe maître.
    #[test]
    fn carnet_chiffre_du_reglage_au_redemarrage() {
        use crate::notebook_ui::LockedNotebook;
        use hublot_core::sealed;
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.db.entries[0].folder = "Clients/Acme".into();
        app.save();
        app.open_tab(Tab::Settings);
        app.settings_page = crate::settings_ui::SettingsPage::Passwords;
        app.write_layout();
        app.ask_protect();
        assert!(app.vault_dialog.is_some() && !app.protection_open(), "le coffre d'abord");
        app.vault_dialog = None;
        app.vault = Some(vault(dir.path()));
        app.ask_protect();
        step(&mut app, vec![]);
        let out = step(&mut app, vec![]);
        let at = text_at(&out, "Chiffrer");
        click_at(&mut app, at);
        step(&mut app, vec![]);
        assert!(!app.protection_open(), "fait");
        for f in ["data.json", "layout.json"] {
            assert!(sealed::is_sealed_file(&dir.path().join(f)), "{f}");
        }
        assert_eq!(sealed::clear_copies(&app.db_path).len(), 1, "la copie de sécurité est signalée");
        // La disposition continue de s'écrire chiffrée.
        app.open_folders.insert("Clients".into());
        app.write_layout();
        assert!(sealed::is_sealed_file(&dir.path().join("layout.json")));
        let (db, before) = (app.db.clone(), std::fs::read(dir.path().join("layout.json")).unwrap());
        drop(app);

        // Redémarrage.
        sealed::set_key(&dir.path().join("data.json"), None);
        let mut app = drawn_app(dir.path());
        (app.demo, app.db, app.read_only) = (false, Database::default(), true);
        app.locked_notebook = Some(LockedNotebook::default());
        step(&mut app, vec![]);
        let out = step(&mut app, vec![]);
        assert!(texts(&out).contains("Ton carnet est chiffré") && !texts(&out).contains("SRV-HV-01"));
        app.write_layout();
        app.save_readings(true);
        assert_eq!(std::fs::read(dir.path().join("layout.json")).unwrap(), before, "rien n'est écrasé");
        let other = Vault::create(&dir.path().join("autre.bin"), "maitre-fictif").unwrap();
        assert!(!app.open_locked(&other) && app.locked_notebook.is_some(), "un autre coffre ne l'ouvre pas");
        let good = Vault::open(&app.vault_path, "maître-fictif").unwrap();
        assert!(app.open_locked(&good));
        assert!(app.db == db && !app.read_only && app.locked_notebook.is_none());
        assert!(app.open_folders.contains("Clients") && matches!(app.tabs[0], Tab::Settings), "disposition retrouvée");
        app.save();
        assert!(sealed::is_sealed_file(&app.db_path));
        sealed::set_key(&app.db_path, None);
    }

    #[test]
    fn alerte_de_sauvegarde_dans_la_barre_d_etat() {
        use hublot_core::backup::{BackupStatus, Destination};
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let p = theme::palette(&app.ctx);
        let alert = |app: &HublotApp| app.backup_alert(&p).map(|a| a.0).unwrap_or_default();
        assert_eq!(alert(&app), "Aucune sauvegarde planifiée");
        app.db.settings.backups.push(Destination { path: dir.path().join("dest").display().to_string(), ..Default::default() });
        assert_eq!(alert(&app), "Sauvegarde jamais faite");
        let ctx = app.ctx.clone();
        let wait = |app: &mut HublotApp, done: &dyn Fn(&HublotApp) -> bool| {
            for _ in 0..200 {
                app.poll_backups(&ctx);
                if done(app) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("trop long");
        };
        wait(&mut app, &|a| a.db.settings.backups[0].last_ok.is_some() && a.backup_checked(0));
        assert_eq!(alert(&app), "", "faite puis relue");
        // Abîmée ensuite : la relecture le voit.
        let dest = dir.path().join("dest");
        let name = hublot_core::backup::list(&dest).pop().unwrap();
        std::fs::write(dest.join(name).join("data.json"), "{").unwrap();
        app.recheck_backups();
        wait(&mut app, &|a| a.backup_checked(0));
        assert_eq!(alert(&app), "Dernière sauvegarde abîmée");
        app.db.settings.backups[0].record(BackupStatus { at: crate::backup_ui::now_unix(), ok: false, message: "absent".into() });
        assert!(alert(&app).starts_with("Sauvegarde en échec, dernière réussie"));
    }

    #[test]
    fn filtres_dans_l_arbre_et_la_palette() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.db.entries[0].folder = "Clients/Acme".into();
        app.filter = "client:acme type:rdp".into();
        step(&mut app, vec![]);
        let shown = texts(&step(&mut app, vec![]));
        assert!(shown.contains("SRV-HV-01") && shown.contains("1 résultat"), "{shown}");
        app.filter = "type:ssh".into();
        step(&mut app, vec![]);
        let shown = texts(&step(&mut app, vec![]));
        assert!(shown.contains("Aucune connexion ne correspond") && shown.contains("client:acme"), "l'aide apparaît");
        app.filter.clear();
        // Aucun résultat, puis plusieurs : la liste reprend toute sa hauteur.
        app.palette = Some(crate::palette::PaletteState { query: "zzzz".into(), sel: 0 });
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        app.palette.as_mut().unwrap().query.clear();
        for _ in 0..3 {
            step(&mut app, vec![]);
        }
        let out = step(&mut app, vec![]);
        let list = out.shapes.iter().find(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().starts_with("Entrée")));
        assert!(list.unwrap().clip_rect.height() > 200.0, "la liste reste coincée : {:?}", list.unwrap().clip_rect);
        app.palette = Some(crate::palette::PaletteState { query: "type:web".into(), sel: 0 });
        step(&mut app, vec![]);
        step(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::CTRL)]);
        assert!(matches!(app.tabs.last(), Some(Tab::Entry(id)) if *id == app.db.entries[1].id), "la seule fiche web");
    }

    /// Du clic à la conclusion, contre un port local fermé.
    #[test]
    fn diagnostic_d_un_port_ferme() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let id = app.db.entries[0].id;
        (app.db.entries[0].host, app.db.entries[0].port) = ("127.0.0.1".into(), closed_port());
        app.diagnose(id);
        let mut shown = String::new();
        for _ in 0..300 {
            shown = texts(&step(&mut app, vec![]));
            if shown.contains("Ça bloque") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(shown.contains("Ça bloque à l'étape « Port »") && shown.contains("refuse la connexion"), "{shown}");
        step(&mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.diagnosis.is_none(), "Échap ferme");
    }

    #[test]
    fn tableau_de_bord_et_suppression_d_une_fiche_utilisee() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        for (e, f) in app.db.entries.iter_mut().zip(["Clients/Acme", "Clients/Beta"]) {
            e.folder = f.into();
        }
        let mut veeam = Entry::new("Veeam Acme", Protocol::Web);
        (veeam.web_kind, veeam.folder) = (hublot_core::WebKind::Veeam, "Clients/Acme".into());
        let id = veeam.id;
        app.db.upsert(veeam);
        app.open_dashboard();
        step(&mut app, vec![]);
        let shown = texts(&step(&mut app, vec![]));
        assert!(shown.contains("Clients › Acme") && shown.contains("Jamais lu") && shown.contains("Aucune erreur connue"), "{shown}");
        let failed = vec!["Nuit".to_string()];
        let c = hublot_core::overview::Content::Backups { jobs: 1, failed, warnings: vec![], unknown: 0, repositories_down: vec![] };
        app.record_reading(id, Ok(c));
        app.record_reading(id, Err("délai dépassé".into()));
        let shown = texts(&step(&mut app, vec![]));
        assert!(
            shown.contains("1 sauvegarde en échec : Nuit") && shown.contains("délai dépassé") && shown.contains("1 client avec une erreur"),
            "{shown}"
        );
        app.save_readings(true);
        app.dashboard.readings.clear();
        app.load_readings();
        assert_eq!(app.dashboard.readings.len(), 1, "gardé au redémarrage");

        let (a, b) = (app.db.entries[0].id, app.db.entries[1].id);
        app.db.entries[0].protocol = Protocol::Ssh;
        (app.db.entries[1].protocol, app.db.entries[1].via) = (Protocol::Ssh, Some(a));
        app.db.upsert_group(hublot_core::LaunchGroup {
            id: Uuid::new_v4(),
            name: "Régie".into(),
            folder: String::new(),
            entries: vec![a, b],
            position: None,
        });
        app.confirm_delete = Some(Removal { entries: vec![a], folder: None });
        step(&mut app, vec![]);
        let shown = texts(&step(&mut app, vec![]));
        assert!(shown.contains("rebond SSH à « Portail »") && shown.contains("« Régie »"), "{shown}");
        step(&mut app, vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(app.confirm_delete.is_none() && app.db.get(a).is_some(), "Échap annule");
    }

    /// Le mot de passe ne se voit que sur demande, 30 secondes au plus, coffre ouvert.
    #[test]
    fn mot_de_passe_affiche_sur_demande() {
        const SECRET: &str = "Mouette-de-test-7";
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        let (id, other) = (app.db.entries[0].id, app.db.entries[1].id);
        let mut vault = Vault::create(&app.vault_path, "maitre-fictif").unwrap();
        vault.set(id, SECRET).unwrap();
        app.vault = Some(vault);
        app.show_entry(id);
        let seen = |app: &mut HublotApp| {
            step(app, vec![]);
            texts(&step(app, vec![])).contains(SECRET)
        };
        assert!(!seen(&mut app), "masqué au départ");
        app.toggle_secret(id);
        assert!(seen(&mut app));
        app.toggle_secret(id);
        assert!(!seen(&mut app), "remasqué à la demande");

        app.toggle_secret(id);
        app.shown_secret = Some((id, std::time::Instant::now() - SECRET_SHOWN));
        assert!(!seen(&mut app), "remasqué tout seul");

        // Dans l'éditeur, regarder n'est pas modifier.
        app.edit(id);
        assert!(!seen(&mut app));
        app.toggle_secret(id);
        assert!(seen(&mut app));
        assert!(matches!(&app.tabs[app.active], Tab::Editor(ed) if !ed.unsaved()));
        app.lock();
        assert!(!seen(&mut app), "coffre verrouillé");
        assert!(app.tabs.iter().all(|t| !matches!(t, Tab::Editor(ed) if !ed.password.is_empty())), "rien ne reste dans le champ");

        // Coffre fermé : le mot de passe maître d'abord, puis l'affichage.
        app.toggle_secret(id);
        assert_eq!((app.pending_show, app.shown_secret), (Some(id), None));
        app.vault_dialog = None;
        app.vault = Some(Vault::open(&app.vault_path, "maitre-fictif").unwrap());
        app.toggle_secret(other);
        assert_eq!(app.shown_secret, None, "rien à montrer");
        let log = std::fs::read_to_string(dir.path().join("data.json")).unwrap_or_default();
        assert!(!log.contains(SECRET));
    }

    /// « Seulement au lancement » : demandé au démarrage, puis ni délai ni Windows ne referme le coffre.
    #[test]
    fn mot_de_passe_maitre_seulement_au_lancement() {
        use std::sync::atomic::AtomicBool;
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.ask_at_launch();
        assert!(app.vault_dialog.is_none(), "pas encore de coffre");
        let vault = vault(dir.path());
        app.ask_at_launch();
        assert!(app.vault_dialog.is_none(), "réglage par défaut : demandé quand il sert");
        app.db.settings.vault_lock_minutes = 0;
        app.ask_at_launch();
        assert!(app.vault_dialog.take().is_some());

        app.vault = Some(vault);
        let ctx = app.ctx.clone();
        // Dix minutes sans activité : assez pour un délai de 5 min, sans dépasser l'âge du PC.
        let away = |app: &mut HublotApp| {
            app.windows_locked = Some(std::sync::Arc::new(AtomicBool::new(true)));
            app.last_activity = Instant::now() - Duration::from_secs(600);
            app.auto_lock(&ctx);
        };
        away(&mut app);
        assert!(app.vault.is_some(), "reste ouvert");
        app.db.settings.vault_lock_minutes = 5;
        app.db.settings.lock_with_windows = false;
        away(&mut app);
        assert!(app.vault.is_none(), "un délai le referme toujours");
    }

    /// Ancien défaut remplacé : dit une fois, puis plus jamais, même après un redémarrage.
    #[test]
    fn nouveau_delai_du_coffre_annonce_une_fois() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        vault(dir.path());
        app.db.settings.vault_delay_notice = true;
        app.tell_new_delay();
        assert!(app.toasts.last().is_some_and(|t| t.contains("après 3 h")), "{:?}", app.toasts.last());
        assert!(!app.db.settings.vault_delay_notice);
        let kept = hublot_core::Database::load(&app.db_path).unwrap();
        assert!(!kept.settings.vault_delay_notice, "noté dans le carnet");
    }
}
