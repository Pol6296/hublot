use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::{launch, Database, Entry, Protocol, ThemeChoice, Vault};

use crate::theme;
use uuid::Uuid;

use crate::tools_ui::ToolsState;
use crate::vault_ui::{Mode, Outcome, VaultDialog};

/// Verrouillage automatique du coffre après cette durée sans activité.
const AUTO_LOCK: Duration = Duration::from_secs(15 * 60);

/// Formulaire d'édition d'une entrée.
struct Editor {
    entry: Entry,
    tags: String,
    password: String,
    password_touched: bool,
    is_new: bool,
}

impl Editor {
    fn new(entry: Entry, is_new: bool) -> Self {
        Self {
            tags: entry.tags.join(", "),
            entry,
            password: String::new(),
            password_touched: false,
            is_new,
        }
    }
}

pub struct HublotApp {
    db: Database,
    db_path: PathBuf,
    selected: Option<Uuid>,
    search: String,
    editor: Option<Editor>,
    status: String,
    tools: ToolsState,
    show_tools: bool,
    show_settings: bool,
    vault: Option<Vault>,
    vault_path: PathBuf,
    vault_dialog: Option<VaultDialog>,
    /// Connexion demandée pendant que le coffre était verrouillé.
    pending_connect: Option<Uuid>,
    last_activity: Instant,
    /// Mode démo : rien n'est enregistré sur disque.
    demo: bool,
    capture: Option<crate::capture::Capture>,
}

impl HublotApp {
    pub fn load(ctx: &egui::Context, args: crate::capture::Args) -> Self {
        let mut app = if args.demo { Self::open(crate::demo::database(), PathBuf::new(), String::new(), PathBuf::new()) } else { Self::from_disk() };
        app.demo = args.demo;
        if app.demo {
            app.selected = app.db.entries.first().map(|e| e.id);
        }
        app.capture = args.screenshot.map(crate::capture::Capture::new);
        crate::theme::apply(ctx, args.theme.unwrap_or(app.db.settings.theme));
        app
    }

    fn from_disk() -> Self {
        let (db, db_path, status) = match Database::default_path() {
            Ok(path) => match Database::load(&path) {
                Ok(db) => (db, path, String::new()),
                Err(e) => (Database::default(), path, format!("Erreur de chargement : {e:#}")),
            },
            Err(e) => (Database::default(), PathBuf::from("data.json"), format!("{e:#}")),
        };
        let vault_path = Vault::default_path().unwrap_or_else(|_| PathBuf::from("vault.bin"));
        Self::open(db, db_path, status, vault_path)
    }

    fn open(db: Database, db_path: PathBuf, status: String, vault_path: PathBuf) -> Self {
        let vault_dialog = Vault::exists(&vault_path).then(|| VaultDialog::new(Mode::Unlock));
        Self {
            demo: false,
            capture: None,
            db,
            db_path,
            selected: None,
            search: String::new(),
            editor: None,
            status,
            tools: ToolsState::default(),
            show_tools: false,
            show_settings: false,
            vault: None,
            vault_path,
            vault_dialog,
            pending_connect: None,
            last_activity: Instant::now(),
        }
    }

    fn save(&mut self) {
        if self.demo {
            return;
        }
        if let Err(e) = self.db.save(&self.db_path) {
            self.status = format!("Échec de la sauvegarde : {e:#}");
        }
    }

    /// Ouvre la fenêtre adaptée : déverrouiller si le coffre existe, sinon le créer.
    fn ask_vault(&mut self) {
        let mode = if Vault::exists(&self.vault_path) { Mode::Unlock } else { Mode::Create };
        self.vault_dialog = Some(VaultDialog::new(mode));
    }

    fn lock(&mut self) {
        if self.vault.take().is_some() {
            self.status = "Coffre verrouillé".into();
        }
    }

