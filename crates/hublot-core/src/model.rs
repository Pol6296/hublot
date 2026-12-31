use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Type de connexion géré par Hublot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Protocol {
    Rdp,
    Ssh,
    Vnc,
    Web,
    PowerShell,
    /// Profil OpenVPN : `host` porte son nom, `port` ne sert pas.
    OpenVpn,
    Telnet,
    /// Port série de ce PC : `host` porte son nom (`COM3`), `port` ne sert pas.
    Serial,
}

impl Protocol {
    pub const ALL: [Protocol; 8] = [
        Protocol::Rdp,
        Protocol::Ssh,
        Protocol::Vnc,
        Protocol::Web,
        Protocol::PowerShell,
        Protocol::OpenVpn,
        Protocol::Telnet,
        Protocol::Serial,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Protocol::Rdp => "RDP",
            Protocol::Ssh => "SSH",
            Protocol::Vnc => "VNC",
            Protocol::Web => "Web",
            Protocol::PowerShell => "PowerShell",
            Protocol::OpenVpn => "OpenVPN",
            Protocol::Telnet => "Telnet",
            Protocol::Serial => tr!("Port série"),
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Rdp => 3389,
            Protocol::Ssh => 22,
            Protocol::Vnc => 5900,
            Protocol::Web => 443,
            Protocol::PowerShell => 5985,
            Protocol::OpenVpn | Protocol::Serial => 0,
            Protocol::Telnet => 23,
        }
    }
}

pub use crate::rdp_options::RdpOptions;
pub use crate::serial::SerialOptions;

/// Source des identifiants à l'ouverture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CredentialMode {
    /// Mot de passe du coffre (confié au Gestionnaire d'identification Windows).
    #[default]
    Stored,
    /// Toujours demander le mot de passe : rien n'est confié à Windows, mstsc le demande.
    AskEachTime,
    /// Aucun identifiant fourni par Hublot.
    None,
}

impl CredentialMode {
    pub const ALL: [CredentialMode; 3] = [CredentialMode::Stored, CredentialMode::AskEachTime, CredentialMode::None];

    pub fn label(self) -> &'static str {
        match self {
            CredentialMode::Stored => tr!("Mot de passe enregistré"),
            CredentialMode::AskEachTime => tr!("Toujours demander le mot de passe"),
            CredentialMode::None => tr!("Aucun"),
        }
    }
}

/// Statut d'une fiche.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryStatus {
    #[default]
    Normal,
    Maintenance,
    OutOfService,
    /// Bloque la connexion.
    Locked,
}

impl EntryStatus {
    pub const ALL: [EntryStatus; 4] = [EntryStatus::Normal, EntryStatus::Maintenance, EntryStatus::OutOfService, EntryStatus::Locked];

    pub fn label(self) -> &'static str {
        match self {
            EntryStatus::Normal => tr!("Normal"),
            EntryStatus::Maintenance => tr!("En maintenance"),
            EntryStatus::OutOfService => tr!("Hors service"),
            EntryStatus::Locked => tr!("Verrouillé"),
        }
    }
}

/// `AAAA-MM-JJ` valide (mois 1–12, jour 1–31).
pub fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| {
        s[r].parse::<u32>().ok().filter(|_| b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()))
    };
    matches!((num(0..4), num(5..7), num(8..10)), (Some(_), Some(1..=12), Some(1..=31)))
}

/// Date du jour (UTC) au format `AAAA-MM-JJ`.
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    date_from_days((secs / 86_400) as i64)
}

/// Jours depuis le 1970-01-01 → `AAAA-MM-JJ` (algorithme de H. Hinnant).
fn date_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Ordre des fiches dans un dossier : priorité décroissante, puis nom sans casse.
pub fn tree_cmp(a: &Entry, b: &Entry) -> std::cmp::Ordering {
    b.priority.cmp(&a.priority).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
}

/// Où s'ouvre une connexion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenMode {
    /// Dans un onglet de Hublot (RDP et SSH ; les autres protocoles
    /// s'ouvrent dans leur client).
    #[default]
    Integrated,
    /// Dans le client de Windows (mstsc, terminal, navigateur…).
    External,
}

impl OpenMode {
    pub const ALL: [OpenMode; 2] = [OpenMode::Integrated, OpenMode::External];

