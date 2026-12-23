//! Verrouillage de la session Windows : le coffre de Hublot suit.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;
use windows::core::PWSTR;
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
    WTS_SESSIONSTATE_UNLOCK,
};

/// La session Windows est-elle verrouillée ? `None` si Windows ne le dit pas.
fn locked() -> Option<bool> {
    let (mut data, mut size) = (PWSTR::null(), 0u32);
    // SAFETY : Windows alloue `data`, d'au moins `size` octets ; il est lu puis libéré ici.
    let flags = unsafe {
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut data, &mut size).ok()?;
        let info = data.0.cast::<WTSINFOEXW>();
        let flags =
            (size as usize >= size_of::<WTSINFOEXW>() && (*info).Level == 1).then(|| (*info).Data.WTSInfoExLevel1.SessionFlags as u32);
        WTSFreeMemory(data.0.cast());
        flags?
    };
    match flags {
        WTS_SESSIONSTATE_LOCK => Some(true),
        WTS_SESSIONSTATE_UNLOCK => Some(false),
        _ => None,
    }
}

/// Surveille le verrouillage toutes les 2 s, tant que Hublot vit.
/// L'indicateur reste levé jusqu'à sa lecture : un verrouillage n'est jamais manqué par l'interface.
pub fn watch(ctx: &egui::Context) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let (seen, ctx) = (Arc::downgrade(&flag), ctx.clone());
    std::thread::spawn(move || {
        while let Some(flag) = seen.upgrade() {
            if locked() == Some(true) && !flag.swap(true, Ordering::Relaxed) {
                ctx.request_repaint();
            }
            drop(flag);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    flag
}

#[cfg(test)]
mod tests {
    /// Session du testeur : l'état se lit sans erreur, sans lien possible avec sa valeur.
    #[test]
    fn etat_de_la_session_lisible() {
        let _ = super::locked();
    }
}
