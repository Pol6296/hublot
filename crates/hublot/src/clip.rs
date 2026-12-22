//! Mot de passe au presse-papiers : hors de l'historique Windows (Win+V) et de
//! sa synchronisation, puis effacé, sauf si autre chose a été copié entre-temps.
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use zeroize::{Zeroize, Zeroizing};

const CF_UNICODETEXT: u32 = 13;

/// Presse-papiers ouvert ; refermé quand il est lâché.
struct Open;

impl Open {
    fn new() -> Option<Self> {
        // Un autre programme peut le tenir un instant.
        for _ in 0..10 {
            // SAFETY : fermé par `Drop`.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY : ouvert par `new`.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn put(format: u32, bytes: &[u8]) -> windows::core::Result<()> {
    // SAFETY : le bloc a la taille copiée ; Windows en devient propriétaire.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let p = GlobalLock(mem).cast::<u8>();
        if p.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(mem);
        SetClipboardData(format, Some(HANDLE(mem.0)))?;
    }
    Ok(())
}

/// Copie un secret ; `false` si le presse-papiers est resté indisponible.
pub fn copy_secret(text: &str) -> bool {
    let Some(_open) = Open::new() else { return false };
    let wide: Zeroizing<Vec<u8>> = Zeroizing::new(text.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect());
    // SAFETY : presse-papiers ouvert.
    if unsafe { EmptyClipboard() }.is_err() || put(CF_UNICODETEXT, &wide).is_err() {
        return false;
    }
    // Formats documentés par Windows pour rester hors de l'historique et du nuage.
    let flags: [PCWSTR; 3] =
        [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")];
    for name in flags {
        // SAFETY : chaîne constante terminée par un zéro.
        let _ = put(unsafe { RegisterClipboardFormatW(name) }, &0u32.to_le_bytes());
    }
    true
}

fn text() -> Option<Zeroizing<String>> {
    // SAFETY : presse-papiers ouvert par l'appelant ; lecture bornée par la taille du bloc.
    unsafe {
        let mem = HGLOBAL(GetClipboardData(CF_UNICODETEXT).ok()?.0);
        let p = GlobalLock(mem).cast::<u16>();
        if p.is_null() {
            return None;
        }
        let all = std::slice::from_raw_parts(p, GlobalSize(mem) / 2);
        let mut units = all.iter().copied().take_while(|c| *c != 0).collect::<Vec<u16>>();
        let _ = GlobalUnlock(mem);
        let s = Zeroizing::new(String::from_utf16_lossy(&units));
        units.zeroize();
        Some(s)
    }
}

/// Vide le presse-papiers s'il contient encore ce secret.
pub fn clear_secret(secret: &str) {
    let Some(_open) = Open::new() else { return };
    if text().is_some_and(|t| *t == secret) {
        // SAFETY : presse-papiers ouvert.
        unsafe {
            let _ = EmptyClipboard();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowStationW(name: *const u16, flags: u32, access: u32, sa: *const u8) -> isize;
        fn SetProcessWindowStation(station: isize) -> i32;
    }

    /// Le presse-papiers appartient à la « station » Windows : le test se relance
    /// dans la sienne, pour ne jamais toucher à celui de l'utilisateur.
    #[test]
    fn secret_efface_sauf_si_remplace() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "clip::tests::dans_sa_station"])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && log.contains("1 passed"), "{log}");
    }

    #[test]
    #[ignore = "lancé par secret_efface_sauf_si_remplace"]
    fn dans_sa_station() {
        // SAFETY : station anonyme, propre à ce processus.
        let isolated = unsafe {
            let s = CreateWindowStationW(std::ptr::null(), 0, 0x37F, std::ptr::null());
            s != 0 && SetProcessWindowStation(s) != 0
        };
        assert!(isolated, "station isolée refusée : rien n'est copié");
        let read = || Open::new().and_then(|_o| text()).map(|t| t.to_string());
        assert!(copy_secret("fictif-é-1"));
        assert_eq!(read().as_deref(), Some("fictif-é-1"));
        clear_secret("fictif-é-1");
        assert_eq!(read(), None, "effacé");
        // L'utilisateur a copié autre chose : on n'y touche pas.
        assert!(copy_secret("autre texte"));
        clear_secret("fictif-é-1");
        assert_eq!(read().as_deref(), Some("autre texte"));
    }
}
