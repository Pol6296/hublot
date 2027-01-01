//! Mise à jour intégrée : cherchée au démarrage et à la demande, installée après
//! accord, active au redémarrage suivant.
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use eframe::egui::{self, RichText, Sense};
use hublot_core::applog;
use hublot_core::hyper::Error;
use hublot_core::update::{self, Release};

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic, Palette};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const TIMEOUT_MS: i32 = 20_000;
/// La réponse de GitHub fait quelques Ko.
const MAX_ANSWER: usize = 4 << 20;

/// Exe à lancer une fois Hublot fermé et ses fichiers enregistrés.
static RESTART: OnceLock<PathBuf> = OnceLock::new();

/// Appelé en toute fin de programme.
pub fn restart_if_asked() {
    if let Some(exe) = RESTART.get() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

enum Work {
    /// Octets reçus.
    Progress(u64),
    Done(Result<()>),
}

struct Download {
    rx: Receiver<Work>,
    received: u64,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct UpdateState {
    /// Vérification du démarrage lancée.
    started: bool,
    check: Option<Receiver<Result<Option<Release>>>>,
    /// Demandée à la main : le résultat est toujours annoncé.
    asked: bool,
    pub found: Option<Release>,
    download: Option<Download>,
    error: Option<String>,
    /// La nouvelle version est en place, elle attend un redémarrage.
    installed: bool,
    pub open: bool,
}

fn describe(e: Error) -> String {
    match e {
        Error::Timeout => tr!("GitHub ne répond pas").into(),
        Error::Unreachable(m) => tr!("GitHub est injoignable ({m})", m = m),
        e => tr!("GitHub est injoignable ({e})", e = e),
    }
}

fn ok_status(status: u32) -> Result<()> {
    match status {
        200 => Ok(()),
        403 | 429 => bail!(tr!("GitHub limite le nombre de demandes, réessaie dans une heure")),
        404 => bail!(tr!("GitHub ne trouve pas de version publiée")),
        s => bail!(tr!("GitHub a répondu {s}", s = s)),
    }
}

/// Dernière version stable. Rien du carnet ni du PC n'est envoyé.
fn fetch(url: &str) -> Result<Option<Release>> {
    let mut body = Vec::new();
    let status = crate::http::read_public(url, TIMEOUT_MS, |c| {
        body.extend_from_slice(c);
        body.len() <= MAX_ANSWER
    });
    ok_status(status.map_err(|e| anyhow::anyhow!(describe(e)))?)?;
    update::check(&String::from_utf8_lossy(&body), CURRENT)
}

/// Télécharge à côté de l'exe, contrôle, puis remplace. Rien n'est lancé ici.
fn download(url: &str, exe: &Path, r: &Release, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<()> {
    let new = update::new_path(exe);
    let _ = std::fs::remove_file(&new);
    let mut file = File::create(&new).context(tr!("Hublot n'a pas le droit d'écrire dans son dossier"))?;
    let (mut received, mut disk) = (0u64, Ok(()));
    let status = crate::http::read_public(url, TIMEOUT_MS, |c| {
        received += c.len() as u64;
        // Plus long qu'annoncé : inutile de continuer, le contrôle le refusera.
        if cancel.load(Ordering::Relaxed) || received > r.size {
            return false;
        }
        disk = file.write_all(c);
        progress(received);
        disk.is_ok()
    });
    let result = (|| {
        ok_status(status.map_err(|e| anyhow::anyhow!(tr!("téléchargement interrompu, {}", describe(e))))?)?;
        disk.context(tr!("écriture du téléchargement"))?;
        ensure!(!cancel.load(Ordering::Relaxed), tr!("téléchargement annulé"));
        file.sync_all().context(tr!("écriture du téléchargement"))
    })();
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    update::install(exe, r)
}

pub fn megabytes(n: u64) -> String {
    hublot_core::lang::decimal(format!("{:.1} {}", n as f64 / 1e6, tr!("Mo")))
}

/// L'ancien exe s'efface quand il a fini de se fermer.
fn clean_later() {
    std::thread::spawn(|| {
        let Ok(exe) = std::env::current_exe() else { return };
        for _ in 0..20 {
            if update::clean(&exe) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

impl HublotApp {
    /// Au démarrage, puis suivi des tâches de fond.
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        if !std::mem::replace(&mut self.updates.started, true) && !self.demo && !cfg!(test) {
            clean_later();
            self.check_updates(ctx, false);
        }
        match self.updates.check.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => {
                self.updates.check = None;
                self.update_result(result);
            }
            Some(Err(TryRecvError::Disconnected)) => self.updates.check = None,
            _ => {}
        }
        let mut done = None;
        if let Some(d) = &mut self.updates.download {
            loop {
                match d.rx.try_recv() {
                    Ok(Work::Progress(n)) => d.received = n,
                    Ok(Work::Done(r)) => done = Some(r),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        done.get_or_insert_with(|| Err(anyhow::anyhow!(tr!("téléchargement interrompu"))));
                        break;
                    }
                }
            }
        }
        if let Some(result) = done {
            self.download_done(result);
        }
    }

    pub fn check_updates(&mut self, ctx: &egui::Context, asked: bool) {
        self.updates.asked |= asked;
        if self.updates.check.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.updates.check = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&format!("https://api.github.com/repos/{}/releases/latest", update::REPO)));
            ctx.request_repaint();
        });
    }

    fn update_result(&mut self, result: Result<Option<Release>>) {
        let asked = std::mem::take(&mut self.updates.asked);
        match result {
            Ok(Some(r)) => {
                if !asked {
                    self.toasts.info(tr!("Hublot {} est disponible", r.version));
                }
                self.updates.found = Some(r);
                self.updates.error = None;
                self.updates.open |= asked;
            }
            Ok(None) => {
                self.updates.found = None;
                if asked {
                    self.toasts.ok(tr!("Hublot est à jour (version {CURRENT})", CURRENT = CURRENT));
                }
            }
            Err(e) if asked => self.toasts.error(tr!("Vérification des mises à jour impossible : {e}", e = format_args!("{e:#}"))),
            // Sans Internet, le démarrage reste silencieux.
            Err(e) => applog::info(&format!("Vérification des mises à jour impossible : {e:#}")),
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        let Some(r) = self.updates.found.clone().filter(|_| self.updates.download.is_none()) else { return };
        self.updates.error = None;
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => return self.download_done(Err(e.into())),
        };
        applog::info(&format!("Téléchargement de Hublot {}", r.version));
        let (tx, rx): (Sender<Work>, _) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.updates.download = Some(Download { rx, received: 0, cancel: cancel.clone() });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut shown = 0;
            let result = download(&r.url(), &exe, &r, &cancel, |n| {
                // Une image par pour cent.
                if n * 100 / r.size > shown {
                    shown = n * 100 / r.size;
                    let _ = tx.send(Work::Progress(n));
                    ctx.request_repaint();
                }
            });
            let _ = tx.send(Work::Done(result));
            ctx.request_repaint();
        });
    }

    fn download_done(&mut self, result: Result<()>) {
        let cancelled = self.updates.download.take().is_some_and(|d| d.cancel.load(Ordering::Relaxed));
        let version = self.updates.found.as_ref().map(|r| r.version.clone()).unwrap_or_default();
        match result {
            // Même annulée trop tard : le fichier est déjà remplacé.
            Ok(()) => {
                self.updates.installed = true;
                self.toasts.ok(tr!("Hublot {version} est installé : redémarre-le pour l'utiliser", version = version));
            }
            Err(_) if cancelled => self.toasts.info(tr!("Mise à jour annulée")),
            Err(e) => {
                let e = format!("{e:#}");
                applog::error(&format!("Mise à jour vers {version} impossible : {e}"));
                if !self.updates.open {
                    self.toasts.error(tr!("Mise à jour impossible : {e}", e = e));
                }
                self.updates.error = Some(e);
            }
        }
    }

    /// À droite du numéro de version, dans la barre du bas. `wide` : place pour le texte.
    pub fn update_badge(&mut self, ui: &mut egui::Ui, p: &Palette, width: f32) {
        let u = &self.updates;
        let narrow = width < 980.0;
        let (text, color) = match (&u.found, &u.download) {
            (Some(_), _) if u.installed && narrow => (tr!("Redémarrer").into(), p.accent),
            (Some(r), _) if u.installed => (tr!("Redémarrer pour passer à la {}", r.version), p.accent),
            (Some(r), Some(d)) => (tr!("Téléchargement {} %", d.received * 100 / r.size), p.accent),
            (Some(r), None) if narrow => (tr!("Installer la {}", r.version), p.accent),
            (Some(r), None) => (tr!("Installer la version {}", r.version), p.accent),
            _ if u.check.is_some() => (tr!("Vérification…").into(), p.muted),
            _ if width >= 1300.0 => (tr!("Vérifier les mises à jour").into(), p.muted),
            _ => (String::new(), p.muted),
        };
        let known = u.found.is_some();
        ui.spacing_mut().item_spacing.x = theme::SPACE_S;
        let mut r = ui.add(egui::Label::new(theme::icon(ic::REFRESH, 11.0).color(color)).sense(Sense::click()));
        if !text.is_empty() {
            r |= ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).sense(Sense::click()));
        }
        ui.spacing_mut().item_spacing.x = theme::SPACE_M;
        let hint = if known { tr!("Voir la nouvelle version") } else { tr!("Vérifier les mises à jour") };
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint).clicked() {
            self.ask_update(ui.ctx());
        }
    }

    /// Montre la version trouvée, ou la cherche.
    pub fn ask_update(&mut self, ctx: &egui::Context) {
        if self.updates.found.is_some() {
            self.updates.open = true;
        } else if self.demo {
            self.toasts.info(tr!("Pas de vérification en mode démo"));
        } else {
            self.check_updates(ctx, true);
        }
    }

    pub fn update_modal(&mut self, ctx: &egui::Context) {
        let Some(r) = self.updates.found.clone().filter(|_| self.updates.open) else { return };
        let p = theme::palette(ctx);
        let u = &self.updates;
        let running = self.tabs.iter().filter(|t| matches!(t, Tab::Session(s) if !s.ended())).count();
        let unsaved = self.tabs.iter().filter(|t| matches!(t, Tab::Editor(e) if e.unsaved())).count();
        let (mut start, mut cancel, mut restart, mut close) = (false, false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("update")).show(ctx, |ui| {
            ui.set_width(460.0);
            let title = if u.installed { tr!("Hublot {} est installé", r.version) } else { tr!("Hublot {} est disponible", r.version) };
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_S);
            if u.installed {
                ui.label(RichText::new(tr!("La version {CURRENT} tourne encore. Redémarre Hublot pour utiliser la nouvelle.", CURRENT = CURRENT)).color(p.muted));
                for (n, text) in [
                    (running, trn!("{running} session(s) ouverte(s) (sera|seront) fermée(s).", running = running)),
                    (unsaved, trn!("{unsaved} fiche(s) en cours de modification (sera|seront) perdue(s).", unsaved = unsaved)),
                ] {
                    if n > 0 {
                        ui.add_space(theme::SPACE_M);
                        ui.label(RichText::new(text).color(p.warn));
                    }
                }
            } else {
                let line = tr!("Version actuelle : {CURRENT}. Téléchargement : {}.", megabytes(r.size), CURRENT = CURRENT);
                ui.label(RichText::new(line).color(p.muted));
            }
            if !u.installed && !r.notes.is_empty() {
                ui.add_space(theme::SPACE_ML);
                let height = (ctx.content_rect().height() - 300.0).clamp(80.0, 320.0);
                egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(&r.notes);
                });
            }
            ui.add_space(theme::SPACE_ML);
            if let Some(d) = &u.download {
                let part = d.received as f32 / r.size as f32;
                let text = tr!("{} sur {}", megabytes(d.received), megabytes(r.size));
                ui.visuals_mut().extreme_bg_color = p.border;
                ui.add(egui::ProgressBar::new(part).desired_width(ui.available_width()).text(text));
                ui.add_space(theme::SPACE_ML);
            } else if let Some(e) = &u.error {
                ui.label(RichText::new(tr!("Mise à jour impossible : {e}. La version {CURRENT} reste en place.", e = e, CURRENT = CURRENT)).color(p.danger));
                ui.add_space(theme::SPACE_ML);
            } else if !u.installed {
                let how = tr!("Hublot contrôle le fichier avant de l'installer. Un redémarrage sera nécessaire ; ton carnet et ton coffre ne sont pas touchés.");
                ui.label(RichText::new(how).small().color(p.muted));
                ui.add_space(theme::SPACE_ML);
            }
            ui.horizontal(|ui| {
                if u.installed {
                    restart = theme::primary_button(ui, ic::REFRESH, tr!("Redémarrer maintenant")).clicked();
                    close = ui.button(tr!("Plus tard")).clicked();
                } else if u.download.is_some() {
                    cancel = ui.button(tr!("Annuler")).clicked();
                    close = ui.button(tr!("Continuer en arrière-plan")).clicked();
                } else {
                    let label = if u.error.is_some() { tr!("Réessayer") } else { tr!("Installer") };
                    start = theme::primary_button(ui, ic::DOWN, label).clicked();
                    close = ui.button(tr!("Plus tard")).clicked();
                }
            });
        });
        if cancel {
            if let Some(d) = &self.updates.download {
                d.cancel.store(true, Ordering::Relaxed);
            }
        }
        if start {
            self.start_download(ctx);
        }
        if restart {
            if let Ok(exe) = std::env::current_exe() {
                let _ = RESTART.set(exe);
                self.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if close || cancel || restart || resp.should_close() {
            self.updates.open = false;
        }
    }

    /// Démo : une version fictive. `stage` : proposée, en téléchargement, en échec ou installée.
    pub fn demo_update(&mut self, stage: &str) {
        let notes = tr!("Hublot 9.9 : exemple de nouveautés.\n\nNouveautés\n• Mise à jour intégrée\n• Logos des constructeurs\n\nCorrections\n• Le curseur reste stable");
        self.updates.found = Some(Release { version: "9.9.0".into(), notes: notes.into(), size: 33_596_928, sha256: String::new() });
        self.updates.open = true;
        match stage {
            "maj-cours" => {
                // Émetteur oublié exprès : la barre reste où elle est.
                let (tx, rx) = channel();
                std::mem::forget(tx);
                self.updates.download = Some(Download { rx, received: 14_400_000, cancel: Default::default() });
            }
            "maj-echec" => {
                self.updates.error = Some(tr!("téléchargement interrompu, GitHub est injoignable (connexion interrompue)").into())
            }
            "maj-installee" => self.updates.installed = true,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Serveur HTTP d'une seule réponse.
    fn serve(status: &'static str, body: &'static [u8], announced: usize) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/hublot.exe", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0u8; 4096]);
            let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {announced}\r\nConnection: close\r\n\r\n").as_bytes());
            let _ = s.write_all(body);
        });
        url
    }

    fn release() -> Release {
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into();
        Release { version: "99.0.0".into(), notes: String::new(), size: 3, sha256 }
    }

    fn exe() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("hublot.exe");
        std::fs::write(&exe, "ancien").unwrap();
        (d, exe)
    }

    fn app() -> HublotApp {
        let args = crate::capture::Args { demo: true, ..Default::default() };
        HublotApp::load(&egui::Context::default(), args)
    }

    #[test]
    fn telecharge_controle_et_remplace() {
        let (_d, exe) = exe();
        let mut seen = 0;
        download(&serve("200 OK", b"abc", 3), &exe, &release(), &AtomicBool::new(false), |n| seen = n).unwrap();
        assert_eq!((seen, std::fs::read(&exe).unwrap().as_slice()), (3, &b"abc"[..]));
    }

    #[test]
    fn tout_echec_laisse_l_exe_en_place_et_aucun_reste() {
        let cases: [(&str, &[u8], usize, bool, &str); 7] = [
            ("200 OK", b"abd", 3, false, "empreinte"),
            ("200 OK", b"abcdef", 6, false, "incomplet"),
            ("200 OK", b"ab", 2, false, "incomplet"),
            ("200 OK", b"ab", 3, false, ""),
            ("200 OK", b"abc", 3, true, "annulé"),
            ("404 Not Found", b"abc", 3, false, "ne trouve pas"),
            ("503 Service Unavailable", b"abc", 3, false, "répondu 503"),
        ];
        for (status, body, announced, cancel, why) in cases {
            let (d, exe) = exe();
            let e = download(&serve(status, body, announced), &exe, &release(), &AtomicBool::new(cancel), |_| {}).unwrap_err();
            assert!(format!("{e:#}").contains(why), "{status} : {e:#}");
            assert_eq!(std::fs::read(&exe).unwrap(), b"ancien");
            assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "{status}");
        }
        let (_d, exe) = exe();
        let e = download("http://127.0.0.1:1/x", &exe, &release(), &AtomicBool::new(false), |_| {}).unwrap_err();
        assert!(format!("{e:#}").contains("injoignable"), "{e:#}");
    }

    #[test]
    fn lecture_de_la_derniere_version() {
        let page = br#"{"tag_name":"v0.0.1","assets":[]}"#;
        assert_eq!(fetch(&serve("200 OK", page, page.len())).unwrap(), None);
        let e = fetch(&serve("403 rate limit exceeded", b"{}", 2)).unwrap_err();
        assert!(e.to_string().contains("dans une heure"));
        assert!(fetch(&serve("200 OK", b"<html>", 6)).is_err());
    }

    #[test]
    fn le_demarrage_se_tait_sans_internet_la_demande_repond_toujours() {
        let mut app = app();
        app.update_result(Err(anyhow::anyhow!("GitHub est injoignable")));
        assert_eq!(app.toasts.last(), None);
        app.updates.asked = true;
        app.update_result(Err(anyhow::anyhow!("GitHub est injoignable")));
        assert!(app.toasts.last().unwrap().contains("GitHub est injoignable"));
        app.updates.asked = true;
        app.update_result(Ok(None));
        assert!(app.toasts.last().unwrap().contains(CURRENT) && !app.updates.open);
        // Trouvée au démarrage : annoncée, sans ouvrir de fenêtre.
        app.update_result(Ok(Some(release())));
        assert!(app.toasts.last().unwrap().contains("99.0.0 est disponible") && !app.updates.open);
        app.updates.asked = true;
        app.update_result(Ok(Some(release())));
        assert!(app.updates.open);
    }

    #[test]
    fn echec_puis_reussite_du_telechargement() {
        let mut app = app();
        app.updates.found = Some(release());
        app.download_done(Err(anyhow::anyhow!("coupé")));
        assert!(app.updates.error.is_some() && !app.updates.installed);
        app.download_done(Ok(()));
        assert!(app.updates.installed && app.toasts.last().unwrap().contains("redémarre"));
    }

    /// Vraie requête : lancée à la main, la suite normale reste hors ligne.
    #[test]
    #[ignore = "contacte GitHub"]
    fn vraie_lecture_sur_github() {
        println!("{:?}", fetch("https://api.github.com/repos/Pol6296/hublot/releases/latest").unwrap());
    }
}
