//! Bureau RDP intégré : contrôle ActiveX du client Bureau à distance de Windows
//! (mstscax.dll, le moteur de mstsc), hébergé par ATL dans une fenêtre enfant
//! placée sur la zone de l'onglet.
//!
//! Les réglages viennent des lignes `.rdp` que Hublot produit pour la fiche
//! (`rdpfile::file_bytes`), pour rester identiques à l'ouverture externe.
//! Le mot de passe n'est transmis qu'en mémoire, au contrôle.
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::model::Entry;
use hublot_core::rdpfile;
use windows::core::{s, w, Interface, BOOL, BSTR, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, VARIANT_BOOL};
use windows::Win32::System::Com::{
    CoInitializeEx, IDispatch, COINIT_APARTMENTTHREADED, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT,
    DISPPARAMS,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{VariantClear, VARENUM, VARIANT, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_I2, VT_I4};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EnumThreadWindows, GetWindowTextW, IsWindowVisible, SetWindowPos, ShowWindow, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNA, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};
use zeroize::Zeroizing;

use crate::theme;

/// Versions du contrôle, de la plus récente à la plus ancienne (« NotSafeForScripting »).
const CLSIDS: [&str; 3] = [
    "{A0C63C30-F08D-4AB4-907C-34905D770C7D}", // MsRdpClient10
    "{8B918B82-7985-4C24-89DF-C33AD2BBFBCD}", // MsRdpClient9
    "{A3BC03A0-041D-42E3-AD22-882B7865C9C5}", // MsRdpClient7
];

/// Pourquoi une fiche RDP doit s'ouvrir dans mstsc plutôt que dans Hublot.
pub fn external_only(e: &Entry) -> Option<&'static str> {
    let o = &e.rdp;
    if rdpfile::is_signed(e) {
        Some("fichier .rdp signé : ouvert dans mstsc pour garder la signature")
    } else if o.remote_app {
        Some("RemoteApp : ouvert dans mstsc")
    } else if o.multimon {
        Some("plusieurs écrans : ouvert dans mstsc")
    } else if o.azure_ad || o.remote_guard || o.restricted_admin {
        Some("authentification Azure AD, Remote Guard ou admin restreint : ouverte dans mstsc")
    } else if !o.vm_id.trim().is_empty() {
        Some("console Hyper-V : ouverte dans mstsc")
    } else if !o.kdc_proxy.trim().is_empty() {
        Some("proxy KDC : ouvert dans mstsc")
    } else {
        None
    }
}

#[derive(Clone, PartialEq, Debug)]
enum State {
    /// Contrôle pas encore créé (on attend la taille de la zone).
    Waiting,
    Connecting,
    Connected,
    Closed(String),
    Failed(String),
}

pub struct RdpHost {
    entry: Entry,
    password: Option<Zeroizing<String>>,
    child: Option<HWND>,
    control: Option<IDispatch>,
    state: State,
    was_connected: bool,
    started: Instant,
    last_poll: Instant,
    /// Taille de bureau demandée (pixels) et moment du dernier changement de zone.
    desktop: (u32, u32),
    resize_since: Option<(Instant, (u32, u32))>,
    /// Dernière image où l'onglet a été dessiné : sinon la fenêtre est masquée.
    pub shown_frame: u64,
}

impl RdpHost {
    pub fn new(entry: Entry, password: Option<Zeroizing<String>>) -> Self {
        Self {
            entry,
            password,
            child: None,
            control: None,
            state: State::Waiting,
            was_connected: false,
            started: Instant::now(),
            last_poll: Instant::now(),
            desktop: (0, 0),
            resize_since: None,
            shown_frame: 0,
        }
    }

    /// Connexion en cours (la capture d'écran attend son issue).
    pub fn connecting(&self) -> bool {
        matches!(self.state, State::Waiting | State::Connecting)
    }

    /// Contrôle créé : la connexion avance même onglet masqué.
    pub fn launched(&self) -> bool {
        self.state != State::Waiting
    }

    /// Déconnectée ou en échec.
    pub fn ended(&self) -> bool {
        matches!(self.state, State::Closed(_) | State::Failed(_))
    }

