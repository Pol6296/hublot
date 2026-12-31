//! Comptes partagés et réglages de dossier.
use eframe::egui::{self, RichText};
use hublot_core::shared::{base_rdp, Effective};
use hublot_core::{Credential, CredentialMode, Entry, FolderDefaults, Protocol};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::app::{HublotApp, Tab};
use crate::editor_rdp::{self, Page};
use crate::theme::{self, ic, Palette};
use crate::vpn_ui::VpnForm;

pub struct AccountEditor {
    pub account: Credential,
    pub is_new: bool,
    password: Zeroizing<String>,
    touched: bool,
    /// Fiche en cours d'édition à relier au nouveau compte.
    link: Option<Uuid>,
    confirm_delete: bool,
}

/// Pages RDP proposées pour un dossier : celles qui valent pour plusieurs serveurs.
const PAGES: [Page; 5] = [Page::Gateway, Page::Display, Page::LocalResources, Page::Experience, Page::Authentication];

pub struct FolderSettings {
    pub folder: String,
    credential: Option<Uuid>,
    /// Porte le domaine et les options RDP pendant l'édition.
    form: Entry,
    page: Page,
    vpn: VpnForm,
    live: bool,
}

impl FolderSettings {
    fn defaults(&self) -> FolderDefaults {
        FolderDefaults {
            credential: self.credential,
            domain: self.form.domain.trim().to_string(),
            rdp: (self.form.rdp != base_rdp()).then(|| self.form.rdp.clone()),
            vpn: self.vpn.vpn(),
            live: self.live,
        }
    }
}

/// Liste déroulante des comptes partagés.
fn account_combo(ui: &mut egui::Ui, accounts: &[Credential], value: &mut Option<Uuid>) {
    let name = |id: Uuid| accounts.iter().find(|c| c.id == id).map_or(tr!("Aucun"), |c| c.name.as_str());
    egui::ComboBox::from_id_salt("folder-account").selected_text(value.map_or(tr!("Aucun"), name)).width(300.0).show_ui(ui, |ui| {
        ui.selectable_value(value, None, tr!("Aucun"));
        for c in accounts {
            ui.selectable_value(value, Some(c.id), &c.name).on_hover_text(c.full_username());
        }
    });
}

impl HublotApp {
    /// La fiche a-t-elle son propre mot de passe ? Faux si le coffre est fermé.
    pub fn own_password(&self, id: Uuid) -> bool {
        self.vault.as_ref().is_some_and(|v| v.get(id).is_some())
    }

    /// Fiche complétée par son compte partagé et par ses dossiers.
    pub fn effective(&self, e: &Entry) -> Effective {
        self.db.effective(e, self.own_password(e.id))
    }

    pub fn edit_account(&mut self, id: Uuid) {
        if let Some(c) = self.db.credential(id) {
            self.account_editor = Some(AccountEditor {
                account: c.clone(),
                is_new: false,
                password: Default::default(),
                touched: false,
                link: None,
                confirm_delete: false,
            });
        }
    }

    pub fn new_account(&mut self) {
        self.account_editor = Some(AccountEditor {
            account: Credential::new(),
            is_new: true,
            password: Default::default(),
            touched: false,
            link: None,
            confirm_delete: false,
        });
    }

    /// Nouveau compte repris de la fiche en cours d'édition, qui l'utilisera.
    pub fn new_account_from(&mut self, tab: usize) {
        let Some(Tab::Editor(ed)) = self.tabs.get(tab) else { return };
        let e = &ed.entry;
        let password = if ed.password_touched {
            ed.password.clone()
        } else {
            self.vault.as_ref().and_then(|v| v.get(e.id)).map(|p| Zeroizing::new(p.to_string())).unwrap_or_default()
        };
        let client = e.folder.rsplit('/').next().unwrap_or_default().trim();
        let name = if client.is_empty() { String::new() } else { format!("Admin {client}") };
        let account = Credential { name, username: e.username.clone(), domain: e.domain.clone(), ..Credential::new() };
        let touched = !password.is_empty();
        self.account_editor = Some(AccountEditor { account, is_new: true, password, touched, link: Some(e.id), confirm_delete: false });
    }