    pub fn label(self) -> &'static str {
        match self {
            OpenMode::Integrated => tr!("Intégrée"),
            OpenMode::External => tr!("Externe"),
        }
    }
}

/// Nature d'une fiche web : site, carte de gestion d'un serveur ou hyperviseur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebKind {
    #[default]
    Site,
    /// HPE iLO.
    Ilo,
    /// Dell iDRAC.
    Idrac,
    /// Proxmox VE.
    Proxmox,
    /// VMware vCenter, ou ESXi seul.
    VCenter,
    /// Veeam Backup & Replication.
    Veeam,
    /// NAS Synology (DSM).
    Synology,
    /// NAS QNAP (QTS, QuTS hero).
    Qnap,
    /// Hôte Microsoft Hyper-V, piloté par WMI : ni page web, ni certificat.
    HyperV,
}

/// Navigateur d'une fiche web ouverte hors de Hublot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Browser {
    /// Navigateur par défaut de Windows (ou modèle de commande des Réglages).
    #[default]
    System,
    Chrome,
    Edge,
    Firefox,
}

impl Browser {
    pub const ALL: [Browser; 4] = [Browser::System, Browser::Chrome, Browser::Edge, Browser::Firefox];

    pub fn label(self) -> &'static str {
        match self {
            Browser::System => tr!("Par défaut de Windows"),
            Browser::Chrome => "Chrome",
            Browser::Edge => "Edge",
            Browser::Firefox => "Firefox",
        }
    }
}

/// Types proposés à la création d'une fiche : protocole et nature web.
pub const ENTRY_TYPES: [(Protocol, WebKind); 16] = [
    (Protocol::Rdp, WebKind::Site),
    (Protocol::Ssh, WebKind::Site),
    (Protocol::Telnet, WebKind::Site),
    (Protocol::Serial, WebKind::Site),
    (Protocol::Vnc, WebKind::Site),
    (Protocol::Web, WebKind::Site),
    (Protocol::Web, WebKind::Ilo),
    (Protocol::Web, WebKind::Idrac),
    (Protocol::Web, WebKind::Proxmox),
    (Protocol::Web, WebKind::VCenter),
    (Protocol::Web, WebKind::HyperV),
    (Protocol::Web, WebKind::Veeam),
    (Protocol::Web, WebKind::Synology),
    (Protocol::Web, WebKind::Qnap),
    (Protocol::PowerShell, WebKind::Site),
    (Protocol::OpenVpn, WebKind::Site),
];

/// Nom affiché d'un type de fiche.
pub fn type_label(protocol: Protocol, kind: WebKind) -> &'static str {
    match (protocol, kind) {
        (Protocol::Web, WebKind::Ilo) => "iLO",
        (Protocol::Web, WebKind::Idrac) => "iDRAC",
        (Protocol::Web, WebKind::Proxmox) => "Proxmox",
        (Protocol::Web, WebKind::VCenter) => "vCenter",
        (Protocol::Web, WebKind::Veeam) => "Veeam",
        (Protocol::Web, WebKind::Synology) => "Synology",
        (Protocol::Web, WebKind::Qnap) => "QNAP",
        (Protocol::Web, WebKind::HyperV) => "Hyper-V",
        _ => protocol.label(),
    }
}