    pub fn hide(&self) {
        if let Some(h) = self.child {
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }

    fn destroy(&mut self) {
        if let Some(c) = self.control.take() {
            let _ = call(&c, "Disconnect", &mut []);
        }
        if let Some(h) = self.child.take() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    /// Dessine l'onglet et place la fenêtre du contrôle par-dessus.
    pub fn ui(&mut self, ui: &mut egui::Ui, parent: Option<isize>, blocked: bool) {
        let p = theme::palette(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(0x10, 0x12, 0x16));
        self.shown_frame = ui.ctx().cumulative_frame_nr();
        let ppp = ui.ctx().pixels_per_point();
        let px = |v: f32| (v * ppp).round() as i32;
        let (x, y, wd, ht) = (px(rect.left()), px(rect.top()), px(rect.width()).max(1), px(rect.height()).max(1));
        let want = (even(wd as u32), even(ht as u32));

        // Message sous la fenêtre (visible tant qu'elle n'est pas affichée).
        let host = self.entry.host.clone();
        let mut reconnect = false;
        match &self.state {
            State::Closed(msg) | State::Failed(msg) => {
                let msg = msg.clone();
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(40.0)));
                child.vertical_centered(|ui| {
                    ui.add_space(rect.height() * 0.25);
                    ui.label(RichText::new(&msg).size(16.0).color(p.text));
                    ui.add_space(theme::SPACE_M);
                    if theme::primary_button(ui, theme::ic::PLAY, "Reconnecter").clicked() {
                        reconnect = true;
                    }
                });
            }
            _ => {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("Connexion à {host}…"),
                    egui::FontId::proportional(15.0),
                    p.muted,
                );
            }
        }
        if reconnect {
            self.destroy();
            self.state = State::Waiting;
            self.was_connected = false;
        }

        if self.state == State::Waiting {
            match parent {
                Some(parent) if wd > 50 && ht > 50 => {
                    self.desktop = want;
                    match self.create(HWND(parent as *mut c_void), x, y, wd, ht) {
                        Ok(()) => {
                            self.state = State::Connecting;
                            self.started = Instant::now();
                        }
                        Err(e) => {
                            self.destroy();
                            self.state = State::Failed(format!("Impossible d'ouvrir le bureau intégré : {e}"));
                        }
                    }
                }
                _ => {}
            }
        }

        if let Some(h) = self.child {
            let live = matches!(self.state, State::Connecting | State::Connected);
            unsafe {
                let _ = SetWindowPos(h, None, x, y, wd, ht, SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = ShowWindow(h, if blocked || !live { SW_HIDE } else { SW_SHOWNA });
            }
        }

        // État de la connexion, relu régulièrement (pas d'abonnement aux événements COM).
        if self.last_poll.elapsed() >= Duration::from_millis(400) {
            self.last_poll = Instant::now();
            self.poll();
        }
        if self.state == State::Connected {
            self.track_resize(want, ppp);
        }
        // Connecté, le bureau se dessine seul : on ne surveille que la déconnexion et la taille.
        let wait = match self.state {
            State::Connected if self.resize_since.is_none() => 1000,
            State::Closed(_) | State::Failed(_) => return,
            _ => 400,
        };
        ui.ctx().request_repaint_after(Duration::from_millis(wait));
    }

    /// Relit l'état d'un bureau dont l'onglet n'est pas dessiné.
    pub fn poll_hidden(&mut self) {
        if self.last_poll.elapsed() >= Duration::from_secs(4) {
            self.last_poll = Instant::now();
            self.poll();
        }
    }

    fn poll(&mut self) {
        let Some(c) = self.control.as_ref() else { return };
        let Ok(v) = get(c, "Connected") else { return };
        let connected = variant_i32(&v).unwrap_or(0);
        match (connected, &self.state) {
            (1, State::Connecting) => {
                self.state = State::Connected;
                self.was_connected = true;
                if std::env::args().any(|a| a == "--connect") {
                    eprintln!("rdp : connecté à {}", self.entry.host);
                }
            }
            (0, State::Connected) | (0, State::Connecting) if self.started.elapsed() > Duration::from_secs(2) => {
                let reason = get(c, "ExtendedDisconnectReason").ok().and_then(|v| variant_i32(&v)).unwrap_or(0);
                let what = if self.was_connected { "Session fermée" } else { "Connexion impossible" };
                let msg = if reason > 0 { format!("{what} (code {reason})") } else { what.to_string() };
                self.state = if self.was_connected { State::Closed(msg) } else { State::Failed(msg) };
                self.destroy();
            }
            _ => {}
        }
    }

