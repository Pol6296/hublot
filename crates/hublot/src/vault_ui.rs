//! Fenêtre du coffre : création, déverrouillage, changement du mot de passe maître.

use std::path::Path;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, RichText};
use hublot_core::Vault;

use crate::theme;
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Unlock,
    Create,
    ChangeMaster,
}

/// Résultat du déverrouillage, déposé par le thread de dérivation.
type Pending = Arc<Mutex<Option<Result<Vault, String>>>>;

pub struct VaultDialog {
    pub mode: Mode,
    pw1: Zeroizing<String>,
    pw2: Zeroizing<String>,
    error: String,
    /// Dérivation Argon2 en cours dans un thread (≈ 0,3 s) : l'interface reste fluide.
    pending: Option<Pending>,
}

/// Ce que la fenêtre demande à l'application.
pub enum Outcome {
    Opened(Vault),
    Changed,
    Closed,
}

impl VaultDialog {
    pub fn new(mode: Mode) -> Self {
        Self { mode, pw1: Zeroizing::new(String::new()), pw2: Zeroizing::new(String::new()), error: String::new(), pending: None }
    }

    /// Affiche la fenêtre ; `vault` est le coffre ouvert (pour ChangeMaster).
    pub fn show(&mut self, ctx: &egui::Context, path: &Path, vault: Option<&mut Vault>) -> Option<Outcome> {
        let mut open = true;
        let mut outcome = None;
        let done = self.pending.as_ref().map(|slot| slot.lock().unwrap().take());
        match done {
            Some(Some(Ok(v))) => {
                self.pending = None;
                return Some(Outcome::Opened(v));
            }
            Some(Some(Err(e))) => {
                self.pending = None;
                hublot_core::applog::warn(&format!("Coffre : {e}"));
                self.error = e;
                self.pw1.clear();
                self.pw2.clear();
            }
            Some(None) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
            None => {}
        }
        let title = match self.mode {
            Mode::Unlock => tr!("Déverrouiller le coffre"),
            Mode::Create => tr!("Créer le coffre"),
            Mode::ChangeMaster => tr!("Changer le mot de passe maître"),
        };
        // Même présentation que les autres fenêtres : modale, titre, explication en gris.
        let p = theme::palette(ctx);
        let resp = egui::Modal::new(egui::Id::unique("vault-dialog")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_M);
            {
                match self.mode {
                    Mode::Unlock => {
                        ui.label(
                            RichText::new(tr!("Les mots de passe sont chiffrés dans vault.bin, à côté de hublot.exe.")).color(p.muted),
                        );
                    }
                    Mode::Create => {
                        ui.label(
                            RichText::new(tr!("Le coffre chiffre tes mots de passe dans vault.bin, à côté de hublot.exe.")).color(p.muted),
                        );
                        ui.label(RichText::new(tr!("Sans le mot de passe maître, ils sont irrécupérables.")).strong());
                    }
                    Mode::ChangeMaster => {
                        ui.label(RichText::new(tr!("Le coffre sera rechiffré avec le nouveau mot de passe.")).color(p.muted));
                    }
                }
                ui.add_space(theme::SPACE_M);
                let label = if self.mode == Mode::ChangeMaster { tr!("Nouveau mot de passe") } else { tr!("Mot de passe maître") };
                ui.label(label);
                let r1 = ui.add(egui::TextEdit::singleline(&mut *self.pw1).password(true).desired_width(280.0));
                let first = self.mode == Mode::Unlock || ui.memory(|m| m.focused().is_none());
                if first && !r1.has_focus() && self.pw1.is_empty() {
                    r1.request_focus();
                }
                let mut enter = r1.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if self.mode != Mode::Unlock {
                    ui.label(tr!("Confirmation"));
                    let r2 = ui.add(egui::TextEdit::singleline(&mut *self.pw2).password(true).desired_width(280.0));
                    let first = std::mem::replace(&mut enter, r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    // Entrée mène à la confirmation ; une confirmation fausse se ressaisit aussitôt.
                    let retype = !self.error.is_empty() && !self.pw1.is_empty() && ui.memory(|m| m.focused().is_none());
                    if first || retype {
                        r2.request_focus();
                    }
                }
                if !self.error.is_empty() {
                    ui.colored_label(p.danger, theme::sentence(&self.error));
                }
                ui.add_space(theme::SPACE_M);
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(if self.mode == Mode::Create { tr!("Création du coffre…") } else { tr!("Déchiffrement…") });
                    });
                } else {
                    ui.horizontal(|ui| {
                        let go = theme::primary_button(ui, theme::ic::CHECK, tr!("Valider")).clicked() || enter;
                        if go {
                            outcome = self.submit(ui.ctx(), path, vault);
                        }
                        if ui.button(tr!("Annuler")).clicked() {
                            open = false;
                        }
                    });
                }
            }
        });
        if resp.should_close() {
            open = false;
        }
        if !open {
            return Some(Outcome::Closed);
        }
        outcome
    }

    fn submit(&mut self, ctx: &egui::Context, path: &Path, vault: Option<&mut Vault>) -> Option<Outcome> {
        if self.mode != Mode::Unlock && *self.pw1 != *self.pw2 {
            self.error = tr!("Les deux saisies ne correspondent pas.").into();
            self.pw2.clear();
            return None;
        }
        if self.mode != Mode::ChangeMaster {
            let slot = Arc::new(Mutex::new(None));
            let out = slot.clone();
            let (mode, path, pw, ctx) = (self.mode, path.to_path_buf(), self.pw1.clone(), ctx.clone());
            std::thread::spawn(move || {
                let res = if mode == Mode::Unlock { Vault::open(&path, &pw) } else { Vault::create(&path, &pw) };
                *out.lock().unwrap() = Some(res.map_err(|e| format!("{e:#}")));
                ctx.request_repaint();
            });
            self.pending = Some(slot);
            return None;
        }
        let res = match self.mode {
            Mode::Unlock | Mode::Create => unreachable!(),
            Mode::ChangeMaster => match vault {
                Some(v) => v.change_master(&self.pw1).map(|()| Outcome::Changed),
                None => Err(anyhow::anyhow!(tr!("le coffre est verrouillé"))),
            },
        };
        match res {
            Ok(o) => Some(o),
            Err(e) => {
                self.error = format!("{e:#}");
                self.pw1.clear();
                self.pw2.clear();
                None
            }
        }
    }
}
