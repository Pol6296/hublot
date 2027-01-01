//! Notifications brèves en bas à droite : chaque action laisse une trace visible.
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};

use crate::theme::{self, ic};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Ok,
    Info,
    Warn,
    Error,
}

struct Toast {
    text: String,
    kind: Kind,
    /// Premier affichage : un message émis fenêtre réduite attend d'être vu.
    born: Option<Instant>,
    /// Porte le bouton « Annuler ».
    undo: bool,
}

impl Toast {
    fn life(&self) -> Duration {
        if self.undo || matches!(self.kind, Kind::Error | Kind::Warn) {
            LIFE_ERROR
        } else {
            LIFE
        }
    }

    /// Opacité, et délai avant qu'elle change à nouveau (nul pendant une animation).
    fn motion(&self, now: Instant, enter: f32, exit: f32) -> (f32, Duration) {
        let age = self.born.map_or(0.0, |b| (now - b).as_secs_f32());
        let left = self.life().as_secs_f32() - age;
        if age < enter {
            (egui::emath::easing::quadratic_out(age / enter), Duration::ZERO)
        } else if left < exit {
            ((left / exit).max(0.0), Duration::ZERO)
        } else {
            (1.0, Duration::from_secs_f32(left - exit))
        }
    }
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    /// Un enregistrement vient d'échouer : pas de « ✓ » dans la même image.
    unsaved: bool,
}

const LIFE: Duration = Duration::from_millis(3500);
const LIFE_ERROR: Duration = Duration::from_secs(7);

impl Toasts {
    pub fn push(&mut self, kind: Kind, text: impl Into<String>) {
        use hublot_core::applog::{self, Level};
        let text = text.into();
        let level = match kind {
            Kind::Ok | Kind::Info => Level::Info,
            Kind::Warn => Level::Warn,
            Kind::Error => Level::Error,
        };
        applog::write(level, &text);
        self.items.push(Toast { text, kind, born: None, undo: false });
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn ok(&mut self, text: impl Into<String>) {
        if !self.unsaved {
            self.push(Kind::Ok, text);
        }
    }

    /// Action faite, avec un bouton pour l'annuler.
    pub fn undoable(&mut self, text: impl Into<String>) {
        let unsaved = self.unsaved;
        self.push(if unsaved { Kind::Info } else { Kind::Ok }, text);
        self.items.iter_mut().for_each(|t| t.undo = false);
        if let Some(t) = self.items.last_mut() {
            t.undo = true;
        }
    }

    /// Il n'y a plus rien à annuler.
    pub fn done(&mut self) {
        self.items.iter_mut().for_each(|t| t.undo = false);
    }

    pub fn not_saved(&mut self, text: impl Into<String>) {
        self.unsaved = true;
        self.push(Kind::Error, text);
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(Kind::Info, text);
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.push(Kind::Warn, text);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.push(Kind::Error, text);
    }

    #[cfg(test)]
    pub fn texts(&self) -> Vec<&str> {
        self.items.iter().map(|t| t.text.as_str()).collect()
    }

    #[cfg(test)]
    pub fn last(&self) -> Option<&str> {
        self.items.last().map(|t| t.text.as_str())
    }

    /// Vrai si « Annuler » vient d'être cliqué.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        self.unsaved = false;
        let now = Instant::now();
        self.items.retain_mut(|t| now - *t.born.get_or_insert(now) < t.life());
        if self.items.is_empty() {
            return false;
        }
        let mut undo = false;
        // Une image de plus seulement quand quelque chose bouge, ou va bouger.
        let (enter, exit) = (ctx.style_of(ctx.theme()).animation_time, crate::perf_ui::exit_time(ctx));
        let next = self.items.iter().map(|t| t.motion(now, enter, exit).1).min();
        ctx.request_repaint_after(next.unwrap_or(LIFE));
        let p = theme::palette(ctx);
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -40.0])
            .order(egui::Order::Foreground)
            .interactable(self.items.iter().any(|t| t.undo))
            .show(ctx, |ui| {
                for t in &self.items {
                    let shown = t.motion(now, enter, exit).0;
                    ui.set_opacity(shown);
                    let (glyph, color) = match t.kind {
                        Kind::Ok => (ic::CHECK, p.ok),
                        Kind::Info => (ic::INFO, p.muted),
                        Kind::Warn => (ic::WARNING, p.warn),
                        Kind::Error => (ic::WARNING, p.danger),
                    };
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        // Glisse depuis la droite, en gardant sa largeur.
                        .outer_margin(Margin {
                            left: ((1.0 - shown) * 12.0) as i8,
                            right: -((1.0 - shown) * 12.0) as i8,
                            top: 0,
                            bottom: 0,
                        })
                        .shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(60) })
                        .show(ui, |ui| {
                            ui.set_max_width(380.0);
                            ui.horizontal(|ui| {
                                ui.label(theme::icon(glyph, 14.0).color(color));
                                ui.label(egui::RichText::new(&t.text).color(p.text));
                                undo |= t.undo && ui.button(tr!("Annuler la suppression")).on_hover_text("Ctrl+Z").clicked();
                            });
                        });
                    ui.add_space(theme::SPACE_M);
                }
            });
        undo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apparition_puis_repos_sans_redessin() {
        let now = Instant::now();
        let at = |ms: u64| {
            Toast { text: String::new(), kind: Kind::Ok, born: Some(now - Duration::from_millis(ms)), undo: false }.motion(now, 0.16, 0.12)
        };
        assert_eq!(at(0), (0.0, Duration::ZERO));
        let (shown, wait) = at(1000);
        assert_eq!(shown, 1.0);
        assert!(wait > Duration::from_secs(2), "au repos, aucune image demandée avant la sortie : {wait:?}");
        assert!(at(3450).0 < 0.5);
        let off = Toast { text: String::new(), kind: Kind::Ok, born: Some(now), undo: false }.motion(now, 0.0, 0.0);
        assert_eq!(off.0, 1.0, "animations coupées : affiché tout de suite");
    }

    #[test]
    fn pas_de_reussite_annoncee_apres_un_echec() {
        let mut t = Toasts::default();
        t.not_saved("Échec de l'enregistrement");
        t.ok("Renommée");
        assert_eq!(t.items.len(), 1);
        t.items.clear();
        egui::Context::default().run_ui(Default::default(), |ui| assert!(!t.show(ui.ctx()))).textures_delta.clear();
        t.ok("Renommée");
        assert_eq!(t.items.len(), 1, "l'action suivante est annoncée");
    }
}
