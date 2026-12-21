//! Ouverture des connexions avec les clients natifs de Windows
//! (mstsc, OpenSSH, Windows Terminal, navigateur, client VNC).

use std::path::PathBuf;
use std::process::{Child, Command};

use anyhow::{bail, Context, Result};

use crate::model::{CredentialMode, Entry, Protocol};
use crate::rdp_options::{RdpType, HYPERV_PORT};
use crate::store::Settings;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Une commande à lancer : programme + arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub program: String,
    pub args: Vec<String>,
}

impl Plan {
    fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn spawn(&self) -> Result<()> {
        Command::new(&self.program)
            .args(&self.args)
            .spawn()
            .with_context(|| format!("impossible de lancer {}", self.program))?;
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
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || " ._-()[]".contains(c) { c } else { ' ' })
        .collect();
    let t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().any(char::is_alphanumeric) { t } else { "Hublot".into() }
}

/// Retire les caractères de contrôle (retours à la ligne compris) : une valeur
/// ne doit jamais pouvoir ajouter une ligne au fichier `.rdp`.
pub(crate) fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// Options de ligne de commande de mstsc propres à la fiche.
pub fn mstsc_flags(e: &Entry) -> Vec<&'static str> {
    let r = &e.rdp;
    [
        (r.admin_session, "/admin"),
        (r.remote_guard, "/remoteGuard"),
        (r.restricted_admin, "/restrictedAdmin"),
        (r.public_mode, "/public"),
    ]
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
        bail!("programme local refusé : indique le chemin complet d'un .exe ({program})");
    }
    if !path.is_file() {
        bail!("programme local introuvable : {program}");
    }
    Ok(Some(Plan {
        program: program.to_string(),
        args: split_args(&one_line(&e.rdp.post_args)),
    }))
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

fn terminal(title: &str, cmd: &[&str], settings: &Settings) -> Plan {
    let title = safe_title(title);
    let title = title.as_str();
    if settings.use_windows_terminal && which("wt.exe").is_some() {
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

/// Commande à lancer pour tout protocole autre que RDP (qui passe par un fichier).
pub fn plan(e: &Entry, settings: &Settings) -> Result<Plan> {
    if e.host.trim().is_empty() {
        bail!("aucun hôte renseigné");
    }
    let port = e.port.to_string();
    Ok(match e.protocol {
        Protocol::Ssh => {
            let target = if e.username.is_empty() {
                e.host.clone()
            } else {
                format!("{}@{}", e.username, e.host)
            };
            terminal(e.title(), &["ssh", "-p", &port, &target], settings)
        }
        Protocol::PowerShell => {
            let mut cmd = format!("Enter-PSSession -ComputerName {} -Port {}", e.host, e.port);
            if !e.username.is_empty() {
                cmd.push_str(&format!(" -Credential '{}'", e.full_username()));
            }
            terminal(
                e.title(),
                &["powershell.exe", "-NoExit", "-Command", &cmd],
                settings,
            )
        }
        Protocol::Web => Plan::new("rundll32.exe", &["url.dll,FileProtocolHandler", &web_url(e)]),
        Protocol::Vnc => {
            if settings.vnc_viewer.trim().is_empty() {
                bail!("aucun client VNC configuré (Réglages)");
            }
            Plan::new(&settings.vnc_viewer, &[&format!("{}::{}", e.host, e.port)])
        }
        Protocol::Rdp => Plan::new("mstsc.exe", &[]),
    })
}

pub fn web_url(e: &Entry) -> String {
    let h = e.host.trim();
    if h.starts_with("http://") || h.starts_with("https://") {
        return h.to_string();
    }
    let scheme = if e.port == 80 { "http" } else { "https" };
    match e.port {
        80 | 443 => format!("{scheme}://{h}"),
        p => format!("{scheme}://{h}:{p}"),
    }
}

/// Ouvre la connexion. Le mot de passe RDP est confié à Windows (cmdkey,
/// cible `TERMSRV/<hôte>`) pour que mstsc se connecte sans le redemander,
/// sauf si la fiche demande les identifiants à chaque fois.
/// Renvoie le processus mstsc (pour l'agitateur de souris), `None` sinon.
pub fn launch(e: &Entry, settings: &Settings, password: Option<&str>) -> Result<Option<Child>> {
    if e.protocol != Protocol::Rdp {
        plan(e, settings)?.spawn()?;
        return Ok(None);
    }
    if e.host.trim().is_empty() {
        bail!("aucun hôte renseigné");
    }
    // Validé avant d'ouvrir mstsc : une erreur de chemin ne laisse rien à moitié lancé.
    let post = post_launch_plan(e)?;
    let stored = e.credentials == CredentialMode::Stored;
    if let (Some(pw), false, true) = (password, e.username.is_empty(), stored) {
        let mut cmd = Command::new("cmdkey.exe");
        cmd.args([
            format!("/generic:TERMSRV/{}", e.host),
            format!("/user:{}", e.full_username()),
            format!("/pass:{pw}"),
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.status().context("cmdkey a échoué")?;
    } else if !stored {
        // Ancien identifiant enregistré : sinon mstsc l'utiliserait sans rien demander.
        let mut cmd = Command::new("cmdkey.exe");
        cmd.arg(format!("/delete:TERMSRV/{}", e.host));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let _ = cmd.status();
    }
    let path = std::env::temp_dir().join(format!("hublot-{}.rdp", e.id));
    std::fs::write(&path, rdp_file(e))?;
    let child = Command::new("mstsc.exe")
        .args(mstsc_flags(e))
        .arg(&path)
        .spawn()
        .context("impossible de lancer mstsc")?;
    if let Some(post) = post {
        let delay = std::time::Duration::from_millis(u64::from(e.rdp.post_delay_ms));
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let _ = post.spawn();
        });
    }
    Ok(Some(child))
}

/// Cherche un exécutable dans le PATH.
pub fn which(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join(exe))
            .find(|p| p.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_wt() -> Settings {
        Settings {
            use_windows_terminal: false,
            ..Settings::default()
        }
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
    fn vnc_requires_viewer() {
        let mut e = Entry::new("x", Protocol::Vnc);
        e.host = "pc".into();
        assert!(plan(&e, &no_wt()).is_err());
        let s = Settings {
            vnc_viewer: "C:\\vnc.exe".into(),
            ..no_wt()
        };
        assert_eq!(plan(&e, &s).unwrap().args, ["pc::5900"]);
    }
}
