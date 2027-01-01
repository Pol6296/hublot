//! Curseur de la souris : seulement celui qui aide.
use std::sync::atomic::{AtomicIsize, Ordering};

use eframe::egui::{self, CursorIcon};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{CallWindowProcW, SetWindowLongPtrW, GWLP_WNDPROC, WM_SETCURSOR, WNDPROC};

/// Windows n'a pas de main ouverte : il montre la croix fléchée au simple survol d'un onglet ou
/// d'une ligne déplaçable. Elle ne reste que pendant le déplacement.
pub fn calm(ctx: &egui::Context) {
    ctx.output_mut(|o| {
        if o.cursor_icon == CursorIcon::Grab {
            o.cursor_icon = CursorIcon::Default;
        }
    });
}

/// Souris dans la fenêtre de Hublot, demandée à Windows : egui ne la suit pas pendant un glissement de fichiers.
pub fn position(ctx: &egui::Context) -> Option<egui::Pos2> {
    use windows::Win32::{Foundation::POINT, Graphics::Gdi::ScreenToClient, UI::WindowsAndMessaging::GetCursorPos};
    let window = crate::rdp_embed::main_window()?;
    let mut at = POINT::default();
    // SAFETY : `at` vit pendant les deux appels.
    unsafe {
        GetCursorPos(&mut at).ok()?;
        ScreenToClient(HWND(window as *mut _), &mut at).ok().ok()?;
    }
    Some(egui::pos2(at.x as f32, at.y as f32) / ctx.pixels_per_point())
}

static BEFORE: AtomicIsize = AtomicIsize::new(0);

/// Sur un bureau RDP ou une page web, le curseur est à eux. Windows interroge d'abord la fenêtre
/// de Hublot, qui remettait à chaque mouvement son dernier curseur (souvent la flèche double du
/// séparateur tout juste traversé).
unsafe extern "system" fn proc(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_SETCURSOR && w.0 as isize != window.0 as isize {
        return LRESULT(0);
    }
    // SAFETY : `BEFORE` vient de `SetWindowLongPtrW` pour cette fenêtre ; à zéro, l'appel ne fait rien.
    unsafe {
        let before: WNDPROC = std::mem::transmute(BEFORE.load(Ordering::Acquire));
        CallWindowProcW(before, window, msg, w, l)
    }
}

/// À appeler une fois, depuis le fil de la fenêtre.
pub fn leave_to_children(window: isize) {
    if BEFORE.load(Ordering::Acquire) != 0 {
        return;
    }
    // SAFETY : fenêtre de ce fil ; aucun message ne peut arriver entre les deux lignes.
    let before = unsafe { SetWindowLongPtrW(HWND(window as *mut _), GWLP_WNDPROC, proc as *const () as isize) };
    BEFORE.store(before, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::*;

    static SET: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn like_winit(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if msg == WM_SETCURSOR {
            SET.fetch_add(1, Ordering::Relaxed);
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(h, msg, w, l) }
    }

    /// Le curseur d'une fenêtre posée dans Hublot n'est plus repris par Hublot.
    #[test]
    fn curseur_laisse_au_bureau_distant() {
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(like_winit), lpszClassName: w!("hublot-essai-curseur"), ..Default::default() };
            assert_ne!(RegisterClassW(&class), 0);
            let make = |parent: Option<HWND>, class, style| {
                CreateWindowExW(Default::default(), class, w!(""), style, 0, 0, 50, 50, parent, None, None, None).unwrap()
            };
            let top = make(None, w!("hublot-essai-curseur"), WS_OVERLAPPEDWINDOW);
            let child = make(Some(top), w!("STATIC"), WS_CHILD);
            let over = |target: HWND| {
                let at = LPARAM((HTCLIENT | WM_MOUSEMOVE << 16) as isize);
                SendMessageW(target, WM_SETCURSOR, Some(WPARAM(target.0 as usize)), Some(at));
                SET.swap(0, Ordering::Relaxed)
            };
            assert_eq!(over(child), 1, "sans correction, Hublot remet son curseur");
            leave_to_children(top.0 as isize);
            assert_eq!(over(child), 0);
            assert_eq!(over(top), 1, "le sien reste le sien");
            let _ = DestroyWindow(top);
        }
    }

    #[test]
    fn pas_de_croix_au_survol() {
        let ctx = egui::Context::default();
        for (asked, kept) in [(CursorIcon::Grab, CursorIcon::Default), (CursorIcon::ResizeHorizontal, CursorIcon::ResizeHorizontal)] {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                ui.ctx().set_cursor_icon(asked);
                calm(ui.ctx());
            });
            out.textures_delta.clear();
            assert_eq!(out.platform_output.cursor_icon, kept);
        }
    }
}
