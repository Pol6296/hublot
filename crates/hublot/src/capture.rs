//! Options de ligne de commande pour la démo et les captures du README :
//! `hublot.exe --demo --theme dark --screenshot docs/assets/dark.png`.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::ThemeChoice;

#[derive(Default)]
pub struct Args {
    /// Données fictives en mémoire, jamais enregistrées.
    pub demo: bool,
    pub theme: Option<ThemeChoice>,
    pub screenshot: Option<PathBuf>,
    /// Ouvre la palette avec cette recherche (captures du README).
    pub palette: Option<String>,
    /// Ouvre directement l'aperçu d'import de ce fichier (captures du README).
    pub import: Option<PathBuf>,
    /// Ouvre les réglages et lance un benchmark court ; capture une fois fini.
    pub bench: bool,
    /// Ouvre l'onglet Multi-ping au démarrage.
    pub multiping: bool,
    /// Ouvre l'onglet Scanner réseau au démarrage.
    pub scanner: bool,
    pub tools: bool,
    /// Ouvre l'éditeur de cette fiche (démo) avec un mot de passe fictif saisi.
    pub edit: Option<String>,
    /// Avec `--edit` : sous-onglet Interface ; seul : icône et couleur d'un dossier.
    pub look: bool,
    /// Ouvre les réglages au démarrage.
    pub settings: bool,
    /// Catégorie des réglages à montrer (`--page Sauvegardes`).
    pub page: Option<crate::settings_ui::SettingsPage>,
    /// Ouvre la session de cette fiche au démarrage (essais sur une copie de base) ;
    /// la capture attend la fin de la connexion RDP.
    pub connect: Option<String>,
    /// Taille de fenêtre en points (`--size 760x440`), pour l'audit de l'interface.
    pub size: Option<[f32; 2]>,
    /// Mise à l'échelle simulée (`--scale 1.5` ≈ Windows à 150 %).
    pub scale: Option<f32>,
    /// Démo : ouvre une boîte de dialogue (`coffre`, `bitwarden`, `supprimer`, `renommer`, `groupe`, `serveur`)
    /// ou une page du premier démarrage (`accueil`, `migration`).
    pub dialog: Option<String>,
    /// Ouvre l'onglet Supervision (`problemes`, `dashboards` ou `tv`).
    pub supervision: Option<crate::supervision::view::Section>,
    /// Ouvre le coffre existant avec la ligne lue sur l'entrée standard, jamais en argument.
    pub unlock_stdin: bool,
    /// Avec `--screenshot` : capture de la TV à cette taille (`--tv 1920x1080`), sans la fenêtre principale.
    pub tv: Option<[i32; 2]>,
    /// Page de la playlist à capturer, à partir de 0.
    pub tv_page: usize,
}

impl Args {
    pub fn parse() -> Self {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--demo" => a.demo = true,
                "--bench" => a.bench = true,
                "--theme" => a.theme = it.next().as_deref().and_then(ThemeChoice::from_key),
                "--screenshot" => a.screenshot = it.next().map(PathBuf::from),
                "--import" => a.import = it.next().map(PathBuf::from),
                "--multiping" => a.multiping = true,
                "--scanner" => a.scanner = true,
                "--tools" => a.tools = true,
                "--edit" => a.edit = it.next(),
                "--look" => a.look = true,
                "--settings" => a.settings = true,
                "--page" => a.page = it.next().as_deref().and_then(crate::settings_ui::SettingsPage::from_label),
                "--connect" => a.connect = it.next(),
                "--dialog" => a.dialog = it.next(),
                "--size" => {
                    a.size = it.next().and_then(|s| {
                        let (w, h) = s.split_once('x')?;
                        Some([w.parse().ok()?, h.parse().ok()?])
                    })
                }
                "--supervision" => a.supervision = it.next().as_deref().and_then(crate::supervision::view::Section::from_arg),
                "--unlock-stdin" => a.unlock_stdin = true,
                "--tv" => {
                    a.tv = it.next().and_then(|s| {
                        let (w, h) = s.split_once('x')?;
                        Some([w.parse().ok()?, h.parse().ok()?]).filter(|s: &[i32; 2]| s.iter().all(|v| (1..=16_384).contains(v)))
                    })
                }
                "--tv-page" => a.tv_page = it.next().and_then(|s| s.parse().ok()).unwrap_or(0),
                "--scale" => a.scale = it.next().and_then(|s| s.parse().ok()).filter(|f: &f32| (0.5..=3.0).contains(f)),
                "--palette" => a.palette = Some(it.next().unwrap_or_default()),
                _ => {}
            }
        }
        a
    }
}

/// Première ligne de l'entrée standard, lue sans passer par le tampon de `std`, qui garderait le secret.
pub fn secret_line() -> Option<zeroize::Zeroizing<String>> {
    use std::io::Read;
    use std::os::windows::io::{AsHandle, OwnedHandle};
    let handle: OwnedHandle = std::io::stdin().as_handle().try_clone_to_owned().ok()?;
    let mut input = std::fs::File::from(handle);
    // Capacité fixe : aucune copie laissée par un agrandissement.
    let mut line = zeroize::Zeroizing::new(Vec::with_capacity(1024));
    let mut byte = [0u8; 1];
    while line.len() < line.capacity() && input.read(&mut byte).is_ok_and(|n| n == 1) && byte[0] != b'\n' {
        line.push(byte[0]);
    }
    zeroize::Zeroize::zeroize(&mut byte);
    let text = std::str::from_utf8(&line).ok()?.trim_end_matches('\r');
    Some(zeroize::Zeroizing::new(text.to_string()))
}

/// Prend une capture de la fenêtre 2,5 s après le démarrage (barre système mesurée)
/// et au moins 1 s après que l'app est prête (benchmark fini), puis ferme l'app.
pub struct Capture {
    path: PathBuf,
    started: Instant,
    requested: bool,
    ready_since: Option<Instant>,
    done: Arc<AtomicBool>,
}

impl Capture {
    pub fn new(path: PathBuf) -> Self {
        Self { path, started: Instant::now(), requested: false, ready_since: None, done: Arc::new(AtomicBool::new(false)) }
    }

    pub fn tick(&mut self, ctx: &egui::Context, ready: bool) {
        ctx.request_repaint_after(Duration::from_millis(100));
        let ready_since = if ready { *self.ready_since.get_or_insert_with(Instant::now) } else { Instant::now() };
        if self.done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.started.elapsed() >= Duration::from_millis(2500)
            && ready
            && ready_since.elapsed() >= Duration::from_secs(1)
            && !self.requested
        {
            self.requested = true;
            let path = self.path.clone();
            let done = self.done.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.resolution();
                let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Err(e) = image::save_buffer(&path, &bytes, w as u32, h as u32, image::ExtendedColorType::Rgba8) {
                    eprintln!("capture : {e}");
                }
                done.store(true, Ordering::SeqCst);
            });
        }
    }
}
