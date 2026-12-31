//! Réglages › Performances : benchmark lancé dans un thread, barre de
//! progression, puis sous-scores par épreuve et score global.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};
use hublot_core::bench::{self, BenchReport, Sizes};

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

enum Msg {
    Stage(usize, String),
    Done(Option<BenchReport>),
}

#[derive(Default)]
pub struct BenchState {
    rx: Option<Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
    /// Épreuve en cours (index, libellé).
    stage: (usize, String),
    /// Captures du README : faire défiler jusqu'au résultat.
    pub reveal: bool,
}

impl BenchState {
    pub fn running(&self) -> bool {
        self.rx.is_some()
    }

    /// Lance le benchmark dans un thread ; l'interface n'attend jamais.
    pub fn start(&mut self, ctx: &egui::Context, sizes: Sizes) {
        if self.running() {
            return;
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = cancel.clone();
        self.rx = Some(rx);
        self.stage = (0, hublot_core::lang::tr(bench::STAGES[0].1).to_string());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress = |i: usize, label: &str| {
                let _ = tx.send(Msg::Stage(i, label.to_string()));
                ctx.request_repaint();
            };
            let mut report = bench::run_with(sizes, progress, &cancel);
            if let Some(r) = report.as_mut() {
                if let Some(cpu) = cpu_brand() {
                    r.machine = bench::with_cores(&cpu);
                }
            }
            let _ = tx.send(Msg::Done(report));
            ctx.request_repaint();
        });
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Nom commercial du processeur (« Intel(R) Core(TM)… »), plus lisible que
/// la variable d'environnement utilisée par le cœur.
fn cpu_brand() -> Option<String> {
    use sysinfo::{CpuRefreshKind, RefreshKind, System};
    let sys = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing())).ok()?;
    sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty())
}

impl HublotApp {
    /// Relève les messages du thread de benchmark (à chaque image).
    pub fn poll_bench(&mut self) {
        let Some(rx) = self.bench.rx.as_ref() else { return };
        let mut done = None;
        let mut crashed = false;
        loop {
            match rx.try_recv() {
                Ok(Msg::Stage(i, label)) => self.bench.stage = (i, label),
                Ok(Msg::Done(r)) => done = Some(r),
                Err(TryRecvError::Empty) => break,
                // Le fil s'est arrêté sans rendre de résultat (panique) : on débloque l'écran.
                Err(TryRecvError::Disconnected) => {
                    crashed = done.is_none();
                    break;
                }
            }
        }
        if crashed {
            self.bench.rx = None;
            self.toasts.error(tr!("Le benchmark s'est arrêté sur une erreur"));
            return;
        }
        match done {
            Some(Some(report)) => {
                self.bench.rx = None;
                self.toasts.ok(tr!("Benchmark terminé : score {}", report.total));
                self.db.settings.last_bench = Some(report);
                self.save();
            }
            Some(None) => {
                self.bench.rx = None;
                self.toasts.info(tr!("Benchmark annulé"));
            }
            None => {}
        }
    }

    pub fn bench_section(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let running = self.bench.running();
        ui.horizontal(|ui| {
            if running {
                let (i, label) = &self.bench.stage;
                let n = bench::STAGES.len();
                ui.add(
                    egui::ProgressBar::new((*i as f32 + 0.5) / n as f32)
                        .desired_width(360.0)
                        .desired_height(24.0)
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(theme::RADIUS))
                        .text(RichText::new(format!("{}/{n} · {label}…", i + 1)).color(p.text)),
                );
                if theme::icon_button(ui, ic::CLOSE, tr!("Annuler")).clicked() {
                    self.bench.cancel();
                }
            } else {
                if theme::primary_button(ui, ic::PLAY, tr!("Lancer le benchmark")).clicked() {
                    let ctx = ui.ctx().clone();
                    self.bench.start(&ctx, Sizes::FULL);
                }
                if let Some(r) = &self.db.settings.last_bench {
                    if theme::icon_button(ui, ic::COPY, tr!("Copier le rapport")).clicked() {
                        ui.ctx().copy_text(r.to_text());
                        self.toasts.ok(tr!("Rapport copié"));
                    }
                }
            }
        });

        if let Some(r) = &self.db.settings.last_bench {
            ui.add_space(theme::SPACE_M + 4.0);
            let resp = report_card(ui, p, r, running);
            if self.bench.reveal && !running {
                resp.scroll_to_me(Some(egui::Align::Max));
            }
        }
    }
}

/// Carte du résultat : score global à gauche, une barre par épreuve à droite.
fn report_card(ui: &mut egui::Ui, p: &Palette, r: &BenchReport, dimmed: bool) -> egui::Response {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            if dimmed {
                ui.multiply_opacity(0.5);
            }
            ui.set_width(ui.available_width().min(760.0));
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    ui.label(RichText::new(r.total.to_string()).size(46.0).family(theme::semibold()).color(p.accent));
                    ui.label(RichText::new(tr!("score global")).color(p.muted));
                    ui.add_space(theme::SPACE_M);
                    ui.label(bench::verdict(r.total));
                    ui.add_space(theme::SPACE_M);
                    ui.label(RichText::new(&r.machine).small().color(p.muted));
                    ui.label(RichText::new(format!("{} UTC", bench::fmt_date(r.date))).small().color(p.muted));
                });
                ui.add_space(theme::SPACE_L);
                ui.vertical(|ui| {
                    // Échelle commune : au moins le double de la référence.
                    let max = r.stages.iter().map(|s| s.score).max().unwrap_or(0).max(2000) as f32;
                    for s in &r.stages {
                        stage_row(ui, p, s, max);
                        ui.label(RichText::new(bench::explain(&s.name)).small().color(p.muted));
                        ui.add_space(theme::SPACE_M);
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(tr!("Le trait vertical marque le PC de référence (1000) : à 2000, c'est deux fois plus rapide. Ces épreuves mesurent le processeur, pas l'affichage ni le réseau.")).small().color(p.muted));
                });
            });
        })
        .response
}

fn stage_row(ui: &mut egui::Ui, p: &Palette, s: &bench::Stage, max: f32) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(200.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(200.0);
            ui.add(egui::Label::new(hublot_core::lang::tr(&s.label)).truncate());
        });
        let bar_w = (ui.available_width() - 150.0).clamp(80.0, 300.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 22.0), Sense::hover());
        let track = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), 10.0));
        let painter = ui.painter();
        painter.rect_filled(track, CornerRadius::same(5), p.raised);
        let frac = (s.score as f32 / max).clamp(0.02, 1.0);
        let fill = if s.score >= 1000 {
            p.ok
        } else if s.score >= 500 {
            p.warn
        } else {
            p.danger
        };
        painter.rect_filled(
            egui::Rect::from_min_size(track.min, egui::vec2(track.width() * frac, track.height())),
            CornerRadius::same(5),
            fill,
        );
        let x = track.left() + track.width() * 1000.0 / max;
        painter.line_segment([egui::pos2(x, rect.top() + 3.0), egui::pos2(x, rect.bottom() - 3.0)], Stroke::new(1.5, p.muted));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(140.0, 22.0), Sense::hover());
        let painter = ui.painter();
        painter.text(
            egui::pos2(rect.left() + 46.0, rect.center().y),
            Align2::RIGHT_CENTER,
            s.score.to_string(),
            FontId::new(14.0, theme::semibold()),
            p.text,
        );
        painter.text(
            egui::pos2(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            bench::fmt_duration(s.elapsed),
            FontId::monospace(12.0),
            p.muted,
        );
    });
}
