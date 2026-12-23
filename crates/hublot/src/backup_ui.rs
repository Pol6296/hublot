//! Sauvegardes planifiées : contrôle périodique, lancement en arrière-plan,
//! section « Sauvegardes » des réglages.
use std::collections::BTreeSet;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, RichText};
use hublot_core::backup::{self, BackupStatus, Destination, Schedule, Snapshot};

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

/// Intervalle entre deux contrôles des planifications.
const CHECK_EVERY: Duration = Duration::from_secs(30);

pub struct BackupState {
    tx: Sender<(String, BackupStatus)>,
    rx: Receiver<(String, BackupStatus)>,
    /// Destinations (chemin) en cours de sauvegarde.
    running: BTreeSet<String>,
    /// `None` = jamais contrôlé : le premier contrôle (démarrage) rattrape les sauvegardes manquées.
    last_check: Option<Instant>,
}

impl Default for BackupState {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, running: BTreeSet::new(), last_check: None }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `JJ/MM/AAAA HH:MM` en heure locale.
pub fn fmt_local(unix: u64) -> String {
    let name = backup::folder_name(unix);
    let d = &name["hublot-".len()..];
    format!("{}/{}/{} {}:{}", &d[6..8], &d[4..6], &d[0..4], &d[9..11], &d[11..13])
}

impl HublotApp {
    /// Appelé à chaque image : rattrapage au démarrage, puis contrôle toutes les 30 s.
    pub fn poll_backups(&mut self, ctx: &egui::Context) {
        while let Ok((path, status)) = self.backups.rx.try_recv() {
            self.backups.running.remove(&path);
            if status.ok {
                hublot_core::applog::info(&format!("Sauvegarde vers {path} réussie"));
            } else {
                self.toasts.error(format!("Sauvegarde vers {path} échouée : {}", status.message));
            }
            if let Some(d) = self.db.settings.backups.iter_mut().find(|d| d.path == path) {
                d.last = Some(status);
                self.save();
            }
        }
        if self.demo || self.read_only {
            return;
        }
        if self.backups.last_check.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
            return;
        }
        self.backups.last_check = Some(Instant::now());
        ctx.request_repaint_after(CHECK_EVERY);
        let now = now_unix();
        let offset = backup::local_offset(now);
        let due: Vec<String> = self
            .db
            .settings
            .backups
            .iter()
            .filter(|d| d.enabled && !d.path.trim().is_empty())
            .filter(|d| backup::due(now, offset, d.last.as_ref().map(|s| s.at), d.schedule))
            .map(|d| d.path.clone())
            .collect();
        for path in due {
            self.start_backup(&path);
        }
    }

    /// Lance une sauvegarde vers `path` dans un fil, si aucune n'y est déjà en cours.
    pub fn start_backup(&mut self, path: &str) {
        if self.demo {
            self.toasts.info("Mode démo : sauvegarde désactivée");
            return;
        }
        let Some(dest) = self.db.settings.backups.iter().find(|d| d.path == path).cloned() else { return };
        if !self.backups.running.insert(dest.path.clone()) {
            return;
        }
        let icons = hublot_core::icons::icons_dir().ok();
        let snap = match Snapshot::of(&self.db, &self.vault_path, icons) {
            Ok(s) => s,
            Err(e) => {
                self.backups.running.remove(&dest.path);
                self.toasts.error(format!("Sauvegarde impossible : {e:#}"));
                return;
            }
        };
        let checker = self.vault.as_ref().map(|v| v.checker());
        let tx = self.backups.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let at = now_unix();
            let dir = std::path::PathBuf::from(dest.path.trim());
            let status = match backup::run(&dir, &snap, checker.as_ref(), dest.keep, at) {
                Ok(name) => BackupStatus { at, ok: true, message: name },
                Err(e) => BackupStatus { at, ok: false, message: format!("{e:#}") },
            };
            let _ = tx.send((dest.path, status));
            ctx.request_repaint();
        });
    }

    pub fn backups_running(&self, path: &str) -> bool {
        self.backups.running.contains(path)
    }

    /// Section « Sauvegardes » des réglages. Renvoie `true` si un réglage a changé.
    pub fn backup_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        let mut run_now: Option<String> = None;
        let mut remove: Option<usize> = None;
        let running: Vec<bool> = self.db.settings.backups.iter().map(|d| self.backups_running(&d.path)).collect();
        for (i, d) in self.db.settings.backups.iter_mut().enumerate() {
            egui::Frame::new()
                .fill(p.surface)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().min(760.0));
                    changed |= destination_ui(ui, p, i, d, running[i], &mut run_now, &mut remove);
                });
            ui.add_space(theme::SPACE_M);
        }
        if theme::icon_button(ui, ic::ADD, "Ajouter une destination").clicked() {
            if let Some(dir) = rfd::FileDialog::new().set_title("Dossier de sauvegarde").pick_folder() {
                self.db.settings.backups.push(Destination { path: dir.display().to_string(), ..Default::default() });
                changed = true;
            }
        }
        ui.add_space(theme::SPACE_L);
        crate::settings_ui::block(ui, p, "Revenir en arrière", "Remplace le carnet et le coffre par ceux d'une sauvegarde.", |ui| {
            if theme::icon_button(ui, ic::RECENT, "Restaurer une sauvegarde…").clicked() {
                self.open_restore();
            }
        });
        if let Some(i) = remove {
            self.db.settings.backups.remove(i);
            changed = true;
        }
        if let Some(path) = run_now {
            self.start_backup(&path);
        }
        changed
    }
}

