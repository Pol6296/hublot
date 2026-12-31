//! Veille du PC empêchée tant que Hublot est ouvert.
//!
//! Sur un PC en « veille moderne », Windows s'endort dès que l'écran s'éteint ou que le capot se ferme :
//! empêcher la veille automatique ne suffit pas. Hublot garde donc l'écran allumé et neutralise, dans le
//! mode de gestion de l'alimentation actif, le capot, les boutons et l'extinction après verrouillage.
//! Les valeurs d'origine sont écrites sur le disque avant tout changement, puis remises à la fermeture,
//! à l'arrêt de Windows ou, après un plantage, au démarrage suivant.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use windows::core::{w, GUID};
use windows::Win32::Foundation::{LocalFree, HLOCAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerSetActiveScheme, PowerWriteACValueIndex,
    PowerWriteDCValueIndex, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ENDSESSION,
    WNDCLASSW,
};

const BUTTONS: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const LOCK_SCREEN: GUID = GUID::from_u128(0x8ec4b3a5_6868_48c2_be75_4f3044be88a7);
/// Capot, bouton d'alimentation, bouton de veille, écran éteint après verrouillage.
const SETTINGS: [(GUID, GUID); 4] = [
    (BUTTONS, GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936)),
    (BUTTONS, GUID::from_u128(0x7648efa3_dd9c_4e3e_b566_50f929386280)),
    (BUTTONS, GUID::from_u128(0x96996bc0_ad50_47ec_923b_6f41874dd9eb)),
    (VIDEO, LOCK_SCREEN),
];

/// Valeurs d'origine : (rang dans `SETTINGS`, sur secteur, valeur).
#[derive(Serialize, Deserialize)]
struct Saved {
    scheme: Uuid,
    values: Vec<(usize, bool, u32)>,
}

/// Cette valeur endort-elle le PC ? Un bouton réglé sur « Arrêter » garde son rôle.
fn sleeps(setting: usize, value: u32) -> bool {
    if SETTINGS[setting].1 == LOCK_SCREEN {
        value != 0
    } else {
        matches!(value, 1 | 2)
    }
}

fn active() -> Result<GUID> {
    let mut p = std::ptr::null_mut();
    // SAFETY : Windows alloue le GUID ; il est copié puis libéré ici.
    unsafe {
        PowerGetActiveScheme(None, &mut p).ok().context(tr!("mode d'alimentation illisible"))?;
        let g = *p;
        LocalFree(Some(HLOCAL(p.cast())));
        Ok(g)
    }
}

fn read(scheme: &GUID, i: usize, ac: bool) -> Option<u32> {
    let (group, setting) = &SETTINGS[i];
    let mut v = 0;
    // SAFETY : tous les pointeurs visent des valeurs vivantes.
    let code = unsafe {
        if ac {
            PowerReadACValueIndex(None, Some(scheme), Some(group), Some(setting), &mut v).0
        } else {
            PowerReadDCValueIndex(None, Some(scheme), Some(group), Some(setting), &mut v)
        }
    };
    (code == 0).then_some(v)
}

fn write(scheme: &GUID, i: usize, ac: bool, v: u32) -> bool {
    let (group, setting) = &SETTINGS[i];
    // SAFETY : tous les pointeurs visent des valeurs vivantes.
    unsafe {
        if ac {
            PowerWriteACValueIndex(None, scheme, Some(group), Some(setting), v).0 == 0
        } else {
            PowerWriteDCValueIndex(None, scheme, Some(group), Some(setting), v) == 0
        }
    }
}

/// Windows ne relit un mode d'alimentation que lorsqu'il est activé.
fn refresh(scheme: &GUID) {
    if active().is_ok_and(|a| a == *scheme) {
        // SAFETY : `scheme` est vivant.
        let _ = unsafe { PowerSetActiveScheme(None, Some(scheme)) };
    }
}

fn block(scheme: &GUID, file: &Path) -> Result<()> {
    // Reste d'un arrêt brutal : les vraies valeurs d'origine sont dans le fichier.
    unblock(file)?;
    let values: Vec<_> = (0..SETTINGS.len())
        .flat_map(|i| [(i, true), (i, false)])
        .filter_map(|(i, ac)| read(scheme, i, ac).filter(|v| sleeps(i, *v)).map(|v| (i, ac, v)))
        .collect();
    if values.is_empty() {
        return Ok(());
    }
    let saved = Saved { scheme: Uuid::from_u128(scheme.to_u128()), values };
    // Écriture durable : une coupure de courant ne doit pas perdre les valeurs d'origine.
    hublot_core::store::write_durable(&file.with_extension("json.tmp"), file, &serde_json::to_vec(&saved)?)
        .with_context(|| tr!("écriture de {}", file.display()))?;
    let refused = saved.values.iter().filter(|(i, ac, _)| !write(scheme, *i, *ac, 0)).count();
    refresh(scheme);
    // Une stratégie d'entreprise peut l'emporter : la valeur est relue.
    if refused > 0 || saved.values.iter().any(|(i, ac, _)| read(scheme, *i, *ac) != Some(0)) {
        bail!(tr!("Windows refuse de changer le capot ou les boutons ; ils peuvent encore endormir le PC"));
    }
    Ok(())
}

