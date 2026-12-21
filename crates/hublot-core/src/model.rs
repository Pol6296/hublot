use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Type de connexion géré par Hublot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Protocol {
    Rdp,
    Ssh,
    Vnc,
    Web,
    PowerShell,
}

impl Protocol {
    pub const ALL: [Protocol; 5] = [
        Protocol::Rdp,
        Protocol::Ssh,
        Protocol::Vnc,
        Protocol::Web,
        Protocol::PowerShell,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Protocol::Rdp => "RDP",
            Protocol::Ssh => "SSH",
            Protocol::Vnc => "VNC",
            Protocol::Web => "Web",
            Protocol::PowerShell => "PowerShell",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Rdp => 3389,
            Protocol::Ssh => 22,
            Protocol::Vnc => 5900,
            Protocol::Web => 443,
            Protocol::PowerShell => 5985,
        }
    }
}

/// Options propres aux sessions RDP.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RdpOptions {
    pub fullscreen: bool,
    pub multimon: bool,
    pub admin_session: bool,
    pub redirect_drives: bool,
    pub redirect_clipboard: bool,
}

/// Une entrée du carnet de connexions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub name: String,
    /// Chemin du dossier, séparé par des `/` (ex. `Clients/Acme`). Vide = racine.
    #[serde(default)]
    pub folder: String,
    pub protocol: Protocol,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub rdp: RdpOptions,
}

impl Entry {
    pub fn new(name: impl Into<String>, protocol: Protocol) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            folder: String::new(),
            protocol,
            host: String::new(),
            port: protocol.default_port(),
            username: String::new(),
            domain: String::new(),
            tags: Vec::new(),
            notes: String::new(),
            favorite: false,
            rdp: RdpOptions {
                redirect_clipboard: true,
                ..Default::default()
            },
        }
    }

    /// Copie avec un nouvel identifiant (le mot de passe n'est pas copié).
    pub fn duplicate(&self) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: format!("{} (copie)", self.name),
            ..self.clone()
        }
    }

    /// `DOMAINE\utilisateur` ou `utilisateur`.
    pub fn full_username(&self) -> String {
        if self.domain.is_empty() {
            self.username.clone()
        } else {
            format!("{}\\{}", self.domain, self.username)
        }
    }

    /// Recherche insensible à la casse sur nom, hôte, dossier, utilisateur et tags.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        [&self.name, &self.host, &self.folder, &self.username]
            .iter()
            .any(|f| f.to_lowercase().contains(&q))
            || self.tags.iter().any(|t| t.to_lowercase().contains(&q))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_entry_uses_protocol_default_port() {
        assert_eq!(Entry::new("a", Protocol::Ssh).port, 22);
        assert_eq!(Entry::new("a", Protocol::Rdp).port, 3389);
    }

    #[test]
    fn matches_name_host_and_tags() {
        let mut e = Entry::new("Serveur AD", Protocol::Rdp);
        e.host = "dc01.corp.local".into();
        e.tags = vec!["Prod".into()];
        assert!(e.matches("ad"));
        assert!(e.matches("DC01"));
        assert!(e.matches("prod"));
        assert!(e.matches("  "));
        assert!(!e.matches("linux"));
    }

    #[test]
    fn full_username_with_domain() {
        let mut e = Entry::new("a", Protocol::Rdp);
        e.username = "admin".into();
        assert_eq!(e.full_username(), "admin");
        e.domain = "CORP".into();
        assert_eq!(e.full_username(), "CORP\\admin");
    }

    #[test]
    fn duplicate_gets_new_id() {
        let e = Entry::new("a", Protocol::Rdp);
        let d = e.duplicate();
        assert_ne!(e.id, d.id);
        assert_eq!(d.name, "a (copie)");
    }
}