    fn connect(&mut self, id: Uuid) {
        let Some(entry) = self.db.get(id).cloned() else { return };
        // Coffre existant mais verrouillé : on le déverrouille d'abord.
        if self.vault.is_none() && Vault::exists(&self.vault_path) {
            self.pending_connect = Some(id);
            self.ask_vault();
            return;
        }
        let password = self.vault.as_ref().and_then(|v| v.get(id));
        self.status = match launch::launch(&entry, &self.db.settings, password) {
            Ok(()) => format!("Connexion à {} lancée", entry.name),
            Err(e) => format!("{} : {e:#}", entry.name),
        };
    }

    fn delete(&mut self, id: Uuid) {
        if let Some(e) = self.db.remove(id) {
            // Coffre verrouillé : le mot de passe orphelin sera purgé au prochain déverrouillage.
            if let Some(v) = self.vault.as_mut() {
                let _ = v.remove(id);
            }
            self.status = format!("{} supprimée", e.name);
            if self.selected == Some(id) {
                self.selected = None;
            }
            self.save();
        }
    }

    fn new_entry(&mut self, protocol: Protocol) {
        let mut e = Entry::new("Nouvelle connexion", protocol);
        if let Some(sel) = self.selected.and_then(|id| self.db.get(id)) {
            e.folder = sel.folder.clone();
        }
        self.editor = Some(Editor::new(e, true));
    }

