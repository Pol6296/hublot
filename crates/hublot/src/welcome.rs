//! Premier démarrage : une page qui présente Hublot, puis l'assistant qui
//! reprend les connexions et les mots de passe de Remote Desktop Manager.
//! L'assistant se rouvre depuis le menu et la palette.
use eframe::egui::{self, RichText};
use hublot_core::tr;

use crate::app::HublotApp;
use crate::import_ui::ImportState;
use crate::rdm_steps::{self, StepAct};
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
        msg!("Toutes tes machines dans une fenêtre"),
        msg!(
            "Bureau à distance, SSH et fichiers, VNC, PowerShell, pages web, cartes iLO et iDRAC : chacune dans son onglet. \
         Un clic montre la fiche, un double-clic connecte."
        ),
    ),
    (ic::SEARCH, msg!("Trouver sans chercher"), msg!("Ctrl+K, quelques lettres, Entrée : te voilà connecté.")),
    (
        ic::LOCK,
        msg!("Des mots de passe chiffrés"),
        msg!("Ils sont dans un coffre, protégé par un mot de passe maître que toi seul connais. Bitwarden fonctionne aussi."),
    ),
    (ic::NETWORK, msg!("Les outils réseau inclus"), msg!("Scanner de plages et de ports, ping de plusieurs hôtes, DNS, Wake-on-LAN.")),
    (
        ic::DISK,
        msg!("Tout reste chez toi"),
        msg!("Tes données sont à côté de hublot.exe, sans compte ni serveur. Les sauvegardes automatiques se règlent dans les Réglages."),
    ),
];

enum Act {
    Go(Page),
    Finish,
    Step(StepAct),
}

fn intro(ui: &mut egui::Ui, p: &Palette, logo: &egui::TextureHandle) {
    ui.horizontal(|ui| {
        ui.add(egui::Image::new(logo).fit_to_exact_size(egui::vec2(56.0, 56.0)));
        ui.add_space(theme::SPACE_M);
        ui.vertical(|ui| {
            ui.label(RichText::new(tr!("Bienvenue dans Hublot")).size(24.0).family(theme::semibold()));
            ui.label(RichText::new(tr!("Ton carnet de connexions : serveurs, équipements et pages d'administration.")).color(p.muted));
        });
    });
    ui.add_space(theme::SPACE_XL);
    for (glyph, title, text) in FEATURES {
        ui.horizontal_top(|ui| {
            ui.add_sized([32.0, 22.0], egui::Label::new(theme::icon(glyph, 18.0).color(p.accent)));
            ui.vertical(|ui| {
                ui.label(RichText::new(hublot_core::lang::tr(title)).size(15.0).family(theme::semibold()));
                ui.label(RichText::new(hublot_core::lang::tr(text)).color(p.muted));
            });
        });
        ui.add_space(theme::SPACE_L);
    }
}

/// Boutons toujours visibles, même en petite fenêtre.
fn footer(ui: &mut egui::Ui, p: &Palette, w: &Welcome, act: &mut Option<Act>) {
    match w.page {
        Page::Intro => {
            if theme::primary_button(ui, ic::FORWARD, tr!("Continuer")).clicked() {
                *act = Some(Act::Go(Page::Rdm));
            }
        }
        Page::Rdm => {
            if theme::icon_button(ui, ic::BACK, tr!("Présentation")).clicked() {
                *act = Some(Act::Go(Page::Intro));
            }
            let end = if w.import.as_ref().is_some_and(|st| st.report.is_some()) { tr!("Ouvrir Hublot") } else { tr!("Plus tard") };
            if theme::icon_button(ui, ic::FORWARD, end).clicked() {
                *act = Some(Act::Finish);
            }
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new(tr!("À retrouver dans le menu : « Migrer depuis RDM ».")).small().color(p.muted));
        }
    }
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
            Some(Act::Step(StepAct::PickFile)) => {
                if let (Some(st), Some(w)) = (self.pick_import(), self.welcome.as_mut()) {
                    w.import = Some(st);
                }
            }
            Some(Act::Step(StepAct::Import)) => {
                let Some(st) = self.welcome.as_mut().and_then(|w| w.import.as_mut()) else { return };
                match st.apply(&mut self.db, self.vault.as_mut()) {
                    Ok(_) => self.save(),
                    Err(e) => self.toasts.error(tr!("Import interrompu : {}", format!("{e:#}"))),
                }
            }
            Some(Act::Step(step)) => self.rdm_step(step),
        }
    }

    fn migration(&self, ui: &mut egui::Ui, p: &Palette, w: &mut Welcome, act: &mut Option<Act>) {
        ui.label(RichText::new(tr!("Tu viens de Remote Desktop Manager ?")).size(24.0).family(theme::semibold()));
        let intro = tr!("Trois étapes, dans cet ordre. Les mots de passe viennent en dernier. Rien n'est modifié dans RDM.");
        ui.label(RichText::new(intro).color(p.muted));
        ui.add_space(theme::SPACE_XL);
        if let Some(step) = rdm_steps::steps_ui(ui, p, w.import.as_mut(), self.rdm_progress()) {
            *act = Some(Act::Step(step));
        }
    }
}