/// Icône d'une fiche ou d'un dossier : glyphe du jeu intégré (clé) ou image
/// importée (nom de fichier dans `icons/` à côté de l'exe).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryIcon {
    Builtin(String),
    Custom(String),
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
    /// Dernière ouverture (secondes depuis l'epoch Unix).
    #[serde(default)]
    pub last_used: Option<u64>,
    #[serde(default)]
    pub credentials: CredentialMode,
    #[serde(default)]
    pub status: EntryStatus,
    #[serde(default)]
    pub status_message: String,
    /// Date d'expiration `AAAA-MM-JJ`.
    #[serde(default)]
    pub expires: Option<String>,
    #[serde(default)]
    pub expire_message: String,
    /// Couleur du nom dans l'arbre et l'onglet (`#RRGGBB`).
    #[serde(default)]
    pub color: Option<String>,
    /// Plus grande d'abord dans son dossier.
    #[serde(default)]
    pub priority: i32,
    /// Place choisie à la main dans son dossier ; `None` = ordre par nom.
    #[serde(default)]
    pub position: Option<u32>,
    /// Titre de l'onglet et de la fenêtre de terminal ; vide = nom.
    #[serde(default)]
    pub tab_title: String,
    /// Icône ; `None` = icône du protocole.
    #[serde(default)]
    pub icon: Option<EntryIcon>,
    /// Ouverture dans Hublot ou dans le client externe.
    #[serde(default)]
    pub open_mode: OpenMode,
    /// Fichier `.rdp` d'origine, pour une fiche importée d'un `.rdp`.
    #[serde(default)]
    pub rdp_file: Option<crate::rdpfile::RdpFileData>,
    /// Élément Bitwarden lié (identifiant de l'élément, jamais son contenu) :
    /// fournit l'utilisateur et le mot de passe à la connexion.
    #[serde(default)]
    pub bitwarden_item: Option<String>,
    /// Fiche web : site, carte de gestion ou hyperviseur.
    #[serde(default)]
    pub web_kind: WebKind,
    /// Fiche web en ouverture externe : navigateur à utiliser.
    #[serde(default)]
    pub browser: Browser,
    /// Compte partagé utilisé à la place de l'utilisateur et du mot de passe de la fiche.
    #[serde(default)]
    pub credential: Option<Uuid>,
    /// Reprend les réglages de ses dossiers pour ce qu'elle ne précise pas.
    #[serde(default = "yes")]
    pub inherit: bool,
    /// Le mot de passe n'a pas changé depuis cette date (secondes Unix).
    #[serde(default)]
    pub password_since: Option<u64>,
    /// Hyperviseur : empreinte SHA-256 du certificat accepté, s'il n'est pas reconnu par Windows.
    #[serde(default)]
    pub cert_sha256: Option<String>,
    /// Page web : accepter sans avertissement le certificat présenté par le site.
    #[serde(default)]
    pub accept_cert: bool,
    /// Fiche SSH par laquelle passer pour joindre ce serveur (SSH, RDP et pages web).
    #[serde(default)]
    pub via: Option<Uuid>,
    /// Port série : vitesse, format et contrôle de flux.
    #[serde(default, skip_serializing_if = "SerialOptions::is_default")]
    pub serial: SerialOptions,
    /// Telnet : envoyer l'utilisateur et le mot de passe, en clair, à l'ouverture.
    #[serde(default)]
    pub telnet_login: bool,
}

/// Port d'entrée de DCOM, par lequel passe WMI.
const DCOM_PORT: u16 = 135;

fn yes() -> bool {
    true
}

impl Entry {
    /// Passe par une passerelle Bureau à distance.
    pub fn uses_gateway(&self) -> bool {
        self.protocol == Protocol::Rdp
            && !self.rdp.gateway_host.trim().is_empty()
            && self.rdp.gateway_usage != crate::rdp_options::GatewayUsage::DontUse
    }

    /// Le rebond SSH vaut pour ce type de fiche.
    pub fn can_jump(&self) -> bool {
        matches!(self.protocol, Protocol::Ssh | Protocol::Rdp) || (self.protocol == Protocol::Web && !self.is_hypervisor())
    }

    /// Fiche SSH par laquelle passer, si ce type de fiche le permet.
    pub fn jump(&self) -> Option<Uuid> {
        self.via.filter(|_| self.can_jump())
    }

    /// Serveur et port à joindre directement ; `None` sans hôte, derrière un rebond SSH ou une passerelle RDP.
    pub fn probe(&self) -> Option<(String, u16)> {
        if self.host.trim().is_empty() || self.jump().is_some() || self.uses_gateway() {
            return None;
        }
        self.address()
    }

