//! Onglet web intégré : WebView2 (Chromium Edge, déjà présent sous Windows 11)
//! par wry, dans une fenêtre enfant placée sous la barre d'adresse de l'onglet.
//! Le profil (cookies, cache) est dans `webview/` à côté de l'exe.
//!
//! Chaîne GNU : le chargeur `WebView2Loader.dll` est intégré à l'exe et importé
//! en différé (voir `build.rs`) ; il est écrit dans `webview/` puis chargé
//! juste avant le premier onglet web.
use std::num::NonZeroIsize;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, RichText};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::theme::{self, ic};

/// Options passées par wry à WebView2 ; à répéter dès qu'on en ajoute une.
pub const DEFAULT_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

/// Ce que l'onglet demande à l'application.
pub enum WebAction {
    /// Page chargée : remplissage automatique possible si l'origine correspond.
    Loaded(String),
    /// Bouton « Remplir ».
    Fill,
    /// Ouvrir la page courante dans le navigateur de Windows.
    OpenExternal(String),
}

enum Event {
    /// Clé publique du certificat à accepter ; vide : Windows le reconnaît.
    Key(Option<String>),
    Loaded(String),
    Title(String),
    Open(String),
}

/// Options de WebView2 : `key` est la clé publique d'un certificat à accepter,
/// et d'aucun autre certificat invalide ; `proxy`, le port local d'un tunnel SSH.
/// Tout le trafic du profil y passe, adresses de bouclage comprises : jamais de connexion directe.
pub fn browser_args(key: Option<String>, proxy: Option<u16>) -> String {
    let mut args = DEFAULT_ARGS.to_string();
    if let Some(k) = key {
        args += &format!(" --ignore-certificate-errors-spki-list={k}");
    }
    if let Some(port) = proxy {
        args += &format!(" --proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback>");
    }
    args
}

/// Fenêtre principale vue par wry.
struct Parent(isize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        // SAFETY : la fenêtre principale vit plus longtemps que les onglets.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd))) })
    }
}

pub struct WebHost {
    start: String,
    view: Option<WebView>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    pub url: String,
    pub title: String,
    address: String,
    failed: Option<String>,
    pub shown_frame: u64,
    /// Le coffre ou l'élément Bitwarden lié peut remplir cette page (bouton actif).
    pub can_fill: bool,
    loaded: bool,
    /// Cookie de session posé avant le premier chargement.
    pub cookie: Option<(&'static str, zeroize::Zeroizing<String>)>,
    /// Options de WebView2 (le profil doit alors être à part).
    pub args: Option<String>,
    /// Console : ni barre d'adresse, ni adresse montrée (elle contient un billet).
    pub bare: bool,
    /// Certificat accepté d'office : profil à part, car l'option vaut pour tout un profil.
    own_context: Option<WebContext>,
    /// Certificat pas encore lu.
    waiting: bool,
    /// Lecture du certificat lancée.
    asked: bool,
    /// Port local du tunnel SSH.
    proxy: Option<u16>,
}

impl WebHost {
    pub fn new(url: String) -> Self {
        let (tx, rx) = channel();
        Self {
            address: url.clone(),
            url: url.clone(),
            start: url,
            view: None,
            tx,
            rx,
            title: String::new(),
            failed: None,
            shown_frame: 0,
            can_fill: false,
            loaded: false,
            cookie: None,
            args: None,
            bare: false,
            own_context: None,
            waiting: false,
            asked: false,
            proxy: None,
        }
    }

    /// Accepte sans avertissement le certificat que le site présente maintenant.
    pub fn accept_cert(mut self, profile: PathBuf) -> Self {
        if self.start.starts_with("https://") {
            self.waiting = true;
            self.own_context.get_or_insert_with(|| WebContext::new(Some(profile)));
        }
        self
    }

    /// Passe par un tunnel SSH, dans un profil à part.
    pub fn through(mut self, port: u16, profile: PathBuf) -> Self {
        self.proxy = Some(port);
        self.args = Some(browser_args(None, self.proxy));
        self.own_context = Some(WebContext::new(Some(profile)));
        self
    }

