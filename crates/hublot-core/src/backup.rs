//! Sauvegardes planifiées de la base vers un ou plusieurs dossiers.
//!
//! Chaque sauvegarde est un dossier `hublot-AAAAMMJJ-HHMMSS` qui contient :
//! - `data.json`, reconstruit depuis la base en mémoire (Hublot en est le
//!   seul écrivain : l'instantané est cohérent même base ouverte) ;
//! - `vault.bin`, copié tel quel (il reste chiffré) ;
//! - `journal.jsonl`, le journal des connexions, et `scans.json`, les scans réseau enregistrés ;
//! - `icons/`, les images d'icônes importées ;
//! - `hublot-backup.json`, la marque qui permet de reconnaître les dossiers
//!   créés par Hublot (seuls ceux-là sont concernés par la rétention).
//!
//! Le dossier est d'abord écrit en `.tmp`, vérifié, puis renommé. La marque garde
//! l'empreinte SHA-256 de chaque fichier : [`inspect`] les compare plus tard.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::store::Database;
use crate::vault::{looks_like_vault, VaultChecker};

pub const MARKER: &str = "hublot-backup.json";
const PREFIX: &str = "hublot-";
/// Attente avant de retenter une sauvegarde ratée (disque débranché, partage absent).
pub const RETRY_AFTER: u64 = 30 * 60;
/// Tentatives gardées par destination.
pub const HISTORY: usize = 20;
/// Au-delà, un essai de restauration est à refaire.
pub const RESTORE_TEST_DAYS: u64 = 90;

/// Quand sauvegarder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Schedule {
    /// Toutes les `minutes` minutes.
    Interval { minutes: u32 },
    /// Chaque jour à heure fixe (heure locale).
    Daily { hour: u8, minute: u8 },
}

impl Default for Schedule {
    fn default() -> Self {
        Schedule::Daily { hour: 12, minute: 0 }
    }
}

/// Résultat de la dernière sauvegarde vers une destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupStatus {
    /// Heure de la tentative (secondes Unix).
    pub at: u64,
    pub ok: bool,
    /// Nom du dossier créé, ou message d'erreur.
    pub message: String,
}

/// Un dossier de destination et sa planification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Destination {
    pub path: String,
    pub schedule: Schedule,
    /// Nombre de sauvegardes gardées dans ce dossier (au moins 1).
    pub keep: u32,
    pub enabled: bool,
    pub last: Option<BackupStatus>,
    /// Heure de la dernière sauvegarde réussie.
    pub last_ok: Option<u64>,
    /// Dernières tentatives, la plus récente d'abord.
    pub history: Vec<BackupStatus>,
}

impl Destination {
    /// Enregistre le résultat d'une sauvegarde.
    pub fn record(&mut self, status: BackupStatus) {
        if status.ok {
            self.last_ok = Some(status.at);
        }
        self.history.insert(0, status.clone());
        self.history.truncate(HISTORY);
        self.last = Some(status);
    }

    /// Une sauvegarde est-elle due ? Après un échec, on réessaie sans attendre le créneau suivant.
    pub fn is_due(&self, now: u64, offset: i64) -> bool {
        if !self.enabled || self.path.trim().is_empty() {
            return false;
        }
        let last = self.last.as_ref();
        due(now, offset, last.map(|s| s.at), self.schedule) || last.is_some_and(|s| !s.ok && now >= s.at.saturating_add(RETRY_AFTER))
    }

    /// Âge au-delà duquel la dernière réussite est trop ancienne : deux créneaux manqués.
    fn too_old(&self) -> u64 {
        match self.schedule {
            Schedule::Daily { .. } => 2 * 86_400,
            Schedule::Interval { minutes } => (u64::from(minutes.max(1)) * 60 * 2).max(86_400),
        }
    }

    /// Ce qui ne va pas dans le suivi de cette destination, sans lire le disque.
    pub fn trouble(&self, now: u64) -> Option<Trouble> {
        if !self.enabled || self.path.trim().is_empty() {
            return None;
        }
        match (self.last_ok, &self.last) {
            (at, Some(s)) if !s.ok => Some(Trouble::Failed { since: at, why: s.message.clone() }),
            (None, _) => Some(Trouble::Never),
            (Some(at), _) if now.saturating_sub(at) > self.too_old() => Some(Trouble::Old(at)),
            _ => None,
        }
    }
}

