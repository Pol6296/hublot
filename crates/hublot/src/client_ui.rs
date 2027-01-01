//! Page d'un client : contacts, contrat, consignes, et l'inventaire à imprimer ou à envoyer.
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::client::{ClientInfo, Contact};
use hublot_core::{inventory, Entry};

use crate::app::{HublotApp, Tab};

use crate::theme::{self, ic, Palette};

pub struct ClientPage {
    pub folder: String,
    info: ClientInfo,
    /// Ce que le carnet contient d'après cette page : s'il change ailleurs, la page le relit.
    written: ClientInfo,
    /// Dans le carnet, pas encore sur le disque.
    dirty: bool,
}

impl ClientPage {
    fn new(folder: &str) -> Self {
        Self { folder: folder.into(), info: ClientInfo::default(), written: ClientInfo::default(), dirty: false }
    }
}

/// Intitulé au-dessus de son champ.
fn field(ui: &mut egui::Ui, p: &Palette, label: &str, value: &mut String, width: f32) -> bool {
    ui.vertical(|ui| {
        ui.set_width(width);
        let l = ui.label(RichText::new(label).color(p.muted).size(12.5));
        ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY)).labelled_by(l.id).changed()
    })
    .inner
}

impl HublotApp {
    pub fn open_client(&mut self, folder: &str) {
        self.open_tab(Tab::Client(Box::new(ClientPage::new(folder))));
    }

    /// Dossier le plus proche de cette fiche qui a une page client remplie.
    pub fn client_of(&self, e: &Entry) -> Option<String> {
        let mut folder = e.folder.as_str();
        while !folder.is_empty() {
            if !self.db.folder_meta(folder).client.is_empty() {
                return Some(folder.to_string());
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
        None
    }

    /// Écrit les pages client modifiées dès que la saisie est finie, même si leur onglet est masqué.
    pub fn save_clients(&mut self, now: bool) {
        if !now && self.ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let mut any = false;
        for t in &mut self.tabs {
            if let Tab::Client(c) = t {
                any |= std::mem::take(&mut c.dirty);
            }
        }
        if any {
            self.save();
        }
    }

    pub fn client_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let Some(Tab::Client(st)) = self.tabs.get_mut(i) else { return };
        if !self.db.folder_tree().contains(&st.folder) {
            ui.label(tr!("Ce dossier n'existe plus."));
            return;
        }
        let mut meta = self.db.folder_meta(&st.folder);
        if meta.client != st.written {
            (st.info, st.written) = (meta.client.clone(), meta.client.clone());
        }
        let folder = st.folder.clone();
        ui.label(RichText::new(folder.rsplit('/').next().unwrap_or(&folder)).heading());
        ui.add_space(theme::SPACE_S);
        let n = self.db.entries_in(&folder).len();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr!("Page client")).color(p.muted));
            ui.label(theme::icon(ic::FOLDER, 11.0).color(p.muted));
            ui.label(RichText::new(folder.replace('/', " › ")).color(p.muted));
            ui.label(RichText::new(trn!("{} connexion(s)", n)).color(p.muted));
        });
        ui.add_space(theme::SPACE_L);
        let mut changed = false;
        let mut export = false;
        let frame = || {
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(16))
        };
        ui.add_enabled_ui(!self.read_only, |ui| {
            ui.label(RichText::new(tr!("Contacts")).strong());
            ui.add_space(theme::SPACE_S);
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut gone = None;
                for (k, c) in st.info.contacts.iter_mut().enumerate() {
                    ui.push_id(k, |ui| {
                        let gap = ui.spacing().item_spacing.x;
                        // Quatre champs et la croix sur une ligne, ou deux lignes de deux.
                        let room = ui.available_width() - 28.0 - gap;
                        let columns = if room >= 560.0 { 4 } else { 2 };
                        let w = (room - gap * (columns - 1) as f32) / columns as f32;
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(room);
                                let Contact { name, role, phone, email } = c;
                                let fields = [(tr!("Nom"), name), (tr!("Rôle"), role), (tr!("Téléphone"), phone), (tr!("E-mail"), email)];
                                let mut fields = fields.into_iter();
                                for _ in 0..4 / columns {
                                    ui.horizontal(|ui| {
                                        for (label, value) in fields.by_ref().take(columns) {
                                            changed |= field(ui, p, label, value, w);
                                        }
                                    });
                                }
                            });
                            if theme::ghost_icon(ui, ic::CLOSE, tr!("Retirer ce contact")).clicked() {
                                gone = Some(k);
                            }
                        });
                    });
                    ui.add_space(theme::SPACE_M);
                }
                if let Some(k) = gone {
                    st.info.contacts.remove(k);
                    changed = true;
                }
                if theme::icon_button(ui, ic::ADD, tr!("Ajouter un contact")).clicked() {
                    st.info.contacts.push(Contact::default());
                }
            });
            ui.add_space(theme::SPACE_L);
            ui.label(RichText::new(tr!("Contrat et consignes")).strong());
            ui.add_space(theme::SPACE_S);
            frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                changed |= field(ui, p, tr!("Numéro de contrat"), &mut st.info.contract, ui.available_width().min(300.0));
                ui.add_space(theme::SPACE_M);
                let l = ui.label(RichText::new(tr!("Consignes : à lire avant d'intervenir")).color(p.muted).size(12.5));
                let notes = egui::TextEdit::multiline(&mut st.info.notes).desired_rows(6).desired_width(f32::INFINITY);
                changed |= ui.add(notes).labelled_by(l.id).changed();
            });
        });
        ui.add_space(theme::SPACE_L);
        ui.horizontal_wrapped(|ui| {
            export = theme::icon_button(ui, ic::PRINT, tr!("Inventaire…"))
                .on_hover_text(tr!("Liste des serveurs à imprimer ou à envoyer, sans compte ni mot de passe"))
                .clicked();
            let note = tr!("Enregistré au fur et à mesure dans le carnet. N'écris aucun mot de passe ici : le carnet n'est pas le coffre.");
            ui.label(RichText::new(note).color(p.muted));
        });
        if changed {
            st.written = st.info.clone().tidy();
            st.dirty = true;
            meta.client = st.written.clone();
            self.db.set_folder_meta(&folder, meta);
        }
        if export {
            self.export_inventory(&folder);
        }
    }

    /// Enregistre l'inventaire d'un dossier, puis l'ouvre dans le navigateur.
    pub fn export_inventory(&mut self, folder: &str) {
        let ids = self.db.entries_in(folder);
        let entries: Vec<&Entry> = ids.iter().filter_map(|id| self.db.get(*id)).collect();
        if entries.is_empty() {
            self.toasts.info(tr!("Aucune connexion dans ce dossier"));
            return;
        }
        let page = inventory::html(folder, &entries, crate::backup_ui::now_unix());
        let client = folder.rsplit('/').next().unwrap_or(folder);
        self.save_page(&tr!("inventaire-{client}.html", client = client), page, |to| tr!("Inventaire enregistré : {}", to.display()));
    }
}
