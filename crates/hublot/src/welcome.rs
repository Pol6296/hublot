//! Premier démarrage : une page qui présente Hublot, puis l'assistant qui
//! reprend les connexions et les mots de passe de Remote Desktop Manager.
//! L'assistant se rouvre depuis le menu et la palette.
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke};
use hublot_core::rdm;

use crate::app::HublotApp;
use crate::import_ui::{self, ImportState};
use crate::theme::{self, ic, Palette};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Intro,
    Rdm,
}

pub struct Welcome {
    pub page: Page,
    /// Export RDM choisi, puis son bilan d'import.
    pub import: Option<ImportState>,
}

impl Welcome {
    pub fn new(page: Page) -> Self {
        Self { page, import: None }
    }
}

const WIDTH: f32 = 640.0;

const FEATURES: [(&str, &str, &str); 5] = [
    (
        ic::DESKTOP,
        "Toutes tes machines dans une fenêtre",
        "Bureau à distance, SSH et fichiers, VNC, PowerShell, pages web, cartes iLO et iDRAC : chacune dans son onglet. \
         Un clic montre la fiche, un double-clic connecte.",
    ),
    (ic::SEARCH, "Trouver sans chercher", "Ctrl+K, quelques lettres, Entrée : te voilà connecté."),
    (
        ic::LOCK,
        "Des mots de passe chiffrés",
        "Ils sont dans un coffre, protégé par un mot de passe maître que toi seul connais. Bitwarden fonctionne aussi.",
    ),
    (ic::NETWORK, "Les outils réseau inclus", "Scanner de plages et de ports, ping de plusieurs hôtes, DNS, Wake-on-LAN."),
    (
        ic::DISK,
        "Tout reste chez toi",
        "Tes données sont à côté de hublot.exe, sans compte ni serveur. Les sauvegardes automatiques se règlent dans les Réglages.",
    ),
];

enum Act {
    Go(Page),
    Finish,
    Vault,
    PickFile,
    Import,
    Passwords,
}

fn intro(ui: &mut egui::Ui, p: &Palette, logo: &egui::TextureHandle) {
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(56.0, 56.0)));
        ui.add_space(theme::SPACE_M);
        ui.vertical(|ui| {
            ui.label(RichText::new("Bienvenue dans Hublot").size(24.0).family(theme::semibold()));
            ui.label(RichText::new("Ton carnet de connexions : serveurs, équipements et pages d'administration.").color(p.muted));
        });
    });
    ui.add_space(theme::SPACE_XL);
    for (glyph, title, text) in FEATURES {
        ui.horizontal_top(|ui| {
            ui.add_sized([32.0, 22.0], egui::Label::new(theme::icon(glyph, 18.0).color(p.accent)));
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(15.0).family(theme::semibold()));
                ui.label(RichText::new(text).color(p.muted));
            });
        });
        ui.add_space(theme::SPACE_L);
    }
}

/// Boutons toujours visibles, même en petite fenêtre.
fn footer(ui: &mut egui::Ui, p: &Palette, w: &Welcome, act: &mut Option<Act>) {
    match w.page {
        Page::Intro => {
            if theme::primary_button(ui, ic::FORWARD, "Continuer").clicked() {
                *act = Some(Act::Go(Page::Rdm));
            }
        }
        Page::Rdm => {
            if theme::icon_button(ui, ic::BACK, "Présentation").clicked() {
                *act = Some(Act::Go(Page::Intro));
            }
            let end = if w.import.as_ref().is_some_and(|st| st.report.is_some()) { "Ouvrir Hublot" } else { "Passer cette étape" };
            if theme::icon_button(ui, ic::FORWARD, end).clicked() {
                *act = Some(Act::Finish);
            }
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new("À retrouver dans le menu : « Migrer depuis RDM ».").small().color(p.muted));
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Active,
    Done,
}

/// Étape numérotée : cochée une fois faite, grisée tant que la précédente ne l'est pas.
fn step(ui: &mut egui::Ui, p: &Palette, n: usize, title: &str, state: State, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 26.0), Sense::hover());
        let center = egui::pos2(rect.left() + 12.0, rect.center().y);
        let color = match state {
            State::Waiting => p.muted,
            State::Active => p.accent,
            State::Done => p.ok,
        };
        ui.painter().circle_stroke(center, 11.0, Stroke::new(1.5, color));
        let (text, font) = match state {
            State::Done => (ic::CHECK.to_string(), FontId::new(11.0, egui::FontFamily::Name("icons".into()))),
            _ => (n.to_string(), FontId::new(13.0, theme::semibold())),
        };
        ui.painter().text(center, Align2::CENTER_CENTER, text, font, color);
        ui.vertical(|ui| {
            let c = if state == State::Waiting { p.muted } else { p.text };
            ui.label(RichText::new(title).size(16.0).family(theme::semibold()).color(c));
            body(ui);
        });
    });
    ui.add_space(theme::SPACE_XL);
}

