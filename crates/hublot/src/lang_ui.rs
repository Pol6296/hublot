//! Langue de l'interface : choisie au tout premier démarrage, puis dans Réglages › Apparence.
use std::path::Path;

use eframe::egui::{self, RichText};
use hublot_core::lang::{self, Lang};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

/// Langue d'affichage de Windows, si Hublot la parle.
fn windows_language() -> Option<Lang> {
    // SAFETY : aucun paramètre, lecture d'un réglage de Windows.
    from_langid(unsafe { GetUserDefaultUILanguage() })
}

/// Un LANGID porte la langue dans ses dix premiers bits, puis le pays.
fn from_langid(id: u16) -> Option<Lang> {
    Some(match id & 0x3ff {
        0x0c => Lang::Fr,
        0x09 => Lang::En,
        0x07 => Lang::De,
        0x0a => Lang::Es,
        0x16 => Lang::Pt,
        0x19 => Lang::Ru,
        0x11 => Lang::Ja,
        0x04 => Lang::Zh,
        _ => return None,
    })
}

/// Langue au démarrage, et s'il faut la demander. Un carnet d'avant ce choix reste en français.
fn at_start(db_path: &Path, windows: Option<Lang>) -> (Lang, bool) {
    match lang::load(db_path) {
        Some(l) => (l, false),
        None if db_path.exists() => (Lang::Fr, false),
        None => (windows.unwrap_or(Lang::En), true),
    }
}

/// À appeler avant le premier texte. Rend `true` s'il faut proposer le choix.
pub fn start(ctx: &egui::Context, db_path: &Path) -> bool {
    let (l, ask) = at_start(db_path, windows_language());
    apply(ctx, l);
    ask
}

/// Change la langue tout de suite, polices comprises.
pub fn apply(ctx: &egui::Context, l: Lang) {
    lang::set(l);
    theme::reload_fonts(ctx);
}

/// Les langues sur deux colonnes, chacune écrite dans la sienne. Rend celle qui vient d'être choisie.
fn list(ui: &mut egui::Ui) -> Option<Lang> {
    let now = lang::current();
    let size = egui::vec2((ui.available_width() - theme::SPACE_M) / 2.0, 36.0);
    let mut picked = None;
    for pair in Lang::ALL.chunks(2) {
        ui.horizontal(|ui| {
            for l in pair {
                let b = egui::Button::new(RichText::new(l.name()).size(15.0)).selected(*l == now).min_size(size);
                if ui.add(b).clicked() && *l != now {
                    picked = Some(*l);
                }
            }
        });
    }
    picked
}

impl HublotApp {
    /// Premier démarrage : la langue avant tout le reste. Rien n'est écrit avant « Continuer ».
    pub fn ask_language_ui(&mut self, ui: &mut egui::Ui) {
        theme::need_every_script(ui.ctx());
        let p = theme::palette(ui.ctx());
        let mut next = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| {
            crate::ssh_ui::centered(ui, ui.available_rect_before_wrap(), |ui| {
                ui.label(RichText::new(tr!("Choisis ta langue")).size(24.0).family(theme::semibold()));
                ui.label(RichText::new(tr!("Tu pourras en changer dans les Réglages, page Apparence.")).color(p.muted));
                ui.add_space(theme::SPACE_L);
                if let Some(l) = list(ui) {
                    apply(ui.ctx(), l);
                }
                ui.add_space(theme::SPACE_L);
                next = theme::primary_button(ui, ic::FORWARD, tr!("Continuer")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
        });
        if next {
            self.ask_language = false;
            self.keep_language();
        }
    }

    /// Choix de la langue dans Réglages › Apparence : effet immédiat.
    pub fn language_block(&mut self, ui: &mut egui::Ui, p: &Palette) {
        theme::need_every_script(ui.ctx());
        let hint = tr!("S'applique tout de suite, au wiki aussi. Tes fiches, tes notes et tes dossiers ne sont pas traduits.");
        let mut picked = None;
        crate::settings_ui::block(ui, p, tr!("Langue"), hint, |ui| {
            egui::ComboBox::from_id_salt("langue").selected_text(lang::current().name()).width(220.0).height(320.0).show_ui(ui, |ui| {
                for l in Lang::ALL {
                    if ui.selectable_label(l == lang::current(), l.name()).clicked() {
                        picked = Some(l);
                    }
                }
            });
        });
        if let Some(l) = picked.filter(|l| *l != lang::current()) {
            apply(ui.ctx(), l);
            self.keep_language();
        }
    }

    fn keep_language(&mut self) {
        hublot_core::applog::action(&format!("Langue : {}", lang::current().code()));
        if !self.demo {
            if let Err(e) = lang::save(&self.db_path, lang::current()) {
                self.toasts.error(tr!("Langue non enregistrée : {e}", e = e));
            }
        }
        if !theme::has_script(lang::current()) {
            self.toasts.warn(tr!("Ce Windows n'a pas de police pour cette langue : des caractères peuvent manquer."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn langue_de_windows_reconnue() {
        for (id, l) in [(0x040c, Lang::Fr), (0x0409, Lang::En), (0x0807, Lang::De), (0x0c0a, Lang::Es)] {
            assert_eq!(from_langid(id), Some(l));
        }
        for (id, l) in [(0x0416, Lang::Pt), (0x0419, Lang::Ru), (0x0411, Lang::Ja), (0x0804, Lang::Zh)] {
            assert_eq!(from_langid(id), Some(l));
        }
        assert_eq!(from_langid(0x0410), None, "italien : pas encore parlé");
    }

    #[test]
    fn langue_au_demarrage() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("data.json");
        assert_eq!(at_start(&db, Some(Lang::De)), (Lang::De, true), "premier démarrage : celle de Windows, à confirmer");
        assert_eq!(at_start(&db, None), (Lang::En, true));
        std::fs::write(&db, "{}").unwrap();
        assert_eq!(at_start(&db, Some(Lang::De)), (Lang::Fr, false), "un carnet déjà là reste en français");
        lang::save(&db, Lang::Ja).unwrap();
        assert_eq!(at_start(&db, Some(Lang::De)), (Lang::Ja, false));
        std::fs::write(lang::path_for(&db), "n'importe quoi").unwrap();
        assert_eq!(at_start(&db, None), (Lang::Fr, false), "un fichier abîmé ne bloque rien");
    }
}
