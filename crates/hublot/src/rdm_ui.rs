//! « Récupérer les mots de passe depuis RDM » : lecture par le module officiel
//! de Devolutions, puis rangement dans le coffre.
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::rdm::{self, Found, RdmError, Recovered};
use uuid::Uuid;

use crate::app::HublotApp;
use crate::theme::{self, ic};

pub enum RdmDialog {
    Intro(usize),
    Running { rx: Receiver<Result<Found, RdmError>>, ids: Vec<Uuid> },
    Done(Recovered),
    Failed(RdmError),
}

impl HublotApp {
    /// Ouvre la fenêtre de récupération, après le coffre s'il est fermé.
    pub fn ask_rdm(&mut self) {
        if self.demo {
            self.toasts.info("Récupération désactivée en mode démo");
            return;
        }
        match &self.vault {
            Some(v) => self.rdm = Some(RdmDialog::Intro(rdm::wanted(&self.db, v).len())),
            None => {
                self.pending_rdm = true;
                self.ask_vault();
            }
        }
    }

    fn start_rdm(&mut self, ctx: &egui::Context) {
        let Some(v) = &self.vault else { return };
        let ids = rdm::wanted(&self.db, v);
        let names: Vec<String> = ids.iter().filter_map(|id| self.db.get(*id)).map(|e| e.name.trim().to_string()).collect();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rdm::read(&names));
            ctx.request_repaint();
        });
        self.rdm = Some(RdmDialog::Running { rx, ids });
    }

    fn poll_rdm(&mut self) {
        let Some(RdmDialog::Running { rx, ids }) = &self.rdm else { return };
        let Ok(result) = rx.try_recv() else { return };
        let next = match (result, self.vault.as_mut()) {
            (Err(e), _) => RdmDialog::Failed(e),
            (Ok(_), None) => RdmDialog::Failed(RdmError::Other("Le coffre s'est verrouillé pendant la lecture. Recommence.".into())),
            (Ok(found), Some(v)) => match rdm::fill(&self.db, v, ids, &found) {
                Ok(r) => RdmDialog::Done(r),
                Err(e) => RdmDialog::Failed(RdmError::Other(format!("Écriture du coffre impossible : {e:#}"))),
            },
        };
        self.rdm = Some(next);
    }

    pub fn rdm_window(&mut self, ctx: &egui::Context) {
        self.poll_rdm();
        let Some(dialog) = &self.rdm else { return };
        let p = theme::palette(ctx);
        let (mut start, mut close, mut copied) = (false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("rdm-recovery")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(RichText::new("Mots de passe de Remote Desktop Manager").heading());
            ui.add_space(theme::SPACE_M);
            match dialog {
                RdmDialog::Intro(0) => {
                    ui.label("Toutes tes fiches ont déjà un mot de passe dans le coffre.");
                }
                RdmDialog::Intro(n) => {
                    ui.label(hublot_core::accord!("{n} fiche(s) (n'a|n'ont) pas de mot de passe dans le coffre."));
                    ui.add_space(theme::SPACE_S);
                    ui.label(
                        RichText::new(
                            "Un export .rdm ne contient que des mots de passe chiffrés. Hublot peut les demander à RDM, installé sur ce PC, \
                             avec le module PowerShell officiel de Devolutions. Ils vont directement dans le coffre : rien n'est écrit \
                             en clair, et les mots de passe déjà enregistrés ne changent pas.",
                        )
                        .color(p.muted),
                    );
                }
                RdmDialog::Running { .. } => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Lecture dans RDM… cela peut prendre quelques minutes.");
                    });
                }
                RdmDialog::Done(r) => {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(ic::CHECK, 16.0).color(p.ok));
                        ui.label(RichText::new(hublot_core::accord!("{} mot(s) de passe ajouté(s) au coffre.", r.filled)).strong());
                    });
                    for (list, what) in [
                        (&r.missing, "sans mot de passe trouvé dans RDM"),
                        (&r.ambiguous, "avec plusieurs mots de passe possibles, laissées vides"),
                    ] {
                        if !list.is_empty() {
                            ui.add_space(theme::SPACE_S);
                            ui.collapsing(hublot_core::accord!("{} fiche(s) {what}", list.len()), |ui| {
                                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                    list.iter().for_each(|n| drop(ui.label(n)));
                                });
                            });
                        }
                    }
                }
                RdmDialog::Failed(e) => {
                    theme::error_text(ui, e.to_string());
                    ui.add_space(theme::SPACE_S);
                    match e {
                        RdmError::NoModule => {
                            ui.label("Dans une fenêtre PowerShell 7 (pwsh), lance cette commande, puis réessaie :");
                            ui.add_space(theme::SPACE_S);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(rdm::INSTALL_COMMAND).monospace().size(12.0));
                                if theme::ghost_icon(ui, ic::COPY, "Copier").clicked() {
                                    ui.ctx().copy_text(rdm::INSTALL_COMMAND.into());
                                    copied = true;
                                }
                            });
                        }
                        RdmError::NoPowerShell => {
                            ui.label("Installe PowerShell 7 depuis le Microsoft Store, puis réessaie.");
                        }
                        RdmError::Other(_) => {
                            ui.label(RichText::new("Ouvre RDM, vérifie que ta source de données s'affiche, puis réessaie.").color(p.muted));
                        }
                    }
                }
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                match dialog {
                    RdmDialog::Intro(n) if *n > 0 => start = theme::primary_button(ui, ic::KEY, "Récupérer").clicked(),
                    RdmDialog::Failed(_) => start = theme::primary_button(ui, ic::REFRESH, "Réessayer").clicked(),
                    _ => {}
                }
                close = ui.button(if matches!(dialog, RdmDialog::Running { .. }) { "Abandonner" } else { "Fermer" }).clicked();
            });
        });
        let running = matches!(dialog, RdmDialog::Running { .. });
        if copied {
            self.toasts.ok("Commande copiée");
        }
        if start {
            self.start_rdm(ctx);
        } else if close || (resp.should_close() && !running) {
            self.rdm = None;
        }
    }
}
