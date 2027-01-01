//! Sauvegardes planifiées : contrôle périodique, lancement en arrière-plan,
//! section « Sauvegardes » des réglages.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, RichText};
use hublot_core::backup::{self, BackupStatus, Destination, Inspection, Schedule, Snapshot, Trouble};

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

/// Intervalle entre deux contrôles des planifications.
const CHECK_EVERY: Duration = Duration::from_secs(30);

/// La dernière sauvegarde de chaque destination est relue à cet intervalle.
const RECHECK_EVERY: Duration = Duration::from_secs(12 * 3600);

/// Résultat d'une relecture ; erreur : dossier inaccessible ou vide.
type Checked = Result<Inspection, String>;

enum Event {
    Done(String, BackupStatus),
    Checked(String, Checked),
}

pub struct BackupState {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    /// Relecture de la dernière sauvegarde, par destination ; `None` : en cours.
    checks: BTreeMap<String, Option<(Instant, Checked)>>,
    /// Destinations (chemin) en cours de sauvegarde.
    running: BTreeSet<String>,
    /// `None` = jamais contrôlé : le premier contrôle (démarrage) rattrape les sauvegardes manquées.
    last_check: Option<Instant>,
}

impl Default for BackupState {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, checks: BTreeMap::new(), running: BTreeSet::new(), last_check: None }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Date et heure locales.
pub fn fmt_local(unix: u64) -> String {
    let name = backup::folder_name(unix);
    let d = &name["hublot-".len()..];
    let n = |r: std::ops::Range<usize>| d[r].parse::<u32>().unwrap_or_default();
    format!("{} {}:{}", hublot_core::lang::date(n(0..4).into(), n(4..6), n(6..8)), &d[9..11], &d[11..13])
}

impl HublotApp {
    /// Appelé à chaque image : rattrapage au démarrage, puis contrôle toutes les 30 s.
    pub fn poll_backups(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.backups.rx.try_recv() {
            let (path, status) = match ev {
                Event::Done(path, status) => (path, status),
                Event::Checked(path, r) => {
                    match &r {
                        Ok(Inspection { problem: Some(why), .. }) => {
                            self.toasts.error(tr!("La dernière sauvegarde dans {path} est inutilisable : {why}", path = path, why = why))
                        }
                        Err(why) => hublot_core::applog::warn(&format!("Contrôle de la sauvegarde dans {path} : {why}")),
                        Ok(_) => hublot_core::applog::info(&format!("Dernière sauvegarde dans {path} relue, sans défaut")),
                    }
                    self.backups.checks.insert(path, Some((Instant::now(), r)));
                    continue;
                }
            };
            self.backups.running.remove(&path);
            let known = self.db.settings.backups.iter().find(|d| d.path == path).and_then(|d| d.last.as_ref());
            // Un disque débranché est réessayé souvent : on ne le répète pas à chaque fois.
            let repeated = known.is_some_and(|l| !l.ok && l.message == status.message);
            if status.ok {
                hublot_core::applog::info(&format!("Sauvegarde vers {path} réussie"));
                self.check_backup(&path);
            } else if !repeated {
                self.toasts.error(tr!("Sauvegarde vers {path} échouée : {}", status.message, path = path));
            }
            if let Some(d) = self.db.settings.backups.iter_mut().find(|d| d.path == path) {
                d.record(status);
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
        let due: Vec<String> = self.db.settings.backups.iter().filter(|d| d.is_due(now, offset)).map(|d| d.path.clone()).collect();
        for path in &due {
            self.start_backup(path);
        }
        // Au démarrage, puis deux fois par jour. Une sauvegarde qui part sera relue à sa fin.
        let stale = |d: &&Destination| match self.backups.checks.get(&d.path) {
            None => true,
            Some(c) => c.as_ref().is_some_and(|(t, _)| t.elapsed() > RECHECK_EVERY),
        };
        let known = self.db.settings.backups.iter().filter(|d| d.enabled && d.last_ok.is_some() && !due.contains(&d.path));
        let paths: Vec<String> = known.filter(stale).map(|d| d.path.clone()).collect();
        for path in paths {
            self.check_backup(&path);
        }
    }

    /// Relit en arrière-plan la dernière sauvegarde de cette destination.
    fn check_backup(&mut self, path: &str) {
        self.backups.checks.insert(path.to_string(), None);
        let (tx, ctx, path) = (self.backups.tx.clone(), self.ctx.clone(), path.to_string());
        std::thread::spawn(move || {
            let r = backup::check_latest(std::path::Path::new(path.trim())).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Event::Checked(path, r));
            ctx.request_repaint();
        });
    }

    /// Avertissement de la barre d'état ; `None` : tout va bien.
    pub fn backup_alert(&self, p: &Palette) -> Option<(String, egui::Color32)> {
        if self.demo || self.read_only {
            return None;
        }
        let active: Vec<&Destination> = self.db.settings.backups.iter().filter(|d| d.enabled && !d.path.trim().is_empty()).collect();
        if active.is_empty() {
            return (!self.db.entries.is_empty()).then(|| (tr!("Aucune sauvegarde planifiée").into(), p.muted));
        }
        let now = now_unix();
        active.iter().find_map(|d| self.destination_alert(d, now)).map(|t| (t, p.danger))
    }

    fn destination_alert(&self, d: &Destination, now: u64) -> Option<String> {
        if self.backups_running(&d.path) {
            return None;
        }
        let days = |at: u64| hublot_core::overview::age(now, at);
        match d.trouble(now) {
            Some(Trouble::Never) => return Some(tr!("Sauvegarde jamais faite").into()),
            Some(Trouble::Old(at)) => return Some(tr!("Dernière sauvegarde {}", days(at))),
            Some(Trouble::Failed { since: Some(at), .. }) => return Some(tr!("Sauvegarde en échec, dernière réussie {}", days(at))),
            Some(Trouble::Failed { since: None, .. }) => return Some(tr!("Sauvegarde en échec").into()),
            None => {}
        }
        match self.backups.checks.get(&d.path) {
            Some(Some((_, Ok(i)))) if i.problem.is_some() => Some(tr!("Dernière sauvegarde abîmée").into()),
            Some(Some((_, Err(_)))) => Some(tr!("Dernière sauvegarde introuvable").into()),
            _ => None,
        }
    }

    /// Lance une sauvegarde vers `path` dans un fil, si aucune n'y est déjà en cours.
    pub fn start_backup(&mut self, path: &str) {
        if self.demo {
            self.toasts.info(tr!("Mode démo : sauvegarde désactivée"));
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
                self.toasts.error(tr!("Sauvegarde impossible : {e}", e = format_args!("{e:#}")));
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
            let _ = tx.send(Event::Done(dest.path, status));
            ctx.request_repaint();
        });
    }

