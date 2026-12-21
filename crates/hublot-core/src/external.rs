//! Outils externes (WinSCP, PuTTY, Wireshark...) : détection et lancement.
//! Aucun mot de passe n'est jamais passé en argument.

use std::path::{Path, PathBuf};

use crate::launch::Plan;
use crate::model::{Entry, Protocol};
use crate::store::Settings;

/// Outil tiers que Hublot sait ouvrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtTool {
    WinScp,
    Putty,
    MobaXterm,
    Wireshark,
    AngryIp,
    AdvancedPortScanner,
    KeePassXc,
    Tailscale,
}

impl ExtTool {
    pub const ALL: [ExtTool; 8] = [
        ExtTool::WinScp,
        ExtTool::Putty,
        ExtTool::MobaXterm,
        ExtTool::Wireshark,
        ExtTool::AngryIp,
        ExtTool::AdvancedPortScanner,
        ExtTool::KeePassXc,
        ExtTool::Tailscale,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExtTool::WinScp => "WinSCP",
            ExtTool::Putty => "PuTTY",
            ExtTool::MobaXterm => "MobaXterm",
            ExtTool::Wireshark => "Wireshark",
            ExtTool::AngryIp => "Angry IP Scanner",
            ExtTool::AdvancedPortScanner => "Advanced Port Scanner",
            ExtTool::KeePassXc => "KeePassXC",
            ExtTool::Tailscale => "Tailscale",
        }
    }

    /// Identifiant stable, utilisé comme clé dans `Settings::tool_paths`.
    pub fn key(self) -> &'static str {
        match self {
            ExtTool::WinScp => "winscp",
            ExtTool::Putty => "putty",
            ExtTool::MobaXterm => "mobaxterm",
            ExtTool::Wireshark => "wireshark",
            ExtTool::AngryIp => "angryip",
            ExtTool::AdvancedPortScanner => "advanced_port_scanner",
            ExtTool::KeePassXc => "keepassxc",
            ExtTool::Tailscale => "tailscale",
        }
    }

    /// `false` pour les outils globaux, sans lien avec une fiche.
    pub fn per_entry(self) -> bool {
        !matches!(self, ExtTool::KeePassXc | ExtTool::Tailscale)
    }

    /// L'outil a-t-il un sens pour une fiche de ce protocole ?
    pub fn applies_to(self, p: Protocol) -> bool {
        match self {
            ExtTool::WinScp | ExtTool::Putty | ExtTool::MobaXterm => p == Protocol::Ssh,
            ExtTool::Wireshark | ExtTool::AngryIp | ExtTool::AdvancedPortScanner => true,
            ExtTool::KeePassXc | ExtTool::Tailscale => false,
        }
    }

    /// Emplacement habituel, relatif à Program Files ou `%LOCALAPPDATA%\Programs`.
    fn install_path(self) -> &'static str {
        match self {
            ExtTool::WinScp => "WinSCP\\WinSCP.exe",
            ExtTool::Putty => "PuTTY\\putty.exe",
            ExtTool::MobaXterm => "Mobatek\\MobaXterm\\MobaXterm.exe",
            ExtTool::Wireshark => "Wireshark\\Wireshark.exe",
            ExtTool::AngryIp => "Angry IP Scanner\\ipscan.exe",
            ExtTool::AdvancedPortScanner => "Advanced Port Scanner\\advanced_port_scanner.exe",
            ExtTool::KeePassXc => "KeePassXC\\KeePassXC.exe",
            ExtTool::Tailscale => "Tailscale\\tailscale-ipn.exe",
        }
    }

    /// Chemin réglé par l'utilisateur s'il existe, sinon emplacements
    /// d'installation habituels, sinon le PATH.
    pub fn detect(self, settings: &Settings) -> Option<PathBuf> {
        if let Some(p) = settings.tool_paths.get(self.key()) {
            let p = PathBuf::from(p.trim());
            if p.is_file() {
                return Some(p);
            }
        }
        let rel = self.install_path();
        let roots = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
            .chain(std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs")));
        for root in roots {
            let p = root.join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
        let exe = rel.rsplit('\\').next().unwrap_or(rel);
        crate::launch::which(exe)
    }

    /// Commande d'ouverture de l'outil pour la fiche `e`.
    pub fn plan(self, e: &Entry, exe: &Path) -> Plan {
        let user_host = if e.username.is_empty() {
            e.host.clone()
        } else {
            format!("{}@{}", e.username, e.host)
        };
        let args: Vec<String> = match self {
            ExtTool::WinScp => vec![format!("sftp://{user_host}:{}/", e.port)],
            ExtTool::Putty => vec!["-ssh".into(), user_host, "-P".into(), e.port.to_string()],
            ExtTool::MobaXterm => {
                vec!["-newtab".into(), format!("ssh {user_host} -p {}", e.port)]
            }
            ExtTool::Wireshark => vec!["-k".into(), "-f".into(), format!("host {}", e.host)],
            ExtTool::AngryIp => vec![e.host.clone()],
            ExtTool::AdvancedPortScanner | ExtTool::KeePassXc | ExtTool::Tailscale => Vec::new(),
        };
        Plan {
            program: exe.to_string_lossy().into_owned(),
            args,
        }
    }
}

/// Vrai si l'hôte et l'utilisateur de la fiche peuvent être passés en
/// arguments à un programme externe sans risque d'injection : lettres,
/// chiffres et `. : _ - [ ] %` seulement, et jamais de `-` en tête. Le
/// domaine suit la même règle (il finit dans le `.rdp` et la commande PowerShell).
pub fn safe_target(e: &Entry) -> bool {
    let ok = |s: &str| {
        !s.starts_with('-')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || ".:_-[]%".contains(c))
    };
    ok(&e.host) && ok(&e.username) && ok(&e.domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssh_entry() -> Entry {
        let mut e = Entry::new("web", Protocol::Ssh);
        e.host = "web01.lan".into();
        e.username = "root".into();
        e.port = 2222;
        e
    }

    #[test]
    fn unsafe_targets_are_rejected() {
        let mut e = ssh_entry();
        assert!(safe_target(&e));
        e.host = "fd00::10".into();
        assert!(safe_target(&e));
        e.host = "a; calc".into();
        assert!(!safe_target(&e));
        e.host = "-oProxyCommand=calc".into();
        assert!(!safe_target(&e));
        e.host = "web01.lan".into();
        e.username = "root&calc".into();
        assert!(!safe_target(&e));
        e.username = "admin".into();
        e.domain = "x'; calc; '".into();
        assert!(!safe_target(&e));
        e.domain = "CORP.LAN".into();
        assert!(safe_target(&e));
    }

    #[test]
    fn winscp_plan_uses_sftp_url() {
        let exe = Path::new("C:\\WinSCP\\WinSCP.exe");
        let mut e = ssh_entry();
        let p = ExtTool::WinScp.plan(&e, exe);
        assert_eq!(p.program, "C:\\WinSCP\\WinSCP.exe");
        assert_eq!(p.args, ["sftp://root@web01.lan:2222/"]);
        e.username.clear();
        assert_eq!(ExtTool::WinScp.plan(&e, exe).args, ["sftp://web01.lan:2222/"]);
    }

    #[test]
    fn putty_plan_has_port() {
        let exe = Path::new("putty.exe");
        let mut e = ssh_entry();
        assert_eq!(
            ExtTool::Putty.plan(&e, exe).args,
            ["-ssh", "root@web01.lan", "-P", "2222"]
        );
        e.username.clear();
        assert_eq!(ExtTool::Putty.plan(&e, exe).args, ["-ssh", "web01.lan", "-P", "2222"]);
    }

    #[test]
    fn other_plans() {
        let exe = Path::new("x.exe");
        let e = ssh_entry();
        assert_eq!(
            ExtTool::MobaXterm.plan(&e, exe).args,
            ["-newtab", "ssh root@web01.lan -p 2222"]
        );
        assert_eq!(ExtTool::Wireshark.plan(&e, exe).args, ["-k", "-f", "host web01.lan"]);
        assert_eq!(ExtTool::AngryIp.plan(&e, exe).args, ["web01.lan"]);
        assert!(ExtTool::AdvancedPortScanner.plan(&e, exe).args.is_empty());
        assert!(ExtTool::KeePassXc.plan(&e, exe).args.is_empty());
        assert!(ExtTool::Tailscale.plan(&e, exe).args.is_empty());
    }

    #[test]
    fn global_tools_not_per_entry() {
        assert!(!ExtTool::KeePassXc.per_entry());
        assert!(!ExtTool::Tailscale.per_entry());
        assert!(ExtTool::WinScp.per_entry());
        for p in Protocol::ALL {
            assert!(!ExtTool::KeePassXc.applies_to(p));
            assert!(!ExtTool::Tailscale.applies_to(p));
            assert!(ExtTool::Wireshark.applies_to(p));
        }
        assert!(ExtTool::Putty.applies_to(Protocol::Ssh));
        assert!(!ExtTool::Putty.applies_to(Protocol::Rdp));
    }

    #[test]
    fn labels_and_keys_are_unique() {
        let keys: std::collections::BTreeSet<_> = ExtTool::ALL.iter().map(|t| t.key()).collect();
        assert_eq!(keys.len(), 8);
        assert!(ExtTool::ALL.iter().all(|t| t.key() == t.key().to_lowercase()));
        assert_eq!(ExtTool::AngryIp.label(), "Angry IP Scanner");
    }

    #[test]
    fn configured_path_wins() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("my-winscp.exe");
        std::fs::write(&exe, b"").unwrap();
        let mut s = Settings::default();
        s.tool_paths
            .insert(ExtTool::WinScp.key().into(), exe.to_string_lossy().into_owned());
        assert_eq!(ExtTool::WinScp.detect(&s), Some(exe));
    }
}