    // ---------- Panneaux ----------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("Fichier", |ui| {
                    if ui.button("Importer (JSON)…").clicked() {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                            match self.db.import(&p) {
                                Ok(n) => {
                                    self.status = format!("{n} entrée(s) importée(s)");
                                    self.save();
                                }
                                Err(e) => self.status = format!("Import : {e:#}"),
                            }
                        }
                    }
                    if ui.button("Exporter (JSON, sans mots de passe)…").clicked() {
                        ui.close();
                        if let Some(p) = rfd::FileDialog::new()
                            .set_file_name("hublot-export.json")
                            .save_file()
                        {
                            self.status = match self.db.export(&p) {
                                Ok(()) => format!("Exporté vers {}", p.display()),
                                Err(e) => format!("Export : {e:#}"),
                            };
                        }
                    }
                    ui.separator();
                    if ui.button("Réglages…").clicked() {
                        ui.close();
                        self.show_settings = true;
                    }
                });
                ui.menu_button("Coffre", |ui| {
                    let exists = Vault::exists(&self.vault_path);
                    if self.vault.is_some() {
                        if ui.button("Verrouiller").clicked() {
                            ui.close();
                            self.lock();
                        }
                        if ui.button("Changer le mot de passe maître…").clicked() {
                            ui.close();
                            self.vault_dialog = Some(VaultDialog::new(Mode::ChangeMaster));
                        }
                    } else if exists {
                        if ui.button("Déverrouiller…").clicked() {
                            ui.close();
                            self.ask_vault();
                        }
                    } else if ui.button("Créer le coffre…").clicked() {
                        ui.close();
                        self.ask_vault();
                    }
                });
                ui.menu_button("Nouvelle connexion", |ui| {
                    for p in Protocol::ALL {
                        if ui.button(p.label()).clicked() {
                            ui.close();
                            self.new_entry(p);
                        }
                    }
                });
                ui.toggle_value(&mut self.show_tools, "Outils");
                let dark = ui.ctx().theme() == egui::Theme::Dark;
                let (glyph, tip) = if dark { (theme::ic::SUN, "Passer en thème clair") } else { (theme::ic::MOON, "Passer en thème sombre") };
                if theme::ghost_icon(ui, glyph, tip).clicked() {
                    self.db.settings.theme = if dark { ThemeChoice::Light } else { ThemeChoice::Dark };
                    theme::apply(ui.ctx(), self.db.settings.theme);
                    self.save();
                }
                ui.separator();
                ui.label("Rechercher :");
                ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(220.0));
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{} connexion(s)", self.db.entries.len()));
                ui.separator();
                let vault_state = match &self.vault {
                    Some(v) => format!("Coffre ouvert ({} mot(s) de passe)", v.len()),
                    None if Vault::exists(&self.vault_path) => "Coffre verrouillé".into(),
                    None => "Pas de coffre".into(),
                };
                if ui.link(vault_state).clicked() && self.vault.is_none() {
                    self.ask_vault();
                }
                ui.separator();
                ui.label(&self.status);
            });
        });
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<(Uuid, Action)> = None;
        egui::Panel::left("tree")
            .resizable(true)
            .default_size(280.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let visible: Vec<&Entry> =
                        self.db.entries.iter().filter(|e| e.matches(&self.search)).collect();

                    let favs: Vec<&Entry> = visible.iter().copied().filter(|e| e.favorite).collect();
                    if !favs.is_empty() {
                        egui::CollapsingHeader::new(RichText::new("★ Favoris").strong())
                            .default_open(true)
                            .show(ui, |ui| {
                                for e in favs {
                                    entry_row(ui, e, self.selected, &mut action);
                                }
                            });
                    }

                    let mut by_folder: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
                    for e in &visible {
                        by_folder.entry(e.folder.as_str()).or_default().push(e);
                    }
                    for (folder, mut entries) in by_folder {
                        entries.sort_by_key(|e| e.name.to_lowercase());
                        let title = if folder.is_empty() { "(racine)" } else { folder };
                        egui::CollapsingHeader::new(title)
                            .id_salt(("folder", folder))
                            .default_open(true)
                            .show(ui, |ui| {
                                for e in entries {
                                    entry_row(ui, e, self.selected, &mut action);
                                }
                            });
                    }
                });
            });

        if let Some((id, act)) = action {
            match act {
                Action::Select => self.selected = Some(id),
                Action::Connect => self.connect(id),
                Action::Edit => {
                    if let Some(e) = self.db.get(id) {
                        self.editor = Some(Editor::new(e.clone(), false));
                    }
                }
                Action::Duplicate => {
                    if let Some(e) = self.db.get(id) {
                        let d = e.duplicate();
                        self.selected = Some(d.id);
                        self.db.upsert(d);
                        self.save();
                    }
                }
                Action::Delete => self.delete(id),
            }
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if self.editor.is_some() {
                self.editor_form(ui);
                return;
            }
            let Some(e) = self.selected.and_then(|id| self.db.get(id)).cloned() else {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.heading("Hublot");
                    ui.label("Sélectionne une connexion, ou crée-en une avec « Nouvelle connexion ».");
                    ui.label("Double-clic pour se connecter, clic droit pour les actions.");
                });
                return;
            };
            ui.heading(&e.name);
            ui.label(format!("{} — {}:{}", e.protocol.label(), e.host, e.port));
            ui.add_space(8.0);
            egui::Grid::new("details").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.label("Dossier");
                ui.label(if e.folder.is_empty() { "(racine)" } else { &e.folder });
                ui.end_row();
                ui.label("Utilisateur");
                ui.label(e.full_username());
                ui.end_row();
                ui.label("Tags");
                ui.label(e.tags.join(", "));
                ui.end_row();
            });
            if !e.notes.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("Notes").strong());
                ui.label(&e.notes);
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Se connecter").strong()).clicked() {
                    self.connect(e.id);
                }
                if ui.button("Modifier").clicked() {
                    self.editor = Some(Editor::new(e.clone(), false));
                }
                if ui.button("Copier l'hôte").clicked() {
                    ui.ctx().copy_text(e.host.clone());
                }
                if ui.button("Copier le mot de passe").clicked() {
                    match self.vault.as_ref().map(|v| v.get(e.id)) {
                        Some(Some(p)) => {
                            ui.ctx().copy_text(p.to_string());
                            self.status = "Mot de passe copié".into();
                        }
                        Some(None) => self.status = "Aucun mot de passe enregistré".into(),
                        None => self.ask_vault(),
                    }
                }
            });
        });
    }

    fn editor_form(&mut self, ui: &mut egui::Ui) {
        let folders = self.db.folders();
        let ed = self.editor.as_mut().unwrap();
        let mut save = false;
        let mut cancel = false;
        ui.heading(if ed.is_new { "Nouvelle connexion" } else { "Modifier la connexion" });
        ui.add_space(8.0);
        egui::Grid::new("editor").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            let e = &mut ed.entry;
            ui.label("Nom");
            ui.text_edit_singleline(&mut e.name);
            ui.end_row();

            ui.label("Type");
            let before = e.protocol;
            egui::ComboBox::from_id_salt("proto")
                .selected_text(e.protocol.label())
                .show_ui(ui, |ui| {
                    for p in Protocol::ALL {
                        ui.selectable_value(&mut e.protocol, p, p.label());
                    }
                });
            if before != e.protocol && e.port == before.default_port() {
                e.port = e.protocol.default_port();
            }
            ui.end_row();

            ui.label("Dossier");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut e.folder);
                egui::ComboBox::from_id_salt("folders")
                    .selected_text("▾")
                    .width(30.0)
                    .show_ui(ui, |ui| {
                        for f in &folders {
                            if ui.selectable_label(false, if f.is_empty() { "(racine)" } else { f }).clicked() {
                                e.folder = f.clone();
                            }
                        }
                    });
            });
            ui.end_row();

            ui.label(if e.protocol == Protocol::Web { "URL / hôte" } else { "Hôte" });
            ui.text_edit_singleline(&mut e.host);
            ui.end_row();

            ui.label("Port");
            ui.add(egui::DragValue::new(&mut e.port).range(1..=65535));
            ui.end_row();

            ui.label("Utilisateur");
            ui.text_edit_singleline(&mut e.username);
            ui.end_row();

            ui.label("Domaine");
            ui.text_edit_singleline(&mut e.domain);
            ui.end_row();

            ui.label("Mot de passe");
            let hint = if ed.is_new { "" } else { "(inchangé)" };
            if ui
                .add(egui::TextEdit::singleline(&mut ed.password).password(true).hint_text(hint))
                .changed()
            {
                ed.password_touched = true;
            }
            ui.end_row();

            ui.label("Tags");
            ui.add(egui::TextEdit::singleline(&mut ed.tags).hint_text("prod, client, …"));
            ui.end_row();

            ui.label("Favori");
            ui.checkbox(&mut e.favorite, "");
            ui.end_row();
        });

        let e = &mut ed.entry;
        if e.protocol == Protocol::Rdp {
            ui.add_space(8.0);
            ui.label(RichText::new("Options RDP").strong());
            ui.checkbox(&mut e.rdp.fullscreen, "Plein écran");
            ui.checkbox(&mut e.rdp.multimon, "Multi-écran");
            ui.checkbox(&mut e.rdp.admin_session, "Session admin (/admin)");
            ui.checkbox(&mut e.rdp.redirect_clipboard, "Presse-papiers");
            ui.checkbox(&mut e.rdp.redirect_drives, "Lecteurs locaux");
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Notes").strong());
        ui.add(egui::TextEdit::multiline(&mut e.notes).desired_rows(4));

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            save = ui.button(RichText::new("Enregistrer").strong()).clicked();
            cancel = ui.button("Annuler").clicked();
        });

        if cancel {
            self.editor = None;
        } else if save {
            // Un mot de passe saisi exige un coffre ouvert : on garde le formulaire.
            if ed.password_touched && self.vault.is_none() {
                self.status = "Ouvre ou crée le coffre pour enregistrer le mot de passe".into();
                self.ask_vault();
                return;
            }
            let mut ed = self.editor.take().unwrap();
            ed.entry.tags = ed
                .tags
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            ed.entry.folder = ed.entry.folder.trim().trim_matches('/').to_string();
            let id = ed.entry.id;
            self.status = format!("{} enregistrée", ed.entry.name);
            if ed.password_touched {
                if let Some(v) = self.vault.as_mut() {
                    if let Err(err) = v.set(id, &ed.password) {
                        self.status = format!("{} enregistrée, mais coffre : {err:#}", ed.entry.name);
                    }
                }
            }
            self.db.upsert(ed.entry);
            self.selected = Some(id);
            self.save();
        }
    }

    fn vault_window(&mut self, ctx: &egui::Context) {
        // Verrouillage automatique après inactivité.
        if ctx.input(|i| !i.events.is_empty() || i.pointer.is_moving()) {
            self.last_activity = Instant::now();
        }
        if self.vault.is_some() {
            if self.last_activity.elapsed() >= AUTO_LOCK {
                self.lock();
                self.status = "Coffre verrouillé après 15 min d'inactivité".into();
            } else {
                ctx.request_repaint_after(Duration::from_secs(30));
            }
        }

        let Some(dialog) = self.vault_dialog.as_mut() else { return };
        match dialog.show(ctx, &self.vault_path, self.vault.as_mut()) {
            None => {}
            Some(Outcome::Closed) => {
                self.vault_dialog = None;
                self.pending_connect = None;
            }
            Some(Outcome::Changed) => {
                self.vault_dialog = None;
                self.status = "Mot de passe maître changé".into();
            }
            Some(Outcome::Opened(mut vault)) => {
                self.vault_dialog = None;
                self.last_activity = Instant::now();
                let db = &self.db;
                let purged = vault.retain(|id| db.get(id).is_some()).unwrap_or(0);
                self.status = match purged {
                    0 => "Coffre ouvert".into(),
                    n => format!("Coffre ouvert ({n} mot(s) de passe orphelin(s) supprimé(s))"),
                };
                self.vault = Some(vault);
                if let Some(id) = self.pending_connect.take() {
                    self.connect(id);
                }
            }
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_settings;
        let mut changed = false;
        egui::Window::new("Réglages").open(&mut open).resizable(false).show(ctx, |ui| {
            let s = &mut self.db.settings;
            ui.horizontal(|ui| {
                ui.label("Thème :");
                for (c, label) in [(ThemeChoice::System, "Comme Windows"), (ThemeChoice::Light, "Clair"), (ThemeChoice::Dark, "Sombre")] {
                    if ui.selectable_value(&mut s.theme, c, label).changed() {
                        theme::apply(ui.ctx(), c);
                        changed = true;
                    }
                }
            });
            changed |= ui
                .checkbox(&mut s.use_windows_terminal, "Ouvrir SSH / PowerShell dans Windows Terminal")
                .changed();
            ui.horizontal(|ui| {
                ui.label("Client VNC :");
                changed |= ui.text_edit_singleline(&mut s.vnc_viewer).changed();
                if ui.button("…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("exe", &["exe"]).pick_file() {
                        s.vnc_viewer = p.display().to_string();
                        changed = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(format!("Base : {}", self.db_path.display()));
        });
        self.show_settings = open;
        if changed {
            self.save();
        }
    }
}

enum Action {
    Select,
    Connect,
    Edit,
    Duplicate,
    Delete,
}

fn entry_row(ui: &mut egui::Ui, e: &Entry, selected: Option<Uuid>, action: &mut Option<(Uuid, Action)>) {
    let text = format!("[{}] {}", e.protocol.label(), e.name);
    let resp = ui
        .selectable_label(selected == Some(e.id), text)
        .on_hover_text(format!("{}:{}", e.host, e.port));
    if resp.double_clicked() {
        *action = Some((e.id, Action::Connect));
    } else if resp.clicked() {
        *action = Some((e.id, Action::Select));
    }
    resp.context_menu(|ui| {
        for (label, act) in [
            ("Se connecter", Action::Connect),
            ("Modifier", Action::Edit),
            ("Dupliquer", Action::Duplicate),
            ("Supprimer", Action::Delete),
        ] {
            if ui.button(label).clicked() {
                *action = Some((e.id, act));
                ui.close();
            }
        }
    });
}

impl eframe::App for HublotApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.top_bar(ui);
        self.status_bar(ui);
        self.tree(ui);
        self.details(ui);
        let ctx = ui.ctx().clone();
        if let Some(c) = self.capture.as_mut() {
            c.tick(&ctx);
        }
        self.vault_window(&ctx);
        self.settings_window(&ctx);
        if self.show_tools {
            self.tools.window(&ctx, &mut self.show_tools);
        }
    }
}
