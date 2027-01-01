//! Hyperviseurs Proxmox VE, VMware vCenter (ou ESXi seul) et Hyper-V : liste des
//! machines, alimentation, snapshots et console. L'envoi HTTP ([`Transport`]) ou
//! WMI ([`hyperv::WmiLink`]) est fourni par l'application ; aucun secret
//! n'apparaît dans les erreurs.
use std::fmt;

use zeroize::Zeroizing;

use crate::model::{Entry, Protocol, WebKind};
use crate::rdp_options::RdpType;
use crate::store::Database;

pub mod hyperv;
pub mod proxmox;
pub mod vsphere;

pub struct Request {
    pub method: &'static str,
    /// Chemin et paramètres, sur le serveur de la fiche.
    pub path: String,
    pub headers: Vec<(&'static str, Zeroizing<String>)>,
    pub body: Zeroizing<String>,
}

#[derive(Default)]
pub struct Response {
    pub status: u16,
    /// Raison donnée à côté du code (Proxmox y met ses messages d'erreur).
    pub reason: String,
    pub cookies: Vec<Zeroizing<String>>,
    /// En-têtes utiles à une session Redfish : `X-Auth-Token` et `Location`.
    pub headers: Vec<(&'static str, Zeroizing<String>)>,
    pub body: Zeroizing<String>,
}

pub trait Transport: Send {
    fn send(&self, r: &Request) -> Result<Response, Error>;
    /// Empreinte SHA-1 du certificat du serveur (`AA:BB:…`), après un premier échange.
    fn thumbprint(&self) -> Option<String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Certificat non reconnu par Windows : empreinte SHA-256 à faire accepter.
    Certificate(String),
    /// Le certificat n'est plus celui accepté pour cette fiche.
    CertificateChanged(String),
    Timeout,
    Unreachable(String),
    /// Utilisateur, mot de passe ou jeton refusé.
    Login(String),
    /// Double authentification demandée.
    Code,
    Forbidden(String),
    /// Session expirée : une nouvelle connexion suffit.
    Expired,
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Certificate(_) => f.write_str(tr!("Le certificat de ce serveur n'est pas reconnu par Windows")),
            Error::CertificateChanged(_) => f.write_str(tr!("Le certificat de ce serveur a changé")),
            Error::Timeout => f.write_str(tr!("Le serveur ne répond pas")),
            Error::Unreachable(m) => f.write_str(&tr!("Serveur injoignable : {m}", m = m)),
            Error::Login(m) if m.is_empty() => f.write_str(tr!("Utilisateur ou mot de passe refusé")),
            Error::Login(m) => f.write_str(&tr!("Connexion refusée : {m}", m = m)),
            Error::Code => f.write_str(tr!("Code de double authentification demandé")),
            Error::Forbidden(m) if m.is_empty() => f.write_str(tr!("Ce compte n'a pas le droit de faire cette action")),
            Error::Forbidden(m) => f.write_str(&tr!("Ce compte n'a pas le droit de faire cette action ({m})", m = m)),
            Error::Expired => f.write_str(tr!("La session a expiré")),
            Error::Other(m) => f.write_str(m),
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    On,
    Off,
    Suspended,
    Unknown,
}

impl Power {
    pub fn label(self) -> &'static str {
        match self {
            Power::On => tr!("Allumée"),
            Power::Off => tr!("Éteinte"),
            Power::Suspended => tr!("Suspendue"),
            Power::Unknown => tr!("Inconnu"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vm {
    /// `qemu/100`, `lxc/101`, `vm-42` ou GUID Hyper-V.
    pub id: String,
    pub name: String,
    /// Nœud Proxmox ou serveur ESXi.
    pub node: String,
    pub container: bool,
    pub template: bool,
    pub power: Power,
    pub cpus: f64,
    /// Part du processeur utilisée (0 à 1).
    pub cpu: Option<f64>,
    pub mem: Option<u64>,
    pub mem_max: u64,
    pub uptime: u64,
    /// Opération en cours (sauvegarde, migration…).
    pub lock: String,
    pub ips: Vec<String>,
    pub hostname: String,
    pub os: Os,
}

impl Vm {
    /// Numéro affiché (`100`), ou l'identifiant vSphere.
    pub fn number(&self) -> &str {
        self.id.rsplit('/').next().unwrap_or(&self.id)
    }

    /// Adresse à mettre dans une fiche : IPv4 d'abord, sinon le nom.
    pub fn address(&self) -> &str {
        let v4 = self.ips.iter().find(|i| i.contains('.'));
        v4.or(self.ips.first()).unwrap_or(if self.hostname.is_empty() { &self.name } else { &self.hostname })
    }

    /// Type de fiche proposé d'après le système.
    pub fn protocol(&self) -> Protocol {
        if self.os == Os::Windows {
            Protocol::Rdp
        } else {
            Protocol::Ssh
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub online: bool,
    pub cpu: Option<f64>,
    pub mem: u64,
    pub mem_max: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Storage {
    pub name: String,
    pub used: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inventory {
    /// « Proxmox VE 8.2.4 », « VMware vCenter Server 8.0.2 ».
    pub product: String,
    pub vms: Vec<Vm>,
    pub nodes: Vec<Node>,
    pub storages: Vec<Storage>,
}

/// Ce qui demande un appel par machine chez Proxmox.
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub ips: Vec<String>,
    pub hostname: String,
    pub os: Os,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOp {
    Start,
    /// Arrêt propre, demandé au système.
    Shutdown,
    Reboot,
    /// Coupure immédiate.
    Stop,
}

impl PowerOp {
    pub const ALL: [PowerOp; 4] = [PowerOp::Start, PowerOp::Shutdown, PowerOp::Reboot, PowerOp::Stop];

    pub fn label(self) -> &'static str {
        match self {
            PowerOp::Start => tr!("Démarrer"),
            PowerOp::Shutdown => tr!("Arrêter proprement"),
            PowerOp::Reboot => tr!("Redémarrer"),
            PowerOp::Stop => tr!("Forcer l'arrêt"),
        }
    }

    pub fn allowed(self, power: Power) -> bool {
        match self {
            PowerOp::Start => power != Power::On && power != Power::Unknown,
            PowerOp::Shutdown | PowerOp::Reboot => power == Power::On,
            PowerOp::Stop => power == Power::On || power == Power::Suspended,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Nom Proxmox, référence vSphere ou chemin WMI.
    pub id: String,
    pub name: String,
    pub description: String,
    /// Date affichable, vide si inconnue.
    pub created: String,
    pub depth: usize,
    /// L'état actuel de la machine en découle.
    pub current: bool,
}

/// Opération suivie par le serveur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub node: String,
    pub id: String,
}

/// `None` : terminée tout de suite, ou sans suivi possible.
pub type Started = Result<Option<Task>>;

/// Page à ouvrir dans un onglet, déjà connectée si possible.
pub struct Page {
    pub path: String,
    /// Cookie de session (nom, valeur), pour ce serveur seulement.
    pub cookie: Option<(&'static str, Zeroizing<String>)>,
}

pub trait Hypervisor: Send {
    /// Ouvre une session ; `code` : double authentification.
    fn login(&mut self, code: Option<&str>) -> Result<()>;
    fn inventory(&mut self) -> Result<Inventory>;
    /// IP, nom et système ; `None` si l'inventaire les donne déjà.
    fn details(&mut self, vm: &Vm) -> Option<Result<Details>>;
    fn power(&mut self, vm: &Vm, op: PowerOp) -> Started;
    /// L'opération est-elle finie ? Une erreur dit pourquoi elle a échoué.
    fn finished(&mut self, task: &Task) -> Result<bool>;
    fn snapshots(&mut self, vm: &Vm) -> Result<Vec<Snapshot>>;
    fn snapshot_create(&mut self, vm: &Vm, name: &str, description: &str, memory: bool) -> Started;
    fn snapshot_restore(&mut self, vm: &Vm, snap: &Snapshot) -> Started;
    fn snapshot_delete(&mut self, vm: &Vm, snap: &Snapshot) -> Started;
    fn console(&mut self, vm: &Vm) -> Result<Page>;
    /// Interface d'administration du serveur.
    fn web(&mut self) -> Page;
    /// Ferme la session côté serveur.
    fn logout(&mut self);
}

/// Client de la fiche, ou `None` si ce n'est pas un hyperviseur joint en HTTPS.
pub fn client(e: &Entry, password: Zeroizing<String>, http: Box<dyn Transport>) -> Option<Box<dyn Hypervisor>> {
    match (e.protocol, e.web_kind) {
        (Protocol::Web, WebKind::Proxmox) => Some(Box::new(proxmox::Proxmox::new(&e.username, &e.domain, password, http))),
        (Protocol::Web, WebKind::VCenter) => Some(Box::new(vsphere::Vsphere::new(&e.full_username(), password, http))),
        _ => None,
    }
}

/// Encodage d'une valeur dans une adresse ou un formulaire.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Nom de snapshot accepté par Proxmox, qui est le plus strict des deux.
pub fn valid_snapshot_name(kind: WebKind, name: &str) -> bool {
    match kind {
        WebKind::Proxmox => {
            let rest = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            (2..=40).contains(&name.len())
                && name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name.chars().all(rest)
                && !name.eq_ignore_ascii_case("current")
        }
        _ => !name.trim().is_empty() && name.chars().count() <= 80,
    }
}

/// Fiches qui ouvrent une machine.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Matches {
    /// Dans le dossier de l'hyperviseur ou en dessous.
    pub near: Vec<uuid::Uuid>,
    /// Ailleurs : peut-être le serveur d'un autre client, à choisir à la main.
    pub far: Vec<uuid::Uuid>,
}

fn bare_host(e: &Entry) -> String {
    let h = e.host.trim().to_lowercase();
    let h = h.split_once("://").map_or(h.as_str(), |(_, r)| r);
    let h = h.split('/').next().unwrap_or(h);
    match h.rsplit_once(':') {
        Some((a, p)) if !a.contains(':') && p.chars().all(|c| c.is_ascii_digit()) => a.to_string(),
        _ => h.trim_matches(['[', ']']).to_string(),
    }
}

/// Associe par adresse IP, nom d'hôte ou nom de fiche. Deux clients ont souvent
/// les mêmes IP : seules les fiches proches de l'hyperviseur sont sûres.
pub fn matches(db: &Database, hyper: &Entry, vm: &Vm) -> Matches {
    let short = |s: &str| s.split('.').next().unwrap_or(s).to_lowercase();
    let (name, hostname) = (vm.name.trim().to_lowercase(), vm.hostname.trim().to_lowercase());
    let hit = |e: &Entry| {
        // Console Hyper-V : l'hôte y sert toutes ses machines, seul l'identifiant dit laquelle.
        if e.protocol == Protocol::Rdp && e.rdp.rdp_type == RdpType::HyperV && !e.rdp.vm_id.trim().is_empty() {
            return e.rdp.vm_id.trim().eq_ignore_ascii_case(&vm.id);
        }
        let host = bare_host(e);
        if host.is_empty() {
            return false;
        }
        let ip = host.parse::<std::net::IpAddr>().is_ok();
        if ip && vm.ips.iter().any(|i| i.eq_ignore_ascii_case(&host)) {
            return true;
        }
        let named = |n: &str| !n.is_empty() && (e.name.trim().to_lowercase() == n || (!ip && (host == n || short(&host) == short(n))));
        named(&name) || named(&hostname)
    };
    let inside =
        |f: &str| hyper.folder.is_empty() || f == hyper.folder || f.strip_prefix(&hyper.folder).is_some_and(|r| r.starts_with('/'));
    let mut m = Matches::default();
    for e in db.entries.iter().filter(|e| e.id != hyper.id && !e.is_hypervisor() && hit(e)) {
        if inside(&e.folder) { &mut m.near } else { &mut m.far }.push(e.id);
    }
    m
}

/// Fiche neuve pour une machine, rangée dans `folder`.
pub fn entry_for(vm: &Vm, protocol: Protocol, folder: &str) -> Entry {
    let mut e = Entry::new(vm.name.clone(), protocol);
    e.host = vm.address().to_string();
    e.folder = crate::store::normalize_folder(folder);
    e
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Méthode, chemin, en-têtes et corps.
    type Seen = (String, String, String, String);

    /// Faux serveur en mémoire : réponses prévues, requêtes gardées.
    #[derive(Clone, Default)]
    pub struct Fake {
        pub seen: Arc<Mutex<Vec<Seen>>>,
        #[allow(clippy::type_complexity)]
        pub reply: Arc<Mutex<Option<Box<dyn FnMut(&Request) -> Result<Response> + Send>>>>,
    }

    impl Fake {
        pub fn new(f: impl FnMut(&Request) -> Result<Response> + Send + 'static) -> Self {
            Self { seen: Default::default(), reply: Arc::new(Mutex::new(Some(Box::new(f)))) }
        }
        pub fn calls(&self) -> Vec<String> {
            self.seen.lock().unwrap().iter().map(|(m, p, _, _)| format!("{m} {p}")).collect()
        }
    }

    impl Transport for Fake {
        fn send(&self, r: &Request) -> Result<Response> {
            let headers = r.headers.iter().map(|(k, v)| format!("{k}: {}", v.as_str())).collect::<Vec<_>>().join("\n");
            self.seen.lock().unwrap().push((r.method.into(), r.path.clone(), headers, r.body.to_string()));
            (self.reply.lock().unwrap().as_mut().unwrap())(r)
        }
        fn thumbprint(&self) -> Option<String> {
            Some("AA:BB".into())
        }
    }

    pub fn ok(body: &str) -> Result<Response> {
        Ok(Response { status: 200, body: Zeroizing::new(body.into()), ..Default::default() })
    }

    pub fn fail(status: u16, reason: &str, body: &str) -> Result<Response> {
        Ok(Response { status, reason: reason.into(), body: Zeroizing::new(body.into()), ..Default::default() })
    }

    /// Suit une opération jusqu'à sa fin.
    pub fn wait(h: &mut dyn Hypervisor, s: Started) -> Result<()> {
        if let Some(t) = s? {
            while !h.finished(&t)? {}
        }
        Ok(())
    }

    pub fn vm(name: &str, ips: &[&str]) -> Vm {
        Vm {
            id: "qemu/100".into(),
            name: name.into(),
            node: "pve1".into(),
            container: false,
            template: false,
            power: Power::On,
            cpus: 2.0,
            cpu: None,
            mem: None,
            mem_max: 0,
            uptime: 0,
            lock: String::new(),
            ips: ips.iter().map(|s| s.to_string()).collect(),
            hostname: String::new(),
            os: Os::Other,
        }
    }

    #[test]
    fn association_sans_melanger_les_clients() {
        let mut db = Database::default();
        let mut add = |name: &str, folder: &str, host: &str| {
            let e = Entry { folder: folder.into(), host: host.into(), ..Entry::new(name, Protocol::Rdp) };
            let id = e.id;
            db.upsert(e);
            id
        };
        let a = add("Compta", "Clients/A/Serveurs", "10.0.0.5");
        let b = add("Paie", "Clients/B", "10.0.0.5");
        let c = add("Clients AB", "Clients/AB", "srv-web.ab.lan:3389");
        let hyper = Entry { folder: "Clients/A".into(), web_kind: WebKind::Proxmox, ..Entry::new("pve", Protocol::Web) };
        assert_eq!(matches(&db, &hyper, &vm("srv-compta", &["10.0.0.5"])), Matches { near: vec![a], far: vec![b] });
        // « Clients/AB » n'est pas un sous-dossier de « Clients/A ».
        assert_eq!(matches(&db, &hyper, &vm("SRV-WEB", &[])), Matches { near: vec![], far: vec![c] });
        assert_eq!(matches(&db, &hyper, &vm("inconnue", &["10.0.0.9"])), Matches::default());
        // Un hyperviseur rangé à la racine voit tout le carnet comme proche.
        let root = Entry { folder: String::new(), ..hyper };
        assert_eq!(matches(&db, &root, &vm("x", &["10.0.0.5"])).near, vec![a, b]);
    }

    #[test]
    fn fiche_proposee() {
        let mut v = vm("SRV-AD", &["fe80::1", "10.0.0.7"]);
        v.os = Os::Windows;
        let e = entry_for(&v, v.protocol(), "Clients/A/");
        assert_eq!((e.name.as_str(), e.host.as_str(), e.port, e.folder.as_str()), ("SRV-AD", "10.0.0.7", 3389, "Clients/A"));
        v.ips.clear();
        v.hostname = "srv-ad.a.lan".into();
        assert_eq!(v.address(), "srv-ad.a.lan");
    }

    #[test]
    fn noms_de_snapshot() {
        for bad in ["", "a", "1avant", "avant maj", "current", "é", &"a".repeat(41)] {
            assert!(!valid_snapshot_name(WebKind::Proxmox, bad), "{bad}");
        }
        assert!(valid_snapshot_name(WebKind::Proxmox, "avant-maj_2"));
        assert!(valid_snapshot_name(WebKind::VCenter, "Avant mise à jour"));
    }

    #[test]
    fn actions_selon_l_etat() {
        let ok = |p| PowerOp::ALL.into_iter().filter(|o| o.allowed(p)).collect::<Vec<_>>();
        assert_eq!(ok(Power::On), [PowerOp::Shutdown, PowerOp::Reboot, PowerOp::Stop]);
        assert_eq!(ok(Power::Off), [PowerOp::Start]);
        assert!(ok(Power::Unknown).is_empty());
    }
}
