//! Migrations versionnées de `data.json`.
//!
//! Chaque palier transforme le JSON brut de la version N à N+1. Avant toute
//! migration, le fichier d'origine est copié en `data.json.v<N>.bak`. Une base
//! plus récente que ce programme est refusée (l'app passe en lecture seule).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

/// Version de schéma produite par ce programme.
pub const LATEST: u32 = 5;

/// Version d'un JSON brut (`1` si absente).
pub fn version_of(v: &Value) -> u32 {
    v.get("version").and_then(Value::as_u64).map_or(1, |n| n as u32)
}

/// Chemin de la copie faite avant de migrer depuis `version`.
pub fn backup_path(path: &Path, version: u32) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(format!(".v{version}.bak"));
    path.with_file_name(name)
}

/// Met `value` à jour vers [`LATEST`]. Sauvegarde d'abord le fichier `path`.
/// Renvoie `true` si une migration a eu lieu (le fichier doit être réécrit).
pub fn upgrade(path: &Path, value: &mut Value) -> Result<bool> {
    let from = version_of(value);
    if from > LATEST {
        bail!("{} vient d'une version plus récente de Hublot (schéma {from}, ce programme gère {LATEST})", path.display());
    }
    if from == LATEST {
        return Ok(false);
    }
    let bak = backup_path(path, from);
    if !bak.exists() {
        fs::copy(path, &bak).with_context(|| format!("copie de sauvegarde {}", bak.display()))?;
    }
    migrate_value(value)?;
    Ok(true)
}

/// Applique les paliers sur le JSON brut, sans toucher au disque.
pub fn migrate_value(value: &mut Value) -> Result<()> {
    let mut v = version_of(value);
    while v < LATEST {
        match v {
            1 => migrate_1_to_2(value),
            2 => migrate_2_to_3(value),
            3 => migrate_3_to_4(value),
            4 => migrate_4_to_5(value),
            _ => bail!("aucune migration depuis le schéma {v}"),
        }
        v += 1;
        value["version"] = json!(v);
    }
    Ok(())
}

/// v5 : élément Bitwarden lié par fiche ; CLI et délai de verrouillage.
fn migrate_4_to_5(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("bitwarden_item").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            s.entry("bitwarden_exe").or_insert_with(|| json!(""));
            s.entry("bitwarden_lock_minutes").or_insert_with(|| json!(15));
            s.entry("keep_awake").or_insert_with(|| json!(false));
        }
    }
}

/// v4 : destinations des sauvegardes planifiées.
fn migrate_3_to_4(value: &mut Value) {
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            s.entry("backups").or_insert_with(|| json!([]));
        }
    }
}

/// v3 : mode d'ouverture et fichier `.rdp` d'origine par fiche ; terminal
/// SSH (repris de l'ancien choix Windows Terminal) et modèles de commande.
fn migrate_2_to_3(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("open_mode").or_insert_with(|| json!("Integrated"));
            e.entry("rdp_file").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            let wt = s.get("use_windows_terminal").and_then(Value::as_bool).unwrap_or(true);
            s.entry("ssh_terminal").or_insert_with(|| json!(if wt { "WindowsTerminal" } else { "Console" }));
            s.entry("command_templates").or_insert_with(|| json!({}));
        }
    }
}

/// v2 : icône par fiche, apparence des dossiers.
fn migrate_1_to_2(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("icon").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        obj.entry("folders").or_insert_with(|| json!({}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Database;

    const V1: &str =
        r#"{"version":1,"entries":[{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389}]}"#;

    #[test]
    fn v1_file_is_backed_up_then_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        fs::write(&path, V1).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(db.version, LATEST);
        assert_eq!(db.entries[0].icon, None);
        assert!(db.folders.is_empty());
        // Copie d'origine intacte, fichier réécrit dans la dernière version.
        assert_eq!(fs::read_to_string(backup_path(&path, 1)).unwrap(), V1);
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(version_of(&raw), LATEST);
        assert!(raw["folders"].is_object());
        assert_eq!(raw["entries"][0]["open_mode"], "Integrated");
    }

    #[test]
    fn v2_keeps_the_old_terminal_choice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let v2 = r#"{"version":2,"entries":[],"folders":{},"settings":{"use_windows_terminal":false}}"#;
        fs::write(&path, v2).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(db.settings.ssh_terminal, crate::store::SshTerminal::Console);
        assert!(db.settings.command_templates.is_empty());
        assert_eq!(fs::read_to_string(backup_path(&path, 2)).unwrap(), v2);
    }

    #[test]
    fn v3_gets_an_empty_backup_list() {
        let mut v = json!({"version": 3, "entries": [], "settings": {"theme": "Dark"}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["settings"]["backups"], json!([]));
        assert_eq!(v["settings"]["theme"], "Dark");
    }

    #[test]
    fn v4_gets_bitwarden_defaults() {
        let mut v = json!({"version": 4, "entries": [{"name": "a"}], "settings": {"theme": "Dark", "backups": []}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], 5);
        assert_eq!(v["entries"][0]["bitwarden_item"], Value::Null);
        assert_eq!(v["settings"]["bitwarden_lock_minutes"], 15);
        assert_eq!(v["settings"]["keep_awake"], false);
        assert_eq!(v["settings"]["bitwarden_exe"], "");
        assert_eq!(v["settings"]["theme"], "Dark");
    }

    #[test]
    fn migration_is_idempotent() {
        let mut v: Value = serde_json::from_str(V1).unwrap();
        migrate_value(&mut v).unwrap();
        let once = v.clone();
        migrate_value(&mut v).unwrap();
        assert_eq!(v, once);
    }

    #[test]
    fn missing_version_counts_as_v1() {
        let mut v = json!({"entries": []});
        migrate_value(&mut v).unwrap();
        assert_eq!(version_of(&v), LATEST);
    }

    #[test]
    fn future_version_is_refused_and_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let raw = r#"{"version":99,"entries":[]}"#;
        fs::write(&path, raw).unwrap();
        assert!(Database::load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        assert!(!backup_path(&path, 99).exists());
    }

    #[test]
    fn current_version_writes_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        Database::default().save(&path).unwrap();
        Database::load(&path).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
