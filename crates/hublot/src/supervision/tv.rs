//! Mode TV : fenêtre plein écran à part, dans son propre fil, avec WebView2.
//!
//! Le fil a sa boucle de messages et son `WebContext` : l'interface de Hublot ne
//! bloque jamais, et la TV continue quand la fenêtre principale est réduite.
//! Deux vues au plus : le mur, mis à jour sur place, et les dashboards.
use std::cell::Cell;
use std::num::NonZeroIsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW,
    GetStockObject, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, DIB_RGB_COLORS, HBRUSH, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
};

use super::{now, wall, Board};

/// Durée minimale d'une page de la playlist.
const MIN_DWELL: Duration = Duration::from_secs(5);
/// Contrôle de la page affichée, et rythme des nouveaux essais.
const CHECK: Duration = Duration::from_secs(15);
/// Vue qui ne répond plus du tout, ou chargement sans fin.
const SILENCE: Duration = Duration::from_secs(60);
/// Un dashboard plus lent que cela est montré pendant son chargement.
const LOAD_WAIT: Duration = Duration::from_secs(15);
/// Rythme de la boucle : Échap, arrêt.
const TICK_MS: u32 = 50;
/// Rythme de lecture de `Board`.
const BOARD_READ: Duration = Duration::from_millis(500);
/// Rafraîchissement de l'heure et des durées du mur.
const WALL_REFRESH: Duration = Duration::from_secs(5);
/// L'ancienne vue reste dessous le temps que la nouvelle se dessine.
const OVERLAP: Duration = Duration::from_millis(300);
/// Attente avant une capture, page chargée, et attente maximale du chargement.
const CAPTURE_DELAY: Duration = Duration::from_secs(2);
const CAPTURE_LIMIT: Duration = Duration::from_secs(45);
/// Créations d'une vue ratées de suite avant d'abandonner, et délai entre deux essais.
const MAX_FAILURES: u32 = 6;
const RETRY: Duration = Duration::from_secs(10);
const BACKGROUND: (u8, u8, u8, u8) = (0x0b, 0x0e, 0x12, 255);

/// Page en erreur : page d'erreur du navigateur ou réponse 5xx.
const CHECK_JS: &str = "(()=>{const n=performance.getEntriesByType('navigation')[0];\
    return location.protocol==='chrome-error:'||(n&&n.responseStatus>=500)?'erreur':'ok'})()";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub label: String,
    /// `x, y, largeur, hauteur`, en pixels physiques.
    pub rect: [i32; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Wall,
    Web(String),
}

// --- Décisions, sans fenêtre ---

