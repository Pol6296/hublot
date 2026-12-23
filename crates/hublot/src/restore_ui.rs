//! Fenêtre « Restaurer une sauvegarde » : liste, confirmation, remplacement.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::restore::{self, Found, Loaded, SAFETY_DIR};
use hublot_core::Vault;

use crate::app::HublotApp;
use crate::backup_ui::{fmt_local, now_unix};
use crate::theme::{self, ic};
use crate::vault_ui::{Mode, VaultDialog};

type Listed = Vec<(String, Found)>;

#[derive(Default)]
pub struct Restore {
    /// `None` : recherche en cours.
    found: Option<Listed>,
    listing: Option<Receiver<Listed>>,
    chosen: Option<PathBuf>,
    confirm: bool,
    loading: Option<Receiver<Result<Loaded, String>>>,
    error: Option<String>,
}

/// Lit les dossiers dans un fil : un disque réseau peut être lent.
fn search(ctx: &egui::Context, dirs: Vec<(String, PathBuf)>) -> Receiver<Listed> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let mut out: Listed = dirs.iter().flat_map(|(name, d)| restore::find(d).into_iter().map(move |f| (name.clone(), f))).collect();
        out.sort_by_key(|(_, f)| std::cmp::Reverse(f.at));
        let _ = tx.send(out);
        ctx.request_repaint();
    });
    rx
}

impl HublotApp {
    pub fn open_restore(&mut self) {
        let mut dirs: Vec<(String, PathBuf)> = Vec::new();
        for d in self.db.settings.backups.iter().filter(|d| !d.path.trim().is_empty()) {
            dirs.push((d.path.trim().into(), PathBuf::from(d.path.trim())));
        }
        dirs.push(("Avant une restauration".into(), self.db_path.with_file_name(SAFETY_DIR)));
        self.restore = Some(Restore { listing: Some(search(&self.ctx, dirs)), ..Default::default() });
    }

    /// Liste fictive, pour les captures.
    pub fn demo_restore(&mut self) {
        let row = |origin: &str, at, entries| (origin.into(), Found { dir: format!("{origin}/{at}").into(), at, entries, vault: true });
        let day = 86_400;
        let last = 1_766_430_000;
        let found: Listed = vec![
            row("D:\\Sauvegardes\\Hublot", last, Some(15)),
            row("Avant une restauration", last - day / 2, Some(14)),
            row("D:\\Sauvegardes\\Hublot", last - day, Some(14)),
            row("D:\\Sauvegardes\\Hublot", last - 2 * day, Some(12)),
        ];
        self.restore = Some(Restore { chosen: Some(found[2].1.dir.clone()), found: Some(found), ..Default::default() });
    }

