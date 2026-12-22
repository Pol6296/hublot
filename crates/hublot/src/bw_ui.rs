//! Bitwarden dans l'interface : déverrouillage (dans un thread, mot de passe
//! maître en mémoire seulement), verrouillage automatique, réglages et choix
//! de l'élément lié à une fiche.
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use eframe::egui::{self, RichText};
use hublot_core::bitwarden::{Bitwarden, Status};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

/// Ce qui attend le déverrouillage.
#[derive(Clone, Copy)]
pub enum BwPending {
    Connect(Uuid),
    Nothing,
}

#[derive(Default)]
pub struct BwPrompt {
    pub password: Zeroizing<String>,
    pub error: Option<String>,
}

pub struct BwState {
    pub vault: Bitwarden,
    pub prompt: Option<BwPrompt>,
    pub pending: Option<BwPending>,
    rx: Option<Receiver<Result<Bitwarden, String>>>,
}

impl BwState {
    pub fn new(exe: PathBuf, minutes: u32) -> Self {
        Self { vault: Bitwarden::new(exe, minutes_to(minutes)), prompt: None, pending: None, rx: None }
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
}

fn minutes_to(m: u32) -> Duration {
    Duration::from_secs(u64::from(m) * 60)
}

/// `bw.exe` des réglages, sinon celui du PATH.
pub fn resolve_exe(setting: &str) -> PathBuf {
    let s = setting.trim();
    if !s.is_empty() {
        return PathBuf::from(s);
    }
    hublot_core::launch::which("bw.exe").or_else(|| hublot_core::launch::which("bw")).unwrap_or_else(|| PathBuf::from("bw.exe"))
}

impl HublotApp {
    /// Demande le mot de passe maître Bitwarden, puis reprend l'action en attente.
    pub fn ask_bitwarden(&mut self, then: BwPending) {
        if self.demo {
            self.toasts.info("Bitwarden : coffre fictif en mode démo");
            return;
        }
        self.bw.pending = Some(then);
        self.bw.prompt = Some(BwPrompt::default());
    }

    fn start_unlock(&mut self, master: Zeroizing<String>) {
        let exe = resolve_exe(&self.db.settings.bitwarden_exe);
        let minutes = self.db.settings.bitwarden_lock_minutes;
        let (tx, rx) = channel();
        let repaint = self.ctx.clone();
        std::thread::spawn(move || {
            let mut bw = Bitwarden::new(exe, minutes_to(minutes));
            let r = match bw.unlock(&master) {
                Ok(_) => Ok(bw),
                Err(e) => {
                    // Sans compte connecté, le déverrouillage ne peut pas marcher : le dire clairement.
                    let hint = match bw.status() {
                        Ok(Status::Unauthenticated) => {
                            " — aucun compte connecté : lance « bw login » une fois dans un terminal".to_string()
                        }
                        _ => String::new(),
                    };
                    Err(format!("{e:#}{hint}"))
                }
            };
            drop(master);
            let _ = tx.send(r);
            repaint.request_repaint();
        });
        self.bw.rx = Some(rx);
    }

    /// Chaque image : résultat du déverrouillage, fenêtre.
    pub fn poll_bitwarden(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.bw.rx {
            if let Ok(r) = rx.try_recv() {
                self.bw.rx = None;
                match r {
                    Ok(vault) => {
                        let n = vault.items().len();
                        self.bw.vault = vault;
                        self.bw.prompt = None;
                        self.toasts.ok(format!("Bitwarden déverrouillé : {n} identifiant(s)"));
                        if let Some(BwPending::Connect(id)) = self.bw.pending.take() {
                            self.connect(id);
                        }
                    }
                    Err(e) => {
                        if let Some(p) = self.bw.prompt.as_mut() {
                            p.error = Some(e);
                        } else {
                            self.toasts.error(format!("Bitwarden : {e}"));
                        }
                    }
                }
            }
        }
        self.bitwarden_window(ctx);
    }

    /// Verrouillage automatique, fenêtre réduite comprise.
    pub fn auto_lock_bitwarden(&mut self, ctx: &egui::Context) {
        if self.bw.vault.tick() {
            self.toasts.info("Bitwarden verrouillé après inactivité");
        } else if self.bw.vault.is_unlocked() {
            ctx.request_repaint_after(Duration::from_secs(30));
        }
    }