    /// Adapte la résolution du bureau distant à la zone, 0,5 s après le dernier changement.
    fn track_resize(&mut self, want: (u32, u32), ppp: f32) {
        if want == self.desktop {
            self.resize_since = None;
            return;
        }
        match self.resize_since {
            Some((t, size)) if size == want && t.elapsed() >= Duration::from_millis(500) => {
                if let Some(c) = self.control.as_ref() {
                    let scale = ((ppp * 100.0).round() as i32).clamp(100, 500);
                    let mut args = [v_i4(want.0 as i32), v_i4(want.1 as i32), v_i4(0), v_i4(0), v_i4(0), v_i4(scale), v_i4(100)];
                    let _ = call(c, "UpdateSessionDisplaySettings", &mut args);
                }
                self.desktop = want;
                self.resize_since = None;
            }
            Some((_, size)) if size == want => {}
            _ => self.resize_since = Some((Instant::now(), want)),
        }
    }

    fn create(&mut self, parent: HWND, x: i32, y: i32, wd: i32, ht: i32) -> Result<(), String> {
        let atl = Atl::load()?;
        let mut last = String::from("contrôle introuvable");
        for clsid in CLSIDS {
            let name: Vec<u16> = clsid.encode_utf16().chain(Some(0)).collect();
            let child = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("AtlAxWin"),
                    PCWSTR(name.as_ptr()),
                    WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                    x,
                    y,
                    wd,
                    ht,
                    Some(parent),
                    None,
                    None,
                    None,
                )
            };
            let Ok(child) = child else { continue };
            match atl.control(child) {
                Ok(c) => {
                    self.child = Some(child);
                    self.control = Some(c);
                    break;
                }
                Err(e) => {
                    last = e;
                    unsafe {
                        let _ = DestroyWindow(child);
                    }
                }
            }
        }
        if self.control.is_none() {
            return Err(last);
        }
        self.configure().map_err(|e| format!("réglages refusés : {e}"))?;
        call(self.control.as_ref().unwrap(), "Connect", &mut []).map_err(|e| format!("Connect : {e}"))?;
        Ok(())
    }

    fn configure(&mut self) -> windows::core::Result<()> {
        let c = self.control.clone().expect("contrôle créé");
        let e = &self.entry;
        put(&c, "Server", v_str(&e.host))?;
        if !e.username.trim().is_empty() {
            let (domain, user) = split_user(&e.username, &e.domain);
            put(&c, "UserName", v_str(&user))?;
            if !domain.is_empty() {
                put(&c, "Domain", v_str(&domain))?;
            }
        }
        put(&c, "DesktopWidth", v_i4(self.desktop.0 as i32))?;
        put(&c, "DesktopHeight", v_i4(self.desktop.1 as i32))?;

        let lines = rdpfile::file_bytes(e)
            .ok()
            .and_then(|b| rdpfile::RdpDoc::parse(&b).ok())
            .map(|d| d.lines().map(str::to_string).collect::<Vec<_>>())
            .unwrap_or_default();
        let val = |key: &str| -> Option<String> {
            lines.iter().find_map(|l| rdpfile::split_prop(l).filter(|(k, _, _)| k.eq_ignore_ascii_case(key)).map(|(_, _, v)| v.to_string()))
        };
        let int = |key: &str| val(key).and_then(|v| v.trim().parse::<i32>().ok());

        if let Some(bpp) = int("session bpp") {
            let _ = put(&c, "ColorDepth", v_i4(bpp));
        }
        let adv = first_object(&c, &["AdvancedSettings9", "AdvancedSettings8", "AdvancedSettings7", "AdvancedSettings2"])?;
        let _ = put(&adv, "RDPPort", v_i4(e.port as i32));
        if let Some(pw) = self.password.as_ref() {
            put(&adv, "ClearTextPassword", v_str(pw))?;
        }
        let _ = put(&adv, "EnableCredSspSupport", v_bool(int("enablecredsspsupport").unwrap_or(1) != 0));
        if let Some(v) = int("authentication level") {
            let _ = put(&adv, "AuthenticationLevel", v_i4(v));
        }
        let _ = put(&adv, "ConnectToAdministerServer", v_bool(int("administrative session").unwrap_or(0) != 0));
        let _ = put(&adv, "SmartSizing", v_bool(true));
        let _ = put(&adv, "RedirectDrives", v_bool(val("drivestoredirect").is_some_and(|v| !v.trim().is_empty())));
        let _ = put(&adv, "RedirectPrinters", v_bool(int("redirectprinters").unwrap_or(0) != 0));
        let _ = put(&adv, "RedirectPorts", v_bool(int("redirectcomports").unwrap_or(0) != 0));
        let _ = put(&adv, "RedirectSmartCards", v_bool(int("redirectsmartcards").unwrap_or(0) != 0));
        let _ = put(&adv, "RedirectClipboard", v_bool(int("redirectclipboard").unwrap_or(1) != 0));
        let _ = put(&adv, "AudioCaptureRedirectionMode", v_bool(int("audiocapturemode").unwrap_or(0) != 0));
        let _ = put(&adv, "EnableAutoReconnect", v_bool(int("autoreconnection enabled").unwrap_or(1) != 0));
        if let Some(v) = int("bitmapcachepersistenable") {
            let _ = put(&adv, "BitmapPersistence", v_i4(v));
        }
        if let Some(v) = int("compression") {
            let _ = put(&adv, "Compression", v_i4(v));
        }
        if let Some(v) = int("connection type") {
            let _ = put(&adv, "NetworkConnectionType", v_i4(v));
        }
        if let Some(v) = val("loadbalanceinfo").filter(|v| !v.is_empty()) {
            let _ = put(&adv, "LoadBalanceInfo", v_str(&v));
        }
        let _ = put(&adv, "allowBackgroundInput", v_i4(1));
        let _ = put(&adv, "ContainerHandledFullScreen", v_i4(1));
        let _ = put(&adv, "EnableWindowsKey", v_i4(1));

        if let Ok(sec) = first_object(&c, &["SecuredSettings3", "SecuredSettings2"]) {
            if let Some(v) = int("audiomode") {
                let _ = put(&sec, "AudioRedirectionMode", v_i4(v));
            }
            if let Some(v) = int("keyboardhook") {
                let _ = put(&sec, "KeyboardHookMode", v_i4(v));
            }
            if let Some(v) = val("alternate shell").filter(|v| !v.is_empty()) {
                let _ = put(&sec, "StartProgram", v_str(&v));
            }
            if let Some(v) = val("shell working directory").filter(|v| !v.is_empty()) {
                let _ = put(&sec, "WorkDir", v_str(&v));
            }
        }

        if let Some(gw) = val("gatewayhostname").filter(|v| !v.trim().is_empty()) {
            let ts = first_object(&c, &["TransportSettings4", "TransportSettings3", "TransportSettings2", "TransportSettings"])?;
            put(&ts, "GatewayHostname", v_str(&gw))?;
            put(&ts, "GatewayUsageMethod", v_i4(int("gatewayusagemethod").unwrap_or(1)))?;
            let _ = put(&ts, "GatewayProfileUsageMethod", v_i4(1));
            if let Some(v) = int("gatewaycredentialssource") {
                let _ = put(&ts, "GatewayCredsSource", v_i4(v));
            }
            if let Some(v) = int("promptcredentialonce") {
                let _ = put(&ts, "GatewayCredSharing", v_i4(v));
            }
        }

        // Sans mot de passe enregistré, le contrôle demande les identifiants lui-même.
        if self.password.is_none() {
            allow_credential_prompt(&c);
        }
        Ok(())
    }
}

