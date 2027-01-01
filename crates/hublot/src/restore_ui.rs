//! Fenêtre « Restaurer une sauvegarde » : liste, confirmation, remplacement.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::backup::Inspection;
use hublot_core::restore::{self, Access, Found, Loaded, SAFETY_DIR};
use hublot_core::{sealed, Vault};
use zeroize::Zeroizing;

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
    /// La lecture en cours est un essai : rien ne sera remplacé.
    trial: bool,
    /// Résultat du dernier essai, et tout a-t-il été contrôlé ?
    tried: Option<(PathBuf, String, bool)>,
    /// Mot de passe maître du jour de la sauvegarde, facultatif.
    master: Zeroizing<String>,
    error: Option<String>,
}

/// Lit les dossiers dans un fil : un disque réseau peut être lent.
fn search(ctx: &egui::Context, dirs: Vec<(String, PathBuf)>) -> Receiver<Listed> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let mut out: Listed = dirs.iter().flat_map(|(name, d)| restore::find(d).into_iter().map(move |f| (name.clone(), f))).collect();
        out.sort_by_key(|(_, f)| std::cmp::Reverse(f.info.at));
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
        dirs.push((tr!("Avant une restauration").into(), self.db_path.with_file_name(SAFETY_DIR)));
        self.restore = Some(Restore { listing: Some(search(&self.ctx, dirs)), ..Default::default() });
    }

    /// Liste fictive, pour les captures.
    pub fn demo_restore(&mut self) {
        let row = |origin: &str, at, entries| {
            let info = Inspection { at, entries, vault: true, sealed: false, hashed: true, problem: None };
            (origin.into(), Found { dir: format!("{origin}/{at}").into(), info })
        };
        let day = 86_400;
        let last = 1_766_430_000;
        let found: Listed = vec![
            row("D:\\Sauvegardes\\Hublot", last, Some(15)),
            row(tr!("Avant une restauration"), last - day / 2, Some(14)),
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
                Ok(loaded) if r.trial => {
                    let dir = r.chosen.clone().unwrap_or_default();
                    hublot_core::applog::info(&format!("Essai de restauration réussi : {}", dir.display()));
                    // Le coffre n'a pas été ouvert : l'essai ne prouve pas tout.
                    if loaded.complete() {
                        self.db.settings.restore_tested = Some(now_unix());
                        self.save();
                    }
                    (r.tried, r.error) = (Some((dir, loaded.summary(), loaded.complete())), None);
                }
                Ok(loaded) => match self.apply_restore(loaded) {
                    Ok(()) => return,
                    Err(e) => (r.error, r.confirm) = (Some(e), false),
                },
                Err(e) => (r.error, r.confirm) = (Some(e), false),
            }
        }
        let sessions = self.tabs.iter().filter(|t| t.is_session()).count();
        let (mut close, mut go, mut browse, mut verify) = (false, false, false, false);
        let sealed_now = sealed::key_for(&self.db_path).is_some();
        let list_h = (ctx.content_rect().height() - 420.0).clamp(90.0, 340.0);
        let resp = egui::Modal::new(egui::Id::unique("restore")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.label(RichText::new(tr!("Restaurer une sauvegarde")).heading());
            ui.add_space(theme::SPACE_S);
            let chosen = r.found.iter().flatten().find(|(_, f)| Some(&f.dir) == r.chosen.as_ref());
            if let (true, Some((origin, f))) = (r.confirm, chosen) {
                ui.label(tr!("Revenir au {} ({origin}) ?", fmt_local(f.info.at), origin = origin));
                ui.add_space(theme::SPACE_M);
                if sealed_now && !f.info.sealed {
                    let text = tr!("Cette sauvegarde est en clair : ton carnet ne sera plus chiffré. Tu pourras le chiffrer de nouveau dans les réglages.");
                    ui.label(RichText::new(text).color(p.warn));
                    ui.add_space(theme::SPACE_S);
                }
                for line in [
                    match f.info.entries {
                        None => tr!("Le nombre de fiches de cette sauvegarde n'est pas connu.").into(),
                        Some(n) if self.locked_notebook.is_some() || self.read_only => trn!("Le carnet affichera {} fiche(s).", n),
                        Some(n) => trn!("Le carnet affichera {} fiche(s), au lieu de {}.", n, self.db.entries.len()),
                    },
                    if f.info.vault {
                        tr!("Le coffre revient aussi à cette date : utilise le mot de passe maître de ce jour-là.").into()
                    } else {
                        tr!("Cette sauvegarde n'a pas de coffre : le coffre actuel est gardé.").to_string()
                    },
                    tr!("Les onglets ouverts se ferment. Le journal et les destinations de sauvegarde ne changent pas.").into(),
                    tr!("L'état actuel est d'abord copié : il apparaîtra dans cette liste, pour revenir en arrière.").into(),
                ] {
                    ui.label(RichText::new(line).color(p.muted));
                }
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    if r.loading.is_some() {
                        ui.spinner();
                        ui.label(tr!("Restauration…"));
                        return;
                    }
                    go = theme::primary_button(ui, ic::REFRESH, tr!("Restaurer")).clicked();
                    if ui.button(tr!("Retour")).clicked() {
                        r.confirm = false;
                    }
                });
                return;
            }
            ui.label(RichText::new(tr!("Choisis la date à laquelle revenir.")).color(p.muted));
            ui.add_space(theme::SPACE_M);
            match &r.found {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("Recherche des sauvegardes…"));
                    });
                }
                Some(list) if list.is_empty() => {
                    ui.label(tr!("Aucune sauvegarde trouvée. Choisis le dossier où elles se trouvent."));
                }
                Some(list) => {
                    egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("restore-list").num_columns(4).spacing([20.0, 8.0]).show(ui, |ui| {
                            for (origin, f) in list {
                                let on = r.chosen.as_ref() == Some(&f.dir);
                                let date = if f.info.at == 0 { tr!("date inconnue").into() } else { fmt_local(f.info.at) };
                                let pick = ui.add_enabled(f.info.problem.is_none(), egui::RadioButton::new(on, date));
                                let tip = f.dir.display().to_string();
                                if pick.on_hover_text(&tip).on_disabled_hover_text(&tip).clicked() {
                                    r.chosen = Some(f.dir.clone());
                                }
                                if let Some(why) = &f.info.problem {
                                    ui.label(RichText::new(tr!("inutilisable")).color(p.danger)).on_hover_text(why);
                                    ui.label(RichText::new(shorten(why)).color(p.danger)).on_hover_text(why);
                                } else {
                                    ui.label(f.info.entries.map_or_else(|| tr!("chiffrée").into(), |n| trn!("{n} fiche(s)", n = n)));
                                    let vault = match (f.info.vault, f.info.sealed) {
                                        (true, true) => tr!("chiffrée, avec coffre"),
                                        (true, false) => tr!("avec coffre"),
                                        _ => tr!("sans coffre"),
                                    };
                                    ui.label(RichText::new(vault).color(p.muted));
                                }
                                ui.label(RichText::new(origin).color(p.muted));
                                ui.end_row();
                            }
                        });
                    });
                }
            }
            if let Some((_, f)) = chosen {
                ui.add_space(theme::SPACE_M);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if f.info.vault {
                        ui.add(
                            egui::TextEdit::singleline(&mut *r.master)
                                .password(true)
                                .hint_text(tr!("Mot de passe maître de ce jour-là (facultatif)"))
                                .desired_width(300.0),
                        );
                    }
                    if r.loading.is_some() {
                        ui.spinner();
                        ui.label(tr!("Lecture…"));
                    } else {
                        let tip = tr!("Essai complet de restauration, sans rien remplacer");
                        verify = ui.button(tr!("Faire un essai")).on_hover_text(tip).clicked();
                    }
                });
                if let Some((_, text, complete)) = r.tried.as_ref().filter(|t| t.0 == f.dir) {
                    ui.add_space(theme::SPACE_S);
                    let (glyph, color) = if *complete { (ic::CHECK, p.ok) } else { (ic::INFO, p.warn) };
                    ui.horizontal_top(|ui| {
                        ui.label(theme::icon(glyph, 12.0).color(color));
                        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
                    });
                }
            }
            if sessions > 0 {
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(trn!("Ferme d'abord les {sessions} session(s) ouverte(s).", sessions = sessions)).color(p.warn));
            }
            if let Some(e) = &r.error {
                ui.add_space(theme::SPACE_M);
                theme::error_text(ui, e);
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                let ok = chosen.is_some() && sessions == 0 && r.loading.is_none();
                if ui.add_enabled_ui(ok, |ui| theme::primary_button(ui, ic::FORWARD, tr!("Continuer"))).inner.clicked() {
                    (r.confirm, r.error) = (true, None);
                }
                browse = ui.button(tr!("Choisir un dossier…")).clicked();
                close = ui.button(tr!("Annuler")).clicked();
            });
        });
        if browse {
            if let Some(dir) = rfd::FileDialog::new().set_title(tr!("Dossier de sauvegardes")).pick_folder() {
                let name = dir.display().to_string();
                r = Restore { listing: Some(search(ctx, vec![(name, dir)])), ..Default::default() };
            }
        }
        if let (true, Some(dir)) = ((go || verify) && !self.demo, r.chosen.clone()) {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            let access = Access {
                key: sealed::key_for(&self.db_path),
                checker: self.vault.as_ref().map(Vault::checker),
                master: (!r.master.is_empty()).then(|| r.master.clone()),
            };
            (r.trial, r.error) = (verify, None);
            std::thread::spawn(move || {
                let _ = tx.send(restore::load(&dir, &access).map_err(|e| format!("{e:#}")));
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
            return Err(tr!("Une session vient de s'ouvrir : rien n'a été restauré").into());
        }
        let icons = hublot_core::icons::icons_dir().unwrap_or_else(|_| Path::new("icons").to_path_buf());
        let db = restore::apply(loaded, &self.db, &self.db_path, &self.vault_path, &icons, now_unix()).map_err(|e| format!("{e:#}"))?;
        self.db = db;
        self.read_only = false;
        self.locked_notebook = None;
        self.vault = None;
        self.forget_hello();
        (self.bulk_undo, self.deleted) = (None, None);
        (self.pending_connect, self.pending_copy, self.pending_rdm, self.pending_regroup) = (None, None, false, false);
        (self.pending_show, self.shown_secret) = (None, None);
        while !self.tabs.is_empty() {
            self.close_tab(0);
        }
        self.selected = None;
        self.icon_cache = Default::default();
        theme::apply(&self.ctx, self.db.settings.theme);
        self.apply_awake();
        self.vault_dialog = Vault::exists(&self.vault_path).then(|| VaultDialog::new(Mode::Unlock));
        self.toasts.ok(trn!("Sauvegarde restaurée : {} fiche(s)", self.db.entries.len()));
        Ok(())
    }
}

/// Raison coupée pour tenir dans la liste ; entière dans l'infobulle.
fn shorten(why: &str) -> String {
    if why.chars().count() <= 34 {
        return why.into();
    }
    why.chars().take(33).chain(['…']).collect()
}
