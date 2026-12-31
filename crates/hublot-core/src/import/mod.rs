//! Import de connexions : export Remote Desktop Manager (XML `.rdm`/`.xml`),
//! `confCons.xml` de mRemoteNG, base KeePass, CSV, ou export JSON de Hublot. L'analyse ne touche jamais la base : seul
//! [`apply`] la modifie, une fois l'aperçu validé.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::Path;

use anyhow::{bail, Context, Result};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::model::{Entry, Protocol};
use crate::store::Database;
use crate::vault::Vault;

mod bad_file;
mod csv;
pub mod keepass;
mod mremoteng;
mod rdm_xml;

pub use self::bad_file::BadFile;
pub use self::csv::parse_csv;
pub use rdm_xml::parse_rdm_xml;

/// Une connexion lue dans un fichier d'import.
#[derive(Clone)]
pub struct Imported {
    pub entry: Entry,
    /// Mot de passe en clair trouvé dans le fichier ; ira dans le coffre.
    pub password: Option<String>,
    /// Le fichier contenait un mot de passe chiffré (RDM `SafePassword`),
    /// impossible à importer.
    pub encrypted_password: bool,
    /// RDM connaît le mot de passe de cette fiche : à lui demander si l'import ne le range pas.
    pub in_rdm: bool,
}

impl Drop for Imported {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

impl fmt::Debug for Imported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Imported")
            .field("entry", &self.entry)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .field("encrypted_password", &self.encrypted_password)
            .field("in_rdm", &self.in_rdm)
            .finish()
    }
}

/// Résultat de l'analyse d'un fichier.
#[derive(Debug, Default)]
pub struct ImportResult {
    pub items: Vec<Imported>,
    /// Entrées de type non géré, sous la forme « Nom (Type) ».
    pub unsupported: Vec<String>,
    /// Réglages présents dans le fichier mais sans équivalent dans Hublot, et
    /// nombre de connexions concernées.
    pub dropped: BTreeMap<&'static str, usize>,
    /// Le fichier vient de mRemoteNG, et non de RDM.
    pub mremoteng: bool,
    /// Le fichier est un export XML de RDM…
    pub rdm: bool,
    /// … fait sans inclure les identifiants : rien ne dit quelles fiches ont un mot de passe.
    pub without_credentials: bool,
    /// Le fichier est une base KeePass : ce qu'elle contient et qui n'est pas repris.
    pub keepass: Option<keepass::Skipped>,
    /// Entrées dont l'adresse ne dit pas le type, avec cette adresse : voir [`ImportResult::set_untyped`].
    pub untyped: Vec<(usize, String)>,
}

/// Que faire d'une entrée déjà présente dans la base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DupPolicy {
    /// Ignorer le doublon.
    #[default]
    Skip,
    /// Garder la fiche existante et ne compléter que ses champs vides.
    Merge,
    /// Importer quand même, en copie.
    Duplicate,
}

/// Bilan d'un import.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub added: usize,
    pub merged: usize,
    pub skipped: usize,
    /// Mots de passe écrits dans le coffre.
    pub passwords: usize,
    /// Mots de passe en clair présents mais non écrits (pas de coffre,
    /// doublon ignoré, ou fiche fusionnée qui en avait déjà un).
    pub passwords_skipped: usize,
    /// Fiches dont le mot de passe reste à demander à RDM, notées dans `rdm_pending`.
    pub to_recover: usize,
}

