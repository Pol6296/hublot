//! Fenêtre « Diagnostic » : pourquoi une connexion n'aboutit pas, étape par étape.
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, RichText};
use hublot_core::diag::{self, Credentials, Step, Subject, Tls, Verdict};
use hublot_core::hyper::{Error, Request, Transport};
use hublot_core::multiping::ping_target;
use hublot_core::{CredentialMode, Entry, Protocol};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic};

pub struct Diagnosis {
    id: Uuid,
    name: String,
    /// Hôte à tracer ; vide pour un profil VPN ou un port série.
    host: String,
    steps: Vec<Step>,
    /// `None` : terminé.
    rx: Option<Receiver<Step>>,
    stopped: bool,
}

/// Présente-t-il un certificat reconnu ? La page est demandée sans aucun identifiant.
fn certificate(e: &Entry) -> Tls {
    let ask = || {
        let http = crate::http::WinHttp::new(&hublot_core::launch::web_url(e), None, 5000, Arc::default())?;
        http.send(&Request { method: "GET", path: "/".into(), headers: Vec::new(), body: Default::default() })
    };
    match ask() {
        Ok(_) => Tls::Trusted,
        Err(Error::Certificate(sha) | Error::CertificateChanged(sha)) => match &e.cert_sha256 {
            Some(known) if !known.eq_ignore_ascii_case(&sha) => Tls::Changed,
            known => Tls::Untrusted { accepted: known.is_some() || e.accept_cert },
        },
        Err(e) => Tls::Failed(e.to_string()),
    }
}

impl HublotApp {
    fn diagnosis_subject(&self, id: Uuid) -> Option<Subject> {
        let raw = self.db.get(id)?;
        let eff = self.effective(raw);
        let secret = eff.secret_id();
        let mut entry = eff.entry;
        let via = match self.db.jumps(raw) {
            Ok(chain) => chain.last().map(|j| (j.name.clone(), j.host.clone(), j.port)),
            Err(_) => None,
        };
        if via.is_some() {
            entry.rdp.gateway_host.clear();
        }
        let credentials = match () {
            _ if entry.credentials != CredentialMode::Stored || entry.bitwarden_item.is_some() => Credentials::Asked,
            _ if entry.protocol == Protocol::Web && !entry.is_native() => Credentials::Asked,
            _ if self.vault.is_none() && self.vault_exists() => Credentials::VaultLocked,
            _ if self.vault.as_ref().is_some_and(|v| v.get(secret).is_some()) => Credentials::Ready,
            _ => Credentials::Missing,
        };
        let last_error = self.tabs.iter().find_map(|t| match t {
            Tab::Session(s) if s.entry_id == id => s.failure(),
            _ => None,
        });
        let vpn = self.db.vpn_of(&raw.folder).filter(|(_, v)| !v.is_empty()).map(|(_, v)| self.vpn.is_ours(v));
        Some(Subject { entry, via, vpn, credentials, last_error })
    }

    pub fn diagnose(&mut self, id: Uuid) {
        let Some(subject) = self.diagnosis_subject(id) else { return };
        let name = subject.entry.name.clone();
        let host = match subject.entry.protocol {
            Protocol::OpenVpn | Protocol::Serial => String::new(),
            _ => ping_target(&subject.entry.host),
        };
        if self.demo {
            self.diagnosis = Some(Diagnosis { id, name, host, steps: crate::demo::diagnosis(), rx: None, stopped: false });
            return;
        }
        hublot_core::applog::info(&format!("{name} : diagnostic demandé"));
        let (tx, rx) = channel();
        let ctx = self.ctx.clone();
        let vpn = (subject.entry.protocol == Protocol::OpenVpn).then(|| self.openvpn_diagnosis(&subject.entry));
        std::thread::spawn(move || {
            // Fenêtre fermée ou diagnostic arrêté : personne n'écoute plus, on s'arrête là.
            let mut tell = |s: Step| {
                let heard = tx.send(s).is_ok();
                ctx.request_repaint();
                heard
            };
            match vpn {
                Some(run) => run(&mut tell),
                None => diag::run(&subject, certificate, &mut tell),
            }
            drop(tx);
            ctx.request_repaint();
        });
        self.diagnosis = Some(Diagnosis { id, name, host, steps: Vec::new(), rx: Some(rx), stopped: false });
    }

