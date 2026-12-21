//! Fenêtre du coffre : création, déverrouillage, changement du mot de passe maître.

use std::path::Path;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, RichText};
use hublot_core::Vault;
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
        Self {
            mode,
            pw1: Zeroizing::new(String::new()),
            pw2: Zeroizing::new(String::new()),
            error: String::new(),
            pending: None,
        }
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
                self.error = e;
                self.pw1.clear();
                self.pw2.clear();
            }
            Some(None) => ctx.request_repaint_after(std::time::Duration::from_millis(50)),
            None => {}
        }
        let title = match self.mode {
            Mode::Unlock => "Déverrouiller le coffre",
            Mode::Create => "Créer le coffre",
            Mode::ChangeMaster => "Changer le mot de passe maître",
        };
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                match self.mode {
                    Mode::Unlock => {
                        ui.label("Les mots de passe sont chiffrés dans vault.bin, à côté de hublot.exe.");
                    }
                    Mode::Create => {
                        ui.label("Le coffre chiffre tes mots de passe dans vault.bin, à côté de hublot.exe.");
                        ui.label(RichText::new("Sans le mot de passe maître, ils sont irrécupérables.").strong());
                    }
                    Mode::ChangeMaster => {
                        ui.label("Le coffre sera rechiffré avec le nouveau mot de passe.");
                    }
                }
                ui.add_space(6.0);
                let label = if self.mode == Mode::ChangeMaster { "Nouveau mot de passe" } else { "Mot de passe maître" };
                ui.label(label);
                let r1 = ui.add(egui::TextEdit::singleline(&mut *self.pw1).password(true).desired_width(280.0));
                if self.mode == Mode::Unlock && !r1.has_focus() && self.pw1.is_empty() {
                    r1.request_focus();
                }
                let mut enter = r1.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if self.mode != Mode::Unlock {
                    ui.label("Confirmation");
                    let r2 = ui.add(egui::TextEdit::singleline(&mut *self.pw2).password(true).desired_width(280.0));
                    enter = r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
                ui.add_space(6.0);
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Déchiffrement…");
                    });
                } else {
                    let go = ui.button(RichText::new("Valider").strong()).clicked() || enter;
                    if go {
                        outcome = self.submit(ui.ctx(), path, vault);
                    }
                }
            });
        if !open {
            return Some(Outcome::Closed);
        }
        outcome
    }

    fn submit(&mut self, ctx: &egui::Context, path: &Path, vault: Option<&mut Vault>) -> Option<Outcome> {
        if self.mode != Mode::Unlock && *self.pw1 != *self.pw2 {
            self.error = "Les deux saisies ne correspondent pas.".into();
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
                None => Err(anyhow::anyhow!("le coffre est verrouillé")),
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