/// Lit un fichier d'import selon son extension.
pub fn parse_file(path: &Path) -> Result<ImportResult> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !matches!(ext.as_str(), "rdm" | "xml" | "csv" | "json" | "rdp") {
        bail!(tr!("format non reconnu pour {} (attendu : .rdm, .xml, .csv, .json ou .rdp)", path.display()));
    }
    const MAX: u64 = 50 * 1024 * 1024;
    let size = std::fs::metadata(path).with_context(|| tr!("lecture de {}", path.display()))?.len();
    if size > MAX {
        bail!(tr!("fichier trop volumineux ({} Mo, maximum 50 Mo)", size / (1024 * 1024)));
    }
    let bytes = std::fs::read(path).with_context(|| tr!("lecture de {}", path.display()))?;
    if ext == "rdp" {
        // Le fichier entier est gardé dans la fiche : ordre, clés inconnues et signature compris.
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tr!("Connexion RDP").into());
        let entry = crate::rdpfile::import(&name, &bytes).with_context(|| tr!("fichier .rdp invalide : {}", path.display()))?;
        return Ok(ImportResult {
            items: vec![Imported { entry, password: None, encrypted_password: false, in_rdm: false }],
            ..Default::default()
        });
    }
    let text = match decode(&bytes) {
        Ok(text) => text,
        Err(_) if matches!(ext.as_str(), "rdm" | "xml") && !starts_like_xml(&bytes) => bail!(bad_file::binary(&bytes)),
        // Coupé au milieu d'une lettre accentuée.
        Err(e) if e.downcast_ref::<std::str::Utf8Error>().is_some_and(|e| e.error_len().is_none()) => bail!(BadFile::Damaged),
        Err(e) => return Err(e.context(tr!("encodage illisible dans {}", path.display()))),
    };
    match ext.as_str() {
        "csv" => parse_csv(&text),
        "json" => parse_json(&text).with_context(|| tr!("export Hublot invalide dans {}", path.display())),
        _ if mremoteng::is_mremoteng(&text) => mremoteng::parse(&text),
        _ => parse_rdm_xml(&text),
    }
}

fn starts_like_xml(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    matches!(bytes, [0xFF, 0xFE, b'<', 0, ..] | [0xFE, 0xFF, 0, b'<', ..]) || bytes.trim_ascii_start().starts_with(b"<")
}

/// Texte UTF-8 (BOM toléré) ou UTF-16 avec BOM.
fn decode(bytes: &[u8]) -> Result<String> {
    let utf16 = |le: bool| -> Result<String> {
        let units: Vec<u16> =
            bytes[2..].as_chunks::<2>().0.iter().map(|&c| if le { u16::from_le_bytes(c) } else { u16::from_be_bytes(c) }).collect();
        Ok(String::from_utf16(&units)?)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => Ok(std::str::from_utf8(rest)?.to_owned()),
        _ => Ok(std::str::from_utf8(bytes)?.to_owned()),
    }
}

type DupKey = (Protocol, String, u16, String, String);

/// Même protocole, hôte, port, utilisateur et cible (insensible à la casse) = doublon.
/// `None` sans adresse : rien ne dit alors que deux fiches désignent la même machine.
fn dup_key(e: &Entry) -> Option<DupKey> {
    let plain = |s: &str| s.trim().to_lowercase();
    let r = &e.rdp;
    // Un même hôte porte plusieurs consoles Hyper-V ou plusieurs applications.
    let target = [&r.vm_id, &r.remote_app_program, &r.remote_app_cmdline, &r.alternate_shell].map(|s| plain(s)).join("\n");
    Some((e.protocol, plain(&e.host), e.port, plain(&e.username), target)).filter(|k| !k.1.is_empty())
}

/// Reconnaît les fiches déjà dans la base, et celles répétées dans le fichier.
struct Known {
    base: HashMap<DupKey, Uuid>,
    /// Dans un même fichier, le dossier compte : deux clients ont souvent les mêmes adresses privées.
    file: HashMap<(DupKey, String), Uuid>,
}

impl Known {
    fn new(db: &Database) -> Self {
        let mut base = HashMap::with_capacity(db.entries.len());
        for e in &db.entries {
            if let Some(k) = dup_key(e) {
                base.entry(k).or_insert(e.id);
            }
        }
        Self { base, file: HashMap::new() }
    }

    fn find(&self, e: &Entry) -> Option<Uuid> {
        let k = dup_key(e)?;
        self.base.get(&k).or_else(|| self.file.get(&(k.clone(), e.folder.to_lowercase()))).copied()
    }

    fn add(&mut self, e: &Entry) {
        if let Some(k) = dup_key(e) {
            self.file.entry((k, e.folder.to_lowercase())).or_insert(e.id);
        }
    }
}

