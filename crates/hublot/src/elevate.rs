//! Règle une carte réseau avec les droits d'administrateur, sans les donner à Hublot.
//!
//! Hublot relance son propre programme par « runas », avec [`FLAG`] et une demande faite seulement
//! d'un identifiant de carte et d'adresses ([`Request`]). Ce second programme n'ouvre ni fenêtre, ni
//! carnet, ni journal : il revérifie la demande, l'applique, et rend un code de sortie ([`Outcome`]).
//! Il n'écrit aucun fichier : personne ne peut donc lui en faire écrire un ailleurs.
use std::ffi::OsString;
use std::time::Duration;

use hublot_core::netprofile::{self, Card, Machine, Outcome, Request};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, HWND, WAIT_OBJECT_0, WIN32_ERROR};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, SetDllDirectoryW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Threading::{GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::netcard;

const FLAG: &str = "--net-apply";
/// Le pire des cas (étapes bloquées, puis retour) tient dans ce délai.
const WAIT: Duration = Duration::from_secs(180);

/// Où en est l'application, pour l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// La fenêtre d'autorisation de Windows est ouverte.
    Asking,
    Applying,
    Checking,
}

/// Lecture et réglage des cartes : le vrai Windows, la démo ou un essai.
pub trait Backend: Send + Sync {
    fn cards(&self) -> Result<Vec<Card>, String>;
    fn apply(&self, request: &Request, window: isize, phase: &dyn Fn(Phase)) -> Outcome;
    /// Hublot a déjà les droits : Windows ne demandera rien.
    fn elevated(&self) -> bool {
        false
    }
    /// Attente entre deux relectures, le temps que le DHCP réponde.
    fn pause(&self) {
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub struct System;

impl Backend for System {
    fn cards(&self) -> Result<Vec<Card>, String> {
        netcard::cards().map_err(|e| format!("{e:#}"))
    }

    fn apply(&self, request: &Request, window: isize, phase: &dyn Fn(Phase)) -> Outcome {
        if cfg!(test) {
            panic!("aucun essai ne règle une vraie carte");
        }
        if elevated() {
            phase(Phase::Applying);
            return netcard::Windows::new().map_or(Outcome::NoTool, |mut m| netprofile::apply(&mut m, request));
        }
        phase(Phase::Asking);
        ask(request, window, phase)
    }

    fn elevated(&self) -> bool {
        elevated()
    }
}

// ---------- Côté élevé ----------

/// À appeler au tout début de `main`. `Some` : le programme a été lancé pour régler une carte et doit
/// s'arrêter avec ce code, quoi qu'il arrive.
pub fn entry() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != FLAG {
        return None;
    }
    // Les DLL chargées ensuite viennent de System32, jamais du dossier de Hublot.
    // SAFETY : appels sans pointeur à garder.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        let _ = SetDllDirectoryW(w!(""));
    }
    let machine = || netcard::Windows::new().map(|m| Box::new(m) as Box<dyn Machine>);
    Some(serve(&args.collect::<Vec<_>>(), elevated(), machine).code() as i32)
}

/// Une seule demande, relue avec les mêmes règles que la saisie.
fn serve(args: &[OsString], elevated: bool, machine: impl FnOnce() -> Option<Box<dyn Machine>>) -> Outcome {
    let [request] = args else { return Outcome::BadRequest };
    let Some(request) = request.to_str().and_then(Request::decode) else { return Outcome::BadRequest };
    if !elevated {
        return Outcome::NoRights;
    }
    machine().map_or(Outcome::NoTool, |mut m| netprofile::apply(&mut *m, &request))
}

fn elevated() -> bool {
    let mut token = HANDLE::default();
    let mut out = TOKEN_ELEVATION::default();
    let size = std::mem::size_of_val(&out) as u32;
    // SAFETY : le jeton est fermé ici ; `out` a la taille annoncée.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let ok = GetTokenInformation(token, TokenElevation, Some((&raw mut out).cast()), size, &mut 0).is_ok();
        let _ = CloseHandle(token);
        ok && out.TokenIsElevated != 0
    }
}

// ---------- Côté Hublot ----------