    pub fn diagnosis_modal(&mut self, ctx: &egui::Context) {
        let Some(d) = self.diagnosis.as_mut() else { return };
        while let Some(rx) = &d.rx {
            match rx.try_recv() {
                Ok(s) => d.steps.push(s),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    d.rx = None;
                    hublot_core::applog::info(&format!("{} : diagnostic, {}", d.name, diag::conclusion(&d.steps)));
                }
            }
        }
        let p = theme::palette(ctx);
        let height = (ctx.content_rect().height() - 220.0).clamp(120.0, 520.0);
        let (mut close, mut again, mut copy, mut edit, mut route) = (false, false, false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("diagnostic")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.0).min(600.0));
            ui.add(egui::Label::new(RichText::new(tr!("Diagnostic de {}", d.name)).heading()).truncate());
            ui.add_space(theme::SPACE_M);
            egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink([false, true]).show(ui, |ui| {
                for s in &d.steps {
                    let (glyph, color) = match s.verdict {
                        Verdict::Ok => (ic::CHECK, p.ok),
                        Verdict::Warning => (ic::WARNING, p.warn),
                        Verdict::Failed => (ic::CLOSE, p.danger),
                        Verdict::Unknown => (ic::INFO, p.muted),
                    };
                    ui.horizontal_top(|ui| {
                        ui.add_sized([20.0, 20.0], egui::Label::new(theme::icon(glyph, 13.0).color(color)));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(s.name).strong());
                            ui.add(egui::Label::new(&s.text).wrap());
                            for a in &s.advice {
                                ui.add(egui::Label::new(RichText::new(tr!("À essayer : {a}", a = a)).color(p.muted)).wrap());
                            }
                        });
                    });
                    ui.add_space(theme::SPACE_M);
                }
                if d.rx.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("Vérification…"));
                    });
                } else if d.stopped {
                    ui.label(RichText::new(tr!("Diagnostic arrêté avant la fin.")).strong());
                } else {
                    ui.separator();
                    ui.add_space(theme::SPACE_S);
                    ui.add(egui::Label::new(RichText::new(diag::conclusion(&d.steps)).strong()).wrap());
                }
            });
            ui.add_space(theme::SPACE_ML);
            ui.horizontal_wrapped(|ui| {
                if d.rx.is_some() && theme::icon_button(ui, ic::CLOSE, tr!("Arrêter")).clicked() {
                    (d.rx, d.stopped) = (None, true);
                }
                close = theme::primary_button(ui, ic::CHECK, tr!("Fermer")).clicked();
                if !d.host.is_empty() {
                    route = theme::icon_button(ui, ic::FORWARD, tr!("Tracer la route")).clicked();
                }
                if d.rx.is_none() {
                    again = theme::icon_button(ui, ic::REFRESH, tr!("Relancer")).clicked();
                    copy = theme::icon_button(ui, ic::COPY, tr!("Copier le résultat")).clicked();
                    edit = theme::icon_button(ui, ic::EDIT, tr!("Modifier la fiche")).clicked();
                }
            });
        });
        let id = d.id;
        if copy {
            ctx.copy_text(diag::report(&d.name, &d.steps));
            self.toasts.ok(tr!("Résultat copié"));
        }
        if route {
            if let Some(d) = self.diagnosis.take() {
                self.tools.trace_to(&d.host);
                self.open_tab(Tab::Tools);
            }
        } else if again {
            self.diagnose(id);
        } else if edit {
            self.diagnosis = None;
            self.edit(id);
        } else if close || resp.should_close() {
            self.diagnosis = None;
        }
    }
}