/// Pour chaque entrée lue : existe-t-elle déjà dans la base, ou plus haut dans le fichier ?
pub fn duplicates(db: &Database, items: &[Imported]) -> Vec<bool> {
    let mut known = Known::new(db);
    let mut seen = |e: &Entry| {
        let found = known.find(e).is_some();
        known.add(e);
        found
    };
    items.iter().map(|it| seen(&it.entry)).collect()
}

/// Ajoute les entrées à la base ; les mots de passe vont uniquement dans le
/// coffre (écrit par [`Vault::set`]). Ceux qui restent à demander à RDM sont
/// notés dans `rdm_pending`. La base n'est pas enregistrée ici.
pub fn apply(db: &mut Database, mut vault: Option<&mut Vault>, items: Vec<Imported>, policy: DupPolicy) -> Result<Report> {
    let mut left = BTreeSet::new();
    let done = add_items(db, vault.as_deref_mut(), items, policy, &mut left);
    // Même après une erreur : les fiches déjà ajoutées attendent leur mot de passe.
    let left: Vec<Uuid> = crate::rdm::wanted(db, vault.as_deref()).into_iter().filter(|id| left.contains(id)).collect();
    let to_recover = left.len();
    let pending = &mut db.settings.rdm_pending;
    let old: BTreeSet<Uuid> = pending.iter().copied().collect();
    pending.extend(left.into_iter().filter(|id| !old.contains(id)));
    Ok(Report { to_recover, ..done? })
}

fn add_items(
    db: &mut Database,
    mut vault: Option<&mut Vault>,
    items: Vec<Imported>,
    policy: DupPolicy,
    left: &mut BTreeSet<Uuid>,
) -> Result<Report> {
    let mut report = Report::default();
    let mut known = Known::new(db);
    for mut item in items {
        let password = item.password.take().map(Zeroizing::new);
        let (mut entry, in_rdm) = (item.entry.clone(), item.in_rdm);
        let found = known.find(&entry);
        let target = match (found, policy) {
            (Some(_), DupPolicy::Skip) => {
                report.skipped += 1;
                None
            }
            (Some(id), DupPolicy::Merge) => {
                if let Some(existing) = db.entries.iter_mut().find(|x| x.id == id) {
                    merge_into(existing, &entry);
                }
                report.merged += 1;
                Some(id)
            }
            _ => {
                entry.id = Uuid::new_v4();
                let id = entry.id;
                known.add(&entry);
                db.entries.push(entry);
                report.added += 1;
                Some(id)
            }
        };
        // Fiche déjà là et coffre fermé : elle a peut-être son mot de passe, on ne l'annonce pas manquant.
        if let Some(id) = target.or(found).filter(|_| in_rdm && (found.is_none() || policy == DupPolicy::Duplicate || vault.is_some())) {
            left.insert(id);
        }
        let Some(password) = password.filter(|p| !p.is_empty()) else { continue };
        match (target, vault.as_deref_mut()) {
            (Some(id), Some(v)) if v.get(id).is_none() => {
                v.set(id, &password)?;
                report.passwords += 1;
            }
            _ => report.passwords_skipped += 1,
        }
    }
    Ok(report)
}

/// Complète les champs vides de `existing` avec ceux de `new`.
fn merge_into(existing: &mut Entry, new: &Entry) {
    for (dst, src) in [
        (&mut existing.host, &new.host),
        (&mut existing.username, &new.username),
        (&mut existing.domain, &new.domain),
        (&mut existing.notes, &new.notes),
        (&mut existing.folder, &new.folder),
    ] {
        if dst.trim().is_empty() && !src.trim().is_empty() {
            dst.clone_from(src);
        }
    }
}

/// Type RDM (ou nom court) → protocole Hublot. `Ok(None)` pour un groupe,
/// `Err(())` pour un type non géré.
pub(crate) fn map_type(t: &str) -> std::result::Result<Option<Protocol>, ()> {
    Ok(Some(match t.trim().to_ascii_lowercase().as_str() {
        "rdpconfigured" | "rdp" => Protocol::Rdp,
        "sshshell" | "putty" | "sshtunnel" | "ssh" => Protocol::Ssh,
        "vnc" => Protocol::Vnc,
        "webbrowser" | "web" => Protocol::Web,
        "powershellremoteconsole" | "powershell" => Protocol::PowerShell,
        "telnet" => Protocol::Telnet,
        "group" => return Ok(None),
        _ => return Err(()),
    }))
}