impl Drop for RdpHost {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn even(v: u32) -> u32 {
    (v.clamp(200, 8192)) & !1
}

/// `DOMAINE\user` ou `user@domaine` restent tels quels ; sinon le domaine de la fiche.
fn split_user(user: &str, domain: &str) -> (String, String) {
    if user.contains('\\') || user.contains('@') {
        (String::new(), user.to_string())
    } else {
        (domain.trim().to_string(), user.to_string())
    }
}

// ---------- Hôte ATL ----------

type AxWinInit = unsafe extern "system" fn() -> BOOL;
type AxGetControl = unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT;

struct Atl {
    get_control: AxGetControl,
}

impl Atl {
    fn load() -> Result<Self, String> {
        unsafe {
            // L'appartement du fil d'interface est déjà initialisé par winit (OLE) ; l'appel est sans effet dans ce cas.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let lib = LoadLibraryW(w!("atl.dll")).map_err(|e| format!("atl.dll : {e}"))?;
            let init = GetProcAddress(lib, s!("AtlAxWinInit")).ok_or("AtlAxWinInit absent")?;
            let get = GetProcAddress(lib, s!("AtlAxGetControl")).ok_or("AtlAxGetControl absent")?;
            let init: AxWinInit = std::mem::transmute(init);
            if !init().as_bool() {
                return Err("AtlAxWinInit a échoué".into());
            }
            Ok(Self { get_control: std::mem::transmute::<unsafe extern "system" fn() -> isize, AxGetControl>(get) })
        }
    }

