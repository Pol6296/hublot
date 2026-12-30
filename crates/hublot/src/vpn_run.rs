//! Établit et coupe le VPN d'un client, hors du fil d'interface : connexion
//! VPN de Windows par l'API RAS, ou programme tiers. Le mot de passe d'une
//! connexion Windows reste celui que Windows a enregistré ; il ne passe jamais
//! par une ligne de commande.
use std::net::TcpStream;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;
use hublot_core::vpn::{split_command, Vpn};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const TIMEOUT: Duration = Duration::from_secs(45);
/// Délai laissé à Windows, ou à la commande, pour couper le VPN.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);
fn cancelled() -> &'static str {
    tr!("Connexion au VPN annulée")
}

/// Connexions VPN et réseau à distance de Windows (utilisateur et poste).
pub fn windows_vpns() -> Vec<String> {
    let mut names: Vec<String> = ras::entries().into_iter().map(|e| e.name).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

/// Rétablit en arrière-plan un VPN tombé ; sans effet s'il est encore là.
pub fn revive(vpn: Vpn) {
    std::thread::spawn(move || {
        if let Vpn::Windows { name } = &vpn {
            // Un échec se voit déjà : l'essai de connexion échoue aussi.
            let _ = ras::connect(name, &Shared::default(), Instant::now() + TIMEOUT);
        }
    });
}

/// Coupe le VPN en arrière-plan. Attendre le fil rendu n'est utile qu'en quittant Hublot.
pub fn close(vpn: Vpn) -> JoinHandle<Result<(), String>> {
    std::thread::spawn(move || tear_down(&vpn))
}

/// L'erreur dit pourquoi le VPN est peut-être encore ouvert.
fn tear_down(vpn: &Vpn) -> Result<(), String> {
    match vpn {
        Vpn::Windows { name } => ras::disconnect(name),
        Vpn::Command { disconnect, .. } => run_disconnect(disconnect),
    }
}

/// Pourquoi l'attente s'arrête avant que le VPN soit établi.
#[derive(Debug, PartialEq)]
enum Stop {
    Cancelled,
    Timeout,
}

#[derive(Default)]
struct State {
    cancelled: bool,
    result: Option<Result<bool, String>>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Attend `step` ; rend la main tout de suite en cas d'annulation.
    fn pause(&self, step: Duration, deadline: Instant) -> Result<(), Stop> {
        let left = deadline.saturating_duration_since(Instant::now());
        let state = self.lock();
        let (state, _) = self.wake.wait_timeout_while(state, step.min(left), |s| !s.cancelled).unwrap_or_else(PoisonError::into_inner);
        if state.cancelled {
            Err(Stop::Cancelled)
        } else if left.is_zero() {
            Err(Stop::Timeout)
        } else {
            Ok(())
        }
    }

    /// Publie le résultat ; un VPN établi malgré l'annulation est d'abord coupé.
    fn finish(&self, vpn: &Vpn, result: Result<bool, String>) {
        let mut state = self.lock();
        if state.cancelled {
            drop(state);
            if result == Ok(true) {
                let _ = tear_down(vpn);
            }
            state = self.lock();
            state.result = Some(Err(cancelled().into()));
        } else {
            state.result = Some(result);
        }
    }
}

/// VPN en cours d'établissement.
pub struct Opening {
    vpn: Vpn,
    shared: Arc<Shared>,
}

impl Opening {
    /// `probe` : serveur de la fiche, qui répond en TCP une fois le VPN établi.
    pub fn start(ctx: &egui::Context, vpn: Vpn, probe: Option<(String, u16)>) -> Self {
        Self::start_with(ctx, vpn, probe, TIMEOUT)
    }

    fn start_with(ctx: &egui::Context, vpn: Vpn, probe: Option<(String, u16)>, timeout: Duration) -> Self {
        let shared = Arc::new(Shared::default());
        let (ctx, job, sh) = (ctx.clone(), vpn.clone(), shared.clone());
        std::thread::spawn(move || {
            let deadline = Instant::now() + timeout;
            let result = match &job {
                Vpn::Windows { name } => ras::connect(name, &sh, deadline),
                Vpn::Command { connect, disconnect } => open_command(connect, disconnect, probe.as_ref(), &sh, deadline),
            };
            sh.finish(&job, result);
            ctx.request_repaint();
        });
        Self { vpn, shared }
    }

    /// `Ok(true)` : établi par Hublot ; `Ok(false)` : il l'était déjà.
    pub fn poll(&self) -> Option<Result<bool, String>> {
        self.shared.lock().result.clone()
    }

    /// Abandonne ; un VPN que cette ouverture vient d'établir est coupé. Ne plus
    /// l'appeler une fois `Ok(true)` pris en compte : c'est à `close` de couper.
    pub fn cancel(&self) {
        let mut state = self.shared.lock();
        state.cancelled = true;
        if state.result == Some(Ok(true)) {
            state.result = Some(Err(cancelled().into()));
            close(self.vpn.clone());
        }
        self.shared.wake.notify_all();
    }

    pub fn label(&self) -> String {
        self.vpn.label()
    }
}

/// Lance une commande sans shell ni console. L'erreur ne cite que le programme.
fn spawn(cmd: &str) -> Result<Child, String> {
    let (program, args) = split_command(cmd).map_err(|e| tr!("VPN : {e}", e = e))?;
    Command::new(&program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(|e| tr!("Impossible de lancer le programme du VPN « {program} » : {e}", program = program, e = e))
}

fn run_disconnect(cmd: &str) -> Result<(), String> {
    if cmd.trim().is_empty() {
        return Err(tr!("aucune commande de déconnexion n'est renseignée").into());
    }
    let mut child = spawn(cmd)?;
    let deadline = Instant::now() + CLOSE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(tr!("la commande de déconnexion a échoué (code {})", s.code().unwrap_or(-1))),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => return Err(tr!("la commande de déconnexion ne s'est pas terminée à temps").into()),
        }
    }
}