    /// Lit le certificat à accepter, une seule fois ; par le tunnel s'il y en a un.
    pub fn read_cert(&mut self, ctx: &egui::Context) {
        if !self.waiting || std::mem::replace(&mut self.asked, true) {
            return;
        }
        let url = self.proxy.map_or_else(|| self.start.clone(), |p| format!("https://127.0.0.1:{p}/"));
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Event::Key(crate::http::untrusted_key(&url)));
            ctx.request_repaint();
        });
    }

    /// Recharge la page, après le retour du tunnel.
    pub fn reload(&self) {
        if let Some(v) = &self.view {
            let _ = v.reload();
        }
    }

    /// Premier chargement pas encore terminé (la capture d'écran l'attend).
    pub fn loading(&self) -> bool {
        !self.loaded && self.failed.is_none()
    }

    /// Page créée : elle se charge même onglet masqué.
    pub fn launched(&self) -> bool {
        self.view.is_some() || self.failed.is_some()
    }

    /// Page réellement ouverte.
    pub fn open(&self) -> bool {
        self.view.is_some() && self.failed.is_none()
    }

    pub fn hide(&self) {
        if let Some(v) = &self.view {
            let _ = v.set_visible(false);
        }
    }

    /// Exécute un script dans la page, seulement si elle est toujours sur l'origine vérifiée.
    pub fn run_script_on(&self, url: &str, js: &str) {
        if let Some(v) = &self.view {
            if v.url().is_ok_and(|u| hublot_core::bitwarden::same_origin(&u, url)) {
                let _ = v.evaluate_script(js);
            }
        }
    }

    fn create(&mut self, parent: isize, ctx: &mut WebContext, bounds: Rect, repaint: egui::Context) -> wry::Result<WebView> {
        let tx = self.tx.clone();
        let tx2 = self.tx.clone();
        let tx3 = self.tx.clone();
        let (r1, r2) = (repaint.clone(), repaint.clone());
        // Console : navigation privée, son adresse ne doit pas rester dans l'historique.
        let mut builder = WebViewBuilder::new_with_web_context(ctx).with_incognito(self.bare);
        if let Some(args) = &self.args {
            builder = builder.with_additional_browser_args(args);
        }
        if self.cookie.is_none() {
            builder = builder.with_url(&self.start);
        }
        let view = builder
            .with_bounds(bounds)
            .with_clipboard(true)
            .with_on_page_load_handler(move |ev, url| {
                if matches!(ev, PageLoadEvent::Finished) && url != "about:blank" {
                    let _ = tx.send(Event::Loaded(url));
                    r1.request_repaint();
                }
            })
            .with_document_title_changed_handler(move |t| {
                let _ = tx2.send(Event::Title(t));
                r2.request_repaint();
            })
            // Les liens « nouvelle fenêtre » s'ouvrent dans le même onglet.
            .with_new_window_req_handler(move |url, _| {
                let _ = tx3.send(Event::Open(url));
                repaint.request_repaint();
                NewWindowResponse::Deny
            })
            .build_as_child(&Parent(parent))?;
        if let Some((name, value)) = self.cookie.take() {
            let host = hublot_core::bitwarden::origin(&self.start).map(|(_, h, _)| h).unwrap_or_default();
            let cookie = wry::cookie::Cookie::build((name, value.as_str())).domain(host).path("/").secure(true).build();
            view.set_cookie(&cookie)?;
            view.load_url(&self.start)?;
        }
        Ok(view)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, parent: Option<isize>, blocked: bool, ctx: &mut Option<WebContext>) -> Vec<WebAction> {
        let p = theme::palette(ui.ctx());
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Loaded(u) => {
                    self.loaded = true;
                    if std::env::args().any(|a| a == "--connect") {
                        // Sans les paramètres : ils peuvent contenir un billet de session.
                        eprintln!("web : page chargée {}", u.split('?').next().unwrap_or_default());
                    }
                    self.url = u.clone();
                    self.address = u.clone();
                    out.push(WebAction::Loaded(u));
                }
                Event::Key(k) => {
                    self.args = Some(browser_args(k, self.proxy));
                    self.waiting = false;
                }
                Event::Title(t) => self.title = t,
                Event::Open(u) => {
                    if let Some(v) = &self.view {
                        let _ = v.load_url(&u);
                    }
                }
            }
        }

        if !self.bare {
            self.bar_ui(ui, &p, &mut out);
        }

        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, p.bg);
        self.shown_frame = ui.ctx().cumulative_frame_nr();
        if let Some(msg) = &self.failed {
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(15.0), p.muted);
            return out;
        }
        let ppp = ui.ctx().pixels_per_point();
        let bounds = Rect {
            position: PhysicalPosition::new((rect.left() * ppp).round() as i32, (rect.top() * ppp).round() as i32).into(),
            size: PhysicalSize::new((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32).into(),
        };
        if self.waiting {
            ui.put(rect, egui::Spinner::new());
            return out;
        }
        if self.view.is_none() {
            let mut own = self.own_context.take();
            if let (Some(parent), Some(ctx)) = (parent, own.as_mut().or(ctx.as_mut())) {
                let made = ensure_loader().and_then(|()| self.create(parent, ctx, bounds, ui.ctx().clone()).map_err(|e| e.to_string()));
                match made {
                    Ok(v) => self.view = Some(v),
                    Err(e) => {
                        // WebView2 absent ou en panne (rare sous Windows 11) : page ouverte dans le navigateur de Windows.
                        if self.bare {
                            self.failed = Some(tr!("Navigateur intégré indisponible ({e})", e = e));
                        } else {
                            self.failed =
                                Some(tr!("Navigateur intégré indisponible ({e}) : page ouverte dans le navigateur de Windows", e = e));
                            out.push(WebAction::OpenExternal(self.start.clone()));
                        }
                    }
                }
            }
            self.own_context = own;
        }
        if let Some(v) = &self.view {
            let _ = v.set_bounds(bounds);
            let _ = v.set_visible(!blocked);
        }
        out
    }

    /// Navigation, adresse et remplissage.
    fn bar_ui(&mut self, ui: &mut egui::Ui, p: &theme::Palette, out: &mut Vec<WebAction>) {
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(8, 8)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let nav = |ui: &mut egui::Ui, glyph: &str, tip: &str| theme::ghost_icon(ui, glyph, tip).clicked();
                if nav(ui, ic::BACK, tr!("Précédent")) {
                    self.eval("history.back()");
                }
                if nav(ui, ic::FORWARD, tr!("Suivant")) {
                    self.eval("history.forward()");
                }
                if nav(ui, ic::REFRESH, tr!("Recharger")) {
                    self.eval("location.reload()");
                }
                let right = 220.0;
                let r = ui.add(egui::TextEdit::singleline(&mut self.address).desired_width((ui.available_width() - right).max(120.0)));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let target = normalize(&self.address);
                    match (&self.view, target) {
                        (Some(v), Some(t)) => {
                            let _ = v.load_url(&t);
                        }
                        (_, None) => self.address = self.url.clone(),
                        _ => {}
                    }
                }
                let fill = ui.add_enabled(self.can_fill, egui::Button::new(RichText::new(format!("{}  {}", ic::KEY, tr!("Remplir")))));
                if fill
                    .on_hover_text(tr!("Remplir avec les identifiants de la fiche"))
                    .on_disabled_hover_text(tr!(
                        "Enregistre un mot de passe dans la fiche ou lie un élément Bitwarden ; la page doit être à l'adresse de la fiche"
                    ))
                    .clicked()
                {
                    out.push(WebAction::Fill);
                }
                if theme::ghost_icon(ui, ic::EXTERNAL, tr!("Ouvrir dans le navigateur")).clicked() {
                    out.push(WebAction::OpenExternal(self.url.clone()));
                }
            });
        });
    }

    fn eval(&self, js: &str) {
        if let Some(v) = &self.view {
            let _ = v.evaluate_script(js);
        }
    }
}

