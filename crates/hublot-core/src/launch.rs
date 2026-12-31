//! Ouverture des connexions avec les clients natifs de Windows
//! (mstsc, OpenSSH, Windows Terminal, navigateur, client VNC).

use std::path::PathBuf;
use std::process::{Child, Command};

use anyhow::{bail, Context, Result};

use crate::model::{Browser, CredentialMode, Entry, Protocol};
use crate::rdp_options::{RdpType, HYPERV_PORT};
use crate::store::{Settings, SshTerminal};
use crate::{rdpfile, wincred};

/// Délai maximal avant suppression du `.rdp` temporaire et de l'identifiant,
/// si mstsc ne s'est pas encore fermé.
pub const CLEANUP_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// Une commande à lancer : programme + arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub program: String,
    pub args: Vec<String>,
}

impl Plan {
    fn new(program: &str, args: &[&str]) -> Self {
        Self { program: program.into(), args: args.iter().map(|s| s.to_string()).collect() }
    }

    fn spawn(&self) -> Result<()> {
        Command::new(&self.program).args(&self.args).spawn().with_context(|| tr!("impossible de lancer {}", self.program))?;
        Ok(())
    }
}

/// `fd00::10` → `[fd00::10]` pour pouvoir y accoler `:port`.
fn bracket_ipv6(host: &str) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}

/// Titre d'onglet de terminal sans risque : `wt.exe` coupe sur `;` et
/// `cmd /C start` interprète `" & | ^ < >`. On ne garde que lettres,
/// chiffres, espaces et `. _ - ( ) [ ]`.
pub fn safe_title(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_alphanumeric() || " ._-()[]".contains(c) { c } else { ' ' }).collect();
    let t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().any(char::is_alphanumeric) {
        t
    } else {
        "Hublot".into()
    }
}

/// Retire les caractères de contrôle (retours à la ligne compris) : une valeur
/// ne doit jamais pouvoir ajouter une ligne au fichier `.rdp`.
pub(crate) fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// Options de ligne de commande de mstsc propres à la fiche.
pub fn mstsc_flags(e: &Entry) -> Vec<&'static str> {
    let r = &e.rdp;
    [(r.admin_session, "/admin"), (r.remote_guard, "/remoteGuard"), (r.restricted_admin, "/restrictedAdmin"), (r.public_mode, "/public")]
        .into_iter()
        .filter_map(|(on, f)| on.then_some(f))
        .collect()
}

/// Découpe des arguments façon Windows simplifiée : espaces séparateurs,
/// guillemets doubles pour grouper. Aucun shell n'est impliqué.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut started) = (false, false);
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

/// Programme local à lancer après la connexion, validé.
/// Seul un `.exe` existant est accepté : un script `.bat`/`.cmd` passerait
/// par `cmd.exe`.
pub fn post_launch_plan(e: &Entry) -> Result<Option<Plan>> {
    let program = one_line(&e.rdp.post_program);
    let program = program.trim();
    if program.is_empty() {
        return Ok(None);
    }
    let path = std::path::Path::new(program);
    let is_exe = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
    if !is_exe || !path.is_absolute() {
        bail!(tr!("programme local refusé : indique le chemin complet d'un .exe ({program})", program = program));
    }
    if !path.is_file() {
        bail!(tr!("programme local introuvable : {program}", program = program));
    }
    Ok(Some(Plan { program: program.to_string(), args: split_args(&one_line(&e.rdp.post_args)) }))
}

/// Contenu du fichier `.rdp` passé à mstsc.
pub fn rdp_file(e: &Entry) -> String {
    let b = |v: bool| if v { 1 } else { 0 };
    let port = if e.rdp.rdp_type == RdpType::HyperV { HYPERV_PORT } else { e.port };
    let ask = e.credentials == CredentialMode::AskEachTime;
    let mut lines = vec![
        format!("full address:s:{}:{}", bracket_ipv6(&one_line(&e.host)), port),
        format!("screen mode id:i:{}", if e.rdp.fullscreen { 2 } else { 1 }),
        format!("use multimon:i:{}", b(e.rdp.multimon)),
        format!("administrative session:i:{}", b(e.rdp.admin_session)),
        format!("redirectdrives:i:{}", b(e.rdp.redirect_drives)),
        format!("redirectclipboard:i:{}", b(e.rdp.redirect_clipboard)),
        format!("prompt for credentials:i:{}", b(ask)),
    ];
    if !e.username.is_empty() {
        lines.push(format!("username:s:{}", one_line(&e.full_username())));
    }
    lines.extend(e.rdp.extra_lines());
    lines.join("\r\n") + "\r\n"
}

