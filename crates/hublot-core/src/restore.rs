//! Retour à une sauvegarde. L'état actuel est d'abord copié dans
//! `avant-restauration/`, à côté du carnet, pour pouvoir y revenir.
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::backup::{folder_name, list, prune, MARKER};
use crate::store::write_durable;
use crate::vault::looks_like_vault;
use crate::{journal, scandiff, Database};

/// Dossier des copies faites avant chaque restauration.
pub const SAFETY_DIR: &str = "avant-restauration";
const SAFETY_KEEP: u32 = 5;

/// Une sauvegarde trouvée.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub dir: PathBuf,
    /// Secondes Unix.
    pub at: u64,
    /// Nombre de fiches ; `None` : carnet illisible.
    pub entries: Option<usize>,
    pub vault: bool,
}

/// Sauvegardes de `dir` (ou `dir` lui-même si c'en est une), les plus récentes d'abord.
pub fn find(dir: &Path) -> Vec<Found> {
    let dirs = if dir.join(MARKER).is_file() { vec![dir.to_path_buf()] } else { list(dir).into_iter().map(|n| dir.join(n)).collect() };
    let read = |p: PathBuf| fs::read(p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let mut out: Vec<Found> = dirs
        .into_iter()
        .map(|d| Found {
            at: read(d.join(MARKER)).and_then(|m| m["created"].as_u64()).unwrap_or(0),
            entries: read(d.join("data.json")).and_then(|v| Some(v["entries"].as_array()?.len())),
            vault: d.join("vault.bin").is_file(),
            dir: d,
        })
        .collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.at));
    out
}

/// Contenu d'une sauvegarde, lu et vérifié en entier avant de toucher aux données.
pub struct Loaded {
    db: Database,
    vault: Option<Vec<u8>>,
    scans: Option<Vec<u8>>,
    icons: Vec<(String, Vec<u8>)>,
}

pub fn load(dir: &Path) -> Result<Loaded> {
    let mut value: Value = serde_json::from_slice(&fs::read(dir.join("data.json")).context("lecture du carnet sauvegardé")?)
        .context("carnet sauvegardé illisible")?;
    if crate::migrate::version_of(&value) > crate::migrate::LATEST {
        bail!("cette sauvegarde vient d'une version plus récente de Hublot");
    }
    crate::migrate::migrate_value(&mut value)?;
    let db = serde_json::from_value(value).context("carnet sauvegardé illisible")?;
    let optional = |name: &str| {
        let p = dir.join(name);
        p.is_file().then(|| fs::read(&p).with_context(|| format!("lecture de {name}"))).transpose()
    };
    let vault = optional("vault.bin")?;
    if vault.as_ref().is_some_and(|v| !looks_like_vault(v)) {
        bail!("le coffre de cette sauvegarde est abîmé");
    }
    let mut icons = Vec::new();
    for f in fs::read_dir(dir.join("icons")).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if crate::icons::is_valid_name(&name) {
            icons.push((name, fs::read(f.path())?));
        }
    }
    Ok(Loaded { db, vault, scans: optional(scandiff::FILE)?, icons })
}

/// Copie telle quelle des fichiers actuels, même abîmés. `None` s'il n'y a rien à garder.
fn keep_current(db_path: &Path, vault: &Path, now: u64) -> Result<Option<PathBuf>> {
    let files = [
        ("data.json", db_path.to_path_buf()),
        ("vault.bin", vault.to_path_buf()),
        (journal::FILE, journal::path_for(db_path)),
        (scandiff::FILE, scandiff::path_for(db_path)),
    ];
    if !files.iter().take(2).any(|(_, p)| p.is_file()) {
        return Ok(None);
    }
    let root = db_path.with_file_name(SAFETY_DIR);
    let base = folder_name(now);
    let mut name = base.clone();
    let mut n = 2;
    while root.join(&name).exists() {
        name = format!("{base}-{n}");
        n += 1;
    }
    let dir = root.join(&name);
    fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;
    let mut names = Vec::new();
    for (name, from) in files.iter().filter(|(_, p)| p.is_file()) {
        let bytes = fs::read(from).with_context(|| format!("lecture de {name}"))?;
        write_durable(&dir.join(format!("{name}.tmp")), &dir.join(name), &bytes)?;
        if fs::read(dir.join(name))? != bytes {
            bail!("la copie de {name} diffère de l'original");
        }
        names.push(*name);
    }
    let marker = json!({ "created": now, "app": env!("CARGO_PKG_VERSION"), "files": names });
    fs::write(dir.join(MARKER), serde_json::to_vec_pretty(&marker)?)?;
    let _ = prune(&root, SAFETY_KEEP, &name);
    Ok(Some(dir))
}