fn destination_ui(
    ui: &mut egui::Ui,
    p: &Palette,
    i: usize,
    d: &mut Destination,
    running: bool,
    run_now: &mut Option<String>,
    remove: &mut Option<usize>,
) -> bool {
    let mut changed = false;
    egui::Grid::new(("backup-dest", i)).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label("Dossier");
        ui.horizontal(|ui| {
            changed |=
                ui.add(egui::TextEdit::singleline(&mut d.path).desired_width((ui.available_width() - 110.0).clamp(160.0, 420.0))).changed();
            if ui.button("Parcourir…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_title("Dossier de sauvegarde").pick_folder() {
                    d.path = dir.display().to_string();
                    changed = true;
                }
            }
        });
        ui.end_row();

        ui.label("Planification");
        ui.horizontal(|ui| {
            let mut daily = matches!(d.schedule, Schedule::Daily { .. });
            changed |= ui.selectable_value(&mut daily, true, "Chaque jour à").changed();
            if let Schedule::Daily { hour, minute } = &mut d.schedule {
                changed |= ui.add(egui::DragValue::new(hour).range(0..=23).custom_formatter(|v, _| format!("{v:02}"))).changed();
                ui.label(":");
                changed |= ui.add(egui::DragValue::new(minute).range(0..=59).custom_formatter(|v, _| format!("{v:02}"))).changed();
            }
            ui.add_space(theme::SPACE_M);
            changed |= ui.selectable_value(&mut daily, false, "Toutes les").changed();
            if let Schedule::Interval { minutes } = &mut d.schedule {
                changed |= ui.add(egui::DragValue::new(minutes).range(5..=10_080).suffix(" min")).changed();
            }
            match (daily, d.schedule) {
                (true, Schedule::Interval { .. }) => d.schedule = Schedule::default(),
                (false, Schedule::Daily { .. }) => d.schedule = Schedule::Interval { minutes: 60 },
                _ => {}
            }
        });
        ui.end_row();

        ui.label("Rétention");
        ui.horizontal(|ui| {
            changed |= ui.add(egui::DragValue::new(&mut d.keep).range(1..=999)).changed();
            ui.label("copies gardées dans ce dossier");
        });
        ui.end_row();

        ui.label("Dernière");
        ui.horizontal_wrapped(|ui| match (&d.last, running) {
            (_, true) => {
                ui.spinner();
                ui.label("Sauvegarde en cours…");
            }
            (None, false) => {
                ui.label(RichText::new("Jamais faite").color(p.muted));
            }
            (Some(s), false) if s.ok => {
                ui.label(theme::icon(ic::CHECK, 12.0).color(p.ok));
                ui.label(RichText::new(format!("OK le {}", fmt_local(s.at))).color(p.ok));
                ui.label(RichText::new(&s.message).small().color(p.muted));
            }
            (Some(s), false) => {
                ui.label(theme::icon(ic::WARNING, 12.0).color(p.danger));
                ui.label(RichText::new(format!("Erreur le {}", fmt_local(s.at))).color(p.danger));
                ui.label(RichText::new(&s.message).small().color(p.danger));
            }
        });
        ui.end_row();
    });
    ui.add_space(theme::SPACE_M);
    ui.horizontal(|ui| {
        changed |= ui.checkbox(&mut d.enabled, "Activée").changed();
        ui.add_space(theme::SPACE_M);
        if ui.add_enabled(!running && !d.path.trim().is_empty(), egui::Button::new("Sauvegarder maintenant")).clicked() {
            *run_now = Some(d.path.clone());
        }
        if ui.button("Retirer").on_hover_text("Retire la destination ; les sauvegardes déjà faites restent sur le disque").clicked() {
            *remove = Some(i);
        }
    });
    changed
}