fn terminal(title: &str, cmd: &[&str], use_wt: bool) -> Plan {
    let title = safe_title(title);
    let title = title.as_str();
    if use_wt && which("wt.exe").is_some() {
        let mut args = vec!["new-tab", "--title", title];
        args.extend_from_slice(cmd);
        Plan::new("wt.exe", &args)
    } else {
        // `start "titre" ...` ouvre une nouvelle console.
        let mut args = vec!["/C", "start", title];
        args.extend_from_slice(cmd);
        Plan::new("cmd.exe", &args)
    }
}

/// Une valeur de fiche peut-elle entrer dans un argument de modèle ?
/// Pas d'option déguisée (`-` en tête), pas de caractère de contrôle ni de
/// métacaractère de `cmd.exe`, au cas où le modèle l'appellerait.
fn template_value_ok(v: &str) -> bool {
    !v.starts_with('-') && !v.chars().any(|c| c.is_control() || "&|<>^\"".contains(c))
}

/// Commande issue d'un modèle `programme arg {host} {port} {user}` :
/// découpée en arguments, sans shell, variables remplacées argument par argument.
pub fn template_plan(template: &str, e: &Entry) -> Result<Plan> {
    let host = if e.protocol == Protocol::Web { web_url(e) } else { e.host.trim().to_string() };
    let user = e.username.trim().to_string();
    if !template_value_ok(&host) || !template_value_ok(&user) {
        bail!(tr!("hôte ou utilisateur refusé pour un modèle de commande (caractère spécial ou « - » en tête)"));
    }
    let mut parts = split_args(template).into_iter();
    let Some(program) = parts.next() else { bail!(tr!("modèle de commande vide")) };
    if program.contains('{') {
        bail!(tr!("le programme du modèle ne peut pas être une variable"));
    }
    let args = parts.map(|a| a.replace("{host}", &host).replace("{port}", &e.port.to_string()).replace("{user}", &user)).collect();
    Ok(Plan { program, args })
}

/// Commande à lancer pour tout protocole autre que RDP (qui passe par un fichier).
pub fn plan(e: &Entry, settings: &Settings) -> Result<Plan> {
    if e.host.trim().is_empty() {
        bail!(tr!("aucun hôte renseigné"));
    }
    if e.is_hyperv() {
        bail!(tr!("{} s'ouvre seulement dans Hublot", e.type_label()));
    }
    if e.protocol == Protocol::Web && e.browser != Browser::System {
        return browser_plan(&web_url(e), e.browser);
    }
    if e.protocol != Protocol::Ssh {
        if let Some(t) = settings.command_templates.get(&e.protocol).filter(|t| !t.trim().is_empty()) {
            return template_plan(t, e);
        }
    }
    let port = e.port.to_string();
    Ok(match e.protocol {
        Protocol::Ssh => {
            let target = if e.username.is_empty() { e.host.clone() } else { format!("{}@{}", e.username, e.host) };
            terminal(e.title(), &["ssh", "-p", &port, &target], settings.ssh_terminal == SshTerminal::WindowsTerminal)
        }
        Protocol::PowerShell => {
            terminal(e.title(), &["powershell.exe", "-NoExit", "-Command", &pssession(e)], settings.use_windows_terminal)
        }
        Protocol::Web => browser_plan(&web_url(e), Browser::System)?,
        Protocol::Vnc => {
            bail!(tr!("VNC s'ouvre dans Hublot ; pour un autre client, indique sa commande dans les Réglages"))
        }
        Protocol::Telnet | Protocol::Serial => bail!(tr!("{} s'ouvre seulement dans Hublot", e.protocol.label())),
        Protocol::OpenVpn => bail!(tr!("un profil OpenVPN s'ouvre depuis sa fiche, par OpenVPN GUI")),
        Protocol::Rdp => Plan::new("mstsc.exe", &[]),
    })
}