    #[cfg(test)]
    pub fn backup_checked(&self, i: usize) -> bool {
        self.db.settings.backups.get(i).is_some_and(|d| matches!(self.backups.checks.get(&d.path), Some(Some(_))))
    }

    /// Relit toutes les destinations sans attendre.
    #[cfg(test)]
    pub fn recheck_backups(&mut self) {
        let paths: Vec<String> = self.db.settings.backups.iter().map(|d| d.path.clone()).collect();
        paths.iter().for_each(|p| self.check_backup(p));
    }

    pub fn backups_running(&self, path: &str) -> bool {
        self.backups.running.contains(path)
    }

    /// Section « Sauvegardes » des réglages. Renvoie `true` si un réglage a changé.
    pub fn backup_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        let mut run_now: Option<String> = None;
        let mut remove: Option<usize> = None;
        let mut check: Option<String> = None;
        let running: Vec<bool> = self.db.settings.backups.iter().map(|d| self.backups_running(&d.path)).collect();
        for (i, d) in self.db.settings.backups.iter_mut().enumerate() {
            egui::Frame::new()
                .fill(p.surface)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().min(760.0));
                    changed |=
                        destination_ui(ui, p, i, d, running[i], self.backups.checks.get(&d.path), &mut run_now, &mut remove, &mut check);
                });
            ui.add_space(theme::SPACE_M);
        }
        if theme::icon_button(ui, ic::ADD, tr!("Ajouter une destination")).clicked() {
            if let Some(dir) = rfd::FileDialog::new().set_title(tr!("Dossier de sauvegarde")).pick_folder() {
                self.db.settings.backups.push(Destination { path: dir.display().to_string(), ..Default::default() });
                changed = true;
            }
        }
        ui.add_space(theme::SPACE_L);
        crate::settings_ui::block(
            ui,
            p,
            tr!("Revenir en arrière"),
            tr!("Remplace le carnet et le coffre par ceux d'une sauvegarde, ou vérifie seulement qu'elle peut être restaurée."),
            |ui| {
                let (text, late) = restore_test(self.db.settings.restore_tested, now_unix());
                ui.horizontal_wrapped(|ui| {
                    let (glyph, color) = if late { (ic::WARNING, p.warn) } else { (ic::CHECK, p.ok) };
                    ui.label(theme::icon(glyph, 12.0).color(color));
                    ui.label(text);
                });
                ui.add_space(theme::SPACE_M);
                if theme::icon_button(ui, ic::RECENT, tr!("Restaurer une sauvegarde…")).clicked() {
                    self.open_restore();
                }
            },
        );
        self.copies_block(ui, p);
        let hint = tr!("Une copie de chaque élément, dans un dossier daté.");
        crate::settings_ui::block(ui, p, tr!("Ce que contient une sauvegarde"), hint, |ui| {
            let sealed = !self.demo && hublot_core::sealed::is_sealed_file(&self.db_path);
            egui::Grid::new("backup-content").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                let (state, color) = if sealed { (tr!("chiffré"), p.ok) } else { (tr!("lisible, sans aucun mot de passe"), p.warn) };
                for (what, state, color) in [
                    (tr!("Coffre des mots de passe"), tr!("toujours chiffré par ton mot de passe maître"), p.ok),
                    (tr!("Carnet, journal des connexions et scans"), state, color),
                    (tr!("Images d'icônes importées"), tr!("lisibles"), p.muted),
                ] {
                    ui.label(what);
                    ui.label(RichText::new(state).color(color));
                    ui.end_row();
                }
            });
            ui.add_space(theme::SPACE_S);
            let text = tr!("Pas inclus : le journal technique, la disposition des volets et les connexions gardées par les pages web.");
            ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
        });
        if let Some(i) = remove {
            self.db.settings.backups.remove(i);
            changed = true;
        }
        if let Some(path) = run_now {
            self.start_backup(&path);
        }
        if let Some(path) = check {
            if self.demo {
                self.toasts.info(tr!("Mode démo : contrôle désactivé"));
            } else {
                self.check_backup(&path);
            }
        }
        changed
    }
}