#[cfg(target_env = "gnu")]
static LOADER: &[u8] = include_bytes!("../../../assets/webview2/WebView2Loader.dll");

/// Rend le chargeur WebView2 disponible avant le premier appel à wry (une fois).
fn ensure_loader() -> Result<(), String> {
    #[cfg(target_env = "gnu")]
    {
        static DONE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
        DONE.get_or_init(load_loader).clone()
    }
    #[cfg(not(target_env = "gnu"))]
    Ok(())
}

/// Écrit la DLL intégrée dans `webview/` (si absente ou différente), vérifie
/// son contenu octet par octet, puis la charge par son chemin complet : le
/// chargement différé de wry retrouve ce module déjà en mémoire.
#[cfg(target_env = "gnu")]
fn load_loader() -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("webview")))
        .ok_or_else(|| tr!("dossier de l'exe introuvable").to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    let path = dir.join("WebView2Loader.dll");
    if !std::fs::read(&path).is_ok_and(|b| b == LOADER) {
        let tmp = dir.join("WebView2Loader.dll.tmp");
        std::fs::write(&tmp, LOADER).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            tr!("écriture de {} : {e}", path.display(), e = e)
        })?;
        if !std::fs::read(&path).is_ok_and(|b| b == LOADER) {
            return Err(tr!("WebView2Loader.dll modifiée sur le disque : chargement refusé").into());
        }
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY : chemin UTF-16 terminé par zéro ; la DLL vient de l'exe et vient d'être vérifiée.
    unsafe { windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::PCWSTR(wide.as_ptr())) }
        .map(|_| ())
        .map_err(|e| tr!("chargement de WebView2Loader.dll : {e}", e = e))
}

/// Adresse tapée → URL http(s) ; refuse les autres schémas (`file:`, `javascript:`…).
pub fn normalize(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return None;
    }
    match s.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") => Some(s.to_string()),
        Some(_) => None,
        None if s.contains(':') && !s.contains('.') && !s.starts_with('[') && s.split(':').next().is_some_and(|h| h != "localhost") => None,
        None => Some(format!("https://{s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses() {
        assert_eq!(normalize("intra.lan").as_deref(), Some("https://intra.lan"));
        assert_eq!(normalize("http://10.0.0.1:8080/x").as_deref(), Some("http://10.0.0.1:8080/x"));
        assert_eq!(normalize("localhost:3000").as_deref(), Some("https://localhost:3000"));
        assert_eq!(normalize("javascript:alert(1)"), None);
        assert_eq!(normalize("file:///C:/Windows"), None);
        assert_eq!(normalize("a b"), None);
        assert_eq!(normalize(""), None);
    }
}