/// Commande de session PowerShell à distance. L'appelant a validé la fiche
/// avec `safe_target` : aucune valeur ne peut sortir de sa place.
pub fn pssession(e: &Entry) -> String {
    let mut cmd = tr!("Enter-PSSession -ComputerName {} -Port {}", e.host, e.port);
    if !e.username.is_empty() {
        cmd.push_str(&format!(" -Credential '{}'", e.full_username()));
    }
    cmd
}

/// Emplacements habituels d'un navigateur (par machine, puis par utilisateur).
fn browser_exe(b: Browser) -> Option<PathBuf> {
    let rel = match b {
        Browser::System => return None,
        Browser::Chrome => r"Google\Chrome\Application\chrome.exe",
        Browser::Edge => r"Microsoft\Edge\Application\msedge.exe",
        Browser::Firefox => r"Mozilla Firefox\firefox.exe",
    };
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join(rel))
        .find(|p| p.is_file())
}

/// Commande d'ouverture d'une page http(s) dans le navigateur choisi.
pub fn browser_plan(url: &str, browser: Browser) -> Result<Plan> {
    if crate::bitwarden::origin(url).is_none() || !url.starts_with("http") || url.chars().any(|c| c.is_control() || c == '"') {
        bail!(tr!("adresse web refusée"));
    }
    if browser == Browser::System {
        return Ok(Plan::new("rundll32.exe", &["url.dll,FileProtocolHandler", url]));
    }
    let exe = browser_exe(browser).with_context(|| tr!("{} n'est pas installé sur ce PC", browser.label()))?;
    Ok(Plan { program: exe.to_string_lossy().into_owned(), args: vec![url.to_string()] })
}

/// Ouvre une page dans le navigateur choisi.
pub fn open_url(url: &str, browser: Browser) -> Result<()> {
    browser_plan(url, browser)?.spawn()
}

pub fn web_url(e: &Entry) -> String {
    let h = e.host.trim();
    if h.starts_with("http://") || h.starts_with("https://") {
        return h.to_string();
    }
    let scheme = if e.port == 80 { "http" } else { "https" };
    let has_port = h.rsplit_once(':').is_some_and(|(_, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    match e.port {
        // Ports habituels de ces produits ; un port écrit dans l'adresse passe avant.
        443 if !has_port && e.web_kind == crate::WebKind::Proxmox => format!("{scheme}://{h}:8006"),
        443 if !has_port && e.web_kind == crate::WebKind::Veeam => format!("{scheme}://{h}:9419"),
        443 if !has_port && e.web_kind == crate::WebKind::Synology => format!("{scheme}://{h}:5001"),
        80 | 443 => format!("{scheme}://{h}"),
        p => format!("{scheme}://{h}:{p}"),
    }
}

/// Ouvre la connexion. Le mot de passe RDP est confié au Gestionnaire
/// d'identification Windows (`CredWriteW`, cible `TERMSRV/<hôte>`, session
/// seulement) pour que mstsc se connecte sans le redemander, sauf si la fiche
/// demande les identifiants à chaque fois. Le `.rdp` temporaire et
/// l'identifiant sont retirés à la fermeture de mstsc, au plus tard après
/// [`CLEANUP_AFTER`].
/// Renvoie le processus mstsc (pour l'agitateur de souris), `None` sinon.
pub fn launch(e: &Entry, settings: &Settings, password: Option<&str>) -> Result<Option<Child>> {
    if e.protocol != Protocol::Rdp {
        plan(e, settings)?.spawn()?;
        return Ok(None);
    }
    if e.host.trim().is_empty() {
        bail!(tr!("aucun hôte renseigné"));
    }
    // Validé avant d'ouvrir mstsc : une erreur de chemin ne laisse rien à moitié lancé.
    let post = post_launch_plan(e)?;
    let bytes = rdpfile::file_bytes(e)?;
    let stored = e.credentials == CredentialMode::Stored;
    let cred = match (password, e.username.is_empty(), stored) {
        (Some(pw), false, true) => Some(wincred::write(&e.host, &e.full_username(), pw)?),
        _ => {
            if !stored {
                // Ancien identifiant enregistré : sinon mstsc l'utiliserait sans rien demander.
                wincred::delete(&e.host);
            }
            None
        }
    };
    let path = std::env::temp_dir().join(format!("hublot-{}.rdp", uuid::Uuid::new_v4()));
    let spawned = std::fs::write(&path, &bytes)
        .context(tr!("impossible d'écrire le fichier .rdp temporaire"))
        .and_then(|_| Command::new("mstsc.exe").args(mstsc_flags(e)).arg(&path).spawn().context(tr!("impossible de lancer mstsc")));
    let child = match spawned {
        Ok(child) => child,
        Err(err) => {
            let _ = std::fs::remove_file(&path);
            if let Some(prev) = cred {
                wincred::restore(prev);
            }
            return Err(err);
        }
    };
    let pid = child.id();
    std::thread::spawn(move || {
        wait_pid(pid, CLEANUP_AFTER);
        let _ = std::fs::remove_file(&path);
        if let Some(prev) = cred {
            wincred::restore(prev);
        }
    });
    if let Some(post) = post {
        let delay = std::time::Duration::from_millis(u64::from(e.rdp.post_delay_ms));
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let _ = post.spawn();
        });
    }
    Ok(Some(child))
}

