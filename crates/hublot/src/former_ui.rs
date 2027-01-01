//! Anciens mots de passe d'une fiche ou d'un compte : ceux que le coffre a gardés, avec leur date.
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::multiping::fmt_local_date;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::app::HublotApp;
use crate::theme;

const SHOWN: Duration = Duration::from_secs(30);

pub struct Former {
    /// Place du mot de passe dans le coffre : la fiche, ou son compte partagé.
    secret: Uuid,
    name: String,
    shown: Option<(usize, Instant)>,
    /// « Tout effacer » attend une confirmation.
    clearing: bool,
}

enum Do {
    Close,
    Toggle(usize),
    Copy(usize),
    Clear,
}

impl HublotApp {
    /// Combien d'anciens mots de passe le coffre ouvert garde pour cette place.
    pub fn former_count(&self, secret: Uuid) -> usize {
        self.vault.as_ref().map_or(0, |v| v.former(secret).len())
    }

    pub fn open_former(&mut self, secret: Uuid, name: &str) {
        self.former = Some(Former { secret, name: name.into(), shown: None, clearing: false });
    }

    pub fn former_modal(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.former.take() else { return };
        // Coffre verrouillé entre-temps : plus rien à montrer. La démo montre des exemples inventés.
        let demo = [(1_788_000_000, "exemple-2".to_string()), (1_764_500_000, "exemple-1".to_string())];
        let list = match &self.vault {
            Some(v) => v.former(st.secret),
            None if self.demo => &demo,
            None => return,
        };
        if list.is_empty() {
            return;
        }
        st.shown = st.shown.filter(|(_, at)| at.elapsed() < SHOWN);
        if let Some((_, at)) = st.shown {
            ctx.request_repaint_after(SHOWN.saturating_sub(at.elapsed()));
        }
        let p = theme::palette(ctx);
        let mut todo = None;
        let resp = egui::Modal::new(egui::Id::unique("former")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(tr!("Anciens mots de passe de « {} »", st.name)).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("Gardés dans le coffre chiffré, cinq au plus. La date est celle du remplacement.")).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            egui::Grid::new("former-list").num_columns(3).spacing([24.0, 8.0]).show(ui, |ui| {
                for (i, (when, password)) in list.iter().enumerate() {
                    let shown = st.shown.is_some_and(|(n, _)| n == i);
                    ui.label(RichText::new(fmt_local_date(*when)).color(p.muted));
                    ui.scope(|ui| {
                        ui.set_width(150.0);
                        let text = if shown { password.as_str() } else { "••••••••" };
                        // Non sélectionnable : une copie à la main irait dans l'historique de Windows.
                        ui.add(egui::Label::new(RichText::new(text).monospace()).wrap().selectable(false));
                    });
                    ui.horizontal(|ui| {
                        if ui.small_button(if shown { tr!("Masquer") } else { tr!("Afficher") }).clicked() {
                            todo = Some(Do::Toggle(i));
                        }
                        if ui.small_button(tr!("Copier")).clicked() {
                            todo = Some(Do::Copy(i));
                        }
                    });
                    ui.end_row();
                }
            });
            ui.add_space(theme::SPACE_L);
            if st.clearing {
                ui.label(RichText::new(tr!("Effacer ces anciens mots de passe ? Celui en service reste.")).color(p.warn));
                ui.add_space(theme::SPACE_S);
            }
            ui.horizontal(|ui| {
                if st.clearing {
                    if ui.button(RichText::new(tr!("Effacer")).color(p.danger)).clicked() {
                        todo = Some(Do::Clear);
                    }
                    if ui.button(tr!("Annuler")).clicked() {
                        st.clearing = false;
                    }
                } else {
                    if ui.button(tr!("Fermer")).clicked() {
                        todo = Some(Do::Close);
                    }
                    if ui.button(tr!("Tout effacer…")).clicked() {
                        st.clearing = true;
                    }
                }
            });
        });
        if resp.should_close() {
            todo.get_or_insert(Do::Close);
        }
        match todo {
            Some(Do::Close) => return,
            Some(Do::Toggle(i)) => st.shown = if st.shown.is_some_and(|(n, _)| n == i) { None } else { Some((i, Instant::now())) },
            Some(Do::Copy(i)) => {
                let password = Zeroizing::new(list[i].1.clone());
                if self.copy_secret(&password) {
                    self.toasts.ok(tr!("Ancien mot de passe copié, effacé dans 30 secondes"));
                }
            }
            Some(Do::Clear) => {
                if let Some(Err(e)) = self.vault.as_mut().map(|v| v.forget_former(st.secret)) {
                    self.toasts.not_saved(tr!("Coffre : {e}", e = format_args!("{e:#}")));
                }
                return;
            }
            None => {}
        }
        self.former = Some(st);
    }
}
