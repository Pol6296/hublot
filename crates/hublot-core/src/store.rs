use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::Entry;

pub const DB_VERSION: u32 = 1;

/// Mode portable : les données vivent à côté de `hublot.exe`, pour que le
/// dossier puisse être copié tel quel (clé USB, autre poste).
pub fn portable_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("chemin de l'exécutable introuvable")?;
    Ok(exe.parent().context("dossier de l'exécutable introuvable")?.to_path_buf())
}

/// Thème de l'interface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    /// Suit le thème clair/sombre de Windows.
    #[default]
    System,
    Light,
    Dark,
}

/// Réglages globaux de l'application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Ouvre SSH / PowerShell dans Windows Terminal si disponible.
    pub use_windows_terminal: bool,
    /// Chemin du client VNC (RealVNC, TightVNC, UltraVNC...).
    pub vnc_viewer: String,
    pub theme: ThemeChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            use_windows_terminal: true,
            vnc_viewer: String::new(),
            theme: ThemeChoice::System,
        }
    }
}

/// Base de connexions, sérialisée en JSON. Les mots de passe n'y sont jamais
/// écrits : ils vivent dans le Gestionnaire d'identification Windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Database {
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub settings: Settings,
}

impl Default for Database {
    fn default() -> Self {
        Self {
            version: DB_VERSION,
            entries: Vec::new(),
            settings: Settings::default(),
        }
    }
}

impl Database {
    /// `data.json` à côté de `hublot.exe`.
    pub fn default_path() -> Result<PathBuf> {
        Ok(portable_dir()?.join("data.json"))
    }

    /// Charge la base ; un fichier absent donne une base vide.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("JSON invalide dans {}", path.display()))
    }

    /// Écrit via un fichier temporaire pour ne jamais laisser une base tronquée.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        fs::rename(&tmp, path).with_context(|| format!("écriture de {}", path.display()))
    }

    pub fn get(&self, id: Uuid) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Ajoute ou remplace l'entrée portant le même identifiant.
    pub fn upsert(&mut self, entry: Entry) {
        match self.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(slot) => *slot = entry,
            None => self.entries.push(entry),
        }
    }

    pub fn remove(&mut self, id: Uuid) -> Option<Entry> {
        let pos = self.entries.iter().position(|e| e.id == id)?;
        Some(self.entries.remove(pos))
    }

    /// Tous les dossiers utilisés, triés.
    pub fn folders(&self) -> BTreeSet<String> {
        self.entries.iter().map(|e| e.folder.clone()).collect()
    }

    /// Exporte les entrées (sans mots de passe) dans un fichier JSON.
    pub fn export(&self, path: &Path) -> Result<()> {
        fs::write(path, serde_json::to_string_pretty(&self.entries)?)?;
        Ok(())
    }

    /// Importe des entrées depuis un export Hublot ou Relais ; renvoie le nombre ajouté.
    /// Les identifiants sont régénérés pour éviter toute collision.
    pub fn import(&mut self, path: &Path) -> Result<usize> {
        let raw = fs::read_to_string(path)?;
        let entries: Vec<Entry> = serde_json::from_str(&raw)?;
        let n = entries.len();
        for mut e in entries {
            e.id = Uuid::new_v4();
            self.entries.push(e);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("data.json");
        let mut db = Database::default();
        let mut e = Entry::new("srv", Protocol::Rdp);
        e.folder = "Clients/Acme".into();
        db.upsert(e);
        db.save(&path).unwrap();
        assert_eq!(Database::load(&path).unwrap(), db);
    }

    #[test]
    fn settings_theme_defaults_to_system() {
        let db: Database = serde_json::from_str(r#"{"version":1,"settings":{"use_windows_terminal":true}}"#).unwrap();
        assert_eq!(db.settings.theme, ThemeChoice::System);
    }

    #[test]
    fn missing_file_gives_empty_db() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::load(&dir.path().join("nope.json")).unwrap();
        assert!(db.entries.is_empty());
    }

    #[test]
    fn upsert_replaces_and_remove_deletes() {
        let mut db = Database::default();
        let mut e = Entry::new("a", Protocol::Ssh);
        db.upsert(e.clone());
        e.name = "b".into();
        db.upsert(e.clone());
        assert_eq!(db.entries.len(), 1);
        assert_eq!(db.get(e.id).unwrap().name, "b");
        assert!(db.remove(e.id).is_some());
        assert!(db.entries.is_empty());
    }

    #[test]
    fn export_then_import_regenerates_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("export.json");
        let mut db = Database::default();
        db.upsert(Entry::new("a", Protocol::Ssh));
        db.export(&path).unwrap();
        let original = db.entries[0].id;
        assert_eq!(db.import(&path).unwrap(), 1);
        assert_eq!(db.entries.len(), 2);
        assert_ne!(db.entries[1].id, original);
    }
}
