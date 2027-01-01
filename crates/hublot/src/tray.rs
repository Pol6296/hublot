//! Notifications de Windows : l'icône de Hublot près de l'heure, présente seulement quand elle a quelque chose à dire.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use eframe::egui;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, LoadIconW, RegisterClassW, IDI_APPLICATION, MSG, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_LBUTTONUP, WNDCLASSW,
};

const FROM_ICON: u32 = WM_APP + 1;

/// Fenêtre invisible qui reçoit les clics de l'icône ; 0 si Windows l'a refusée.
static WINDOW: OnceLock<isize> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
static SHOWN: AtomicBool = AtomicBool::new(false);
static CLICKED: AtomicBool = AtomicBool::new(false);

fn window() -> Option<HWND> {
    let raw = *WINDOW.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY : la classe et la fenêtre vivent autant que ce fil, qui traite leurs messages.
            unsafe {
                let class = WNDCLASSW { lpfnWndProc: Some(on_message), lpszClassName: w!("HublotAvis"), ..Default::default() };
                RegisterClassW(&class);
                let made =
                    CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, None, None);
                let _ = tx.send(made.map_or(0, |h| h.0 as isize));
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    DispatchMessageW(&msg);
                }
            }
        });
        rx.recv().unwrap_or(0)
    });
    (raw != 0).then_some(HWND(raw as *mut _))
}

unsafe extern "system" fn on_message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == FROM_ICON && [NIN_BALLOONUSERCLICK, WM_LBUTTONUP].contains(&(lp.0 as u32)) {
        CLICKED.store(true, Ordering::Relaxed);
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
    }
    DefWindowProcW(h, msg, wp, lp)
}

/// Texte pour un champ de taille fixe : coupé entre deux caractères, toujours terminé par un zéro.
fn wide<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0u16; N];
    let mut at = 0;
    for c in text.chars() {
        let mut buf = [0u16; 2];
        let units = c.encode_utf16(&mut buf);
        if at + units.len() >= N {
            break;
        }
        out[at..at + units.len()].copy_from_slice(units);
        at += units.len();
    }
    out
}

/// Affiche une notification de Windows. `false` si Windows la refuse.
pub fn show(ctx: &egui::Context, title: &str, text: &str, warning: bool) -> bool {
    let _ = CTX.set(ctx.clone());
    let Some(window) = window() else { return false };
    // SAFETY : la structure est remplie ici et Windows la copie pendant l'appel.
    unsafe {
        // Icône numéro 1 de l'exe.
        let icon = GetModuleHandleW(None)
            .and_then(|m| LoadIconW(Some(m.into()), PCWSTR(std::ptr::without_provenance(1))))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default();
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_INFO,
            uCallbackMessage: FROM_ICON,
            hIcon: icon,
            szTip: wide("Hublot"),
            szInfoTitle: wide(title),
            szInfo: wide(text),
            dwInfoFlags: if warning { NIIF_WARNING } else { NIIF_INFO },
            ..Default::default()
        };
        // L'icône a pu disparaître avec un redémarrage de l'Explorateur : on la remet.
        let done = Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() || Shell_NotifyIconW(NIM_ADD, &data).as_bool();
        SHOWN.store(done, Ordering::Relaxed);
        done
    }
}

/// Retire l'icône, si elle est là.
pub fn remove() {
    if !SHOWN.swap(false, Ordering::Relaxed) {
        return;
    }
    if let Some(window) = window() {
        let data = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: window, uID: 1, ..Default::default() };
        // SAFETY : structure valide pendant l'appel.
        unsafe { _ = Shell_NotifyIconW(NIM_DELETE, &data) };
    }
}

/// La notification ou l'icône vient d'être cliquée.
pub fn clicked() -> bool {
    CLICKED.swap(false, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn texte_coupe_et_termine() {
        assert_eq!(super::wide::<4>("abcdef"), [97, 98, 99, 0]);
        // Un caractère de deux unités n'est jamais coupé en deux.
        assert_eq!(super::wide::<4>("ab😀"), [97, 98, 0, 0]);
        assert_eq!(super::wide::<4>(""), [0; 4]);
    }
}