    fn control(&self, child: HWND) -> Result<IDispatch, String> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        unsafe {
            (self.get_control)(child, &mut raw).ok().map_err(|e| e.to_string())?;
            if raw.is_null() {
                return Err("contrôle RDP non créé".into());
            }
            let unk = windows::core::IUnknown::from_raw(raw);
            unk.cast::<IDispatch>().map_err(|e| e.to_string())
        }
    }
}

// ---------- IDispatch ----------

fn dispid(d: &IDispatch, name: &str) -> windows::core::Result<i32> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0i32;
    unsafe { d.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0x0400, &mut id)? };
    Ok(id)
}

fn invoke(d: &IDispatch, name: &str, flags: DISPATCH_FLAGS, args: &mut [VARIANT], out: Option<&mut VARIANT>) -> windows::core::Result<()> {
    let id = dispid(d, name)?;
    let mut named = DISPID_PROPERTYPUT;
    // Les arguments IDispatch sont passés dans l'ordre inverse.
    args.reverse();
    let params = DISPPARAMS {
        rgvarg: if args.is_empty() { std::ptr::null_mut() } else { args.as_mut_ptr() },
        rgdispidNamedArgs: if flags == DISPATCH_PROPERTYPUT { &mut named } else { std::ptr::null_mut() },
        cArgs: args.len() as u32,
        cNamedArgs: u32::from(flags == DISPATCH_PROPERTYPUT),
    };
    let r = unsafe { d.Invoke(id, &GUID::zeroed(), 0x0400, flags, &params, out.map(|o| o as *mut VARIANT), None, None) };
    for a in args.iter_mut() {
        unsafe {
            let _ = VariantClear(a);
        }
    }
    r
}

fn put(d: &IDispatch, name: &str, v: VARIANT) -> windows::core::Result<()> {
    invoke(d, name, DISPATCH_PROPERTYPUT, &mut [v], None)
}

fn get(d: &IDispatch, name: &str) -> windows::core::Result<VARIANT> {
    let mut out = empty();
    invoke(d, name, DISPATCH_PROPERTYGET, &mut [], Some(&mut out))?;
    Ok(out)
}

fn call(d: &IDispatch, name: &str, args: &mut [VARIANT]) -> windows::core::Result<()> {
    let mut out = empty();
    let r = invoke(d, name, DISPATCH_METHOD, args, Some(&mut out));
    unsafe {
        let _ = VariantClear(&mut out);
    }
    r
}

