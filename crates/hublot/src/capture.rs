//! Options de ligne de commande pour la démo et les captures du README :
//! `hublot.exe --demo --theme dark --screenshot docs/assets/dark.png`.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui;
use hublot_core::ThemeChoice;

#[derive(Default)]
pub struct Args {
    /// Données fictives en mémoire, jamais enregistrées.
    pub demo: bool,
    pub theme: Option<ThemeChoice>,
    pub screenshot: Option<PathBuf>,
}

impl Args {
    pub fn parse() -> Self {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--demo" => a.demo = true,
                "--theme" => {
                    a.theme = match it.next().as_deref() {
                        Some("light") => Some(ThemeChoice::Light),
                        Some("dark") => Some(ThemeChoice::Dark),
                        _ => None,
                    }
                }
                "--screenshot" => a.screenshot = it.next().map(PathBuf::from),
                _ => {}
            }
        }
        a
    }
}

/// Prend une capture de la fenêtre après quelques images, puis ferme l'app.
pub struct Capture {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl Capture {
    pub fn new(path: PathBuf) -> Self {
        Self { path, frames: 0, requested: false, done: Arc::new(AtomicBool::new(false)) }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        if self.done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.frames >= 12 && !self.requested {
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