/// Adresse affichable : http(s) avec un hôte, sans espace ni caractère de contrôle.
fn allowed(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        && !rest.is_empty()
        && !rest.starts_with(['/', '?', '#'])
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn playlist(pages: Vec<(Page, Duration)>) -> Vec<(Page, Duration)> {
    pages
        .into_iter()
        .filter(|(p, _)| match p {
            Page::Wall => true,
            Page::Web(u) => allowed(u),
        })
        .map(|(p, d)| (p, d.max(MIN_DWELL)))
        .collect()
}

/// Page courante de la playlist (jamais vide).
struct Rotation {
    pages: Vec<(Page, Duration)>,
    index: usize,
    since: Instant,
}

impl Rotation {
    fn new(pages: Vec<(Page, Duration)>, now: Instant) -> Self {
        Self { pages, index: 0, since: now }
    }

    fn page(&self) -> &Page {
        &self.pages[self.index].0
    }

    /// La page courante vient d'apparaître : sa durée commence.
    fn shown(&mut self, now: Instant) {
        self.since = now;
    }

    /// Passe à la page suivante si la durée est écoulée.
    fn advance(&mut self, now: Instant) -> bool {
        if self.pages.len() < 2 || now.duration_since(self.since) < self.pages[self.index].1 {
            return false;
        }
        self.index = (self.index + 1) % self.pages.len();
        self.since = now;
        true
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Act {
    Nothing,
    Ask,
    Rebuild,
}

/// Santé de la vue affichée.
struct Health {
    asked: Instant,
    answered: Instant,
}

impl Health {
    fn new(now: Instant) -> Self {
        Self { asked: now, answered: now }
    }

    fn tick(&mut self, now: Instant) -> Act {
        if now.duration_since(self.answered) >= SILENCE {
            *self = Self::new(now);
            Act::Rebuild
        } else if now.duration_since(self.asked) >= CHECK {
            self.asked = now;
            Act::Ask
        } else {
            Act::Nothing
        }
    }

    /// Réponse reçue. Vrai : recharger la page, sauf si un chargement est déjà en cours.
    fn answer(&mut self, now: Instant, bad: bool, loading: Option<Instant>) -> bool {
        self.answered = now;
        bad && loading.is_none_or(|t| now.duration_since(t) >= SILENCE)
    }
}

/// Réponse d'un script, en JSON : page en erreur ou non. `None` : le script n'a pas tourné, ce n'est pas une réponse.
fn verdict(json: &str) -> Option<bool> {
    match json {
        "\"ok\"" => Some(false),
        "\"erreur\"" => Some(true),
        _ => None,
    }
}

/// Échap lu au clavier : le focus est dans les fenêtres de WebView2, d'un autre processus.
#[derive(Default)]
struct Escape {
    front: bool,
    held: bool,
}

impl Escape {
    /// `read` n'est appelé que si la TV est au premier plan.
    fn poll(&mut self, front: bool, read: impl FnOnce() -> i16) -> bool {
        if !front {
            *self = Self::default();
            return false;
        }
        let state = read();
        let down = state < 0;
        if !self.front {
            // Vide la mémoire d'un appui fait dans une autre fenêtre.
            *self = Self { front: true, held: down };
            return false;
        }
        if self.held {
            self.held = down;
            return false;
        }
        down || state & 1 != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Monitor {
    device: String,
    rect: [i32; 4],
    primary: bool,
}

/// Où mettre la TV après un changement d'écrans. `None` : son écran a disparu, on la masque
/// plutôt que de couvrir l'écran de travail.
fn place(home: &Monitor, screens: &[Monitor]) -> Option<[i32; 4]> {
    let same = |f: &dyn Fn(&Monitor) -> bool| screens.iter().find(|m| f(m)).map(|m| m.rect);
    same(&|m| m.device == home.device).or_else(|| same(&|m| m.rect == home.rect)).or_else(|| same(&|m| m.primary && home.primary))
}

// --- Windows ---

// Absents des modules de la crate `windows` activés dans Cargo.toml.
#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(hwnd: HWND, hdc: HDC, flags: u32) -> BOOL;
    fn SetThreadDpiAwarenessContext(context: isize) -> isize;
}
const PER_MONITOR_AWARE_V2: isize = -4;
const PW_RENDERFULLCONTENT: u32 = 2;

/// Coordonnées en pixels physiques pour ce fil, quel que soit le réglage du processus.
struct PhysicalPixels(isize);

impl PhysicalPixels {
    fn new() -> Self {
        // SAFETY : constante documentée ; l'ancien contexte est remis à la destruction.
        Self(unsafe { SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY : valeur rendue par le premier appel.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

fn size([left, top, right, bottom]: [i32; 4]) -> [i32; 4] {
    [left, top, right - left, bottom - top]
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY : `out` pointe le vecteur de l'appelant, vivant pendant l'énumération ; `cbSize` annonce la forme étendue.
        unsafe {
            if GetMonitorInfoW(m, &mut info as *mut _ as *mut MONITORINFO).as_bool() {
                let r = info.monitorInfo.rcMonitor;
                (*(out.0 as *mut Vec<Monitor>)).push(Monitor {
                    device: String::from_utf16_lossy(&info.szDevice).trim_end_matches('\0').to_string(),
                    rect: size([r.left, r.top, r.right, r.bottom]),
                    primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        true.into()
    }
    let _pixels = PhysicalPixels::new();
    let mut out: Vec<Monitor> = Vec::new();
    // SAFETY : le rappel n'est utilisé que pendant l'appel.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out.sort_by_key(|m| (m.rect[0], m.rect[1]));
    out
}

/// Écrans de la machine, de gauche à droite.
pub fn screens() -> Vec<Screen> {
    let label =
        |i: usize, m: &Monitor| format!("Écran {} : {} × {}{}", i + 1, m.rect[2], m.rect[3], if m.primary { " (principal)" } else { "" });
    monitors().iter().enumerate().map(|(i, m)| Screen { label: label(i, m), rect: m.rect }).collect()
}

/// Ce que la fenêtre a reçu, lu par la boucle.
#[derive(Default)]
struct Signals {
    close: Cell<bool>,
    resized: Cell<bool>,
    screens: Cell<bool>,
    focus: Cell<bool>,
}

thread_local! {
    static SIGNALS: Signals = Signals::default();
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => SIGNALS.with(|s| s.close.set(true)),
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => SIGNALS.with(|s| s.close.set(true)),
        WM_SIZE => SIGNALS.with(|s| s.resized.set(true)),
        WM_DPICHANGED | WM_DISPLAYCHANGE => SIGNALS.with(|s| s.screens.set(true)),
        WM_SETFOCUS => SIGNALS.with(|s| s.focus.set(true)),
        WM_GETMINMAXINFO => {
            // Sans cela, Windows limite la fenêtre à la taille du bureau (capture 4K sur un écran 1080p).
            // SAFETY : Windows passe une structure valide avec ce message.
            unsafe { (*(lp.0 as *mut MINMAXINFO)).ptMaxTrackSize = windows::Win32::Foundation::POINT { x: 32_000, y: 32_000 } };
        }
        // SAFETY : traitement par défaut, avec les arguments reçus.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

/// Fenêtre de la TV, détruite avec ce fil.
struct Window(HWND);

impl Window {
    fn new([x, y, w, h]: [i32; 4], front: bool) -> Result<Self, String> {
        static CLASS: OnceLock<bool> = OnceLock::new();
        // SAFETY : classe enregistrée une seule fois, avec des ressources du système ou de l'exe.
        unsafe {
            let module = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            CLASS.get_or_init(|| {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: module.into(),
                    // Icône de Hublot, première ressource de l'exe.
                    hIcon: LoadIconW(Some(module.into()), PCWSTR(1 as _)).unwrap_or_default(),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    lpszClassName: w!("HublotTV"),
                    ..Default::default()
                }) != 0
            });
            let ex = if front { WS_EX_TOPMOST } else { WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW };
            let style = WS_POPUP | WS_CLIPCHILDREN;
            let hwnd = CreateWindowExW(ex, w!("HublotTV"), w!("Hublot TV"), style, x, y, w, h, None, None, Some(module.into()), None)
                .map_err(|e| e.to_string())?;
            let window = Self(hwnd);
            window.fit([x, y, w, h]);
            let _ = ShowWindow(hwnd, if front { SW_SHOW } else { SW_SHOWNOACTIVATE });
            if front {
                let _ = SetForegroundWindow(hwnd);
            }
            Ok(window)
        }
    }

    fn fit(&self, [x, y, w, h]: [i32; 4]) {
        // SAFETY : fenêtre de ce fil.
        let _ = unsafe { SetWindowPos(self.0, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER) };
    }

    fn client(&self) -> (i32, i32) {
        let mut r = RECT::default();
        // SAFETY : fenêtre de ce fil.
        let _ = unsafe { GetClientRect(self.0, &mut r) };
        (r.right, r.bottom)
    }

    fn bounds(&self) -> Rect {
        let (w, h) = self.client();
        Rect { position: PhysicalPosition::new(0, 0).into(), size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into() }
    }

    /// Au premier plan, elle ou une fenêtre qui en dépend (liste déroulante d'une page).
    fn front(&self) -> bool {
        // SAFETY : simples lectures de l'état des fenêtres.
        unsafe {
            let f = GetForegroundWindow();
            f == self.0 || (!f.is_invalid() && GetAncestor(f, GA_ROOTOWNER) == self.0)
        }
    }

    /// Image de cette seule fenêtre, même recouverte ou hors de l'écran.
    fn save_png(&self, path: &Path) -> Result<(), String> {
        let (w, h) = self.client();
        let mut bgra = vec![0u8; w as usize * h as usize * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY : objets GDI créés et libérés ici ; le tampon a la taille annoncée.
        let ok = unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bitmap.into());
            let printed = PrintWindow(self.0, dc, PW_RENDERFULLCONTENT).as_bool();
            SelectObject(dc, old);
            let lines = GetDIBits(dc, bitmap, 0, h as u32, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            printed && lines == h
        };
        if !ok {
            return Err("image de la fenêtre refusée par Windows".into());
        }
        let rgb: Vec<u8> = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        image::save_buffer(path, &rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).map_err(|e| format!("{} : {e}", path.display()))
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0 .0 as isize).ok_or(HandleError::Unavailable)?;
        // SAFETY : les vues sont détruites avant la fenêtre (ordre dans `run`).
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd))) })
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY : fenêtre de ce fil, détruite une fois.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// Écran et système tenus éveillés tant que ce fil vit.
struct Awake;

impl Awake {
    fn new() -> Self {
        // SAFETY : réglage propre à ce fil.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        Self
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY : même fil.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

struct Com;

impl Com {
    fn new() -> Self {
        // SAFETY : premier usage de COM dans ce fil.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY : après la destruction des vues.
        unsafe { CoUninitialize() };
    }
}

// --- Vues ---

enum Event {
    Loaded,
    Answer(String),
}

/// Une WebView2 et ce qu'elle a répondu.
struct View {
    web: WebView,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    health: Health,
    /// Chargement en cours depuis.
    loading: Option<Instant>,
    /// Dernier contrôle en erreur : à recharger avant de la remontrer.
    bad: bool,
}

impl View {
    fn new(window: &Window, ctx: &mut WebContext, page: &Page, board: &Board) -> Result<Self, String> {
        let (tx, rx) = channel();
        let loaded = tx.clone();
        // Mêmes options d'environnement que les onglets web : WebView2 n'en accepte qu'un jeu par dossier.
        let b = WebViewBuilder::new_with_web_context(ctx)
            .with_bounds(window.bounds())
            .with_background_color(BACKGROUND)
            .with_visible(false)
            .with_focused(false)
            .with_devtools(false)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_on_page_load_handler(move |ev, _| {
                if matches!(ev, PageLoadEvent::Finished) {
                    let _ = loaded.send(Event::Loaded);
                }
            });
        let b = match page {
            Page::Wall => {
                b.with_html(wall::html(board, now())).with_navigation_handler(|u| u.starts_with("data:") || u.starts_with("about:"))
            }
            Page::Web(u) => b.with_url(u).with_navigation_handler(|u| allowed(&u)),
        };
        let web = b.build_as_child(window).map_err(|e| e.to_string())?;
        let now = Instant::now();
        Ok(Self { web, tx, rx, health: Health::new(now), loading: Some(now), bad: false })
    }

    fn eval(&self, js: &str) {
        let tx = self.tx.clone();
        let _ = self.web.evaluate_script_with_callback(js, move |r| {
            let _ = tx.send(Event::Answer(r));
        });
    }

    fn load(&mut self, url: &str) {
        self.loading = Some(Instant::now());
        self.bad = false;
        let _ = self.web.load_url(url);
    }

    /// Fenêtre de la vue encore là (une page peut la fermer par `window.close`).
    fn alive(&self) -> bool {
        // SAFETY : simple lecture.
        unsafe { IsWindow(Some(self.web.hwnd())) }.as_bool()
    }

    fn raise(&self) {
        // SAFETY : fenêtre enfant de ce fil.
        let _ = unsafe { SetWindowPos(self.web.hwnd(), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

enum Mode {
    /// Au premier plan, sur l'écran choisi.
    Front,
    Capture(PathBuf),
    /// Essais : ni premier plan, ni focus.
    #[cfg(test)]
    Behind,
}

/// État de la boucle. L'ordre des champs est celui de leur destruction : vues, contexte, fenêtre.
struct Show {
    wall: Option<View>,
    web: Option<View>,
    ctx: WebContext,
    window: Window,
    list: Rotation,
    /// Adresse chargée dans la vue des dashboards.
    url: String,
    /// Vue affichée : le mur, sinon les dashboards.
    on_wall: bool,
    /// Page courante pas encore affichée.
    waiting: bool,
    /// Ancienne vue à masquer.
    leaving: Option<Instant>,
    board: Board,
    wall_drawn: Instant,
    failures: u32,
    /// Création ratée : prochain essai. La vue précédente reste affichée.
    retry: Option<Instant>,
}

impl Show {
    fn new(window: Window, dir: PathBuf, pages: Vec<(Page, Duration)>, board: Board) -> Result<Self, String> {
        let t = Instant::now();
        let mut s = Self {
            wall: None,
            web: None,
            ctx: WebContext::new(Some(dir)),
            window,
            list: Rotation::new(pages, t),
            url: String::new(),
            on_wall: false,
            waiting: true,
            leaving: None,
            board,
            wall_drawn: t,
            failures: 0,
            retry: None,
        };
        s.on_wall = *s.list.page() == Page::Wall;
        s.open()?;
        Ok(s)
    }

    /// Prépare la page courante ; `settle` l'affichera une fois prête.
    fn open(&mut self) -> Result<(), String> {
        self.waiting = true;
        let page = self.list.page().clone();
        match &page {
            Page::Wall if self.wall.is_none() => self.wall = Some(View::new(&self.window, &mut self.ctx, &page, &self.board)?),
            Page::Wall => {}
            Page::Web(u) => {
                match &mut self.web {
                    None => self.web = Some(View::new(&self.window, &mut self.ctx, &page, &self.board)?),
                    Some(v) if self.url != *u || v.bad => v.load(u),
                    Some(_) => {}
                }
                self.url.clone_from(u);
            }
        }
        Ok(())
    }

    /// Affiche la page attendue dès qu'elle est chargée, ou après `LOAD_WAIT`.
    fn settle(&mut self, t: Instant) {
        let to_wall = *self.list.page() == Page::Wall;
        let (new, old) = if to_wall { (&mut self.wall, &self.web) } else { (&mut self.web, &self.wall) };
        let Some(new) = new else { return };
        if new.loading.is_some_and(|l| t.duration_since(l) < LOAD_WAIT) {
            return;
        }
        if to_wall != self.on_wall {
            // L'ancienne vue reste devant pendant que la nouvelle se dessine : pas d'éclair.
            if let Some(old) = old {
                old.raise();
                self.leaving = Some(t);
            }
        }
        let _ = new.web.set_visible(true);
        new.health = Health::new(t);
        self.on_wall = to_wall;
        self.waiting = false;
        self.list.shown(t);
        if self.window.front() {
            let _ = new.web.focus();
        }
    }

    fn shown(&mut self) -> &mut Option<View> {
        if self.on_wall {
            &mut self.wall
        } else {
            &mut self.web
        }
    }

    /// `open`, avec de nouveaux essais avant d'abandonner.
    fn reopen(&mut self, t: Instant) -> Result<(), String> {
        match self.open() {
            Ok(()) => {
                self.failures = 0;
                self.retry = None;
                Ok(())
            }
            Err(e) => {
                self.failures += 1;
                self.retry = Some(t + RETRY);
                if self.failures < MAX_FAILURES {
                    Ok(())
                } else {
                    Err(e)
                }
            }
        }
    }

    fn events(&mut self, t: Instant) {
        for (v, url) in [(&mut self.wall, None), (&mut self.web, Some(&self.url))] {
            let Some(v) = v else { continue };
            while let Ok(e) = v.rx.try_recv() {
                match e {
                    Event::Loaded => {
                        v.loading = None;
                        v.bad = false;
                    }
                    Event::Answer(r) => {
                        let Some(bad) = verdict(&r) else { continue };
                        v.bad = bad;
                        if let (true, Some(url)) = (v.health.answer(t, bad, v.loading), url) {
                            v.load(url);
                        }
                    }
                }
            }
        }
    }

    /// Contrôle la vue affichée ; la recrée si elle ne répond plus.
    fn check(&mut self, t: Instant) -> Result<(), String> {
        let act = match self.shown() {
            Some(v) if v.alive() => v.health.tick(t),
            _ => Act::Rebuild,
        };
        match (act, self.shown()) {
            (Act::Nothing, _) => {}
            (Act::Ask, v) => {
                if let Some(v) = v {
                    v.eval(CHECK_JS);
                }
            }
            (Act::Rebuild, v) => {
                *v = None;
                self.reopen(t)?;
            }
        }
        Ok(())
    }

    fn draw_wall(&mut self, t: Instant) {
        self.wall_drawn = t;
        if let Some(v) = self.wall.as_ref().filter(|v| v.loading.is_none()) {
            // Chaîne JSON : aussi une chaîne JavaScript valide.
            let html = serde_json::Value::String(wall::body(&self.board, now()));
            v.eval(&format!("document.body.innerHTML={html};'ok'"));
        }
    }

    fn resize(&self) {
        for v in [&self.wall, &self.web].into_iter().flatten() {
            let _ = v.web.set_bounds(self.window.bounds());
        }
    }

    fn tick(&mut self, t: Instant) -> Result<(), String> {
        self.events(t);
        if self.leaving.is_some_and(|l| t.duration_since(l) >= OVERLAP) {
            self.leaving = None;
            if let Some(v) = if self.on_wall { &self.web } else { &self.wall } {
                let _ = v.web.set_visible(false);
            }
        }
        if let Some(r) = self.retry {
            return if t >= r { self.reopen(t) } else { Ok(()) };
        }
        if self.waiting {
            self.settle(t);
            Ok(())
        } else if self.leaving.is_none() && self.list.advance(t) {
            self.reopen(t)
        } else {
            self.check(t)
        }
    }
}

fn read_board(board: &Mutex<Board>) -> Board {
    // Verrou empoisonné : les données restent lisibles, la TV continue.
    board.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Boucle de la TV, jusqu'à l'arrêt.
fn run(
    rect: [i32; 4],
    pages: Vec<(Page, Duration)>,
    dir: PathBuf,
    board: &Mutex<Board>,
    mode: &Mode,
    stop: &AtomicBool,
) -> Result<(), String> {
    let pages = playlist(pages);
    if pages.is_empty() {
        return Err("aucune page à afficher (adresses http:// ou https:// seulement)".into());
    }
    let front = matches!(mode, Mode::Front);
    let _pixels = PhysicalPixels::new();
    let _com = Com::new();
    let _awake = Awake::new();
    crate::web_embed::ensure_loader()?;
    // Sans dossier accessible, WebView2 ouvre sa propre boîte d'erreur et ne rend jamais la main.
    std::fs::create_dir_all(&dir).map_err(|e| format!("dossier {} : {e}", dir.display()))?;
    let home = monitors().into_iter().find(|m| m.rect == rect);
    let window = Window::new(rect, front)?;
    let mut show = Show::new(window, dir, pages, read_board(board))?;
    let mut escape = Escape::default();
    let mut board_read = Instant::now();
    let started = Instant::now();
    let mut ready: Option<Instant> = None;

    loop {
        // SAFETY : boucle de messages de ce fil.
        unsafe {
            MsgWaitForMultipleObjects(None, false, TICK_MS, QS_ALLINPUT);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // SAFETY : lecture du clavier, seulement au premier plan.
        let escaped = escape.poll(front && show.window.front(), || unsafe { GetAsyncKeyState(VK_ESCAPE.0.into()) });
        if stop.load(Ordering::Relaxed) || escaped || SIGNALS.with(|s| s.close.get()) {
            return Ok(());
        }
        let t = Instant::now();
        if let (true, true, Some(home)) = (SIGNALS.with(|s| s.screens.take()), front, &home) {
            match place(home, &monitors()) {
                Some(r) => {
                    show.window.fit(r);
                    // SAFETY : fenêtre de ce fil.
                    let _ = unsafe { ShowWindow(show.window.0, SW_SHOWNOACTIVATE) };
                }
                // SAFETY : idem.
                None => drop(unsafe { ShowWindow(show.window.0, SW_HIDE) }),
            }
        }
        if SIGNALS.with(|s| s.resized.take()) {
            show.resize();
        }
        if SIGNALS.with(|s| s.focus.take()) && front {
            if let Some(v) = show.shown() {
                let _ = v.web.focus();
            }
        }
        show.tick(t)?;
        if t.duration_since(board_read) >= BOARD_READ {
            board_read = t;
            let fresh = read_board(board);
            if fresh != show.board {
                show.board = fresh;
                show.draw_wall(t);
            }
        }
        if t.duration_since(show.wall_drawn) >= WALL_REFRESH {
            show.draw_wall(t);
        }
        if let Mode::Capture(path) = mode {
            let loaded = !show.waiting && show.shown().as_ref().is_some_and(|v| v.loading.is_none());
            if loaded && ready.is_none() {
                ready = Some(t);
            }
            if ready.is_some_and(|r| t.duration_since(r) >= CAPTURE_DELAY) || t.duration_since(started) >= CAPTURE_LIMIT {
                return show.window.save_png(path).map_err(|e| format!("capture : {e}"));
            }
        }
    }
}

// --- Vu de la fenêtre principale ---

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    done: AtomicBool,
    thread: AtomicU32,
    error: Mutex<Option<String>>,
}

impl Shared {
    fn fail(&self, e: &str) {
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("Mode TV arrêté : {e}"));
    }
}

/// Fin du fil, même par une panique.
struct Done(Arc<Shared>);

impl Drop for Done {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.fail("erreur interne");
        }
        self.0.done.store(true, Ordering::SeqCst);
    }
}

pub struct Tv {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Tv {
    /// Ouvre la TV sur `rect`. Avec `capture` : ni premier plan ni focus, une image PNG de la première page, puis fermeture.
    pub fn start(rect: [i32; 4], pages: Vec<(Page, Duration)>, web_dir: PathBuf, board: Arc<Mutex<Board>>, capture: Option<PathBuf>) -> Tv {
        Self::launch(rect, pages, web_dir, board, capture.map_or(Mode::Front, Mode::Capture))
    }

    fn launch(rect: [i32; 4], pages: Vec<(Page, Duration)>, web_dir: PathBuf, board: Arc<Mutex<Board>>, mode: Mode) -> Tv {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let spawned = std::thread::Builder::new().name("tv".into()).spawn(move || {
            let _done = Done(s.clone());
            // SAFETY : lecture de l'identifiant de ce fil.
            s.thread.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
            if let Err(e) = run(rect, pages, web_dir, &board, &mode, &s.stop) {
                if !s.stop.load(Ordering::SeqCst) {
                    s.fail(&e);
                }
            }
        });
        if let Err(e) = &spawned {
            shared.fail(&e.to_string());
            shared.done.store(true, Ordering::SeqCst);
        }
        Tv { shared, thread: spawned.ok() }
    }

    pub fn running(&self) -> bool {
        !self.shared.done.load(Ordering::SeqCst)
    }

    /// Message à montrer dans la fenêtre principale si la TV n'a pas pu s'ouvrir ou continuer.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Demande l'arrêt, sans attendre.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let id = self.shared.thread.load(Ordering::SeqCst);
        if id != 0 && self.running() {
            // Interrompt aussi l'attente de WebView2 pendant sa création.
            // SAFETY : simple message ; un fil déjà fini le refuse.
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
}

impl Drop for Tv {
    fn drop(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web(u: &str) -> Page {
        Page::Web(u.into())
    }

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn adresses_acceptees() {
        for ok in ["http://127.0.0.1:13000/d/a/b?kiosk", "https://grafana.exemple.test/", "HTTPS://G.test"] {
            assert!(allowed(ok), "{ok}");
        }
        for ko in [
            "",
            "http://",
            "https:///x",
            "file:///C:/Windows",
            "javascript:alert(1)",
            "data:text/html,x",
            "chrome://gpu",
            "ms-settings:",
            "grafana.test",
            "https://a b",
            " https://a",
            "https://a\nb",
        ] {
            assert!(!allowed(ko), "{ko}");
        }
    }

    #[test]
    fn playlist_nettoyee() {
        let p = playlist(vec![(Page::Wall, s(1)), (web("file:///c:/"), s(30)), (web("https://a.test"), s(30))]);
        assert_eq!(p, [(Page::Wall, s(5)), (web("https://a.test"), s(30))]);
        assert!(playlist(vec![(web("javascript:1"), s(9))]).is_empty());
    }

    #[test]
    fn rotation_de_la_playlist() {
        let t = Instant::now();
        let mut r = Rotation::new(vec![(Page::Wall, s(5)), (web("https://a.test"), s(20)), (web("https://b.test"), s(5))], t);
        assert_eq!(r.page(), &Page::Wall);
        assert!(!r.advance(t + s(4)));
        assert!(r.advance(t + s(5)));
        assert_eq!(r.page(), &web("https://a.test"));
        // La durée part de l'affichage de la page, pas du début de son chargement.
        r.shown(t + s(12));
        assert!(!r.advance(t + s(31)));
        assert!(r.advance(t + s(32)));
        r.shown(t + s(33));
        assert!(r.advance(t + s(38)));
        assert_eq!(r.page(), &Page::Wall);
        // Page unique : jamais rechargée.
        let mut one = Rotation::new(vec![(web("https://a.test"), s(5))], t);
        assert!(!one.advance(t + s(100_000)));
    }

    #[test]
    fn reponse_du_controle() {
        assert_eq!(verdict("\"erreur\""), Some(true));
        assert_eq!(verdict("\"ok\""), Some(false));
        assert_eq!((verdict(""), verdict("null")), (None, None));
    }

    #[test]
    fn reprise_apres_erreur() {
        let t = Instant::now();
        let mut h = Health::new(t);
        assert_eq!(h.tick(t + s(14)), Act::Nothing);
        assert_eq!(h.tick(t + s(15)), Act::Ask);
        assert_eq!(h.tick(t + s(16)), Act::Nothing);
        assert!(!h.answer(t + s(16), false, None));
        // En erreur : rechargée, puis contrôlée 15 s plus tard.
        assert_eq!(h.tick(t + s(30)), Act::Ask);
        assert!(h.answer(t + s(30), true, None));
        assert_eq!(h.tick(t + s(44)), Act::Nothing);
        assert_eq!(h.tick(t + s(45)), Act::Ask);
        // Rechargement encore en cours : on ne l'interrompt pas, sauf s'il dure.
        assert!(!h.answer(t + s(45), true, Some(t + s(30))));
        assert!(h.answer(t + s(91), true, Some(t + s(30))));
    }

    #[test]
    fn vue_muette_recreee() {
        let t = Instant::now();
        let mut h = Health::new(t);
        for n in [15, 30, 45] {
            assert_eq!(h.tick(t + s(n)), Act::Ask);
        }
        assert_eq!(h.tick(t + s(60)), Act::Rebuild);
        // Nouvelle chance de 60 s ensuite.
        assert_eq!(h.tick(t + s(61)), Act::Nothing);
        assert_eq!(h.tick(t + s(75)), Act::Ask);
    }

    #[test]
    fn echap_seulement_au_premier_plan() {
        const DOWN: i16 = i16::MIN;
        let mut e = Escape::default();
        assert!(!e.poll(false, || panic!("lecture du clavier hors du premier plan")));
        // Appui fait ailleurs avant le passage au premier plan : ignoré.
        assert!(!e.poll(true, || 1));
        assert!(!e.poll(true, || 0));
        assert!(e.poll(true, || DOWN | 1));
        // Appui bref entre deux lectures.
        assert!(e.poll(true, || 1));
        // Touche encore tenue en arrivant : il faut la relâcher d'abord.
        let mut e = Escape::default();
        assert!(!e.poll(true, || DOWN));
        assert!(!e.poll(true, || DOWN));
        assert!(!e.poll(true, || 0));
        assert!(e.poll(true, || DOWN));
    }

    #[test]
    fn ecran_debranche() {
        let (a, b) = ([0, 0, 1920, 1080], [1920, 0, 3840, 2160]);
        let m = |device: &str, rect, primary| Monitor { device: device.into(), rect, primary };
        let home = m("D2", b, false);
        assert_eq!(place(&home, &[m("D1", a, true), m("D2", [1920, 0, 1920, 1080], false)]), Some([1920, 0, 1920, 1080]));
        assert_eq!(place(&home, &[m("D1", a, true), m("D7", b, false)]), Some(b));
        // Écran de la TV absent : ne jamais venir couvrir l'écran de travail.
        assert_eq!(place(&home, &[m("D1", a, true)]), None);
        assert_eq!(place(&m("D1", a, true), &[m("D9", b, true)]), Some(b));
    }

    #[test]
    fn ecrans_de_la_machine() {
        let list = screens();
        assert!(list.iter().all(|s| s.rect[2] > 0 && s.rect[3] > 0 && s.label.starts_with("Écran ")));
    }
}

/// Vraies fenêtres et vrai WebView2, sur des données fictives : `cargo test -p hublot tv::reel -- --ignored --test-threads=1`.
/// `HUBLOT_TV_DIR` : dossier des images et du profil. Les essais Grafana demandent `tools/faux-serveurs/faux.py`.
#[cfg(test)]
mod reel {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicUsize;

    use super::super::{Row, ServerView};
    use super::*;

    const GRAFANA: &str = "http://127.0.0.1:13000";

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn dir() -> PathBuf {
        let d = std::env::var_os("HUBLOT_TV_DIR").map_or_else(|| std::env::temp_dir().join("hublot-tv"), PathBuf::from);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn server(name: &str, failure: Option<&str>, age: Option<i64>) -> ServerView {
        ServerView { name: name.into(), failure: failure.map(Into::into), last_ok: age.map(|a| now() - a) }
    }

    fn row(severity: u8, host: &str, client: &str, name: &str, age: i64, acknowledged: bool) -> Row {
        // Rang dans `all_known`.
        let server = ["Cabinet Dubois", "Garage Martin", "Imprimerie Lefèvre"].iter().position(|n| *n == client).unwrap_or(3);
        Row { server, severity, host: host.into(), client: client.into(), name: name.into(), since: now() - age, acknowledged, entry: None }
    }

    fn rows() -> Vec<Row> {
        vec![
            row(5, "Dubois - Contrôleur de domaine", "Cabinet Dubois", "Service NTDS arrêté", 420, false),
            row(4, "Lefèvre - Messagerie", "Imprimerie Lefèvre", "File d'attente des messages en hausse", 300, false),
            row(4, "Dubois - Serveur de fichiers", "Cabinet Dubois", "Disque D: presque plein (96 %)", 5400, true),
            row(
                4,
                "srv-sauvegarde-secondaire-site-distant-de-l-atelier-nord-01.atelier.test",
                "Atelier Nord et ses filiales régionales",
                "Dernière sauvegarde complète du serveur de production en échec depuis plus de sept heures : espace insuffisant sur la cible",
                25_200,
                false,
            ),
            row(3, "Martin - NAS", "Garage Martin", "Température du disque 2 élevée", 7200, false),
            row(2, "Lefèvre - Site web", "Imprimerie Lefèvre", "Certificat <b>www.lefevre.test</b> expire dans 7 jours & plus", 3600, false),
            row(1, "Martin - Imprimante accueil", "Garage Martin", "Toner noir bientôt vide", 190_000, true),
            row(0, "Lefèvre - Commutateur atelier", "Imprimerie Lefèvre", "Port 12 redémarré", 45, false),
        ]
    }

    fn all_known() -> Vec<ServerView> {
        ["Cabinet Dubois", "Garage Martin", "Imprimerie Lefèvre", "Atelier Nord"].map(|n| server(n, None, Some(20))).to_vec()
    }

    fn wait(tv: &Tv, limit: u64) {
        let t = Instant::now();
        while tv.running() {
            assert!(t.elapsed() < s(limit), "la TV ne s'arrête pas");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Capture `page` en 1080p et en 4K, et contrôle la taille des images.
    fn shoot(name: &str, page: Page, board: Board) {
        let board = Arc::new(Mutex::new(board));
        for (w, h) in [(1920, 1080), (3840, 2160)] {
            let png = dir().join(format!("{name}-{h}.png"));
            let _ = std::fs::remove_file(&png);
            let tv = Tv::start([0, 0, w, h], vec![(page.clone(), s(30))], dir().join("webview"), board.clone(), Some(png.clone()));
            while tv.running() {
                let mut owner = 0;
                // SAFETY : simples lectures.
                unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
                assert_ne!(owner, std::process::id(), "la capture a pris le premier plan");
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(tv.error(), None);
            assert_eq!(image::image_dimensions(&png).unwrap(), (w as u32, h as u32));
        }
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn captures_du_mur() {
        shoot("normal", Page::Wall, Board { servers: all_known(), rows: rows() });
        let many = (0..500)
            .map(|i| {
                row(
                    5 - (i / 84) as u8,
                    &format!("srv-{i:03}"),
                    "Garage Martin",
                    &format!("Alerte fictive n° {}", i + 1),
                    60 + i * 37,
                    i % 2 == 1,
                )
            })
            .collect();
        shoot("500", Page::Wall, Board { servers: all_known(), rows: many });
        shoot("vide", Page::Wall, Board { servers: all_known(), rows: vec![] });
        shoot("aucun-serveur", Page::Wall, Board::default());
        let mut servers = all_known();
        servers[0] = server("Cabinet Dubois", Some("serveur injoignable"), Some(725));
        servers[1] = server("Garage Martin", Some("jeton refusé"), None);
        shoot("inconnu", Page::Wall, Board { servers: servers.clone(), rows: rows() });
        shoot("inconnu-sans-probleme", Page::Wall, Board { servers, rows: vec![] });
        let lost = (0..6).map(|i| server(&format!("Client fictif {i}"), Some("serveur injoignable"), Some(4000))).collect();
        shoot("tous-inconnus", Page::Wall, Board { servers: lost, rows: rows() });
    }

    /// Le mur suit `Board` sans recharger la page : l'image montre l'état changé après l'ouverture.
    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn captures_apres_changement() {
        let png = dir().join("maj-1080.png");
        let board = Arc::new(Mutex::new(Board { servers: all_known(), rows: vec![] }));
        let tv = Tv::start([0, 0, 1920, 1080], vec![(Page::Wall, s(30))], dir().join("webview"), board.clone(), Some(png.clone()));
        std::thread::sleep(Duration::from_millis(1500));
        board.lock().unwrap().rows = rows();
        wait(&tv, 60);
        assert_eq!(tv.error(), None);
        // Rouge de « Désastre » : absent de la page de départ.
        assert!(image::open(&png).unwrap().to_rgb8().pixels().any(|p| p.0 == [0xff, 0x6f, 0x61]));
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn echap_et_fermeture_recus_par_la_fenetre() {
        for (msg, wp) in [(WM_KEYDOWN, VK_ESCAPE.0 as usize), (WM_CLOSE, 0)] {
            let tv = behind(vec![(Page::Wall, s(5))]);
            std::thread::sleep(s(3));
            assert!(tv.running());
            // SAFETY : message simple à la seule fenêtre TV de cet essai.
            unsafe {
                let hwnd = FindWindowW(w!("HublotTV"), None).unwrap();
                let mut owner = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut owner));
                assert_eq!(owner, std::process::id());
                PostMessageW(Some(hwnd), msg, WPARAM(wp), LPARAM(0)).unwrap();
            }
            wait(&tv, 3);
            assert_eq!(tv.error(), None);
        }
    }

    /// Une vraie TV au premier plan, quelques secondes : Échap la ferme alors que le focus est dans WebView2.
    #[test]
    #[ignore = "couvre l'écran quelques secondes et envoie la touche Échap"]
    fn echap_ferme_la_tv() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP};
        let board = Arc::new(Mutex::new(Board { servers: all_known(), rows: rows() }));
        let tv = Tv::start(screens()[0].rect, vec![(Page::Wall, s(30))], dir().join("webview"), board, None);
        let t = Instant::now();
        let mut owner = 0;
        while owner != std::process::id() && t.elapsed() < s(5) {
            std::thread::sleep(Duration::from_millis(100));
            // SAFETY : simples lectures.
            unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
        }
        // Jamais de touche envoyée à une autre application.
        assert_eq!(owner, std::process::id(), "Windows a refusé le premier plan : essai non concluant");
        std::thread::sleep(s(2));
        assert!(tv.running());
        // SAFETY : appui puis relâchement d'Échap, la TV étant au premier plan.
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner));
            assert_eq!(owner, std::process::id());
            keybd_event(VK_ESCAPE.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            std::thread::sleep(Duration::from_millis(30));
            keybd_event(VK_ESCAPE.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        let t = Instant::now();
        wait(&tv, 5);
        println!("fermée {} ms après Échap", t.elapsed().as_millis());
        assert_eq!(tv.error(), None);
    }

    /// Se connecte au faux Grafana dans le profil des essais, comme le ferait l'utilisateur dans la page.
    fn log_in() {
        let _pixels = PhysicalPixels::new();
        let _com = Com::new();
        crate::web_embed::ensure_loader().unwrap();
        let window = Window::new([0, 0, 800, 600], false).unwrap();
        let mut ctx = WebContext::new(Some(dir().join("webview")));
        let page = Page::Web(format!("{GRAFANA}/login?redirect=/"));
        let view = View::new(&window, &mut ctx, &page, &Board::default()).unwrap();
        let mut loads = 0;
        let t = Instant::now();
        while loads < 2 {
            assert!(t.elapsed() < s(30), "faux Grafana absent ?");
            // SAFETY : boucle de messages de ce fil.
            unsafe {
                MsgWaitForMultipleObjects(None, false, TICK_MS, QS_ALLINPUT);
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            while let Ok(e) = view.rx.try_recv() {
                if matches!(e, Event::Loaded) {
                    loads += 1;
                    view.eval("document.querySelector('form')?.submit()");
                }
            }
        }
        drop(view);
    }

    #[test]
    #[ignore = "demande tools/faux-serveurs/faux.py"]
    fn captures_de_grafana() {
        log_in();
        shoot("grafana", Page::Web(format!("{GRAFANA}/d/dubois-srv/serveurs-dubois?kiosk&refresh=1m")), Board::default());
    }

    /// Petit serveur local : `answer(n)` donne le code et le corps de la n-ième page demandée.
    fn serve(listener: TcpListener, answer: impl Fn(usize) -> (u16, &'static str) + Send + 'static) -> Arc<AtomicUsize> {
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        std::thread::spawn(move || {
            for c in listener.incoming().flatten() {
                let mut lines = BufReader::new(&c).lines().map_while(Result::ok);
                let first = lines.next().unwrap_or_default();
                lines.take_while(|l| !l.is_empty()).for_each(drop);
                let (code, body) = if first.starts_with("GET /page") { answer(h.fetch_add(1, Ordering::SeqCst)) } else { (404, "") };
                let _ = write!(
                    &c,
                    "HTTP/1.1 {code} X\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        hits
    }

    fn behind(pages: Vec<(Page, Duration)>) -> Tv {
        Tv::launch([0, 0, 640, 360], pages, dir().join("webview"), Arc::new(Mutex::new(Board::default())), Mode::Behind)
    }

    /// Secondes avant la n-ième demande.
    fn until(hits: &AtomicUsize, n: usize, limit: u64) -> f32 {
        let t = Instant::now();
        while hits.load(Ordering::SeqCst) < n {
            assert!(t.elapsed() < s(limit), "demande {n} jamais reçue");
            std::thread::sleep(Duration::from_millis(50));
        }
        t.elapsed().as_secs_f32()
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn page_en_erreur_rechargee() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let page = Page::Web(format!("http://{}/page", l.local_addr().unwrap()));
        let hits = serve(l, |n| if n < 2 { (503, "panne") } else { (200, "ok") });
        let tv = behind(vec![(page, s(5))]);
        until(&hits, 1, 20);
        println!("503 : rechargée après {:.1} s puis {:.1} s", until(&hits, 2, 25), until(&hits, 3, 25));
        std::thread::sleep(s(20));
        assert_eq!(hits.load(Ordering::SeqCst), 3, "page saine rechargée");
        assert!(tv.running());
        drop(tv);

        // Serveur éteint au départ : page d'erreur du navigateur.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        let tv = behind(vec![(Page::Web(format!("http://{addr}/page")), s(5))]);
        std::thread::sleep(s(8));
        let hits = serve(TcpListener::bind(addr).unwrap(), |_| (200, "ok"));
        println!("serveur revenu : page demandée après {:.1} s", until(&hits, 1, 40));
        drop(tv);
    }

    #[test]
    #[ignore = "dure plus d'une minute"]
    fn page_figee_recreee() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let page = Page::Web(format!("http://{}/page", l.local_addr().unwrap()));
        let hits = serve(l, |n| (200, if n == 0 { "<script>onload=()=>setTimeout(()=>{for(;;);},500)</script>" } else { "ok" }));
        let tv = behind(vec![(page, s(5))]);
        until(&hits, 1, 20);
        println!("page figée : recréée après {:.1} s", until(&hits, 2, 100));
        assert!(tv.running());
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn playlist_sans_rechargement_inutile() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let page = Page::Web(format!("http://{}/page", l.local_addr().unwrap()));
        let hits = serve(l, |_| (200, "ok"));
        let tv = behind(vec![(Page::Wall, s(5)), (page, s(5))]);
        std::thread::sleep(s(28));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(tv.running());
        let t = Instant::now();
        drop(tv);
        println!("arrêt en {} ms", t.elapsed().as_millis());
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn verrou_empoisonne_et_erreurs() {
        let board = Arc::new(Mutex::new(Board { servers: all_known(), rows: rows() }));
        let b = board.clone();
        let _ = std::thread::spawn(move || {
            let _held = b.lock().unwrap();
            panic!("panique voulue par l'essai");
        })
        .join();
        assert!(board.is_poisoned());
        let tv = Tv::launch([0, 0, 640, 360], vec![(Page::Wall, s(5))], dir().join("webview"), board, Mode::Behind);
        std::thread::sleep(s(4));
        assert!(tv.running() && tv.error().is_none());
        drop(tv);

        let tv = behind(vec![(Page::Web("file:///C:/".into()), s(5))]);
        wait(&tv, 5);
        assert!(tv.error().unwrap().contains("aucune page à afficher"));
        // Profil impossible à créer : un fichier porte ce nom.
        let file = dir().join("pas-un-dossier");
        std::fs::write(&file, "x").unwrap();
        let tv = Tv::launch([0, 0, 640, 360], vec![(Page::Wall, s(5))], file, Arc::default(), Mode::Behind);
        wait(&tv, 60);
        println!("{}", tv.error().unwrap());
    }

    /// Poignées et fils de ce processus ; processus WebView2 qui en descendent.
    fn counts() -> String {
        let script = format!(
            "$p=Get-Process -Id {0};$all=Get-CimInstance Win32_Process;$ids=@({0});$n=0;\
             do{{$k=@($all|?{{$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids -and $_.Name -eq 'msedgewebview2.exe'}});\
             $ids+=$k.ProcessId;$n+=$k.Count}}while($k.Count);\"poignées $($p.HandleCount), fils $($p.Threads.Count), WebView2 $n\"",
            std::process::id()
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8;{script}")])
            .output();
        String::from_utf8_lossy(&out.unwrap().stdout).trim().to_string()
    }

    fn number(counts: &str, name: &str) -> i64 {
        counts.split(name).nth(1).unwrap().trim_start().split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
    }

    #[test]
    #[ignore = "ouvre de vraies fenêtres"]
    fn vingt_ouvertures_sans_fuite() {
        println!("avant : {}", counts());
        let mut first = String::new();
        for i in 1..=20 {
            let tv = behind(vec![(Page::Wall, s(5))]);
            std::thread::sleep(Duration::from_millis(2500));
            assert!(tv.running(), "{:?}", tv.error());
            let t = Instant::now();
            drop(tv);
            let closed = t.elapsed().as_millis();
            if [1, 2, 5, 10, 15, 20].contains(&i) {
                std::thread::sleep(s(3));
                let c = counts();
                println!("après {i} (arrêt en {closed} ms) : {c}");
                if i == 2 {
                    first = c;
                } else if i == 20 {
                    // WebView2 garde une poignée sur son processus navigateur terminé à chaque ouverture (18 ici) ;
                    // la fenêtre et le fil de la TV n'en laissent aucune.
                    assert!(number(&c, "poignées") - number(&first, "poignées") <= 18 + 6, "{first} → {c}");
                    assert!(number(&c, "fils") - number(&first, "fils") < 6, "{first} → {c}");
                    assert_eq!(number(&c, "WebView2"), 0);
                }
            }
        }
    }
}