/// Premier sous-objet disponible (les noms changent avec la version du contrôle).
fn first_object(d: &IDispatch, names: &[&str]) -> windows::core::Result<IDispatch> {
    let mut last = windows::core::Error::empty();
    for n in names {
        match get(d, n) {
            Ok(mut v) => {
                let obj = unsafe {
                    let inner = &v.Anonymous.Anonymous;
                    if inner.vt == VT_DISPATCH {
                        (*inner.Anonymous.pdispVal).clone()
                    } else {
                        None
                    }
                };
                unsafe {
                    let _ = VariantClear(&mut v);
                }
                if let Some(o) = obj {
                    return Ok(o);
                }
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn empty() -> VARIANT {
    // SAFETY : un VARIANT tout à zéro est VT_EMPTY.
    unsafe { std::mem::zeroed() }
}

fn with(vt: VARENUM, set: impl FnOnce(&mut windows::Win32::System::Variant::VARIANT_0_0_0)) -> VARIANT {
    let mut v = empty();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = vt;
        set(&mut inner.Anonymous);
    }
    v
}

fn v_i4(i: i32) -> VARIANT {
    with(VT_I4, |u| u.lVal = i)
}

fn v_bool(b: bool) -> VARIANT {
    with(VT_BOOL, |u| u.boolVal = VARIANT_BOOL(if b { -1 } else { 0 }))
}

fn v_str(s: &str) -> VARIANT {
    with(VT_BSTR, |u| u.bstrVal = ManuallyDrop::new(BSTR::from(s)))
}

fn variant_i32(v: &VARIANT) -> Option<i32> {
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_I4 => Some(inner.Anonymous.lVal),
            VT_I2 => Some(inner.Anonymous.iVal as i32),
            VT_BOOL => Some(inner.Anonymous.boolVal.0 as i32),
            _ => None,
        }
    }
}

// ---------- Interfaces non scriptables ----------

/// IMsRdpClientNonScriptable3 et 5 : autorise le contrôle à demander les identifiants.
/// Ces interfaces ne passent pas par IDispatch : appel direct dans la table virtuelle,
/// à l'emplacement vérifié par le test `emplacements_vtable` contre la bibliothèque de types.
const IID_NS3: GUID = GUID::from_u128(0xB3378D90_0728_45C7_8ED7_B6159FB92219);
const IID_NS5: GUID = GUID::from_u128(0x4F6996D5_D7B1_412C_B0FF_063718566907);
const SLOT_PROMPT_FOR_CREDENTIALS: usize = 19;
const SLOT_ALLOW_PROMPTING: usize = 63;

fn allow_credential_prompt(c: &IDispatch) {
    type PutBool = unsafe extern "system" fn(*mut c_void, VARIANT_BOOL) -> HRESULT;
    for (iid, slot) in [(IID_NS3, SLOT_PROMPT_FOR_CREDENTIALS), (IID_NS5, SLOT_ALLOW_PROMPTING)] {
        let mut raw: *mut c_void = std::ptr::null_mut();
        unsafe {
            if c.query(&iid, &mut raw).is_err() || raw.is_null() {
                continue;
            }
            let vtbl = *(raw as *const *const usize);
            let f: PutBool = std::mem::transmute(*vtbl.add(slot));
            let _ = f(raw, VARIANT_BOOL(-1));
            let unk = windows::core::IUnknown::from_raw(raw);
            drop(unk);
        }
    }
}

// ---------- Fenêtre principale ----------

/// Fenêtre principale de Hublot (fil d'interface), parente des bureaux intégrés.
pub fn main_window() -> Option<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut buf = [0u16; 64];
            let n = GetWindowTextW(h, &mut buf);
            if IsWindowVisible(h).as_bool() && String::from_utf16_lossy(&buf[..n.max(0) as usize]).starts_with("Hublot") {
                *(l.0 as *mut isize) = h.0 as isize;
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut found: isize = 0;
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(&mut found as *mut isize as isize));
    }
    (found != 0).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{ITypeInfo, INVOKE_PROPERTYPUT};
    use windows::Win32::System::Ole::LoadTypeLib;

    fn slot(info: &ITypeInfo, name: &str) -> Option<usize> {
        unsafe {
            let attr = info.GetTypeAttr().ok()?;
            let count = (*attr).cFuncs;
            info.ReleaseTypeAttr(attr);
            for i in 0..count as u32 {
                let fd = info.GetFuncDesc(i).ok()?;
                let mut n = BSTR::new();
                let _ = info.GetDocumentation((*fd).memid, Some(&mut n), None, std::ptr::null_mut(), None);
                let hit = n == name && (*fd).invkind == INVOKE_PROPERTYPUT;
                let off = (*fd).oVft as usize;
                info.ReleaseFuncDesc(fd);
                if hit {
                    return Some(off / std::mem::size_of::<usize>());
                }
            }
            None
        }
    }

    #[test]
    fn emplacements_vtable() {
        let Ok(lib) = (unsafe { LoadTypeLib(w!("mstscax.dll")) }) else {
            eprintln!("mstscax.dll absent : test ignoré");
            return;
        };
        let ns3 = unsafe { lib.GetTypeInfoOfGuid(&IID_NS3) }.expect("NonScriptable3");
        assert_eq!(slot(&ns3, "PromptForCredentials"), Some(SLOT_PROMPT_FOR_CREDENTIALS));
        let ns5 = unsafe { lib.GetTypeInfoOfGuid(&IID_NS5) }.expect("NonScriptable5");
        assert_eq!(slot(&ns5, "AllowPromptingForCredentials"), Some(SLOT_ALLOW_PROMPTING));
    }

    #[test]
    fn utilisateur_et_domaine() {
        assert_eq!(split_user("bob", "CORP"), ("CORP".into(), "bob".into()));
        assert_eq!(split_user("CORP\\bob", "X"), (String::new(), "CORP\\bob".into()));
        assert_eq!(split_user("bob@corp.fr", ""), (String::new(), "bob@corp.fr".into()));
        assert_eq!(even(1281), 1280);
        assert_eq!(even(50), 200);
    }
}