/// Remet les valeurs d'origine, sauf celles que l'utilisateur a changées entre-temps.
fn unblock(file: &Path) -> Result<()> {
    let Ok(raw) = std::fs::read(file) else { return Ok(()) };
    // Illisible : rien à en tirer, et le garder bloquerait chaque démarrage.
    let Ok(saved) = serde_json::from_slice::<Saved>(&raw) else {
        return std::fs::remove_file(file).with_context(|| tr!("suppression de {}", file.display()));
    };
    let scheme = GUID::from_u128(saved.scheme.as_u128());
    let mut ok = true;
    for (i, ac, v) in saved.values.into_iter().filter(|(i, ..)| *i < SETTINGS.len()) {
        if read(&scheme, i, ac) == Some(0) {
            ok &= write(&scheme, i, ac, v);
        }
    }
    refresh(&scheme);
    if !ok {
        bail!(tr!("réglages du capot et des boutons non remis"));
    }
    std::fs::remove_file(file).with_context(|| tr!("suppression de {}", file.display()))
}

fn hold(on: bool) {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    // SAFETY : simple appel Win32 sans pointeur. L'état est porté par le fil de l'interface.
    unsafe { SetThreadExecutionState(flags) };
}

/// À côté du carnet : valeurs d'origine de Windows, le temps que Hublot les remplace.
pub fn file(db_path: &Path) -> PathBuf {
    db_path.with_file_name("veille.json")
}

/// Empêche ou rétablit la mise en veille. À appeler depuis le fil de l'interface.
pub fn set(on: bool, db_path: &Path) -> Result<()> {
    hold(on);
    let file = file(db_path);
    if on {
        let _ = FILE.set(file.clone());
        watch_shutdown();
        block(&active()?, &file)
    } else {
        unblock(&file)
    }
}

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// À l'arrêt de Windows, Hublot est coupé sans passer par sa fermeture : une fenêtre invisible est prévenue.
pub fn watch_shutdown() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| _ = std::thread::spawn(shutdown_window));
}

fn shutdown_window() {
    // SAFETY : la classe et la fenêtre vivent autant que ce fil, qui traite leurs messages.
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(on_message), lpszClassName: w!("HublotVeille"), ..Default::default() };
        RegisterClassW(&class);
        let _ = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, None, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn on_message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ENDSESSION && wp.0 != 0 {
        if let Some(f) = FILE.get() {
            let _ = unblock(f);
        }
        hublot_core::applog::info("Windows s'arrête ou ferme la session");
        hublot_core::applog::stop();
    }
    DefWindowProcW(h, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Power::{PowerDeleteScheme, PowerDuplicateScheme};

    /// Windows renvoie l'état précédent du fil : on y lit ce que `hold` a posé.
    #[test]
    fn ecran_et_systeme_gardes_puis_rendus() {
        hold(true);
        let all = ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED;
        // SAFETY : simple appel Win32 sans pointeur.
        assert_eq!(unsafe { SetThreadExecutionState(all) }, all);
        hold(false);
        assert_eq!(unsafe { SetThreadExecutionState(ES_CONTINUOUS) }, ES_CONTINUOUS);
    }

    #[test]
    fn seules_les_valeurs_qui_endorment_changent() {
        assert!(sleeps(0, 1) && sleeps(1, 2) && sleeps(3, 30));
        assert!(!sleeps(0, 0) && !sleeps(1, 3) && !sleeps(3, 0));
    }

    #[test]
    fn fichier_abime_ignore() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("veille.json");
        std::fs::write(&file, b"{\"sch").unwrap();
        unblock(&file).unwrap();
        assert!(!file.exists());
        unblock(&file).unwrap();
    }

    /// Sur une copie du mode d'alimentation, jamais activée puis supprimée : les réglages du PC ne bougent pas.
    #[test]
    #[ignore = "écrit un mode d'alimentation temporaire dans Windows"]
    fn valeurs_neutralisees_puis_remises() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("veille.json");
        let before = active().unwrap();
        let mut p = std::ptr::null_mut();
        // SAFETY : Windows alloue le GUID de la copie ; il est lu puis libéré.
        let copy = unsafe {
            PowerDuplicateScheme(None, &before, &mut p).ok().unwrap();
            let g = *p;
            LocalFree(Some(HLOCAL(p.cast())));
            g
        };
        let all = |s: &GUID| (0..SETTINGS.len()).flat_map(|i| [read(s, i, true), read(s, i, false)]).collect::<Vec<_>>();
        let run = || -> Result<()> {
            for i in 0..3 {
                assert!(write(&copy, i, true, 1) && write(&copy, i, false, 2));
            }
            assert!(write(&copy, 1, true, 3) && write(&copy, 3, true, 30) && write(&copy, 3, false, 30));
            let origin = all(&copy);
            block(&copy, &file)?;
            assert_eq!(all(&copy), [0, 0, 3, 0, 0, 0, 0, 0].map(Some));
            // Arrêt brutal puis nouveau départ : les valeurs d'origine ne sont pas perdues.
            block(&copy, &file)?;
            unblock(&file)?;
            assert_eq!(all(&copy), origin);
            assert!(!file.exists());
            Ok(())
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
        // SAFETY : la copie vient d'être créée ici.
        assert_eq!(unsafe { PowerDeleteScheme(None, &copy) }.0, 0);
        assert_eq!(active().unwrap(), before);
        result.unwrap().unwrap();
    }
}