#[allow(clippy::too_many_arguments)]
fn destination_ui(
    ui: &mut egui::Ui,
    p: &Palette,
    i: usize,
    d: &mut Destination,
    running: bool,
    checked: Option<&Option<(Instant, Checked)>>,
    run_now: &mut Option<String>,
    remove: &mut Option<usize>,
    check: &mut Option<String>,
) -> bool {
    let mut changed = false;
    egui::Grid::new(("backup-dest", i)).num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label(tr!("Dossier"));
        ui.horizontal(|ui| {
            changed |=
                ui.add(egui::TextEdit::singleline(&mut d.path).desired_width((ui.available_width() - 110.0).clamp(160.0, 420.0))).changed();
            if ui.button(tr!("Parcourir…")).clicked() {
                if let Some(dir) = rfd::FileDialog::new().set_title(tr!("Dossier de sauvegarde")).pick_folder() {
                    d.path = dir.display().to_string();
                    changed = true;
                }
            }
        });
        ui.end_row();

        ui.label(tr!("Planification"));
        ui.horizontal(|ui| {
            let mut daily = matches!(d.schedule, Schedule::Daily { .. });
            changed |= ui.selectable_value(&mut daily, true, tr!("Chaque jour à")).changed();
            if let Schedule::Daily { hour, minute } = &mut d.schedule {
                changed |= ui.add(egui::DragValue::new(hour).range(0..=23).custom_formatter(|v, _| format!("{v:02}"))).changed();
                ui.label(":");
                changed |= ui.add(egui::DragValue::new(minute).range(0..=59).custom_formatter(|v, _| format!("{v:02}"))).changed();
            }
            ui.add_space(theme::SPACE_M);
            changed |= ui.selectable_value(&mut daily, false, tr!("Toutes les")).changed();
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

        ui.label(tr!("Rétention"));
        ui.horizontal(|ui| {
            changed |= ui.add(egui::DragValue::new(&mut d.keep).range(1..=999)).changed();
            ui.label(tr!("copies gardées dans ce dossier"));
        });
        ui.end_row();

        ui.label(tr!("Dernière"));
        ui.horizontal_wrapped(|ui| match (&d.last, running) {
            (_, true) => {
                ui.spinner();
                ui.label(tr!("Sauvegarde en cours…"));
            }
            (None, false) => {
                ui.label(RichText::new(tr!("Jamais faite")).color(p.muted));
            }
            (Some(s), false) if s.ok => {
                ui.label(theme::icon(ic::CHECK, 12.0).color(p.ok));
                ui.label(RichText::new(tr!("OK le {}", fmt_local(s.at))).color(p.ok));
                ui.label(RichText::new(&s.message).small().color(p.muted));
            }
            (Some(s), false) => {
                ui.label(theme::icon(ic::WARNING, 12.0).color(p.danger));
                ui.label(RichText::new(tr!("Erreur le {}", fmt_local(s.at))).color(p.danger));
                ui.label(RichText::new(&s.message).small().color(p.danger));
            }
        });
        ui.end_row();

        if let (Some(at), Some(false)) = (d.last_ok, d.last.as_ref().map(|s| s.ok)) {
            ui.label(tr!("Dernière réussie"));
            ui.label(RichText::new(fmt_local(at)).color(p.muted));
            ui.end_row();
        }
        if let Some(c) = checked {
            ui.label(tr!("Contrôle"));
            ui.vertical(|ui| {
                let (text, color) = match c {
                    None => (tr!("Relecture en cours…").into(), p.muted),
                    Some((_, Err(why))) => (why.clone(), p.danger),
                    Some((_, Ok(i))) => check_text(i, p),
                };
                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
            });
            ui.end_row();
        }
    });
    if !d.history.is_empty() {
        egui::CollapsingHeader::new(trn!("{} dernière(s) tentative(s)", d.history.len())).id_salt(("backup-history", i)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(("backup-history-list", i)).max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new(("backup-history-grid", i)).num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                    for s in &d.history {
                        let (word, color) = if s.ok { (tr!("réussie"), p.ok) } else { (tr!("échec"), p.danger) };
                        ui.label(RichText::new(tr!("{} : {word}", fmt_local(s.at), word = word)).color(color));
                        ui.add(egui::Label::new(RichText::new(&s.message).color(p.muted)).truncate()).on_hover_text(&s.message);
                        ui.end_row();
                    }
                });
            });
        });
    }
    ui.add_space(theme::SPACE_M);
    ui.horizontal(|ui| {
        changed |= ui.checkbox(&mut d.enabled, tr!("Activée")).changed();
        ui.add_space(theme::SPACE_M);
        if ui.add_enabled(!running && !d.path.trim().is_empty(), egui::Button::new(tr!("Sauvegarder maintenant"))).clicked() {
            *run_now = Some(d.path.clone());
        }
        let idle = !running && !matches!(checked, Some(None)) && !d.path.trim().is_empty();
        let tip =
            tr!("Contrôle la dernière copie : fichiers présents et intacts. Pour prouver qu'elle se restaure, fais un essai plus bas.");
        if ui.add_enabled(idle, egui::Button::new(tr!("Vérifier"))).on_hover_text(tip).clicked() {
            *check = Some(d.path.clone());
        }
        if ui
            .button(tr!("Retirer"))
            .on_hover_text(tr!("Retire la destination ; les sauvegardes déjà faites restent sur le disque"))
            .clicked()
        {
            *remove = Some(i);
        }
    });
    changed
}

