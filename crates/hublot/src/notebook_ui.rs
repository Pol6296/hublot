//! Carnet chiffré : écran d'ouverture au démarrage et réglage « Protection du carnet ».
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::backup::{self, Snapshot};
use hublot_core::sealed::{self, Key};
use hublot_core::{restore, Database, Vault};

use crate::app::{HublotApp, Tab};
use crate::backup_ui::now_unix;
use crate::theme::{self, ic, Palette};

/// Le carnet est chiffré et pas encore lu : rien d'autre ne s'affiche.
#[derive(Default)]
pub struct LockedNotebook {
    pub error: Option<String>,
    /// Demande de la ligne de commande, faite une fois le carnet lu.
    pub connect: Option<String>,
}

/// Réglage « Protection du carnet ».
#[derive(Default)]
pub struct Protection {
    /// Confirmation à l'écran.
    asking: Option<Ask>,
    /// Confirmation à reprendre une fois le coffre ouvert.
    pub after_unlock: bool,
    error: Option<String>,
    /// Copies en clair laissées par Hublot, et heure de la recherche.
    copies: Option<(Instant, Vec<PathBuf>)>,
    /// Sauvegardes planifiées encore en clair, par dossier.
    old_backups: Option<(Instant, Vec<(usize, String)>)>,
    searching: Option<std::sync::mpsc::Receiver<Vec<(usize, String)>>>,
}

impl Protection {
    /// Confirmation montrée en démo et dans les captures.
    pub fn demo(&mut self) {
        self.asking = Some(Ask::Protect);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Protect,
    Unprotect,
    DeleteCopies,
}

impl HublotApp {
    /// Fenêtre ouverte par le réglage ou l'écran de démarrage.
    pub fn protection_open(&self) -> bool {
        self.protection.asking.is_some()
    }

    // ---------- Démarrage ----------