/// Souci d'une destination de sauvegarde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    Never,
    /// Dernière réussite, trop ancienne.
    Old(u64),
    /// Dernière tentative en échec ; `since` : dernière réussite connue.
    Failed {
        since: Option<u64>,
        why: String,
    },
}

impl Default for Destination {
    fn default() -> Self {
        Self { path: String::new(), schedule: Schedule::default(), keep: 10, enabled: true, last: None, last_ok: None, history: Vec::new() }
    }
}

/// Écart entre l'heure locale et l'heure UTC à l'instant `unix`, en secondes.
pub fn local_offset(unix: u64) -> i64 {
    let [y, mo, d, h, mi, s] = crate::multiping::local_parts(unix);
    let local =
        days_from_civil(i64::from(y), i64::from(mo), i64::from(d)) * 86_400 + i64::from(h) * 3600 + i64::from(mi) * 60 + i64::from(s);
    local - unix as i64
}

/// Jours depuis le 1970-01-01 (algorithme de H. Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Dernier créneau prévu à `now` ou avant (secondes Unix), `None` pour un intervalle.
fn last_slot(now: u64, offset: i64, schedule: Schedule) -> Option<i64> {
    let Schedule::Daily { hour, minute } = schedule else { return None };
    let local_now = now as i64 + offset;
    let mut slot = local_now - local_now.rem_euclid(86_400) + i64::from(hour.min(23)) * 3600 + i64::from(minute.min(59)) * 60;
    if slot > local_now {
        slot -= 86_400;
    }
    Some(slot - offset)
}

/// Une sauvegarde est-elle due ? `last` = heure de la dernière tentative.
/// Un créneau manqué (PC éteint) est dû dès le démarrage suivant.
pub fn due(now: u64, offset: i64, last: Option<u64>, schedule: Schedule) -> bool {
    let Some(last) = last else { return true };
    match schedule {
        Schedule::Interval { minutes } => now >= last + u64::from(minutes.max(1)) * 60,
        Schedule::Daily { .. } => last_slot(now, offset, schedule).is_some_and(|slot| (last as i64) < slot),
    }
}

/// `hublot-AAAAMMJJ-HHMMSS` en heure locale.
pub fn folder_name(unix: u64) -> String {
    let [y, mo, d, h, mi, s] = crate::multiping::local_parts(unix);
    format!("{PREFIX}{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")
}

/// Ce qui est sauvegardé.
pub struct Snapshot {
    /// `data.json` sérialisé depuis la base en mémoire, chiffré si le carnet l'est.
    pub data: Vec<u8>,
    entries: usize,
    /// Clé du carnet chiffré, pour relire la copie.
    key: Option<crate::sealed::Key>,
    pub vault: Option<PathBuf>,
    pub icons: Option<PathBuf>,
    /// Journal des connexions, s'il existe.
    pub journal: PathBuf,
    /// Scans réseau enregistrés, s'il y en a.
    pub scans: PathBuf,
}