impl HublotApp {
    /// Assistant de migration, à la demande.
    pub fn open_migration(&mut self) {
        self.welcome = Some(Welcome::new(Page::Rdm));
    }

    /// Quitte l'accueil. Le carnet est écrit : il ne reviendra pas au prochain démarrage.
    pub fn finish_welcome(&mut self) {
        self.welcome = None;
        if !self.db_path.exists() {
            self.save();
        }
    }

    pub fn welcome_ui(&mut self, ui: &mut egui::Ui) {
        let Some(mut w) = self.welcome.take() else { return };
        let p = theme::palette(ui.ctx());
        let logo = self.logo_texture(ui.ctx());
        let mut act = None;
        let side = ((ui.available_width() - WIDTH) / 2.0).max(theme::SPACE_XL);
        egui::Panel::bottom("accueil-pied")
            .resizable(false)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(0, 12)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    footer(ui, &p, &w, &mut act);
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(("accueil", w.page == Page::Intro)).auto_shrink([false, false]).show(ui, |ui| {
                let top = (ui.available_height() * 0.08).clamp(theme::SPACE_L, 72.0);
                // Colonne centrée ; en fenêtre étroite, elle prend la place disponible.
                let area = ui.available_rect_before_wrap().shrink2(egui::vec2(side, 0.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                    ui.add_space(top);
                    match w.page {
                        Page::Intro => intro(ui, &p, &logo),
                        Page::Rdm => self.migration(ui, &p, &mut w, &mut act),
                    }
                    ui.add_space(theme::SPACE_XL);
                });
            });
        });
        self.welcome = Some(w);
        match act {
            None => {}
            Some(Act::Go(page)) => self.welcome.as_mut().expect("posé juste au-dessus").page = page,
            Some(Act::Finish) => self.finish_welcome(),
            Some(Act::Vault) => self.ask_vault(),
            Some(Act::Passwords) => self.ask_rdm(),
            Some(Act::PickFile) if self.demo => self.toasts.info("Import désactivé en mode démo"),
            Some(Act::PickFile) => {
                if let (Some(path), Some(w)) = (import_ui::pick_file(), self.welcome.as_mut()) {
                    w.import = Some(ImportState::start(&self.ctx, path));
                }
            }
            Some(Act::Import) => {
                let Some(st) = self.welcome.as_mut().and_then(|w| w.import.as_mut()) else { return };
                match st.apply(&mut self.db, self.vault.as_mut()) {
                    Ok(_) => self.save(),
                    Err(e) => self.toasts.error(format!("Import interrompu : {e:#}")),
                }
            }
        }
    }

    fn migration(&self, ui: &mut egui::Ui, p: &Palette, w: &mut Welcome, act: &mut Option<Act>) {
        ui.label(RichText::new("Tu viens de Remote Desktop Manager ?").size(24.0).family(theme::semibold()));
        ui.label(
            RichText::new("Hublot reprend tes connexions, tes dossiers et tes mots de passe. Rien n'est modifié dans RDM.").color(p.muted),
        );
        ui.add_space(theme::SPACE_XL);

        // Le coffre d'abord : les mots de passe lisibles dans l'export y vont dès l'import.
        let vault_open = self.vault.is_some() || self.demo;
        step(ui, p, 1, "Protéger tes mots de passe", if vault_open { State::Done } else { State::Active }, |ui| {
            if vault_open {
                ui.label(RichText::new("Le coffre est ouvert.").color(p.muted));
                return;
            }
            let (text, button) = if self.vault_exists() {
                ("Ouvre ton coffre : les mots de passe y seront rangés, chiffrés.", "Ouvrir le coffre")
            } else {
                (
                    "Choisis un mot de passe maître : il chiffre tous les autres. Personne ne peut le retrouver si tu l'oublies.",
                    "Créer le coffre",
                )
            };
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(theme::SPACE_M);
            if theme::primary_button(ui, ic::LOCK, button).clicked() {
                *act = Some(Act::Vault);
            }
        });

        let imported = w.import.as_ref().is_some_and(|st| st.report.is_some());
        let state = match (imported, vault_open) {
            (true, _) => State::Done,
            (false, true) => State::Active,
            _ => State::Waiting,
        };
        step(ui, p, 2, "Reprendre les connexions", state, |ui| {
            if state != State::Waiting {
                import_step(ui, p, w.import.as_mut(), act);
            }
        });

        // Un carnet déjà rempli peut passer directement aux mots de passe.
        let vault = self.vault.as_ref().filter(|_| imported || !self.db.entries.is_empty());
        let left = vault.map(|v| rdm::wanted(&self.db, v).len());
        let state = match left {
            None => State::Waiting,
            Some(0) => State::Done,
            Some(_) => State::Active,
        };
        step(ui, p, 3, "Récupérer les mots de passe", state, |ui| match left {
            None => {}
            Some(0) => {
                ui.label(RichText::new("Toutes tes fiches ont leur mot de passe.").color(p.muted));
            }
            Some(n) => {
                ui.label(
                    RichText::new(hublot_core::accord!(
                        "{n} fiche(s) (est|sont) sans mot de passe. RDM chiffre ceux de ses exports : Hublot les demande directement à RDM, \
                         installé sur ce PC, et les range dans le coffre."
                    ))
                    .color(p.muted),
                );
                ui.add_space(theme::SPACE_M);
                if theme::primary_button(ui, ic::KEY, "Récupérer dans RDM").clicked() {
                    *act = Some(Act::Passwords);
                }
            }
        });
    }
}

