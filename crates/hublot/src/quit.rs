//! Fin de Hublot, sans jamais retirer une DLL de la mémoire.
//!
//! wgpu charge les pilotes de toutes les puces du PC (Vulkan, Direct3D, OpenGL) et les décharge à la fermeture,
//! alors que des fils de ces pilotes tournent encore : certains plantent, surtout sur les PC à deux puces
//! (gfx-rs/wgpu 6571 et 7309). La fin ordinaire d'un programme prévient ensuite chaque DLL, et des DLL de
//! Windows 11 plantent à ce moment (electron/electron 53038). Chrome et Firefox évitent aussi ce passage.
use std::io::Write;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN};
use windows::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

/// Étape notée avant d'être faite : après un plantage, la dernière ligne du journal dit laquelle.
pub fn step(what: &str) {
    hublot_core::applog::info(&format!("Fermeture : {what}"));
}

/// Garde en mémoire jusqu'à la fin toutes les DLL déjà chargées. wgpu rend ses objets comme d'habitude,
/// seul le déchargement des pilotes n'a plus lieu.
pub fn keep_dlls() {
    let mut list = vec![HMODULE::default(); 1024];
    let (room, mut used) = (size_of_val(&list[..]) as u32, 0);
    // SAFETY : Windows écrit au plus `room` octets dans `list`.
    if !unsafe { K32EnumProcessModules(GetCurrentProcess(), list.as_mut_ptr(), room, &mut used) }.as_bool() {
        return;
    }
    list.truncate(used as usize / size_of::<HMODULE>());
    for m in list {
        // SAFETY : l'adresse n'est que comparée à celles des DLL chargées, jamais lue ici.
        let _ = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                PCWSTR(m.0.cast()),
                &mut HMODULE::default(),
            )
        };
    }
}

/// Arrête le programme sans prévenir les DLL. Tout doit déjà être enregistré.
pub fn now(code: u8) -> ! {
    let _ = std::io::stdout().flush();
    // SAFETY : ne vise que ce programme ; en cas de succès, l'appel ne revient pas.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), code.into()) };
    std::process::exit(code.into())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use windows::core::w;
    use windows::Win32::Foundation::FreeLibrary;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};

    /// Une DLL de Windows que rien d'autre n'utilise ici : chargée puis rendue, comme un pilote graphique.
    #[test]
    fn dll_rendue_mais_gardee() {
        let name = w!("midimap.dll");
        // SAFETY : chaque chargement est rendu une fois.
        unsafe {
            FreeLibrary(LoadLibraryW(name).unwrap()).unwrap();
            assert!(GetModuleHandleW(name).is_err(), "déchargée sans précaution");
            let dll = LoadLibraryW(name).unwrap();
            super::keep_dlls();
            FreeLibrary(dll).unwrap();
            assert!(GetModuleHandleW(name).is_ok(), "gardée");
        }
    }

    fn mark() -> Option<PathBuf> {
        std::env::var_os("HUBLOT_TEST_QUIT").map(PathBuf::from)
    }

    /// Lâché seulement par une fin ordinaire, au même moment que l'appel aux DLL.
    struct Told;

    impl Drop for Told {
        fn drop(&mut self) {
            let _ = std::fs::write(mark().unwrap(), b"");
        }
    }

    thread_local!(static TOLD: Told = const { Told });

    /// Lancé dans un autre processus par `aucune_dll_prevenue`.
    #[test]
    #[ignore = "arrête le programme"]
    fn enfant_qui_s_arrete() {
        if mark().is_none() {
            return;
        }
        TOLD.with(|_| ());
        if std::env::var_os("HUBLOT_TEST_PLAIN").is_some() {
            std::process::exit(7);
        }
        super::now(7);
    }

    #[test]
    fn aucune_dll_prevenue() {
        let dir = tempfile::tempdir().unwrap();
        for plain in [true, false] {
            let mark = dir.path().join(plain.to_string());
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child.args(["--ignored", "--exact", "quit::tests::enfant_qui_s_arrete"]).env("HUBLOT_TEST_QUIT", &mark);
            if plain {
                child.env("HUBLOT_TEST_PLAIN", "1");
            }
            assert_eq!(child.output().unwrap().status.code(), Some(7));
            assert_eq!(mark.exists(), plain, "fin ordinaire : {plain}");
        }
    }
}
