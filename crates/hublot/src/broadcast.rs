//! Saisie groupée : la même commande envoyée à plusieurs sessions SSH ouvertes,
//! après confirmation.
use std::collections::BTreeSet;

use eframe::egui::{self, RichText};
use hublot_core::{Protocol, SavedCommand};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::session::SessionKind;
use crate::theme::{self, ic};

pub struct Broadcast {
    command: String,
    chosen: BTreeSet<Uuid>,
    confirm: bool,
}

/// Session SSH ouverte dans un onglet.
struct Target {
    id: Uuid,
    name: String,
    who: String,
    ready: bool,
}

/// Nom d'un serveur, puis son compte : un nom long est coupé, la fenêtre garde sa largeur.
fn target_row(ui: &mut egui::Ui, p: &theme::Palette, who: &str, name: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width() * 0.55);
        name(ui);
    });
    ui.add(egui::Label::new(RichText::new(who).monospace().size(12.0).color(p.muted)).truncate()).on_hover_text(who);
}

impl HublotApp {
    fn ssh_targets(&self) -> Vec<Target> {
        if self.demo {
            let list = self.db.entries.iter().filter(|e| e.protocol == Protocol::Ssh);
            return list
                .map(|e| Target { id: e.id, name: e.name.clone(), who: format!("{}@{}", e.username, e.host), ready: true })
                .collect();
        }
        self.tabs
            .iter()
            .filter_map(|t| {
                let Tab::Session(s) = t else { return None };
                let SessionKind::Ssh(h) = &s.kind else { return None };
                let name = self.db.get(s.entry_id).map_or_else(|| h.who(), |e| e.name.clone());
                Some(Target { id: s.entry_id, name, who: h.who(), ready: h.ready() })
            })
            .collect()
    }

    /// Ouvre la fenêtre ; seule la session d'où elle vient est cochée.
    pub fn open_broadcast(&mut self, from: Uuid) {
        self.broadcast = Some(Broadcast { command: String::new(), chosen: BTreeSet::from([from]), confirm: false });
    }

    /// Fenêtre remplie, pour les captures.
    pub fn demo_broadcast(&mut self) {
        let chosen = self.ssh_targets().into_iter().map(|t| t.id).collect();
        self.broadcast = Some(Broadcast { command: "df -h".into(), chosen, confirm: true });
    }

    pub fn broadcast_modal(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.broadcast.take() else { return };
        let p = theme::palette(ctx);
        let targets = self.ssh_targets();
        // Une session coupée entre-temps ne reçoit rien.
        b.chosen.retain(|id| targets.iter().any(|t| t.id == *id && t.ready));
        let (mut close, mut send) = (false, false);
        let list_h = (ctx.content_rect().height() - 360.0).clamp(90.0, 280.0);
        let resp = egui::Modal::new(egui::Id::unique("broadcast")).show(ctx, |ui| {
            ui.set_width(480.0);
            let n = b.chosen.len();
            if b.confirm {
                ui.label(RichText::new(trn!("Exécuter sur {n} serveur(s) ?", n = n)).heading());
                ui.add_space(theme::SPACE_M);
                egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(b.command.trim()).monospace()).wrap());
                });
                ui.add_space(theme::SPACE_M);
                egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for t in targets.iter().filter(|t| b.chosen.contains(&t.id)) {
                        ui.horizontal(|ui| target_row(ui, &p, &t.who, |ui| _ = ui.add(egui::Label::new(&t.name).truncate())));
                    }
                });
                ui.add_space(theme::SPACE_M);
                let warning = tr!("Chaque terminal doit attendre une commande : dans un éditeur ou un menu, le texte y serait tapé.");
                ui.label(RichText::new(warning).color(p.warn));
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    send = ui.add_enabled_ui(n > 0, |ui| theme::primary_button(ui, ic::PLAY, tr!("Exécuter"))).inner.clicked();
                    if ui.button(tr!("Retour")).clicked() {
                        b.confirm = false;
                    }
                });
                return;
            }
            ui.label(RichText::new(tr!("Envoyer à plusieurs serveurs")).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("Commande"));
            ui.add(egui::TextEdit::multiline(&mut b.command).code_editor().desired_rows(2).desired_width(f32::INFINITY));
            let saved: Vec<&SavedCommand> = self.db.settings.ssh_commands.iter().filter(|c| !c.keys().is_empty()).collect();
            if !saved.is_empty() {
                ui.add_space(theme::SPACE_S);
                ui.horizontal_wrapped(|ui| {
                    for c in saved {
                        let label = if c.name.trim().is_empty() { &c.command } else { &c.name };
                        if ui.button(label.trim().chars().take(24).collect::<String>()).on_hover_text(&c.command).clicked() {
                            b.command = c.command.clone();
                        }
                    }
                });
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                ui.label(tr!("Sessions SSH ouvertes"));
                let ready: BTreeSet<Uuid> = targets.iter().filter(|t| t.ready).map(|t| t.id).collect();
                if ready.len() > 1 && ui.link(if b.chosen == ready { tr!("Tout décocher") } else { tr!("Tout cocher") }).clicked() {
                    b.chosen = if b.chosen == ready { BTreeSet::new() } else { ready };
                }
            });
            egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for t in &targets {
                    ui.horizontal(|ui| {
                        target_row(ui, &p, if t.ready { &t.who } else { tr!("non connectée") }, |ui| {
                            let mut on = b.chosen.contains(&t.id);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            if ui.add_enabled(t.ready, egui::Checkbox::new(&mut on, &t.name)).changed() {
                                if on {
                                    b.chosen.insert(t.id);
                                } else {
                                    b.chosen.remove(&t.id);
                                }
                            }
                        });
                    });
                }
            });
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                let ok = !b.command.trim().is_empty() && n > 0;
                if ui.add_enabled_ui(ok, |ui| theme::primary_button(ui, ic::FORWARD, tr!("Continuer"))).inner.clicked() {
                    b.confirm = true;
                }
                close = ui.button(tr!("Annuler")).clicked();
            });
        });
        if send {
            self.send_broadcast(&b);
        } else if !close && !resp.should_close() {
            self.broadcast = Some(b);
        }
    }

    fn send_broadcast(&mut self, b: &Broadcast) {
        let keys = SavedCommand { name: String::new(), command: b.command.clone() }.keys();
        let mut sent = 0;
        for t in &self.tabs {
            let Tab::Session(s) = t else { continue };
            if let SessionKind::Ssh(h) = &s.kind {
                if b.chosen.contains(&s.entry_id) && h.ready() {
                    h.write(keys.clone());
                    sent += 1;
                }
            }
        }
        self.toasts.ok(trn!("Commande envoyée à {sent} serveur(s)", sent = sent));
    }
}