fn answers((host, port): &(String, u16)) -> bool {
    hublot_core::icmp::resolve(host).is_ok_and(|ip| TcpStream::connect_timeout(&(ip, *port).into(), PROBE_TIMEOUT).is_ok())
}

fn open_command(
    connect: &str,
    disconnect: &str,
    probe: Option<&(String, u16)>,
    shared: &Shared,
    deadline: Instant,
) -> Result<bool, String> {
    if probe.is_some_and(answers) {
        return Ok(false);
    }
    if shared.lock().cancelled {
        return Err(cancelled().into());
    }
    let mut child = spawn(connect)?;
    let stop = loop {
        let step = match probe {
            Some(p) if answers(p) => return Ok(true),
            Some(_) => Duration::from_secs(1),
            // Sans serveur à sonder, la fin de la commande fait foi.
            None => match child.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(true),
                Ok(Some(s)) => return Err(tr!("Le programme du VPN a échoué (code {})", s.code().unwrap_or(-1))),
                Ok(None) => Duration::from_millis(100),
                Err(e) => return Err(tr!("Programme du VPN perdu de vue : {e}", e = e)),
            },
        };
        if let Err(stop) = shared.pause(step, deadline) {
            break stop;
        }
    };
    if disconnect.trim().is_empty() {
        // Rien d'autre pour le couper ; sans effet s'il est déjà terminé.
        let _ = child.kill();
    } else {
        let _ = run_disconnect(disconnect);
    }
    Err(match (stop, probe) {
        (Stop::Cancelled, _) => cancelled().into(),
        (Stop::Timeout, Some((host, port))) => {
            tr!("Le programme du VPN a été lancé, mais le serveur {host}:{port} ne répond pas", host = host, port = port)
        }
        (Stop::Timeout, None) => tr!("Le programme du VPN ne s'est pas terminé à temps").into(),
    })
}

/// Connexions VPN de Windows (rasapi32).
mod ras {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;