/// Remplace le carnet, le coffre et les scans. Le journal et les destinations de
/// sauvegarde actuels sont gardés. Un échec remet les fichiers d'avant.
pub fn apply(loaded: Loaded, current: &Database, db_path: &Path, vault: &Path, icons_dir: &Path, now: u64) -> Result<Database> {
    let safety = keep_current(db_path, vault, now).context("copie de l'état actuel : rien n'a été restauré")?;
    let mut db = loaded.db;
    if !current.settings.backups.is_empty() {
        db.settings.backups = current.settings.backups.clone();
    }
    let scans = scandiff::path_for(db_path);
    let result = (|| -> Result<()> {
        if let Some(v) = &loaded.vault {
            write_durable(&vault.with_extension("bin.tmp"), vault, v)?;
        }
        if let Some(s) = &loaded.scans {
            write_durable(&scans.with_extension("json.tmp"), &scans, s)?;
        }
        db.save(db_path)
    })();
    if let Err(e) = result {
        for (name, to) in [("data.json", db_path), ("vault.bin", vault), (scandiff::FILE, scans.as_path())] {
            if let Some(from) = safety.as_ref().map(|d| d.join(name)).filter(|p| p.is_file()) {
                fs::copy(from, to).with_context(|| format!("{e:#} ; et {name} n'a pas pu être remis en place"))?;
            }
        }
        return Err(e.context("rien n'a été restauré"));
    }
    // Une icône manquante n'empêche pas d'utiliser le carnet.
    if !loaded.icons.is_empty() && fs::create_dir_all(icons_dir).is_ok() {
        for (name, bytes) in &loaded.icons {
            let to = icons_dir.join(name);
            if !to.exists() {
                let _ = fs::write(to, bytes);
            }
        }
    }
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{self, Destination, Snapshot};
    use crate::model::{Entry, Protocol};
    use crate::vault::KdfParams;
    use crate::Vault;

    struct Lab {
        dir: tempfile::TempDir,
        db: Database,
    }

    impl Lab {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut db = Database::default();
            db.upsert(Entry::new("ancienne", Protocol::Ssh));
            let l = Lab { dir, db };
            l.db.save(&l.data()).unwrap();
            let mut v = Vault::create_with(&l.vault(), "maître-1", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
            v.set(l.db.entries[0].id, "un").unwrap();
            l
        }
        fn data(&self) -> PathBuf {
            self.dir.path().join("data.json")
        }
        fn vault(&self) -> PathBuf {
            self.dir.path().join("vault.bin")
        }
        fn dest(&self) -> PathBuf {
            self.dir.path().join("dest")
        }
        fn backup(&self, now: u64) -> PathBuf {
            let snap = Snapshot::of(&self.db, &self.vault(), None).unwrap();
            self.dest().join(backup::run(&self.dest(), &snap, None, 9, now).unwrap())
        }
        fn restore(&self, from: &Path, now: u64) -> Result<Database> {
            apply(load(from)?, &self.db, &self.data(), &self.vault(), &self.dir.path().join("icons"), now)
        }
    }

    #[test]
    fn restored_then_undone() {
        let mut l = Lab::new();
        fs::write(journal::path_for(&l.data()), "ligne\n").unwrap();
        let saved = l.backup(1_700_000_000);
        // Depuis : une fiche de plus, un autre mot de passe maître, une destination, le journal avance.
        l.db.upsert(Entry::new("nouvelle", Protocol::Rdp));
        l.db.settings.backups.push(Destination { path: "D:/x".into(), ..Default::default() });
        l.db.save(&l.data()).unwrap();
        Vault::open(&l.vault(), "maître-1").unwrap().change_master("maître-2").unwrap();
        fs::write(journal::path_for(&l.data()), "ligne\nautre\n").unwrap();
        let (data, vault) = (fs::read(l.data()).unwrap(), fs::read(l.vault()).unwrap());

        let found = find(&l.dest());
        assert_eq!(found, [Found { dir: saved.clone(), at: 1_700_000_000, entries: Some(1), vault: true }]);
        assert_eq!(find(&saved), found, "le dossier de la sauvegarde elle-même convient");
        let db = l.restore(&saved, 1_700_100_000).unwrap();
        assert_eq!((db.entries.len(), db.entries[0].name.as_str()), (1, "ancienne"));
        assert_eq!(db.settings.backups[0].path, "D:/x", "destinations actuelles gardées");
        assert_eq!(Database::load(&l.data()).unwrap(), db);
        assert_eq!(Vault::open(&l.vault(), "maître-1").unwrap().get(db.entries[0].id), Some("un"));
        assert_eq!(fs::read_to_string(journal::path_for(&l.data())).unwrap(), "ligne\nautre\n");

        // La copie de sécurité permet de revenir exactement à l'état d'avant.
        let safety = find(&l.dir.path().join(SAFETY_DIR));
        assert_eq!((safety.len(), safety[0].entries), (1, Some(2)));
        assert_eq!(fs::read(safety[0].dir.join("vault.bin")).unwrap(), vault);
        assert_eq!(fs::read(safety[0].dir.join("data.json")).unwrap(), data);
        l.restore(&safety[0].dir, 1_700_200_000).unwrap();
        assert_eq!(fs::read(l.data()).unwrap(), data);
        assert_eq!(fs::read(l.vault()).unwrap(), vault);
    }

    #[test]
    fn unreadable_notebook_can_be_replaced() {
        let l = Lab::new();
        let saved = l.backup(1_700_000_000);
        fs::write(l.data(), "abîmé").unwrap();
        assert_eq!(l.restore(&saved, 1_700_100_000).unwrap().entries.len(), 1);
        let safety = find(&l.dir.path().join(SAFETY_DIR));
        assert_eq!(safety[0].entries, None);
        assert_eq!(fs::read_to_string(safety[0].dir.join("data.json")).unwrap(), "abîmé");
    }

    #[test]
    fn damaged_or_newer_backup_changes_nothing() {
        let l = Lab::new();
        let before = (fs::read(l.data()).unwrap(), fs::read(l.vault()).unwrap());
        let saved = l.backup(1_700_000_000);
        fs::write(saved.join("vault.bin"), "x").unwrap();
        assert!(l.restore(&saved, 1).unwrap_err().to_string().contains("abîmé"));
        fs::write(saved.join("data.json"), r#"{"version":99,"entries":[]}"#).unwrap();
        assert!(l.restore(&saved, 1).unwrap_err().to_string().contains("plus récente"));
        fs::write(saved.join("data.json"), "{").unwrap();
        assert!(l.restore(&saved, 1).is_err());
        assert_eq!((fs::read(l.data()).unwrap(), fs::read(l.vault()).unwrap()), before);
        assert!(!l.dir.path().join(SAFETY_DIR).exists());
    }

    #[test]
    fn failed_write_puts_everything_back() {
        let l = Lab::new();
        let saved = l.backup(1_700_000_000);
        Vault::open(&l.vault(), "maître-1").unwrap().change_master("maître-2").unwrap();
        let vault = fs::read(l.vault()).unwrap();
        // Un dossier à la place du fichier temporaire : le carnet ne peut pas être écrit.
        fs::create_dir(l.data().with_extension("json.tmp")).unwrap();
        assert!(l.restore(&saved, 1_700_100_000).is_err());
        assert_eq!(fs::read(l.vault()).unwrap(), vault, "coffre remis en place");
    }

    #[test]
    fn old_backup_is_converted() {
        let l = Lab::new();
        let saved = l.backup(1_700_000_000);
        let raw =
            r#"{"version":1,"entries":[{"id":"6f0c1f0e-4c3e-4a55-9a51-0a5c9a1c0001","name":"v1","protocol":"Ssh","host":"h","port":22}]}"#;
        fs::write(saved.join("data.json"), raw).unwrap();
        let db = l.restore(&saved, 1_700_100_000).unwrap();
        assert_eq!((db.version, db.entries[0].name.as_str()), (crate::migrate::LATEST, "v1"));
        assert_eq!(fs::read_to_string(saved.join("data.json")).unwrap(), raw, "la sauvegarde reste telle quelle");
    }
}
