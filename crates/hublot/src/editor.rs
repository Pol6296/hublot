//! Onglet d'édition d'une connexion.
use eframe::egui::{self, RichText};
use hublot_core::{Entry, Protocol};
use zeroize::Zeroizing;

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic};

pub struct Editor {
    pub entry: Entry,
    pub tags: String,
    pub password: Zeroizing<String>,
    pub password_touched: bool,
    pub is_new: bool,
    focus_done: bool,
}

impl Editor {
    pub fn new(entry: Entry, is_new: bool) -> Self {
        Self {
            tags: entry.tags.join(", "),
            entry,
            password: Zeroizing::new(String::new()),
            password_touched: false,
            is_new,
            focus_done: false,
        }
    }
}

enum Done {
    Save,
    Cancel,
}

impl HublotApp {
    pub fn editor_ui(&mut self, ui: &mut egui::Ui, tab_index: usize) {
        let folders = self.db.folder_tree();
        let p = theme::palette(ui.ctx());
        let Some(Tab::Editor(ed)) = self.tabs.get_mut(tab_index) else { return };
        let mut done = None;
        ui.label(RichText::new(if ed.is_new { "Nouvelle connexion" } else { "Modifier la connexion" }).heading());
        ui.add_space(theme::SPACE_L);
        egui::Grid::new("editor").num_columns(2).spacing([18.0, 10.0]).min_col_width(110.0).show(ui, |ui| {
            let e = &mut ed.entry;
            ui.label("Nom");
            let r = ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(320.0));
            if !ed.focus_done {
                ed.focus_done = true;
                if ed.is_new {
                    r.request_focus();
                }
            }
            ui.end_row();

            ui.label("Type");
            let before = e.protocol;
            ui.horizontal(|ui| {
                for proto in Protocol::ALL {
                    ui.selectable_value(&mut e.protocol, proto, proto.label());
                }
            });
            if before != e.protocol && e.port == before.default_port() {
                e.port = e.protocol.default_port();
            }
            ui.end_row();

            ui.label(if e.protocol == Protocol::Web { "URL" } else { "Hôte" });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut e.host).font(egui::TextStyle::Monospace).desired_width(260.0).hint_text("srv01.domaine.lan ou 10.0.0.5"));
                if e.protocol != Protocol::Web {
                    ui.label("Port");
                    ui.add(egui::DragValue::new(&mut e.port).range(1..=65535));
                }
            });
            ui.end_row();

            ui.label("Dossier");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut e.folder).desired_width(260.0).hint_text("Clients/Exemple"));
                egui::ComboBox::from_id_salt("folders").selected_text("Choisir").width(90.0).show_ui(ui, |ui| {
                    if ui.selectable_label(false, "(racine)").clicked() {
                        e.folder.clear();
                    }
                    for f in &folders {
                        if ui.selectable_label(e.folder == *f, f).clicked() {
                            e.folder = f.clone();
                        }
                    }
                });
            });
            ui.end_row();

            ui.label("Utilisateur");
            ui.add(egui::TextEdit::singleline(&mut e.username).desired_width(200.0));
            ui.end_row();

            ui.label("Domaine");
            ui.add(egui::TextEdit::singleline(&mut e.domain).desired_width(200.0));
            ui.end_row();

            ui.label("Mot de passe");
            ui.horizontal(|ui| {
                let hint = if ed.is_new { "" } else { "inchangé" };
                if ui.add(egui::TextEdit::singleline(&mut *ed.password).password(true).hint_text(hint).desired_width(200.0)).changed() {
                    ed.password_touched = true;
                }
                ui.label(theme::icon(ic::LOCK, 12.0).color(p.muted));
                ui.label(RichText::new("chiffré dans le coffre").small().color(p.muted));
            });
            ui.end_row();

            ui.label("Tags");
            ui.add(egui::TextEdit::singleline(&mut ed.tags).hint_text("prod, client…").desired_width(320.0));
            ui.end_row();

            ui.label("Favori");
            ui.checkbox(&mut e.favorite, "Afficher dans les favoris");
            ui.end_row();
        });

        let e = &mut ed.entry;
        if e.protocol == Protocol::Rdp {
            ui.add_space(theme::SPACE_L);
            ui.label(RichText::new("Options Bureau à distance").strong());
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut e.rdp.fullscreen, "Plein écran");
                ui.checkbox(&mut e.rdp.multimon, "Multi-écran");
                ui.checkbox(&mut e.rdp.admin_session, "Session admin");
                ui.checkbox(&mut e.rdp.redirect_clipboard, "Presse-papiers");
                ui.checkbox(&mut e.rdp.redirect_drives, "Lecteurs locaux");
            });
        }
        ui.add_space(theme::SPACE_L);
        ui.label(RichText::new("Notes").strong());
        ui.add(egui::TextEdit::multiline(&mut e.notes).desired_rows(4).desired_width(f32::INFINITY));

        ui.add_space(theme::SPACE_L);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, ic::CHECK, "Enregistrer").clicked() || ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
                done = Some(Done::Save);
            }
            if ui.add(egui::Button::new("Annuler").min_size(egui::vec2(0.0, 32.0))).clicked() {
                done = Some(Done::Cancel);
            }
            ui.label(RichText::new("Ctrl+S pour enregistrer").small().color(p.muted));
        });

        match done {
            Some(Done::Cancel) => self.close_tab(tab_index),
            Some(Done::Save) => self.save_editor(tab_index),
            None => {}
        }
    }

    fn save_editor(&mut self, tab_index: usize) {
        let Some(Tab::Editor(ed)) = self.tabs.get(tab_index) else { return };
        if ed.entry.name.trim().is_empty() {
            self.toasts.error("Donne un nom à la connexion");
            return;
        }
        // Un mot de passe saisi exige un coffre ouvert : on garde l'onglet.
        if ed.password_touched && self.vault.is_none() {
            self.toasts.info("Ouvre ou crée le coffre pour enregistrer le mot de passe");
            self.ask_vault();
            return;
        }
        let Tab::Editor(mut ed) = self.tabs.remove(tab_index) else { unreachable!() };
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        }
        ed.entry.name = ed.entry.name.trim().to_string();
        ed.entry.tags = ed.tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        ed.entry.folder = ed.entry.folder.trim().replace('\\', "/").trim_matches('/').to_string();
        let id = ed.entry.id;
        let name = ed.entry.name.clone();
        // Ce que l'éditeur ne gère pas reste celui de la base (connexion récente…).
        if let Some(cur) = self.db.get(id) {
            ed.entry.last_used = cur.last_used;
        }
        let mut vault_err = None;
        if ed.password_touched {
            if let Some(v) = self.vault.as_mut() {
                if let Err(err) = v.set(id, &ed.password) {
                    vault_err = Some(format!("{err:#}"));
                }
            }
        }
        self.db.upsert(ed.entry);
        self.save();
        self.show_entry(id);
        match vault_err {
            None => self.toasts.ok(format!("{name} enregistrée")),
            Some(e) => self.toasts.error(format!("{name} enregistrée, mais le coffre a refusé le mot de passe : {e}")),
        }
    }
}