fn import_step(ui: &mut egui::Ui, p: &Palette, import: Option<&mut ImportState>, act: &mut Option<Act>) {
    let mut pick = |ui: &mut egui::Ui, primary: bool| {
        let clicked = if primary {
            theme::primary_button(ui, ic::FOLDER_OPEN, "Choisir l'export").clicked()
        } else {
            ui.button("Choisir un autre fichier").clicked()
        };
        if clicked {
            *act = Some(Act::PickFile);
        }
    };
    let Some(st) = import else {
        ui.label(RichText::new(import_ui::EXPORT_HELP).color(p.muted));
        ui.add_space(theme::SPACE_M);
        pick(ui, true);
        return;
    };
    st.poll();
    if let Some(r) = &st.report {
        let mut text = hublot_core::accord!("{} connexion(s) ajoutée(s)", r.added);
        for (n, what) in [(r.skipped, "déjà présente(s)"), (r.passwords, "mot(s) de passe rangé(s) dans le coffre")] {
            if n > 0 {
                text.push_str(&hublot_core::accord!(", {n} {what}"));
            }
        }
        ui.label(RichText::new(text + ".").color(p.muted));
    } else if let Some(e) = &st.error {
        theme::error_text(ui, e);
        ui.label(RichText::new(import_ui::EXPORT_HELP).color(p.muted));
        ui.add_space(theme::SPACE_M);
        pick(ui, true);
    } else if let Some(res) = &st.result {
        let folders: std::collections::BTreeSet<&str> =
            res.items.iter().map(|i| i.entry.folder.as_str()).filter(|f| !f.is_empty()).collect();
        ui.label(hublot_core::accord!("{} : {} connexion(s) dans {} dossier(s).", st.file_name(), res.items.len(), folders.len()));
        if !res.unsupported.is_empty() {
            ui.label(
                RichText::new(hublot_core::accord!(
                    "{} élément(s) sans équivalent dans Hublot (sera laissé|seront laissés) de côté.",
                    res.unsupported.len()
                ))
                .color(p.muted),
            )
            .on_hover_text(res.unsupported.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
        }
        ui.add_space(theme::SPACE_M);
        let mut go = false;
        ui.horizontal(|ui| {
            go = ui.add_enabled_ui(!res.items.is_empty(), |ui| theme::primary_button(ui, ic::IMPORT, "Importer")).inner.clicked();
            pick(ui, false);
        });
        if go {
            *act = Some(Act::Import);
        }
    } else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Lecture du fichier…");
        });
    }
}
