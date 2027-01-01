//! Fenêtre du coffre : création, déverrouillage, changement du mot de passe maître.

use std::path::Path;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, RichText};
use hublot_core::hello::{self, Signer};
use hublot_core::Vault;

use crate::theme;
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Unlock,
    Create,
    ChangeMaster,
    /// Activer Windows Hello : le mot de passe maître est redemandé.
    EnableHello,
}

/// Résultat déposé par le fil de travail : coffre ouvert, ou `None` si Windows Hello est activé.
type Pending = Arc<Mutex<Option<Result<Option<Vault>, String>>>>;

pub struct VaultDialog {
    pub mode: Mode,
    pw1: Zeroizing<String>,
    pw2: Zeroizing<String>,
    error: String,
    /// Dérivation Argon2 en cours dans un thread (≈ 0,3 s) : l'interface reste fluide.
    pending: Option<Pending>,
    /// Windows attend l'empreinte, le visage ou le code PIN.
    windows_asks: bool,
}

/// Ce que la fenêtre demande à l'application.
pub enum Outcome {
    Opened(Vault),
    Changed,
    HelloOn,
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
            windows_asks: false,
        }
    }

    /// Affiche la fenêtre ; `vault` est le coffre ouvert (pour ChangeMaster).
    pub fn show(&mut self, ctx: &egui::Context, path: &Path, vault: Option<&mut Vault>, signer: &Arc<dyn Signer>) -> Option<Outcome> {
        let mut open = true;
        let mut outcome = None;
        let done = self.pending.as_ref().map(|slot| slot.lock().unwrap().take());
        match done {
            Some(Some(Ok(v))) => {
                self.pending = None;
                return Some(v.map_or(Outcome::HelloOn, Outcome::Opened));
            }
            Some(Some(Err(e))) => {
                (self.pending, self.windows_asks) = (None, false);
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
            Mode::EnableHello => tr!("Ouvrir le coffre avec Windows Hello"),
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
                    Mode::EnableHello => {
                        let text = tr!("Windows te demandera ton empreinte, ton visage ou ton code PIN, deux ou trois fois de suite. Le mot de passe maître marchera toujours.");
                        ui.label(RichText::new(text).color(p.muted));
                    }
                }
                ui.add_space(theme::SPACE_M);
                let label = if self.mode == Mode::ChangeMaster { tr!("Nouveau mot de passe") } else { tr!("Mot de passe maître") };
                ui.label(label);
                let r1 = ui.add(egui::TextEdit::singleline(&mut *self.pw1).password(true).desired_width(280.0));
                let first = self.single() || ui.memory(|m| m.focused().is_none());
                if first && !r1.has_focus() && self.pw1.is_empty() {
                    r1.request_focus();
                }
                let mut enter = r1.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !self.single() {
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
                        ui.label(match self.mode {
                            _ if self.windows_asks => tr!("Réponds à la fenêtre de Windows…"),
                            Mode::Create => tr!("Création du coffre…"),
                            _ => tr!("Déchiffrement…"),
                        });
                    });
                    // Toujours une sortie : la fenêtre de Windows peut rester cachée.
                    if self.windows_asks && self.mode == Mode::Unlock && ui.button(tr!("Utiliser le mot de passe maître")).clicked() {
                        (self.pending, self.windows_asks) = (None, false);
                    }
                } else {
                    ui.horizontal(|ui| {
                        let go = theme::primary_button(ui, theme::ic::CHECK, tr!("Valider")).clicked() || enter;
                        if go {
                            outcome = self.submit(ui.ctx(), path, vault, signer);
                        }
                        if self.mode == Mode::Unlock && hello::enabled(path) && theme::icon_button(ui, theme::ic::UNLOCK, "Windows Hello").clicked() {
                            self.use_hello(ui.ctx(), path, signer);
                        }
                        if ui.button(tr!("Annuler")).clicked() {
                            open = false;
                        }
                    });
                }
            }
        });
        // Pendant la question de Windows, l'option s'activerait sans que rien ne le dise.
        let enabling = self.mode == Mode::EnableHello && self.pending.is_some();
        if resp.should_close() && !enabling {
            open = false;
        }
        if !open {
            return Some(Outcome::Closed);
        }
        outcome
    }

    /// Une seule saisie, sans confirmation.
    fn single(&self) -> bool {
        matches!(self.mode, Mode::Unlock | Mode::EnableHello)
    }

    /// Travail long dans un fil ; la fenêtre reprend le résultat à une image suivante.
    fn start(&mut self, ctx: &egui::Context, work: impl FnOnce() -> anyhow::Result<Option<Vault>> + Send + 'static) {
        let slot = Arc::new(Mutex::new(None));
        let (out, ctx) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = work().map_err(|e| format!("{e:#}"));
            *out.lock().unwrap() = Some(res);
            ctx.request_repaint();
        });
        self.error.clear();
        self.pending = Some(slot);
    }

    pub fn use_hello(&mut self, ctx: &egui::Context, path: &Path, signer: &Arc<dyn Signer>) {
        let (path, signer) = (path.to_path_buf(), signer.clone());
        self.windows_asks = true;
        self.start(ctx, move || hello::open(&*signer, &path).map(Some));
    }

    pub fn submit(&mut self, ctx: &egui::Context, path: &Path, vault: Option<&mut Vault>, signer: &Arc<dyn Signer>) -> Option<Outcome> {
        if !self.single() && *self.pw1 != *self.pw2 {
            self.error = tr!("Les deux saisies ne correspondent pas.").into();
            self.pw2.clear();
            return None;
        }
        if self.mode != Mode::ChangeMaster {
            let (mode, path, pw, signer) = (self.mode, path.to_path_buf(), self.pw1.clone(), signer.clone());
            self.windows_asks = mode == Mode::EnableHello;
            self.start(ctx, move || match mode {
                Mode::EnableHello => hello::enable(&*signer, &path, &pw).map(|()| None),
                Mode::Create => Vault::create(&path, &pw).map(Some),
                _ => Vault::open(&path, &pw).map(Some),
            });
            return None;
        }
        let res = match self.mode {
            Mode::Unlock | Mode::Create | Mode::EnableHello => unreachable!(),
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

    #[cfg(test)]
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    #[cfg(test)]
    pub fn error(&self) -> &str {
        &self.error
    }

    #[cfg(test)]
    pub fn type_master(&mut self, master: &str) {
        self.pw1 = Zeroizing::new(master.into());
        self.pw2 = self.pw1.clone();
    }
}