/// Export JSON Hublot/Relais : mêmes normalisations que les autres formats
/// (nom, hôte, dossier, port 0), nouveaux identifiants.
pub fn parse_json(text: &str) -> Result<ImportResult> {
    let entries: Vec<Entry> = serde_json::from_str(text)?;
    let items = entries
        .into_iter()
        .map(|mut entry| {
            entry.id = Uuid::new_v4();
            entry.name = entry.name.trim().to_string();
            entry.host = entry.host.trim().to_string();
            entry.username = entry.username.trim().to_string();
            entry.domain = entry.domain.trim().to_string();
            entry.folder = folder_path(&entry.folder);
            if entry.port == 0 {
                entry.port = entry.protocol.default_port();
            }
            entry.last_used = None;
            Imported { entry, password: None, encrypted_password: false, in_rdm: false }
        })
        .collect();
    Ok(ImportResult { items, ..Default::default() })
}

/// `A\B\C` (ou `A/B/C`) → `A/B/C`, segments rognés ; vides, `.` et `..` retirés.
pub fn folder_path(group: &str) -> String {
    group.split(['\\', '/']).map(str::trim).filter(|s| !s.is_empty() && *s != "." && *s != "..").collect::<Vec<_>>().join("/")
}

/// Sépare `hote:port` et `[v6]:port`. Une IPv6 nue n'est pas coupée.
pub(crate) fn split_host_port(s: &str) -> (String, Option<u16>) {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('[') {
        if let Some((host, after)) = rest.split_once(']') {
            let port = after.strip_prefix(':').and_then(|p| p.parse().ok());
            return (host.to_string(), port);
        }
    }
    if let Some((host, port)) = s.rsplit_once(':') {
        if !host.contains(':') {
            if let Ok(p) = port.parse::<u16>() {
                return (host.to_string(), Some(p));
            }
        }
    }
    (s.to_string(), None)
}

/// Construit l'entrée à partir des champs bruts communs aux formats XML et CSV.
pub(crate) struct Raw {
    pub name: String,
    pub kind: String,
    pub folder: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub domain: String,
    pub notes: String,
    pub favorite: bool,
    pub password: Option<String>,
    pub encrypted_password: bool,
    pub in_rdm: bool,
    /// Options RDP lues dans le fichier (RDM XML) ; `None` = options d'une fiche neuve.
    pub rdp: Option<crate::model::RdpOptions>,
}

impl Raw {
    /// Ajoute l'entrée au résultat, ou la note comme non reconnue.
    pub(crate) fn push_into(self, out: &mut ImportResult) {
        let protocol = match map_type(&self.kind) {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(()) => {
                out.unsupported.push(format!("{} ({})", self.name, self.kind.trim()));
                return;
            }
        };
        let mut entry = Entry::new(self.name.trim(), protocol);
        entry.folder = folder_path(&self.folder);
        let (host, url_port) = if protocol == Protocol::Web { (self.host.trim().to_string(), None) } else { split_host_port(&self.host) };
        entry.host = host;
        entry.port = self.port.trim().parse::<u16>().ok().filter(|p| *p != 0).or(url_port).unwrap_or(protocol.default_port());
        entry.username = self.username.trim().to_string();
        entry.domain = self.domain.trim().to_string();
        entry.notes = self.notes.trim().to_string();
        entry.favorite = self.favorite;
        if let (Protocol::Rdp, Some(rdp)) = (protocol, self.rdp) {
            entry.rdp = rdp;
        }
        out.items.push(Imported {
            entry,
            password: self.password.filter(|p| !p.is_empty()),
            encrypted_password: self.encrypted_password,
            in_rdm: self.in_rdm,
        });
    }
}

#[cfg(test)]
mod tests;