/// Demande les droits à Windows, puis attend le programme élevé. À appeler hors du fil de l'interface.
fn ask(request: &Request, window: isize, phase: &dyn Fn(Phase)) -> Outcome {
    let Ok(exe) = std::env::current_exe() else { return Outcome::NotStarted(0) };
    let Some(system) = netcard::system_dir() else { return Outcome::NoTool };
    // La demande n'a que des chiffres et « -./,; » : rien à protéger.
    let (exe, args, dir) = (netcard::wide(&exe), netcard::wide(format!("{FLAG} {}", request.encode())), netcard::wide(&system));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: HWND(window as _),
        lpVerb: w!("runas"),
        lpFile: netcard::pcwstr(&exe),
        lpParameters: netcard::pcwstr(&args),
        lpDirectory: netcard::pcwstr(&dir),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY : les textes vivent jusqu'à la fin de la fonction ; le processus rendu est fermé ici.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let started = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        match started {
            Err(e) => return not_started(&e),
            Ok(()) if info.hProcess.is_invalid() => return Outcome::Late,
            Ok(()) => {}
        }
        phase(Phase::Applying);
        let mut code = 0;
        let ended = WaitForSingleObject(info.hProcess, WAIT.as_millis() as u32) == WAIT_OBJECT_0;
        let read = GetExitCodeProcess(info.hProcess, &mut code).is_ok();
        let _ = CloseHandle(info.hProcess);
        if ended && read {
            Outcome::from_code(code)
        } else {
            Outcome::Late
        }
    }
}

/// « Non » dans la fenêtre d'autorisation, ou un vrai refus de lancer.
fn not_started(e: &windows::core::Error) -> Outcome {
    match WIN32_ERROR::from_error(e) {
        Some(ERROR_CANCELLED) => Outcome::Declined,
        Some(code) => Outcome::NotStarted(code.0),
        None => Outcome::NotStarted(e.code().0 as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::netprofile::{Live, NetConfig, Step};
    use uuid::Uuid;

    const CARD: Uuid = Uuid::from_u128(0xDEAD_BEEF);

    struct Fake(Card);

    impl Machine for Fake {
        fn read(&mut self, id: Uuid) -> Option<Card> {
            (id == self.0.id).then(|| self.0.clone())
        }

        fn run(&mut self, _: Uuid, step: &Step) -> bool {
            match step {
                Step::Dns(Some(d)) => self.0.config.dns = vec![*d],
                other => panic!("étape inattendue : {other:?}"),
            }
            true
        }

        fn wait(&mut self) {}
    }

    fn fake() -> Option<Box<dyn Machine>> {
        let card = Card {
            id: CARD,
            index: 3,
            name: "Essai".into(),
            description: String::new(),
            connected: false,
            config: NetConfig::default(),
            exact: true,
            metric: false,
            live: Live::default(),
        };
        Some(Box::new(Fake(card)))
    }

    fn request() -> String {
        let config = NetConfig { dns: vec![[8, 8, 8, 8].into()], ..Default::default() };
        Request { card: CARD, config }.encode()
    }

    fn serve_all(args: &[&str], elevated: bool) -> Outcome {
        serve(&args.iter().map(OsString::from).collect::<Vec<_>>(), elevated, fake)
    }

    #[test]
    fn demande_servie_avec_les_droits() {
        assert_eq!(serve_all(&[&request()], true), Outcome::Applied);
        assert_eq!(serve(&[request().into()], true, || None), Outcome::NoTool);
    }

    #[test]
    fn autorisation_refusee_reconnue() {
        let error = |code: u32| windows::core::Error::from_hresult(WIN32_ERROR(code).to_hresult());
        assert_eq!(not_started(&error(1223)), Outcome::Declined);
        assert_eq!(not_started(&error(2)), Outcome::NotStarted(2));
    }

    #[test]
    fn rien_sans_les_droits() {
        let never = || panic!("aucune carte ne doit être touchée");
        assert_eq!(serve(&[request().into()], false, never), Outcome::NoRights);
    }

    #[test]
    fn demande_piegee_refusee_avant_tout() {
        use std::os::windows::ffi::OsStringExt;
        let r = request();
        let quoted = format!("\"{r}\"");
        for args in [vec![], vec![r.as_str(), "--demo"], vec![r.as_str(), r.as_str()], vec![quoted.as_str()], vec!["C:\\x.bat"], vec![""]] {
            assert_eq!(serve_all(&args, true), Outcome::BadRequest, "{args:?}");
        }
        assert_eq!(serve(&[OsString::from_wide(&[0xD800])], true, fake), Outcome::BadRequest);
    }
}