    pub fn restore_modal(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.restore.take() else { return };
        let p = theme::palette(ctx);
        if let Some(list) = r.listing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (r.found, r.listing) = (Some(list), None);
        }
        if let Some(result) = r.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            r.loading = None;
            match result {
                Ok(loaded) => match self.apply_restore(loaded) {
                    Ok(()) => return,
                    Err(e) => (r.error, r.confirm) = (Some(e), false),
                },
                Err(e) => (r.error, r.confirm) = (Some(e), false),
            }
        }
        let sessions = self.tabs.iter().filter(|t| t.is_session()).count();
        let (mut close, mut go, mut browse) = (false, false, false);
        let list_h = (ctx.content_rect().height() - 340.0).clamp(100.0, 380.0);
        let resp = egui::Modal::new(egui::Id::unique("restore")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(RichText::new("Restaurer une sauvegarde").heading());
            ui.add_space(theme::SPACE_S);
            let chosen = r.found.iter().flatten().find(|(_, f)| Some(&f.dir) == r.chosen.as_ref());
            if let (true, Some((origin, f))) = (r.confirm, chosen) {
                ui.label(format!("Revenir au {} ({origin}) ?", fmt_local(f.at)));
                ui.add_space(theme::SPACE_M);
                let n = f.entries.unwrap_or(0);
                for line in [
                    format!("Le carnet affichera {n} fiche(s), au lieu de {}.", self.db.entries.len()),
                    if f.vault {
                        "Le coffre revient aussi à cette date : utilise le mot de passe maître de ce jour-là.".into()
                    } else {
                        "Cette sauvegarde n'a pas de coffre : le coffre actuel est gardé.".to_string()
                    },
                    "Les onglets ouverts se ferment. Le journal et les destinations de sauvegarde ne changent pas.".into(),
                    "L'état actuel est d'abord copié : il apparaîtra dans cette liste, pour revenir en arrière.".into(),
                ] {
                    ui.label(RichText::new(line).color(p.muted));
                }
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    if r.loading.is_some() {
                        ui.spinner();
                        ui.label("Restauration…");
                        return;
                    }
                    go = theme::primary_button(ui, ic::REFRESH, "Restaurer").clicked();
                    if ui.button("Retour").clicked() {
                        r.confirm = false;
                    }
                });
                return;
            }
            ui.label(RichText::new("Choisis la date à laquelle revenir.").color(p.muted));
            ui.add_space(theme::SPACE_M);
            match &r.found {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Recherche des sauvegardes…");
                    });
                }
                Some(list) if list.is_empty() => {
                    ui.label("Aucune sauvegarde trouvée. Choisis le dossier où elles se trouvent.");
                }
                Some(list) => {
                    egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("restore-list").num_columns(4).spacing([20.0, 8.0]).show(ui, |ui| {
                            for (origin, f) in list {
                                let on = r.chosen.as_ref() == Some(&f.dir);
                                let pick = ui.add_enabled(f.entries.is_some(), egui::RadioButton::new(on, fmt_local(f.at)));
                                if pick.on_hover_text(f.dir.display().to_string()).clicked() {
                                    r.chosen = Some(f.dir.clone());
                                }
                                ui.label(f.entries.map_or_else(|| "illisible".into(), |n| format!("{n} fiches")));
                                ui.label(RichText::new(if f.vault { "avec coffre" } else { "sans coffre" }).color(p.muted));
                                ui.label(RichText::new(origin).color(p.muted));
                                ui.end_row();
                            }
                        });
                    });
                }
            }
            if sessions > 0 {
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(format!("Ferme d'abord les {sessions} session(s) ouverte(s).")).color(p.warn));
            }
            if let Some(e) = &r.error {
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(e).color(p.danger));
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                let ok = chosen.is_some() && sessions == 0;
                if ui.add_enabled_ui(ok, |ui| theme::primary_button(ui, ic::FORWARD, "Continuer")).inner.clicked() {
                    (r.confirm, r.error) = (true, None);
                }
                browse = ui.button("Choisir un dossier…").clicked();
                close = ui.button("Annuler").clicked();
            });
        });
        if browse {
            if let Some(dir) = rfd::FileDialog::new().set_title("Dossier de sauvegardes").pick_folder() {
                let name = dir.display().to_string();
                r = Restore { listing: Some(search(ctx, vec![(name, dir)])), ..Default::default() };
            }
        }
        if let (true, Some(dir)) = (go && !self.demo, r.chosen.clone()) {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(restore::load(&dir).map_err(|e| format!("{e:#}")));
                ctx.request_repaint();
            });
            r.loading = Some(rx);
        }
        // Une restauration commencée va au bout.
        if r.loading.is_some() || (!close && !resp.should_close()) {
            self.restore = Some(r);
        }
    }

    /// Remplace les données, puis repart comme au démarrage.
    fn apply_restore(&mut self, loaded: Loaded) -> Result<(), String> {
        if self.tabs.iter().any(|t| t.is_session()) {
            return Err("Une session vient de s'ouvrir : rien n'a été restauré".into());
        }
        let icons = hublot_core::icons::icons_dir().unwrap_or_else(|_| Path::new("icons").to_path_buf());
        let db = restore::apply(loaded, &self.db, &self.db_path, &self.vault_path, &icons, now_unix()).map_err(|e| format!("{e:#}"))?;
        self.db = db;
        self.read_only = false;
        self.vault = None;
        (self.pending_connect, self.pending_copy, self.pending_rdm, self.pending_regroup) = (None, None, false, false);
        while !self.tabs.is_empty() {
            self.close_tab(0);
        }
        self.selected = None;
        self.icon_cache = Default::default();
        theme::apply(&self.ctx, self.db.settings.theme);
        crate::app::keep_awake(self.db.settings.keep_awake);
        self.vault_dialog = Vault::exists(&self.vault_path).then(|| VaultDialog::new(Mode::Unlock));
        self.toasts.ok(format!("Sauvegarde restaurée : {} fiche(s)", self.db.entries.len()));
        Ok(())
    }
}