    fn bitwarden_window(&mut self, ctx: &egui::Context) {
        let busy = self.bw.busy();
        let Some(prompt) = self.bw.prompt.as_mut() else { return };
        let p = theme::palette(ctx);
        let mut submit = false;
        let mut close = false;
        egui::Modal::new(egui::Id::unique("bitwarden-unlock")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new("Déverrouiller Bitwarden").heading());
            ui.add_space(theme::SPACE_M);
            ui.label(
                RichText::new("Le mot de passe maître reste en mémoire le temps du déverrouillage ; il n'est jamais enregistré.")
                    .color(p.muted),
            );
            ui.add_space(theme::SPACE_M);
            let r = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut *prompt.password)
                    .password(true)
                    .hint_text("Mot de passe maître")
                    .desired_width(f32::INFINITY),
            );
            if !busy {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            if let Some(e) = &prompt.error {
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(e).color(p.danger));
            }
            ui.add_space(theme::SPACE_M);
            ui.horizontal(|ui| {
                if busy {
                    ui.spinner();
                    ui.label(RichText::new("Déverrouillage…").color(p.muted));
                } else {
                    if theme::primary_button(ui, ic::UNLOCK, "Déverrouiller").clicked() {
                        submit = true;
                    }
                    if ui.button("Annuler").clicked() {
                        close = true;
                    }
                }
            });
            if !busy && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
        if close {
            self.bw.prompt = None;
            self.bw.pending = None;
            self.cancel_launch();
        } else if submit && !prompt.password.is_empty() {
            let master = std::mem::take(&mut prompt.password);
            prompt.error = None;
            self.start_unlock(master);
        }
    }

    /// Section « Bitwarden » des réglages.
    pub fn bitwarden_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        ui.label(RichText::new("Bitwarden").strong());
        ui.label(
            RichText::new(
                "Identifiants fournis par la CLI officielle bw : remplissage des pages web et identifiants des fiches liées. \
                 Rien n'est écrit sur le disque ; un compte doit être connecté une fois avec « bw login ».",
            )
            .small()
            .color(p.muted),
        );
        ui.add_space(theme::SPACE_M);
        let s = &mut self.db.settings;
        ui.horizontal(|ui| {
            ui.label("CLI bw");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut s.bitwarden_exe).desired_width(360.0).hint_text("bw.exe (cherché dans le PATH)"))
                .changed();
            if ui.button("Parcourir…").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("Programme", &["exe"]).pick_file() {
                    s.bitwarden_exe = path.display().to_string();
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Verrouiller après");
            changed |= ui.add(egui::DragValue::new(&mut s.bitwarden_lock_minutes).range(0..=480).suffix(" min")).changed();
            ui.label(RichText::new("sans utilisation (0 = jamais)").color(p.muted));
        });
        if changed {
            self.bw.vault.lock_after = minutes_to(self.db.settings.bitwarden_lock_minutes);
            if !self.bw.vault.is_unlocked() {
                self.bw = BwState::new(resolve_exe(&self.db.settings.bitwarden_exe), self.db.settings.bitwarden_lock_minutes);
            }
        }
        ui.add_space(theme::SPACE_M);
        ui.horizontal(|ui| {
            if self.bw.vault.is_unlocked() {
                ui.label(theme::icon(ic::UNLOCK, 13.0).color(p.ok));
                ui.label(format!("Déverrouillé : {} identifiant(s)", self.bw.vault.items().len()));
                if ui.button("Verrouiller").clicked() {
                    self.bw.vault.lock();
                    self.toasts.info("Bitwarden verrouillé");
                }
            } else {
                ui.label(theme::icon(ic::LOCK, 13.0).color(p.muted));
                ui.label(RichText::new("Verrouillé").color(p.muted));
                if ui.add_enabled(!self.bw.busy(), egui::Button::new("Déverrouiller…")).clicked() {
                    self.ask_bitwarden(BwPending::Nothing);
                }
            }
        });
        changed
    }
}

/// Choix de l'élément Bitwarden d'une fiche. Renvoie `true` si le choix a changé.
pub fn item_picker(
    ui: &mut egui::Ui,
    p: &Palette,
    bw: &Bitwarden,
    item: &mut Option<String>,
    query: &mut String,
    unlock: &mut bool,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let current = item
            .as_deref()
            .map(|id| bw.items().iter().find(|i| i.id == id).map(|i| i.name.clone()).unwrap_or_else(|| "élément lié".into()));
        match &current {
            Some(name) => {
                ui.label(theme::icon(ic::KEY, 12.0).color(p.accent));
                ui.label(name);
            }
            None => {
                ui.label(RichText::new("Aucun").color(p.muted));
            }
        }
        if bw.is_unlocked() {
            ui.menu_button("Choisir…", |ui| {
                ui.set_width(320.0);
                ui.add(egui::TextEdit::singleline(query).hint_text("Rechercher").desired_width(f32::INFINITY));
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for it in bw.search(query).into_iter().take(80) {
                        let label = if it.username.is_empty() { it.name.clone() } else { format!("{}  —  {}", it.name, it.username) };
                        if ui.selectable_label(item.as_deref() == Some(it.id.as_str()), label).clicked() {
                            *item = Some(it.id.clone());
                            changed = true;
                            ui.close();
                        }
                    }
                });
            });
        } else if ui.button("Déverrouiller Bitwarden…").clicked() {
            *unlock = true;
        }
        if item.is_some() && ui.small_button("Retirer").clicked() {
            *item = None;
            changed = true;
        }
    });
    changed
}