    use windows::core::{BOOL, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_INVALID_HANDLE, HWND};
    use windows::Win32::NetworkManagement::Rras::*;
    use zeroize::Zeroize;

    const STEP: Duration = Duration::from_millis(200);

    pub struct Entry {
        pub name: String,
        book: String,
    }

    fn text(units: &[u16]) -> String {
        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end])
    }

    fn same(a: &str, b: &str) -> bool {
        a.trim().to_lowercase() == b.trim().to_lowercase()
    }

    /// Appelle une énumération RAS en agrandissant le tampon au besoin.
    fn enumerate<T: Clone>(first: T, call: impl Fn(*mut T, &mut u32, &mut u32) -> u32) -> Vec<T> {
        let mut len = 16;
        for _ in 0..4 {
            let mut buf = vec![first.clone(); len];
            let (mut bytes, mut count) = ((len * size_of::<T>()) as u32, 0);
            match call(buf.as_mut_ptr(), &mut bytes, &mut count) {
                0 => {
                    buf.truncate(count as usize);
                    return buf;
                }
                ERROR_BUFFER_TOO_SMALL => len = (bytes as usize / size_of::<T>()).max(len) + 1,
                _ => break,
            }
        }
        Vec::new()
    }

    pub fn entries() -> Vec<Entry> {
        let first = RASENTRYNAMEW { dwSize: size_of::<RASENTRYNAMEW>() as u32, ..Default::default() };
        // SAFETY : tampon de `bytes` octets, dont chaque élément porte sa taille.
        enumerate(first, |p, bytes, count| unsafe { RasEnumEntriesW(PCWSTR::null(), PCWSTR::null(), Some(p), bytes, count) })
            .iter()
            .map(|e| Entry { name: text(&e.szEntryName), book: text(&e.szPhonebookPath) })
            .collect()
    }

    /// Connexions établies ou en cours portant ce nom.
    fn active(name: &str) -> Vec<HRASCONN> {
        let first = RASCONNW { dwSize: size_of::<RASCONNW>() as u32, ..Default::default() };
        // SAFETY : tampon de `bytes` octets, dont chaque élément porte sa taille.
        enumerate(first, |p, bytes, count| unsafe { RasEnumConnectionsW(Some(p), bytes, count) })
            .iter()
            .filter(|c| same(&text(&c.szEntryName), name))
            .map(|c| c.hrasconn)
            .collect()
    }

    /// `Ok(vrai)` : établie ; `Ok(faux)` : en cours ; `Err` : code d'erreur RAS.
    fn status(conn: HRASCONN) -> Result<bool, u32> {
        let mut s = RASCONNSTATUSW { dwSize: size_of::<RASCONNSTATUSW>() as u32, ..Default::default() };
        // SAFETY : structure dont la taille est renseignée ; une poignée périmée est refusée.
        match unsafe { RasGetConnectStatusW(conn, &mut s) } {
            0 if s.rasconnstate == RASCS_Connected => Ok(true),
            0 if s.dwError != 0 => Err(s.dwError),
            0 if s.rasconnstate == RASCS_Disconnected => Err(ERROR_INVALID_HANDLE.0),
            0 => Ok(false),
            code => Err(code),
        }
    }

    /// Raccroche, puis attend que Windows ait libéré la connexion.
    fn hang_up(conn: HRASCONN) {
        // SAFETY : poignée rendue par RAS ; une poignée périmée est refusée.
        unsafe { RasHangUpW(conn) };
        let deadline = Instant::now() + CLOSE_TIMEOUT;
        let mut s = RASCONNSTATUSW { dwSize: size_of::<RASCONNSTATUSW>() as u32, ..Default::default() };
        // SAFETY : voir `status`.
        while unsafe { RasGetConnectStatusW(conn, &mut s) } != ERROR_INVALID_HANDLE.0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn disconnect(name: &str) -> Result<(), String> {
        active(name).into_iter().for_each(hang_up);
        if active(name).is_empty() {
            Ok(())
        } else {
            Err(tr!("Windows n'a pas pu le couper").into())
        }
    }

    /// Texte de Windows pour un code RAS ou système.
    pub(super) fn error_text(code: u32) -> String {
        let mut buf = [0u16; 512];
        // SAFETY : tampon et longueur cohérents.
        if unsafe { RasGetErrorStringW(code, &mut buf) } == 0 {
            tr!("{} (erreur {code})", text(&buf).trim().trim_end_matches('.'), code = code)
        } else {
            std::io::Error::from_raw_os_error(code as i32).to_string()
        }
    }

    pub(super) fn failure(name: &str, code: u32, has_password: bool) -> String {
        let name = name.trim();
        // 703 : Windows voudrait poser une question à l'utilisateur.
        if (!has_password && code == ERROR_AUTHENTICATION_FAILURE) || code == ERROR_INTERACTIVE_MODE {
            return tr!("VPN « {name} » : {}", hint(), name = name);
        }
        let text = tr!("Le VPN « {name} » n'a pas pu se connecter : {}", error_text(code), name = name);
        if has_password {
            text
        } else {
            tr!("{text}. {}", hint(), text = text)
        }
    }

    fn hint() -> &'static str {
        tr!("Windows n'a pas de mot de passe enregistré pour cette connexion. Connecte-la une fois depuis les réglages VPN de Windows en \
         cochant « Mémoriser mes informations de connexion », puis réessaie.")
    }

    /// Paramètres d'appel, mot de passe compris, effacés de la mémoire à la fin.
    struct Params(Box<RASDIALPARAMSW>);

    impl Drop for Params {
        fn drop(&mut self) {
            // SAFETY : structure C sans destructeur, valide quand elle est remplie de zéros.
            unsafe { std::slice::from_raw_parts_mut((&raw mut *self.0).cast::<u8>(), size_of::<RASDIALPARAMSW>()) }.zeroize();
        }
    }

    /// Identité EAP enregistrée par Windows (IKEv2, PEAP…).
    struct Identity(*mut RASEAPUSERIDENTITYW);

    impl Identity {
        fn read(book: &HSTRING, entry: &HSTRING) -> Option<Self> {
            let mut p = null_mut();
            // SAFETY : sans fenêtre ni question ; `p` est libéré par `Drop`.
            let code = unsafe { RasGetEapUserIdentityW(book, entry, RASEAPF_NonInteractive, HWND::default(), &mut p) };
            (code == 0 && !p.is_null()).then_some(Self(p))
        }

        fn blob(&self) -> RASEAPINFO {
            // SAFETY : `pbEapInfo` est le début d'un tableau de `dwSizeofEapInfo` octets.
            unsafe { RASEAPINFO { dwSizeofEapInfo: (*self.0).dwSizeofEapInfo, pbEapInfo: (&raw mut (*self.0).pbEapInfo).cast() } }
        }
    }

    impl Drop for Identity {
        fn drop(&mut self) {
            let blob = self.blob();
            // SAFETY : tampon de RAS, effacé puis libéré une seule fois.
            unsafe {
                std::slice::from_raw_parts_mut(blob.pbEapInfo, blob.dwSizeofEapInfo as usize).zeroize();
                RasFreeEapUserIdentityW(self.0);
            }
        }
    }

    /// Appel en cours, raccroché s'il n'aboutit pas.
    struct Dialing(HRASCONN);

    impl Drop for Dialing {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                hang_up(self.0);
            }
        }
    }

    /// Présente seulement pour que `RasDialW` rende la main ; l'état est lu par `status`.
    unsafe extern "system" fn notified(_: u32, _: RASCONNSTATE, _: u32) {}

    pub fn connect(name: &str, shared: &Shared, deadline: Instant) -> Result<bool, String> {
        let stopped = |s| match s {
            Stop::Cancelled => cancelled().to_string(),
            Stop::Timeout => tr!("Le VPN « {} » ne s'est pas connecté à temps", name.trim()),
        };
        // Déjà établie, ou en train de l'être par l'utilisateur : on l'attend sans y toucher.
        loop {
            let conns = active(name);
            if conns.iter().any(|&c| status(c) == Ok(true)) {
                return Ok(false);
            }
            if !conns.iter().any(|&c| status(c) == Ok(false)) {
                break;
            }
            shared.pause(STEP, deadline).map_err(stopped)?;
        }
        let entry = entries()
            .into_iter()
            .find(|e| same(&e.name, name))
            .ok_or_else(|| tr!("La connexion VPN « {} » n'existe pas dans Windows", name.trim()))?;
        let (book, entry_name) = (HSTRING::from(&entry.book), HSTRING::from(&entry.name));

        let mut params = Params(Box::default());
        params.0.dwSize = size_of::<RASDIALPARAMSW>() as u32;
        let len = entry_name.len().min(256);
        params.0.szEntryName[..len].copy_from_slice(&entry_name[..len]);
        let mut has_password = BOOL(0);
        // SAFETY : structure dont la taille et le nom sont renseignés.
        let code = unsafe { RasGetEntryDialParamsW(&book, &mut *params.0, &mut has_password) };
        if code != 0 {
            return Err(failure(name, code, true));
        }
        let identity = Identity::read(&book, &entry_name);
        let mut ext = RASDIALEXTENSIONS { dwSize: size_of::<RASDIALEXTENSIONS>() as u32, ..Default::default() };
        if let Some(id) = &identity {
            // SAFETY : identité valide tant que `identity` vit, donc jusqu'à la fin de l'appel.
            params.0.szUserName = unsafe { (*id.0).szUserName };
            ext.RasEapInfo = id.blob();
        }
        let has_password = has_password.as_bool() || identity.is_some();

        shared.pause(Duration::ZERO, deadline).map_err(stopped)?;
        let mut conn = HRASCONN::default();
        // SAFETY : `ext`, `params` et `identity` vivent jusqu'à la fin de l'appel ;
        // `notified` est une fonction statique du type 0 (RasDialFunc).
        let code = unsafe { RasDialW(Some(&ext), &book, &*params.0, 0, Some(notified as *const c_void), &mut conn) };
        let dialing = Dialing(conn);
        if code != 0 {
            return Err(failure(name, code, has_password));
        }
        while !status(dialing.0).map_err(|code| failure(name, code, has_password))? {
            shared.pause(STEP, deadline).map_err(stopped)?;
        }
        std::mem::forget(dialing);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const OK: &str = "cmd /c exit 0";

    fn command(connect: &str, disconnect: &str) -> Vpn {
        Vpn::Command { connect: connect.into(), disconnect: disconnect.into() }
    }

    fn open(vpn: Vpn, probe: Option<(String, u16)>, secs: u64) -> Opening {
        Opening::start_with(&egui::Context::default(), vpn, probe, Duration::from_secs(secs))
    }

    fn wait(o: &Opening) -> Result<bool, String> {
        let limit = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(r) = o.poll() {
                return r;
            }
            assert!(Instant::now() < limit, "aucun résultat");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Port local que rien n'écoute.
    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn local(port: u16) -> Option<(String, u16)> {
        Some(("127.0.0.1".into(), port))
    }

    /// Commande qui crée `file` : trace de son exécution.
    fn touch(file: &std::path::Path) -> String {
        format!("cmd /c mkdir \"{}\"", file.display())
    }

    #[test]
    fn already_answering_server_launches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("lance");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let o = open(command(&touch(&mark), ""), local(l.local_addr().unwrap().port()), 5);
        assert_eq!(wait(&o), Ok(false));
        assert!(!mark.exists());
    }

    #[test]
    fn waits_for_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let (up, port) = (dir.path().join("lance"), free_port());
        let o = open(command(&touch(&up), ""), local(port), 15);
        assert_eq!(o.label(), "cmd");
        // La première sonde doit avoir échoué avant que le serveur n'écoute.
        while !up.exists() {
            assert_eq!(o.poll(), None);
            std::thread::sleep(Duration::from_millis(20));
        }
        let _l = TcpListener::bind(("127.0.0.1", port)).unwrap();
        assert_eq!(wait(&o), Ok(true));
    }

    #[test]
    fn exit_code_counts_without_probe() {
        assert_eq!(wait(&open(command(OK, ""), None, 10)), Ok(true));
        assert!(wait(&open(command("cmd /c exit 3", ""), None, 10)).unwrap_err().contains("code 3"));
    }

    #[test]
    fn timeout_runs_disconnect() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("coupe");
        let e = wait(&open(command(OK, &touch(&mark)), local(free_port()), 1)).unwrap_err();
        assert!(e.contains("lancé") && e.contains("ne répond pas"), "{e}");
        assert!(mark.exists());
    }

    #[test]
    fn cancel_runs_disconnect() {
        let dir = tempfile::tempdir().unwrap();
        let (up, down) = (dir.path().join("lance"), dir.path().join("coupe"));
        let o = open(command(&touch(&up), &touch(&down)), local(free_port()), 30);
        while !up.exists() {
            assert_eq!(o.poll(), None);
            std::thread::sleep(Duration::from_millis(20));
        }
        o.cancel();
        assert_eq!(wait(&o), Err(cancelled().into()));
        assert!(down.exists());
    }

    #[test]
    fn cancel_after_success_closes() {
        let dir = tempfile::tempdir().unwrap();
        let down = dir.path().join("coupe");
        let o = open(command(OK, &touch(&down)), None, 10);
        assert_eq!(wait(&o), Ok(true));
        o.cancel();
        assert_eq!(o.poll(), Some(Err(cancelled().into())));
        let limit = Instant::now() + Duration::from_secs(10);
        while !down.exists() {
            assert!(Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn bad_program_is_reported_without_arguments() {
        let e = wait(&open(command("hublot-inexistant.exe --cle hunter2", ""), None, 5)).unwrap_err();
        assert!(e.contains("hublot-inexistant.exe") && !e.contains("hunter2"), "{e}");
        assert!(wait(&open(command("\"cassé", ""), None, 5)).is_err());
    }

    #[test]
    fn close_runs_disconnect() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("coupe");
        let _ = close(command(OK, &touch(&mark))).join().unwrap();
        assert!(mark.exists());
        let _ = close(command(OK, " ")).join().unwrap();
    }

    /// Lecture seule : aucune connexion du poste n'est appelée ni nommée.
    #[test]
    fn windows_side_does_not_crash() {
        let _ = windows_vpns().len();
        let vpn = Vpn::Windows { name: format!("hublot-test-{}", uuid::Uuid::new_v4()) };
        assert!(wait(&open(vpn.clone(), None, 5)).unwrap_err().contains("n'existe pas"));
        let _ = close(vpn).join().unwrap();
        // Démarre comme dans l'application, sur un nom vide.
        assert!(wait(&Opening::start(&egui::Context::default(), Vpn::Windows { name: String::new() }, None)).is_err());
    }

    #[test]
    fn missing_password_is_explained() {
        assert!(ras::failure("a", 691, false).contains("Mémoriser"));
        assert!(ras::failure("a", 703, true).contains("Mémoriser"));
        let e = ras::failure("a", 691, true);
        assert!(e.contains("691") && !e.contains("Mémoriser"), "{e}");
        assert!(!ras::error_text(5).is_empty());
    }

    /// Hublot ne dit « coupé » que si la commande a réussi.
    #[test]
    fn coupure_ratee_signalee() {
        let end = |disconnect: &str| close(Vpn::Command { connect: "x".into(), disconnect: disconnect.into() }).join().unwrap();
        assert!(end("cmd.exe /c exit 0").is_ok());
        assert!(end("cmd.exe /c exit 3").unwrap_err().contains("code 3"));
        assert!(end("").is_err() && end("programme-absent-hublot.exe").is_err());
    }
}
