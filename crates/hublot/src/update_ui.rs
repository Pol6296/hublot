//! Avis de nouvelle version : lue sur la page publique des versions, au
//! démarrage puis une fois par jour. Rien n'est téléchargé sans clic.
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use eframe::egui::{self, RichText, Sense};
use hublot_core::update::{self, Release};
use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// Page ouverte par « Télécharger » : fixe, jamais tirée de la réponse reçue.
const PAGE: &str = "https://github.com/Pol6296/hublot-releases/releases/latest";
const EVERY: Duration = Duration::from_secs(24 * 3600);
/// Taille maximale lue : une réponse normale fait quelques Ko.
const MAX_BYTES: usize = 1 << 20;

#[derive(Default)]
pub struct UpdateState {
    rx: Option<Receiver<Result<Release>>>,
    last: Option<Instant>,
    /// Demandée depuis les Réglages : le résultat est toujours annoncé.
    asked: bool,
    pub found: Option<Release>,
    pub open: bool,
}

/// Poignée WinHTTP refermée quoi qu'il arrive.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self> {
        if h.is_null() {
            return Err(windows::core::Error::from_thread().into());
        }
        Ok(Self(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY : poignée valide, créée par `new` et fermée une seule fois.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Dernière version publiée. Aucune donnée du carnet ni du PC n'est envoyée.
fn fetch() -> Result<Release> {
    let mut body = Vec::new();
    // SAFETY : les poignées vivent jusqu'à la fin du bloc et les tampons pendant chaque appel.
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("Hublot"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000)?;
        let server = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            w!("/repos/Pol6296/hublot-releases/releases/latest"),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).context("GitHub est injoignable")?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).context("GitHub ne répond pas")?;
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            bail!("GitHub a répondu {status}");
        }
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read)?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BYTES {
                bail!("réponse de GitHub trop longue");
            }
        }
    }
    update::parse(&String::from_utf8_lossy(&body))
}

impl HublotApp {
    /// Au démarrage puis chaque jour, si l'option est cochée.
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        match self.updates.rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => {
                self.updates.rx = None;
                self.update_result(result);
            }
            Some(Err(TryRecvError::Disconnected)) => self.updates.rx = None,
            _ => {}
        }
        if self.demo || cfg!(test) || !self.db.settings.check_updates {
            return;
        }
        let left = self.updates.last.map_or(Duration::ZERO, |t| EVERY.saturating_sub(t.elapsed()));
        if left.is_zero() {
            self.check_updates(ctx, false);
        } else {
            ctx.request_repaint_after(left);
        }
    }

    fn check_updates(&mut self, ctx: &egui::Context, asked: bool) {
        self.updates.last = Some(Instant::now());
        self.updates.asked = asked;
        if self.updates.rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.updates.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }

    fn update_result(&mut self, result: Result<Release>) {
        let asked = std::mem::take(&mut self.updates.asked);
        match result {
            Ok(r) if update::is_newer(&r.version, CURRENT) => {
                if self.updates.found.as_ref() != Some(&r) {
                    self.toasts.info(format!("Hublot {} est disponible", r.version));
                }
                self.updates.found = Some(r);
                self.updates.open |= asked;
            }
            Ok(_) if asked => self.toasts.ok(format!("Hublot {CURRENT} est à jour")),
            // Sans Internet, la vérification du jour se tait.
            Err(e) if asked => self.toasts.error(format!("Vérification impossible : {e:#}")),
            _ => {}
        }
    }

    /// Avis à côté du numéro de version, dans la barre du bas.
    pub fn update_badge(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(r) = &self.updates.found else { return };
        let text = RichText::new(format!("Hublot {} est disponible", r.version)).size(12.0).color(p.accent);
        let label = ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_text("Voir les nouveautés");
        if label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.updates.open = true;
        }
    }

    /// Réglages › Système. Renvoie `true` si l'option a changé.
    pub fn update_settings_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let label = "Me prévenir quand une nouvelle version est disponible";
        let changed = ui.checkbox(&mut self.db.settings.check_updates, label).changed();
        ui.add_space(theme::SPACE_M);
        let busy = self.updates.rx.is_some();
        let button = ui.add_enabled_ui(!busy, |ui| theme::icon_button(ui, ic::REFRESH, "Vérifier maintenant"));
        if button.inner.clicked() {
            let ctx = ui.ctx().clone();
            self.check_updates(&ctx, true);
        }
        changed
    }

    pub fn update_modal(&mut self, ctx: &egui::Context) {
        let Some(r) = self.updates.found.as_ref().filter(|_| self.updates.open) else { return };
        let p = theme::palette(ctx);
        let (mut download, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("update")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(format!("Hublot {} est disponible", r.version)).heading());
            ui.add_space(theme::SPACE_S);
            let help = format!("Tu utilises la version {CURRENT}. Télécharge le nouvel exe, ferme Hublot, puis remplace l'ancien.");
            ui.label(RichText::new(help).color(p.muted));
            if !r.notes.is_empty() {
                ui.add_space(theme::SPACE_ML);
                let height = (ctx.content_rect().height() - 260.0).clamp(80.0, 320.0);
                egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(&r.notes);
                });
            }
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                download = theme::primary_button(ui, ic::DOWN, "Télécharger").clicked();
                close = ui.button("Plus tard").clicked();
            });
        });
        if download {
            if let Err(e) = hublot_core::launch::open_url(PAGE, hublot_core::Browser::System) {
                self.toasts.error(format!("{e:#}"));
            }
        }
        if download || close || resp.should_close() {
            self.updates.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vraie requête : lancée à la main, la suite normale reste hors ligne.
    #[test]
    #[ignore]
    fn vraie_lecture_sur_github() {
        println!("{:?}", fetch());
    }
}
