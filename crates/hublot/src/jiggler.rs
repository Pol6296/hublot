//! Agitateur de souris : tant que la fenêtre de la session mstsc est au
//! premier plan, déplace la souris d'un pixel aller-retour toutes les N s,
//! pour éviter la mise en veille de la session distante. S'arrête de
//! lui-même à la fermeture de mstsc.
use std::process::Child;
use std::time::Duration;

/// Bloque le thread appelant jusqu'à la fin du processus `child`.
pub fn run(mut child: Child, interval_secs: u32) {
    let pid = child.id();
    let interval = Duration::from_secs(u64::from(interval_secs.max(1)));
    loop {
        // Attente découpée en pas d'une seconde pour s'arrêter vite.
        let mut waited = Duration::ZERO;
        while waited < interval {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
            waited += Duration::from_secs(1);
        }
        if win::foreground_pid() == Some(pid) {
            win::nudge();
        }
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    const INPUT_MOUSE: u32 = 0;
    const MOUSEEVENTF_MOVE: u32 = 0x0001;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    /// `INPUT` de Win32 limité à la variante souris (la plus grande de l'union).
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Input {
        kind: u32,
        mi: MouseInput,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
    }

    /// Processus propriétaire de la fenêtre au premier plan.
    pub fn foreground_pid() -> Option<u32> {
        // SAFETY : appels Win32 sans précondition ; `pid` est un u32 valide.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (pid != 0).then_some(pid)
        }
    }

    /// Déplacement relatif +1 px puis −1 px : le pointeur revient à sa place.
    pub fn nudge() {
        let mv = |dx| Input {
            kind: INPUT_MOUSE,
            mi: MouseInput { dx, dy: 0, mouse_data: 0, flags: MOUSEEVENTF_MOVE, time: 0, extra_info: 0 },
        };
        let inputs = [mv(1), mv(-1)];
        // SAFETY : tableau local de 2 `Input` au format attendu par SendInput.
        unsafe {
            SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<Input>() as i32);
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn foreground_pid() -> Option<u32> {
        None
    }
    pub fn nudge() {}
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn input_has_win32_size() {
        // sizeof(INPUT) : 40 octets en 64 bits, 28 en 32 bits.
        let expected = if cfg!(target_pointer_width = "64") { 40 } else { 28 };
        assert_eq!(std::mem::size_of::<super::win::Input>(), expected);
    }
}
