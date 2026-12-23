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
//! Le dossier est d'abord écrit en `.tmp`, vérifié, puis renommé.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::store::Database;
use crate::vault::{looks_like_vault, VaultChecker};

pub const MARKER: &str = "hublot-backup.json";
const PREFIX: &str = "hublot-";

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
}

impl Default for Destination {
    fn default() -> Self {
        Self { path: String::new(), schedule: Schedule::default(), keep: 10, enabled: true, last: None }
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
    /// `data.json` sérialisé depuis la base en mémoire.
    pub data: Vec<u8>,
    pub vault: Option<PathBuf>,
    pub icons: Option<PathBuf>,
    /// Journal des connexions, s'il existe.
    pub journal: PathBuf,
    /// Scans réseau enregistrés, s'il y en a.
    pub scans: PathBuf,
}

impl Snapshot {
    pub fn of(db: &Database, vault: &Path, icons: Option<PathBuf>) -> Result<Self> {
        Ok(Self {
            data: serde_json::to_string_pretty(db)?.into_bytes(),
            vault: Some(vault.to_path_buf()),
            icons,
            journal: crate::journal::path_for(vault),
            scans: crate::scandiff::path_for(vault),
        })
    }
}

#[derive(Serialize)]
struct Marker<'a> {
    created: u64,
    app: &'a str,
    files: Vec<String>,
}

/// Fait une sauvegarde dans `dest_dir` ; renvoie le nom du dossier créé.
pub fn run(dest_dir: &Path, snap: &Snapshot, checker: Option<&VaultChecker>, keep: u32, now: u64) -> Result<String> {
    fs::create_dir_all(dest_dir).with_context(|| format!("dossier de destination inaccessible : {}", dest_dir.display()))?;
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
                return Err(e).context("renommage du dossier de sauvegarde");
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
        Some(p) if p.is_file() => Some(fs::read(p).with_context(|| format!("lecture de {}", p.display()))?),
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
    let marker = Marker { created: now, app: env!("CARGO_PKG_VERSION"), files };
    fs::write(tmp.join(MARKER), serde_json::to_vec_pretty(&marker)?)?;

    // Vérification de la copie relue sur le disque.
    let data = fs::read(tmp.join("data.json"))?;
    if data != snap.data {
        bail!("copie de data.json différente de l'original");
    }
    serde_json::from_slice::<Database>(&data).context("copie de data.json illisible")?;
    if let Some(original) = vault {
        let copy = fs::read(tmp.join("vault.bin"))?;
        if copy != original || !looks_like_vault(&copy) {
            bail!("copie de vault.bin différente de l'original ou altérée");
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
        fs::remove_dir_all(dir.join(n)).with_context(|| format!("suppression de l'ancienne sauvegarde {n}"))?;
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