    pub fn locked_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let has_vault = Vault::exists(&self.vault_path);
        let error = self.locked_notebook.as_ref().and_then(|l| l.error.clone());
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::same(24))).show(ui, |ui| {
            ui.add_space((ui.available_height() * 0.28).min(220.0));
            ui.vertical_centered(|ui| {
                ui.set_max_width(460.0);
                ui.label(theme::icon(ic::LOCK, 34.0).color(p.accent));
                ui.add_space(theme::SPACE_ML);
                ui.label(RichText::new(tr!("Ton carnet est chiffré")).heading());
                ui.add_space(theme::SPACE_M);
                let text = if has_vault {
                    tr!("Le mot de passe maître ouvre le coffre et le carnet.")
                } else {
                    tr!("Le fichier vault.bin, qui contient sa clé, n'est plus à côté de hublot.exe. Remets-le à sa place et relance Hublot, ou restaure une sauvegarde.")
                };
                ui.label(RichText::new(text).color(p.muted));
                if let Some(e) = error {
                    ui.add_space(theme::SPACE_M);
                    theme::error_text(ui, e);
                }
                ui.add_space(theme::SPACE_L);
                if has_vault && theme::primary_button(ui, ic::UNLOCK, tr!("Ouvrir le carnet")).clicked() {
                    self.ask_vault();
                }
                ui.add_space(theme::SPACE_M);
                if ui.button(tr!("Restaurer une sauvegarde…")).clicked() {
                    self.open_restore();
                }
            });
        });
    }

    /// Lit le carnet chiffré avec le coffre qui vient de s'ouvrir. `false` : il reste fermé.
    pub fn open_locked(&mut self, vault: &Vault) -> bool {
        let Some(locked) = self.locked_notebook.as_mut() else { return true };
        let Some(key) = Key::from_vault(vault) else {
            locked.error = Some(tr!("Ce coffre ne contient pas la clé de ce carnet : ils ne viennent pas du même endroit.").into());
            return false;
        };
        sealed::set_key(&self.db_path, Some(key));
        match Database::load(&self.db_path) {
            Ok(db) => {
                let connect = locked.connect.take();
                self.locked_notebook = None;
                self.db = db;
                self.read_only = false;
                let opened: Vec<Tab> = std::mem::take(&mut self.tabs);
                self.tab_keys.clear();
                self.load_layout();
                for t in opened {
                    self.open_tab(t);
                }
                self.after_db_loaded();
                if let Some(name) = connect {
                    self.connect_by_name(&name);
                }
                true
            }
            Err(e) => {
                sealed::set_key(&self.db_path, None);
                locked.error = Some(tr!("Carnet illisible : {e}", e = format_args!("{e:#}")));
                false
            }
        }
    }

    // ---------- Réglage ----------

    pub fn protection_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let on = !self.demo && sealed::is_sealed_file(&self.db_path);
        ui.horizontal_wrapped(|ui| {
            let (glyph, text, color) = if on {
                (ic::LOCK, tr!("Carnet chiffré. Hublot demande le mot de passe maître à chaque démarrage."), p.ok)
            } else {
                (ic::UNLOCK, tr!("Carnet lisible : noms, adresses, comptes et commandes sont en clair dans data.json."), p.muted)
            };
            ui.label(theme::icon(glyph, 13.0).color(color));
            ui.label(text);
        });
        ui.add_space(theme::SPACE_M);
        if on {
            if ui.button(tr!("Remettre en clair…")).clicked() {
                self.protection.asking = Some(Ask::Unprotect);
            }
        } else if theme::icon_button(ui, ic::LOCK, tr!("Chiffrer le carnet…")).clicked() {
            self.ask_protect();
        }
        if !on || self.demo {
            if !on {
                let text = tr!(
                    "Le chiffrer demande un coffre et son mot de passe maître. Les mots de passe, eux, sont déjà chiffrés dans vault.bin."
                );
                ui.add_space(theme::SPACE_S);
                ui.add(egui::Label::new(RichText::new(text).small().color(p.muted)).wrap());
            }
            return;
        }
        let stale = self.protection.copies.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(5));
        if stale {
            self.protection.copies = Some((Instant::now(), sealed::clear_copies(&self.db_path)));
        }
        let n = self.protection.copies.as_ref().map_or(0, |c| c.1.len());
        if n > 0 {
            ui.add_space(theme::SPACE_M);
            ui.label(
                RichText::new(trn!("{n} ancienne(s) copie(s) du carnet (reste|restent) en clair à côté de hublot.exe.", n = n))
                    .color(p.warn),
            );
            if ui.button(tr!("Les supprimer…")).clicked() {
                self.protection.asking = Some(Ask::DeleteCopies);
            }
        }
        self.clear_backups_ui(ui, p);
        ui.add_space(theme::SPACE_M);
        let text = tr!("Restent aussi en clair : le journal technique, les fichiers que tu exportes (.rdp, CSV) et les exports RDM que tu as importés.");
        ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
    }

    /// Sauvegardes planifiées faites avant le chiffrement, encore en clair. Lues dans un fil : un partage peut être lent.
    fn clear_backups_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let pr = &mut self.protection;
        if let Some(found) = pr.searching.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (pr.old_backups, pr.searching) = (Some((Instant::now(), found)), None);
        }
        let stale = pr.old_backups.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(60));
        if stale && pr.searching.is_none() {
            let dirs: Vec<String> = self.db.settings.backups.iter().map(|d| d.path.trim().to_string()).filter(|d| !d.is_empty()).collect();
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let count = |d: String| (sealed::clear_backups(Path::new(&d)).len(), d);
                let _ = tx.send(dirs.into_iter().map(count).filter(|(n, _)| *n > 0).collect());
                ctx.request_repaint();
            });
            pr.searching = Some(rx);
        }
        for (n, dir) in pr.old_backups.iter().flat_map(|(_, f)| f) {
            ui.add_space(theme::SPACE_S);
            let text = trn!(
                "{n} sauvegarde(s) encore en clair dans {dir}. Hublot les remplace au fil des suivantes, sans rien supprimer d'avance.",
                n = n,
                dir = dir
            );
            ui.add(egui::Label::new(RichText::new(text).color(p.warn)).wrap());
        }
    }

    pub fn ask_protect(&mut self) {
        if self.demo {
            self.toasts.info(tr!("Indisponible en mode démo"));
        } else if self.read_only {
            self.toasts.error(tr!("Le carnet n'a pas pu être lu : il ne peut pas être chiffré"));
        } else if self.vault.is_none() {
            // La clé se range dans le coffre : il doit être ouvert, ou créé.
            self.protection.after_unlock = true;
            self.ask_vault();
        } else {
            self.protection.asking = Some(Ask::Protect);
        }
    }

    pub fn protection_modal(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.protection.asking else { return };
        let p = theme::palette(ctx);
        let copies = self.protection.copies.as_ref().map(|c| c.1.clone()).unwrap_or_default();
        let lines: &[&str] = match ask {
            Ask::Protect => &[
                tr!("Carnet, journal des connexions, scans et disposition seront chiffrés avec une clé rangée dans ton coffre."),
                tr!("Hublot demandera le mot de passe maître à chaque démarrage. Si tu l'oublies, le carnet est perdu, comme les mots de passe."),
                tr!("Restent lisibles : le journal technique, les profils des pages web, et les sauvegardes déjà faites."),
                tr!("Une copie vérifiée du carnet actuel est faite avant. Une version de Hublot plus ancienne que la 0.15 ne saura pas lire un carnet chiffré."),
            ],
            Ask::Unprotect => &[tr!("Noms, adresses, comptes et commandes redeviendront lisibles par quiconque ouvre le dossier de Hublot.")],
            Ask::DeleteCopies => &[
                tr!("Tu ne pourras plus revenir à ces états du carnet ; tes sauvegardes planifiées ne sont pas touchées."),
                tr!("C'est une suppression ordinaire : sur le disque, un outil de récupération peut encore en retrouver des morceaux."),
            ],
        };
        let (title, verb, glyph) = match ask {
            Ask::Protect => (tr!("Chiffrer le carnet ?"), tr!("Chiffrer"), ic::LOCK),
            Ask::Unprotect => (tr!("Remettre le carnet en clair ?"), tr!("Remettre en clair"), ic::UNLOCK),
            Ask::DeleteCopies => (tr!("Supprimer les copies en clair ?"), tr!("Supprimer"), ic::CLOSE),
        };
        let (mut go, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("protection")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_M);
            for l in lines {
                ui.label(RichText::new(*l).color(p.muted));
                ui.add_space(theme::SPACE_S);
            }
            if ask == Ask::DeleteCopies {
                for c in copies.iter().take(8) {
                    let name = c.strip_prefix(self.db_path.parent().unwrap_or(Path::new(""))).unwrap_or(c);
                    ui.label(RichText::new(name.display().to_string()).monospace().size(12.0));
                }
                if copies.len() > 8 {
                    ui.label(trn!("et {} autre(s)", copies.len() - 8));
                }
            }
            if let Some(e) = &self.protection.error {
                ui.add_space(theme::SPACE_M);
                theme::error_text(ui, e);
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                go = theme::primary_button(ui, glyph, verb).clicked();
                close = ui.button(tr!("Annuler")).clicked();
            });
        });
        if go {
            let done = match ask {
                Ask::Protect => self.protect(),
                Ask::Unprotect => sealed::unprotect(&self.db, &self.db_path).map(|()| tr!("Carnet remis en clair").into()),
                Ask::DeleteCopies => sealed::delete_copies(&copies).map(|()| trn!("{} copie(s) supprimée(s)", copies.len())),
            };
            self.protection.copies = None;
            self.protection.old_backups = None;
            match done {
                Ok(text) => {
                    self.toasts.ok(text);
                    self.protection.error = None;
                    self.protection.asking = None;
                }
                Err(e) => self.protection.error = Some(format!("{e:#}")),
            }
        } else if close || resp.should_close() {
            self.protection.error = None;
            self.protection.asking = None;
        }
    }

    fn protect(&mut self) -> anyhow::Result<String> {
        let Some(vault) = self.vault.as_mut() else { anyhow::bail!(tr!("le coffre vient de se verrouiller : ouvre-le, puis recommence")) };
        let safety = self.db_path.with_file_name(restore::SAFETY_DIR);
        let snap = Snapshot::of(&self.db, &self.vault_path, hublot_core::icons::icons_dir().ok())?;
        backup::run(&safety, &snap, Some(&vault.checker()), 5, now_unix())
            .map_err(|e| e.context(tr!("copie de sécurité impossible, rien n'a changé")))?;
        sealed::protect(&self.db, &self.db_path, vault)?;
        Ok(tr!("Carnet chiffré").into())
    }
}
