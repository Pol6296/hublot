//! Ouverture des connexions avec les clients natifs de Windows
//! (mstsc, OpenSSH, Windows Terminal, navigateur, client VNC).

use std::path::PathBuf;
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::model::{Entry, Protocol};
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
fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// Contenu du fichier `.rdp` passé à mstsc.
pub fn rdp_file(e: &Entry) -> String {
    let b = |v: bool| if v { 1 } else { 0 };
    let mut lines = vec![
        format!("full address:s:{}:{}", bracket_ipv6(&one_line(&e.host)), e.port),
        format!("screen mode id:i:{}", if e.rdp.fullscreen { 2 } else { 1 }),
        format!("use multimon:i:{}", b(e.rdp.multimon)),
        format!("administrative session:i:{}", b(e.rdp.admin_session)),
        format!("redirectdrives:i:{}", b(e.rdp.redirect_drives)),
        format!("redirectclipboard:i:{}", b(e.rdp.redirect_clipboard)),
        "prompt for credentials:i:0".to_string(),
    ];
    if !e.username.is_empty() {
        lines.push(format!("username:s:{}", one_line(&e.full_username())));
    }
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
            terminal(&e.name, &["ssh", "-p", &port, &target], settings)
        }
        Protocol::PowerShell => {
            let mut cmd = format!("Enter-PSSession -ComputerName {} -Port {}", e.host, e.port);
            if !e.username.is_empty() {
                cmd.push_str(&format!(" -Credential '{}'", e.full_username()));
            }
            terminal(
                &e.name,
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
/// cible `TERMSRV/<hôte>`) pour que mstsc se connecte sans le redemander.
pub fn launch(e: &Entry, settings: &Settings, password: Option<&str>) -> Result<()> {
    if e.protocol != Protocol::Rdp {
        return plan(e, settings)?.spawn();
    }
    if e.host.trim().is_empty() {
        bail!("aucun hôte renseigné");
    }
    if let (Some(pw), false) = (password, e.username.is_empty()) {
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
    }
    let path = std::env::temp_dir().join(format!("hublot-{}.rdp", e.id));
    std::fs::write(&path, rdp_file(e))?;
    Command::new("mstsc.exe")
        .arg(&path)
        .spawn()
        .context("impossible de lancer mstsc")?;
    Ok(())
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