/// Dernier essai complet de restauration, et est-il à refaire ?
fn restore_test(at: Option<u64>, now: u64) -> (String, bool) {
    match at {
        None => {
            (tr!("Aucun essai de restauration encore. Une sauvegarde n'est sûre qu'une fois essayée : cela prend une minute.").into(), true)
        }
        Some(at) if now.saturating_sub(at) > hublot_core::backup::RESTORE_TEST_DAYS * 86_400 => {
            (tr!("Dernier essai de restauration le {} : il est temps de le refaire.", fmt_local(at)), true)
        }
        Some(at) => (tr!("Dernier essai de restauration réussi le {}.", fmt_local(at)), false),
    }
}

/// Résultat d'un contrôle, en une phrase.
pub fn check_text(i: &Inspection, p: &Palette) -> (String, egui::Color32) {
    if let Some(why) = &i.problem {
        return (tr!("Inutilisable : {why}", why = why), p.danger);
    }
    let entries = i.entries.map_or(tr!("carnet présent").into(), |n| trn!("{n} fiche(s)", n = n));
    let vault = if i.vault { tr!("coffre présent") } else { tr!("sans coffre") };
    let sealed = if i.sealed { tr!("carnet chiffré") } else { tr!("carnet en clair") };
    let hashed =
        if i.hashed { tr!("fichiers identiques à l'original") } else { tr!("sauvegarde d'avant la 0.15, sans empreintes à comparer") };
    (
        tr!(
            "Celle du {} : {entries}, {sealed}, {vault}, {hashed}",
            fmt_local(i.at),
            entries = entries,
            sealed = sealed,
            vault = vault,
            hashed = hashed
        ),
        p.ok,
    )
}