    /// Serveur et port de la fiche, joignables ou non depuis ce PC.
    pub fn address(&self) -> Option<(String, u16)> {
        if matches!(self.protocol, Protocol::OpenVpn | Protocol::Serial) {
            return None;
        }
        let host = self.host.trim();
        if self.is_hyperv() {
            return Some((host.to_string(), DCOM_PORT));
        }
        if self.protocol == Protocol::Web {
            let url = crate::launch::web_url(self);
            let (scheme, rest) = url.split_once("://")?;
            let authority = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
            let default = if scheme == "http" { 80 } else { 443 };
            return match authority.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => Some((h.to_string(), p.parse().ok()?)),
                _ if authority.is_empty() => None,
                _ => Some((authority.to_string(), default)),
            };
        }
        Some((host.to_string(), self.port))
    }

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
            rdp: crate::shared::base_rdp(),
            last_used: None,
            credentials: CredentialMode::Stored,
            status: EntryStatus::Normal,
            status_message: String::new(),
            expires: None,
            expire_message: String::new(),
            color: None,
            priority: 0,
            position: None,
            tab_title: String::new(),
            icon: None,
            open_mode: OpenMode::default(),
            rdp_file: None,
            bitwarden_item: None,
            web_kind: WebKind::default(),
            browser: Browser::default(),
            credential: None,
            inherit: true,
            password_since: Some(crate::store::now_secs()),
            cert_sha256: None,
            accept_cert: false,
            via: None,
            serial: SerialOptions::default(),
            telnet_login: false,
        }
    }

    /// Ce que la fiche ouvre, en un coup d'œil : adresse, serveur et port, ou profil.
    pub fn target_label(&self) -> String {
        match self.protocol {
            Protocol::Web | Protocol::OpenVpn | Protocol::Serial => self.host.clone(),
            _ => format!("{}:{}", self.host, self.port),
        }
    }

    /// Proxmox, vCenter ou Hyper-V : ouvre la liste de ses machines.
    pub fn is_hypervisor(&self) -> bool {
        self.protocol == Protocol::Web && matches!(self.web_kind, WebKind::Proxmox | WebKind::VCenter | WebKind::HyperV)
    }

    pub fn is_hyperv(&self) -> bool {
        self.protocol == Protocol::Web && self.web_kind == WebKind::HyperV
    }

    /// Carte de gestion d'un serveur, dont l'état se lit par Redfish.
    pub fn is_board(&self) -> bool {
        self.protocol == Protocol::Web && matches!(self.web_kind, WebKind::Ilo | WebKind::Idrac)
    }

    /// S'ouvre seulement dans Hublot : aucun programme de Windows ne prend le relais.
    pub fn only_here(&self) -> bool {
        matches!(self.protocol, Protocol::Telnet | Protocol::Serial) || self.is_hyperv()
    }

    pub fn is_veeam(&self) -> bool {
        self.protocol == Protocol::Web && self.web_kind == WebKind::Veeam
    }

    /// Fiche web qui s'ouvre sur un écran de Hublot et non sur une page.
    pub fn is_native(&self) -> bool {
        self.is_hypervisor() || self.is_veeam()
    }

    /// Nom affiché du type : protocole, carte de gestion ou hyperviseur.
    pub fn type_label(&self) -> &'static str {
        type_label(self.protocol, self.web_kind)
    }

    /// Titre d'onglet : `tab_title` s'il est renseigné, sinon le nom.
    pub fn title(&self) -> &str {
        let t = self.tab_title.trim();
        if t.is_empty() {
            &self.name
        } else {
            t
        }
    }

    /// Couleur personnalisée `#RRGGBB` (ou `RRGGBB`) décodée.
    pub fn color_rgb(&self) -> Option<[u8; 3]> {
        let h = self.color.as_deref()?.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }

    /// La fiche est expirée à la date `today` (`AAAA-MM-JJ`) : date atteinte ou dépassée.
    pub fn is_expired(&self, today: &str) -> bool {
        self.expires.as_deref().is_some_and(|d| valid_date(d) && d <= today)
    }

    /// Copie avec un nouvel identifiant (le mot de passe n'est pas copié).
    pub fn duplicate(&self) -> Self {
        Self { id: Uuid::new_v4(), name: tr!("{} (copie)", self.name), last_used: None, ..self.clone() }
    }

    /// `DOMAINE\utilisateur` ou `utilisateur`.
    pub fn full_username(&self) -> String {
        if self.domain.is_empty() {
            self.username.clone()
        } else {
            format!("{}\\{}", self.domain, self.username)
        }
    }

    /// Texte indexé par la recherche floue : nom, hôte, dossier, utilisateur, tags.
    pub fn search_key(&self) -> String {
        let mut parts = vec![self.name.as_str(), self.host.as_str(), self.folder.as_str(), self.username.as_str()];
        parts.extend(self.tags.iter().map(String::as_str));
        parts.retain(|p| !p.is_empty());
        parts.join(" ")
    }

    /// Recherche insensible à la casse sur nom, hôte, dossier, utilisateur et tags.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        [&self.name, &self.host, &self.folder, &self.username].iter().any(|f| f.to_lowercase().contains(&q))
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

    #[test]
    fn duplicate_resets_last_used() {
        let mut e = Entry::new("a", Protocol::Rdp);
        e.last_used = Some(42);
        assert_eq!(e.duplicate().last_used, None);
    }

    #[test]
    fn search_key_starts_with_name() {
        let mut e = Entry::new("Serveur AD", Protocol::Rdp);
        e.host = "dc01".into();
        e.folder = "Clients/Acme".into();
        e.username = "admin".into();
        e.tags = vec!["prod".into(), "ad".into()];
        assert_eq!(e.search_key(), "Serveur AD dc01 Clients/Acme admin prod ad");
    }

    #[test]
    fn old_entry_json_without_new_fields_loads() {
        let raw = r#"{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389,
            "rdp":{"fullscreen":true,"multimon":false,"admin_session":false,"redirect_drives":false,"redirect_clipboard":true}}"#;
        let e: Entry = serde_json::from_str(raw).unwrap();
        assert!(e.rdp.fullscreen && e.rdp.redirect_clipboard);
        assert_eq!(e.credentials, CredentialMode::Stored);
        assert_eq!(e.status, EntryStatus::Normal);
        assert_eq!((e.expires.as_deref(), e.color.as_deref(), e.priority), (None, None, 0));
        assert_eq!(e.rdp.rdp_type, crate::rdp_options::RdpType::Normal);
        assert_eq!(e.rdp.desktop_size, crate::rdp_options::DesktopSize::Default);
        assert!(!e.rdp.jiggler);
        assert_eq!(e.title(), "srv");
    }

    #[test]
    fn priority_sorts_before_name() {
        let mk = |n: &str, p: i32| {
            let mut e = Entry::new(n, Protocol::Rdp);
            e.priority = p;
            e
        };
        let mut v = [mk("b", 0), mk("Z", 5), mk("a", 0), mk("c", -1), mk("y", 5)];
        v.sort_by(tree_cmp);
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["y", "Z", "a", "b", "c"]);
    }

    #[test]
    fn title_color_and_expiry() {
        let mut e = Entry::new("srv", Protocol::Rdp);
        e.tab_title = "  Prod  ".into();
        assert_eq!(e.title(), "Prod");
        e.color = Some("#FF8000".into());
        assert_eq!(e.color_rgb(), Some([255, 128, 0]));
        e.color = Some("zzz".into());
        assert_eq!(e.color_rgb(), None);
        assert!(!e.is_expired("2026-12-21"));
        e.expires = Some("2026-12-21".into());
        assert!(e.is_expired("2026-12-21"));
        assert!(!e.is_expired("2026-12-20"));
        e.expires = Some("bientôt".into());
        assert!(!e.is_expired("2030-01-01"));
    }

    #[test]
    fn dates() {
        assert!(valid_date("2026-02-28"));
        assert!(!valid_date("2026-13-01"));
        assert!(!valid_date("2026-1-01"));
        assert!(!valid_date("+026-01-01"));
        assert_eq!(date_from_days(0), "1970-01-01");
        assert_eq!(date_from_days(20_808), "2026-12-21");
        assert!(valid_date(&today()));
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;

    #[test]
    fn serveur_a_joindre() {
        let at = |proto, host: &str, port| {
            let mut e = Entry::new("x", proto);
            (e.host, e.port) = (host.into(), port);
            e.probe()
        };
        assert_eq!(at(Protocol::Ssh, " srv ", 2222), Some(("srv".into(), 2222)));
        assert_eq!(at(Protocol::Web, "https://ilo.exemple:8443/a?b=1", 443), Some(("ilo.exemple".into(), 8443)));
        assert_eq!(at(Protocol::Web, "192.0.2.4", 80), Some(("192.0.2.4".into(), 80)));
        assert_eq!(at(Protocol::Web, "192.0.2.4", 443), Some(("192.0.2.4".into(), 443)));
        assert_eq!(at(Protocol::Rdp, "", 3389), None);
        let mut e = Entry::new("x", Protocol::Rdp);
        e.host = "srv".into();
        e.rdp.gateway_host = "passerelle".into();
        assert_eq!(e.probe(), None, "joignable seulement par la passerelle");
    }
}