    /// Réglages › Mots de passe : liste des comptes.
    pub fn accounts_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut open = None;
        if self.db.credentials.is_empty() {
            ui.label(RichText::new(tr!("Aucun compte pour l'instant.")).color(p.muted));
        } else {
            let mut list: Vec<&Credential> = self.db.credentials.iter().collect();
            list.sort_by_cached_key(|c| c.name.to_lowercase());
            egui::Grid::new("accounts").num_columns(4).spacing([20.0, 8.0]).show(ui, |ui| {
                for c in list {
                    ui.label(&c.name);
                    ui.label(RichText::new(c.full_username()).monospace().color(p.muted));
                    let n = self.db.credential_uses(c.id, |id| self.own_password(id));
                    ui.label(RichText::new(trn!("{n} fiche(s)", n = n)).color(p.muted));
                    if theme::ghost_icon(ui, ic::EDIT, tr!("Modifier ce compte")).clicked() {
                        open = Some(c.id);
                    }
                    ui.end_row();
                }
            });
        }
        ui.add_space(theme::SPACE_M);
        ui.horizontal_wrapped(|ui| {
            if theme::icon_button(ui, ic::ADD, tr!("Nouveau compte")).clicked() {
                self.new_account();
            }
            if theme::icon_button(ui, ic::LAYERS, tr!("Regrouper les comptes répétés…")).clicked() {
                self.open_regroup();
            }
        });
        if let Some(id) = open {
            self.edit_account(id);
        }
    }

    pub fn account_modal(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.account_editor.take() else { return };
        let p = theme::palette(ctx);
        let (mut done, mut delete) = (None, false);
        let uses = if ed.is_new { 0 } else { self.db.credential_uses(ed.account.id, |id| self.own_password(id)) };
        let resp = egui::Modal::new(egui::Id::unique("account")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(if ed.is_new { tr!("Nouveau compte partagé") } else { tr!("Modifier le compte partagé") }).heading());
            ui.add_space(theme::SPACE_S);
            let help = tr!("Change le mot de passe ici : toutes les fiches qui utilisent ce compte suivent.");
            ui.label(RichText::new(help).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            egui::Grid::new("account-fields").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                let c = &mut ed.account;
                for (label, value, hint) in
                    [(tr!("Nom"), &mut c.name, "Admin Exemple"), (tr!("Utilisateur"), &mut c.username, ""), (tr!("Domaine"), &mut c.domain, "")]
                {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(320.0));
                    ui.end_row();
                }
                ui.label(tr!("Mot de passe"));
                let hint = if ed.is_new { "" } else { tr!("inchangé") };
                ed.touched |=
                    ui.add(egui::TextEdit::singleline(&mut *ed.password).password(true).hint_text(hint).desired_width(320.0)).changed();
                ui.end_row();
            });
            ui.add_space(theme::SPACE_L);
            if ed.confirm_delete {
                let text = trn!("Supprimer ce compte et son mot de passe ? {uses} fiche(s) (l'utilise et reprendra le sien, ou le demandera|l'utilisent et reprendront le leur, ou le demanderont).", uses = uses);
                theme::error_text(ui, text);
                ui.add_space(theme::SPACE_M);
            }
            ui.horizontal(|ui| {
                if ed.confirm_delete {
                    delete = ui.add(egui::Button::new(RichText::new(tr!("Supprimer")).color(p.on_accent)).fill(p.danger)).clicked();
                    if ui.button(tr!("Garder le compte")).clicked() {
                        ed.confirm_delete = false;
                    }
                    return;
                }
                let ready = !ed.account.name.trim().is_empty() && !ed.account.username.trim().is_empty();
                if ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, ic::CHECK, tr!("Enregistrer"))).inner.clicked() {
                    done = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    done = Some(false);
                }
                if !ed.is_new && ui.button(RichText::new(tr!("Supprimer…")).color(p.danger)).clicked() {
                    ed.confirm_delete = true;
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        if delete {
            let id = ed.account.id;
            // Coffre verrouillé : le mot de passe orphelin est purgé au prochain déverrouillage.
            if let Some(v) = self.vault.as_mut() {
                let _ = v.remove(id);
            }
            self.db.remove_credential(id);
            for t in &mut self.tabs {
                if let Tab::Editor(e) = t {
                    e.forget_account(id);
                }
            }
            self.save();
            self.toasts.ok(tr!("Compte « {} » supprimé", ed.account.name));
            return;
        }
        match done {
            None => self.account_editor = Some(ed),
            Some(false) => {}
            Some(true) => self.save_account(ed),
        }
    }

    fn save_account(&mut self, mut ed: AccountEditor) {
        if ed.touched && self.vault.is_none() && !self.demo {
            self.toasts.info(tr!("Ouvre ou crée le coffre pour enregistrer le mot de passe"));
            self.ask_vault();
            self.account_editor = Some(ed);
            return;
        }
        let c = &mut ed.account;
        for f in [&mut c.name, &mut c.username, &mut c.domain] {
            *f = f.trim().to_string();
        }
        if ed.touched {
            if let Some(Err(err)) = self.vault.as_mut().map(|v| v.set(c.id, &ed.password)) {
                self.toasts.error(tr!("Le coffre a refusé le mot de passe : {err}", err = format_args!("{err:#}")));
                self.account_editor = Some(ed);
                return;
            }
            c.password_since = Some(crate::backup_ui::now_unix());
        }
        let (id, name) = (c.id, c.name.clone());
        self.db.upsert_credential(ed.account);
        if let Some(entry) = ed.link {
            for t in &mut self.tabs {
                if let Tab::Editor(e) = t {
                    if e.entry.id == entry {
                        e.entry.credentials = CredentialMode::Stored;
                        e.entry.credential = Some(id);
                    }
                }
            }
        }
        self.save();
        self.toasts.ok(tr!("Compte « {name} » enregistré", name = name));
    }

    pub fn open_folder_settings(&mut self, folder: &str) {
        let d = self.db.folder_meta(folder).defaults;
        let mut form = Entry::new(folder, Protocol::Rdp);
        form.domain = d.domain;
        form.rdp = d.rdp.unwrap_or_else(base_rdp);
        // En démo, aucune connexion réelle du poste n'apparaît sur une capture.
        let known = if self.demo { vec!["VPN Armateur".into()] } else { crate::vpn_run::windows_vpns() };
        let vpn = VpnForm::new(d.vpn, known);
        self.folder_settings =
            Some(FolderSettings { folder: folder.into(), credential: d.credential, form, page: Page::Gateway, vpn, live: d.live });
    }

    pub fn folder_settings_modal(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.folder_settings.take() else { return };
        let p = theme::palette(ctx);
        let mut done = None;
        let screen = ctx.content_rect().size();
        let resp = egui::Modal::new(egui::Id::unique("folder-settings")).show(ctx, |ui| {
            ui.set_width((screen.x - 80.0).clamp(420.0, 640.0));
            let name = st.folder.rsplit('/').next().unwrap_or(&st.folder);
            ui.label(RichText::new(tr!("Réglages du dossier « {name} »", name = name)).heading());
            ui.add_space(theme::SPACE_S);
            let help = tr!("Repris par ses fiches et ses sous-dossiers, pour ce que la fiche ne précise pas elle-même.");
            ui.label(RichText::new(help).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            egui::ScrollArea::vertical().max_height((screen.y - 260.0).clamp(140.0, 420.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                editor_rdp::grid(ui, "folder-common", |ui| {
                    ui.label(tr!("Compte partagé"))
                        .on_hover_text(tr!("Pour les fiches RDP, SSH et PowerShell sans utilisateur ni mot de passe"));
                    account_combo(ui, &self.db.credentials, &mut st.credential);
                    ui.end_row();
                    ui.label(tr!("Domaine")).on_hover_text(tr!("Pour les fiches RDP et PowerShell qui ont un utilisateur sans domaine"));
                    ui.add(egui::TextEdit::singleline(&mut st.form.domain).desired_width(300.0));
                    ui.end_row();
                    st.vpn.rows(ui, &p);
                    ui.label(tr!("État en direct"))
                        .on_hover_text(tr!("Hublot teste le port de chaque fiche toutes les 30 secondes, fenêtre ouverte"));
                    ui.checkbox(&mut st.live, tr!("Montrer si les serveurs répondent"));
                    ui.end_row();
                });
                ui.add_space(theme::SPACE_L);
                ui.label(RichText::new(tr!("Options RDP")).family(theme::semibold()));
                ui.add_space(theme::SPACE_S);
                ui.horizontal_wrapped(|ui| {
                    for page in PAGES {
                        ui.selectable_value(&mut st.page, page, page.label());
                    }
                });
                ui.add_space(theme::SPACE_M);
                editor_rdp::page_ui(ui, st.page, &mut st.form);
            });
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, ic::CHECK, tr!("Enregistrer")).clicked() {
                    done = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    done = Some(false);
                }
                if ui.button(tr!("Nouveau compte…")).clicked() {
                    self.new_account();
                }
            });
        });
        // Échap ferme d'abord la fenêtre du compte, dessinée par-dessus.
        if resp.should_close() && self.account_editor.is_none() && self.vault_dialog.is_none() {
            done.get_or_insert(false);
        }
        match done {
            None => self.folder_settings = Some(st),
            Some(false) => {}
            Some(true) if !self.vpn_accepted(st.vpn.vpn().as_ref()) => self.folder_settings = Some(st),
            Some(true) => {
                let mut meta = self.db.folder_meta(&st.folder);
                meta.defaults = st.defaults();
                self.db.set_folder_meta(&st.folder, meta);
                self.save();
                self.toasts.ok(tr!("Réglages de « {} » enregistrés", st.folder));
            }
        }
    }
}
