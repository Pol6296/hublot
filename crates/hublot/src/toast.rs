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
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

const LIFE: Duration = Duration::from_millis(3500);
const LIFE_ERROR: Duration = Duration::from_secs(7);

impl Toasts {
    pub fn push(&mut self, kind: Kind, text: impl Into<String>) {
        self.items.push(Toast { text: text.into(), kind, born: None });
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn ok(&mut self, text: impl Into<String>) {
        self.push(Kind::Ok, text);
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

    pub fn show(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.items
            .retain_mut(|t| now - *t.born.get_or_insert(now) < if matches!(t.kind, Kind::Error | Kind::Warn) { LIFE_ERROR } else { LIFE });
        if self.items.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let p = theme::palette(ctx);
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -40.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                for t in &self.items {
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
                        .shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(60) })
                        .show(ui, |ui| {
                            ui.set_max_width(380.0);
                            ui.horizontal(|ui| {
                                ui.label(theme::icon(glyph, 14.0).color(color));
                                ui.label(egui::RichText::new(&t.text).color(p.text));
                            });
                        });
                    ui.add_space(theme::SPACE_M);
                }
            });
    }
}