/// Attend la fin du processus `pid`, au plus `timeout`.
#[cfg(windows)]
fn wait_pid(pid: u32, timeout: std::time::Duration) {
    use std::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    // SAFETY : la poignée est fermée après l'attente.
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return;
        }
        WaitForSingleObject(h, timeout.as_millis().min(u128::from(u32::MAX)) as u32);
        CloseHandle(h);
    }
}

#[cfg(not(windows))]
fn wait_pid(_: u32, timeout: std::time::Duration) {
    std::thread::sleep(timeout);
}

/// Cherche un exécutable dans le PATH.
pub fn which(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|p| p.join(exe)).find(|p| p.is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_wt() -> Settings {
        Settings { use_windows_terminal: false, ssh_terminal: SshTerminal::Console, ..Settings::default() }
    }

    #[test]
    fn terminal_title_cannot_break_out() {
        assert_eq!(safe_title("a ; new-tab cmd /c calc"), "a new-tab cmd c calc");
        assert_eq!(safe_title("a\" & calc & \""), "a calc");
        assert_eq!(safe_title("Serveur École (prod)"), "Serveur École (prod)");
        assert_eq!(safe_title(";;"), "Hublot");
    }

    #[test]
    fn rdp_file_drops_control_characters() {
        let mut e = Entry::new("x", Protocol::Rdp);
        e.host = "h".into();
        e.username = "u".into();
        e.domain = "X\r\nalternate shell:s:calc.exe".into();
        let f = rdp_file(&e);
        assert!(!f.lines().any(|l| l.starts_with("alternate shell")));
    }

    #[test]
    fn ipv6_host_is_bracketed() {
        let mut e = Entry::new("v6", Protocol::Rdp);
        e.host = "fd00::10".into();
        assert!(rdp_file(&e).contains("full address:s:[fd00::10]:3389\r\n"));
        e.host = "[fd00::10]".into();
        assert!(rdp_file(&e).contains("full address:s:[fd00::10]:3389\r\n"));
    }

    #[test]
    fn rdp_file_has_address_and_user() {
        let mut e = Entry::new("dc", Protocol::Rdp);
        e.host = "10.0.0.1".into();
        e.username = "admin".into();
        e.domain = "CORP".into();
        e.rdp.fullscreen = true;
        let f = rdp_file(&e);
        assert!(f.contains("full address:s:10.0.0.1:3389\r\n"));
        assert!(f.contains("username:s:CORP\\admin\r\n"));
        assert!(f.contains("screen mode id:i:2\r\n"));
    }

    #[test]
    fn ssh_plan_without_windows_terminal() {
        let mut e = Entry::new("web01", Protocol::Ssh);
        e.host = "web01".into();
        e.username = "root".into();
        e.port = 2222;
        let p = plan(&e, &no_wt()).unwrap();
        assert_eq!(p.program, "cmd.exe");
        assert_eq!(p.args, ["/C", "start", "web01", "ssh", "-p", "2222", "root@web01"]);
    }

    #[test]
    fn template_replaces_variables_per_argument() {
        let mut e = Entry::new("pc", Protocol::Vnc);
        e.host = "pc 01.lan".into();
        e.port = 5901;
        e.username = "jean".into();
        let mut s = no_wt();
        s.command_templates.insert(Protocol::Vnc, r#""C:\Program Files\vnc.exe" -host={host} {port} --user "{user}""#.into());
        let p = plan(&e, &s).unwrap();
        assert_eq!(p.program, r"C:\Program Files\vnc.exe");
        assert_eq!(p.args, ["-host=pc 01.lan", "5901", "--user", "jean"]);
    }

    #[test]
    fn template_refuses_dangerous_values() {
        let mut e = Entry::new("pc", Protocol::Vnc);
        e.host = "-oProxyCommand=calc".into();
        assert!(template_plan("vnc.exe {host}", &e).is_err());
        e.host = "pc & calc".into();
        assert!(template_plan("cmd /c start {host}", &e).is_err());
        e.host = "pc".into();
        assert!(template_plan("{host} x", &e).is_err());
        assert!(template_plan("   ", &e).is_err());
    }

    #[test]
    fn web_template_gets_the_url() {
        let mut e = Entry::new("fw", Protocol::Web);
        e.host = "fw.local".into();
        e.port = 8443;
        let mut s = no_wt();
        s.command_templates.insert(Protocol::Web, "firefox.exe -new-tab {host}".into());
        assert_eq!(plan(&e, &s).unwrap().args, ["-new-tab", "https://fw.local:8443"]);
    }

    #[test]
    fn chosen_browser_wins_over_the_template() {
        let mut e = Entry::new("ilo", Protocol::Web);
        e.host = "10.0.0.9".into();
        let mut s = no_wt();
        assert_eq!(plan(&e, &s).unwrap().program, "rundll32.exe");
        s.command_templates.insert(Protocol::Web, "autre.exe {host}".into());
        // Edge est présent sur tout Windows 11 ; sinon l'erreur le nomme.
        e.browser = Browser::Edge;
        match plan(&e, &s) {
            Ok(p) => {
                assert!(p.program.ends_with("msedge.exe"));
                assert_eq!(p.args, ["https://10.0.0.9"]);
            }
            Err(err) => assert!(err.to_string().contains("Edge")),
        }
        assert!(browser_plan("file:///C:/x", Browser::System).is_err());
        assert!(browser_plan("--load-extension=x", Browser::Chrome).is_err());
    }

    #[test]
    fn ssh_terminal_choices() {
        let mut e = Entry::new("web01", Protocol::Ssh);
        e.host = "web01".into();
        let s = no_wt();
        assert_eq!(plan(&e, &s).unwrap().program, "cmd.exe");
        // Un modèle ne s'applique pas à SSH, qui a son propre réglage.
        let mut s2 = no_wt();
        s2.command_templates.insert(Protocol::Ssh, "evil.exe".into());
        assert_eq!(plan(&e, &s2).unwrap().program, "cmd.exe");
    }

    #[test]
    fn web_urls() {
        let mut e = Entry::new("fw", Protocol::Web);
        e.host = "fw.local".into();
        assert_eq!(web_url(&e), "https://fw.local");
        e.port = 8443;
        assert_eq!(web_url(&e), "https://fw.local:8443");
        e.port = 80;
        assert_eq!(web_url(&e), "http://fw.local");
        e.host = "https://x.y/z".into();
        assert_eq!(web_url(&e), "https://x.y/z");
    }

    #[test]
    fn empty_host_is_rejected() {
        let e = Entry::new("x", Protocol::Ssh);
        assert!(plan(&e, &no_wt()).is_err());
    }

    #[test]
    fn vnc_external_needs_a_template() {
        let mut e = Entry::new("x", Protocol::Vnc);
        e.host = "pc".into();
        assert!(plan(&e, &no_wt()).is_err());
        let mut s = no_wt();
        s.command_templates.insert(Protocol::Vnc, "vnc.exe {host}::{port}".into());
        assert_eq!(plan(&e, &s).unwrap().args, ["pc::5900"]);
    }
}