impl Snapshot {
    pub fn of(db: &Database, vault: &Path, icons: Option<PathBuf>) -> Result<Self> {
        let near = vault.with_file_name("data.json");
        Ok(Self {
            data: crate::sealed::encode(&near, serde_json::to_string_pretty(db)?.as_bytes())?,
            entries: db.entries.len(),
            key: crate::sealed::key_for(&near),
            vault: Some(vault.to_path_buf()),
            icons,
            journal: crate::journal::path_for(vault),
            scans: crate::scandiff::path_for(vault),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Marker {
    pub created: u64,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub files: Vec<String>,
    /// Empreintes SHA-256 ; vide avant la 0.15.
    #[serde(default)]
    pub sha256: BTreeMap<String, String>,
    /// Nombre de fiches, lisible même si le carnet est chiffré.
    #[serde(default)]
    pub entries: Option<usize>,
}

impl Marker {
    /// Marque de `dir`, avec les empreintes de `files` relues sur le disque.
    pub fn of(dir: &Path, files: Vec<String>, entries: Option<usize>, now: u64) -> Result<Self> {
        let hash = |f: &String| Ok((f.clone(), sha256(&fs::read(dir.join(f)).with_context(|| tr!("relecture de {f}", f = f))?)));
        let sha256 = files.iter().map(hash).collect::<Result<_>>()?;
        Ok(Self { created: now, app: env!("CARGO_PKG_VERSION").into(), files, sha256, entries })
    }

    pub fn write(&self, dir: &Path) -> Result<()> {
        Ok(fs::write(dir.join(MARKER), serde_json::to_vec_pretty(self)?)?)
    }
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// État d'une sauvegarde relue sur le disque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    /// Secondes Unix.
    pub at: u64,
    /// Nombre de fiches ; `None` : inconnu.
    pub entries: Option<usize>,
    pub vault: bool,
    /// Le carnet est chiffré.
    pub sealed: bool,
    /// Empreintes présentes et toutes comparées (absentes avant la 0.15).
    pub hashed: bool,
    /// Pourquoi elle ne pourrait pas être restaurée.
    pub problem: Option<String>,
}

/// Relit toute une sauvegarde : fichiers présents, empreintes, carnet et coffre lisibles.
pub fn inspect(dir: &Path) -> Inspection {
    let mut out = Inspection { at: 0, entries: None, vault: dir.join("vault.bin").is_file(), sealed: false, hashed: false, problem: None };
    let mut problem = |p: String| {
        out.problem.get_or_insert(p);
    };
    let marker: Option<Marker> = fs::read(dir.join(MARKER)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    match &marker {
        None => problem(tr!("fichier marque illisible").into()),
        Some(m) => {
            (out.at, out.entries) = (m.created, m.entries);
            out.hashed = !m.sha256.is_empty();
            for f in &m.files {
                match (fs::read(dir.join(f)), m.sha256.get(f)) {
                    (Err(_), _) => problem(tr!("{f} manque ou ne se lit pas", f = f)),
                    (Ok(b), Some(h)) if sha256(&b) != *h => problem(tr!("{f} a été modifié ou abîmé", f = f)),
                    _ => {}
                }
            }
        }
    }
    match fs::read(dir.join("data.json")) {
        Err(_) => problem(tr!("data.json manque ou ne se lit pas").into()),
        Ok(raw) if crate::sealed::is_sealed(&raw) => {
            out.sealed = true;
            if !out.vault {
                problem(tr!("carnet chiffré sans son coffre").into());
            }
        }
        Ok(raw) => match serde_json::from_slice::<Value>(&raw).ok().and_then(|v| Some(v["entries"].as_array()?.len())) {
            Some(n) => out.entries = Some(n),
            None => {
                out.entries = None;
                problem(tr!("carnet illisible").into());
            }
        },
    }
    if out.vault && !fs::read(dir.join("vault.bin")).is_ok_and(|v| looks_like_vault(&v)) {
        problem(tr!("le coffre est abîmé").into());
    }
    out
}

/// Dernière sauvegarde de `dir`, relue. Erreur si le dossier est inaccessible ou vide.
pub fn check_latest(dir: &Path) -> Result<Inspection> {
    fs::read_dir(dir).with_context(|| tr!("dossier inaccessible : {}", dir.display()))?;
    let name = list(dir).pop().context(tr!("aucune sauvegarde dans ce dossier"))?;
    Ok(inspect(&dir.join(name)))
}

/// Fait une sauvegarde dans `dest_dir` ; renvoie le nom du dossier créé.
pub fn run(dest_dir: &Path, snap: &Snapshot, checker: Option<&VaultChecker>, keep: u32, now: u64) -> Result<String> {
    fs::create_dir_all(dest_dir).with_context(|| tr!("dossier de destination inaccessible : {}", dest_dir.display()))?;
    let base = folder_name(now);
    let mut name = base.clone();
    let mut n = 2;
    while dest_dir.join(&name).exists() {
        name = format!("{base}-{n}");
        n += 1;
    }
    let tmp = dest_dir.join(format!("{name}.tmp"));
    let result = write_and_check(&tmp, snap, checker, now);
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let final_dir = dest_dir.join(&name);
    // Un dossier synchronisé (OneDrive, Google Drive) peut bloquer un instant.
    let mut tries = 0;
    loop {
        match fs::rename(&tmp, &final_dir) {
            Ok(()) => break,
            Err(_) if tries < 3 => {
                tries += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                return Err(e).context(tr!("renommage du dossier de sauvegarde"));
            }
        }
    }
    prune(dest_dir, keep, &name)?;
    Ok(name)
}

fn write_and_check(tmp: &Path, snap: &Snapshot, checker: Option<&VaultChecker>, now: u64) -> Result<()> {
    fs::create_dir_all(tmp)?;
    let mut files = vec!["data.json".to_string()];
    fs::write(tmp.join("data.json"), &snap.data)?;
    let vault = match &snap.vault {
        Some(p) if p.is_file() => Some(fs::read(p).with_context(|| tr!("lecture de {}", p.display()))?),
        _ => None,
    };
    if let Some(bytes) = &vault {
        fs::write(tmp.join("vault.bin"), bytes)?;
        files.push("vault.bin".into());
    }
    if let Some(dir) = snap.icons.as_ref().filter(|d| d.is_dir()) {
        let out = tmp.join("icons");
        fs::create_dir_all(&out)?;
        for f in fs::read_dir(dir)?.flatten().filter(|f| f.path().is_file()) {
            fs::copy(f.path(), out.join(f.file_name()))?;
            files.push(format!("icons/{}", f.file_name().to_string_lossy()));
        }
    }
    for (from, name) in [(&snap.journal, crate::journal::FILE), (&snap.scans, crate::scandiff::FILE)] {
        if from.is_file() {
            fs::copy(from, tmp.join(name))?;
            files.push(name.into());
        }
    }
    Marker::of(tmp, files, Some(snap.entries), now)?.write(tmp)?;

    // Vérification de la copie relue sur le disque.
    let data = fs::read(tmp.join("data.json"))?;
    if data != snap.data {
        bail!(tr!("copie de data.json différente de l'original"));
    }
    let plain = match &snap.key {
        Some(k) => k.open("data.json", &data)?,
        None => zeroize::Zeroizing::new(data),
    };
    serde_json::from_slice::<Database>(&plain).context(tr!("copie de data.json illisible"))?;
    if snap.key.is_some() && vault.is_none() {
        bail!(tr!("carnet chiffré sans son coffre : la copie serait illisible"));
    }
    if let Some(original) = vault {
        let copy = fs::read(tmp.join("vault.bin"))?;
        if copy != original || !looks_like_vault(&copy) {
            bail!(tr!("copie de vault.bin différente de l'original ou altérée"));
        }
        if let Some(c) = checker {
            c.verify(&copy)?;
        }
    }
    Ok(())
}

/// Sauvegardes Hublot présentes dans `dir`, de la plus ancienne à la plus récente.
pub fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().join(MARKER).is_file())
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|n| is_backup_name(n))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `hublot-AAAAMMJJ-HHMMSS` ou `hublot-AAAAMMJJ-HHMMSS-N`.
fn is_backup_name(n: &str) -> bool {
    let Some(rest) = n.strip_prefix(PREFIX) else { return false };
    let mut parts = rest.split('-');
    let date = parts.next().unwrap_or("");
    let time = parts.next().unwrap_or("");
    let extra = parts.next();
    date.len() == 8
        && time.len() == 6
        && date.chars().chain(time.chars()).all(|c| c.is_ascii_digit())
        && extra.is_none_or(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
        && parts.next().is_none()
}

/// Garde les `keep` sauvegardes les plus récentes et retire les `.tmp`
/// laissés par une sauvegarde interrompue. Seuls les dossiers créés par
/// Hublot (nom et fichier marque) sont supprimés.
pub fn prune(dir: &Path, keep: u32, current: &str) -> Result<usize> {
    let names = list(dir);
    let excess = names.len().saturating_sub(keep.max(1) as usize);
    let mut removed = 0;
    for n in names.iter().take(excess).filter(|n| n.as_str() != current) {
        fs::remove_dir_all(dir.join(n)).with_context(|| tr!("suppression de l'ancienne sauvegarde {n}", n = n))?;
        removed += 1;
    }
    for e in fs::read_dir(dir)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(stem) = n.strip_suffix(".tmp") {
            if is_backup_name(stem) && (e.path().join(MARKER).is_file() || e.path().join("data.json").is_file()) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests;
