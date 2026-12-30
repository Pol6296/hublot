//! Retour à une sauvegarde. L'état actuel est d'abord copié dans
//! `avant-restauration/`, à côté du carnet, pour pouvoir y revenir.
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::backup::{folder_name, inspect, list, prune, Inspection, Marker, MARKER};
use crate::sealed::{self, Key};
use crate::store::write_durable;
use crate::vault::{looks_like_vault, VaultChecker};
use crate::{journal, scandiff, Database, Vault};
use zeroize::Zeroizing;

/// Dossier des copies faites avant chaque restauration.
pub const SAFETY_DIR: &str = "avant-restauration";
const SAFETY_KEEP: u32 = 5;

/// Une sauvegarde trouvée.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub dir: PathBuf,
    pub info: Inspection,
}

/// Sauvegardes de `dir` (ou `dir` lui-même si c'en est une), les plus récentes d'abord.
pub fn find(dir: &Path) -> Vec<Found> {
    let dirs = if dir.join(MARKER).is_file() { vec![dir.to_path_buf()] } else { list(dir).into_iter().map(|n| dir.join(n)).collect() };
    let mut out: Vec<Found> = dirs.into_iter().map(|dir| Found { info: inspect(&dir), dir }).collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.info.at));
    out
}

/// De quoi lire une sauvegarde chiffrée.
#[derive(Default)]
pub struct Access {
    /// Clé du carnet actuel : elle convient tant que le coffre n'a pas été recréé.
    pub key: Option<Key>,
    /// Coffre ouvert, pour déchiffrer sa copie sans redemander le mot de passe.
    pub checker: Option<VaultChecker>,
    /// Mot de passe maître du jour de la sauvegarde.
    pub master: Option<Zeroizing<String>>,
}

/// Contenu d'une sauvegarde, lu et vérifié en entier avant de toucher aux données.
pub struct Loaded {
    db: Database,
    vault: Option<Vec<u8>>,
    scans: Option<Vec<u8>>,
    icons: Vec<(String, Vec<u8>)>,
    /// Clé du carnet sauvegardé, s'il est chiffré.
    key: Option<Key>,
    /// Mots de passe lus dans le coffre ; `None` : il n'a pas pu être ouvert.
    passwords: Option<usize>,
}

impl Loaded {
    /// Résultat d'un essai de restauration, sans rien remplacer.
    pub fn summary(&self) -> String {
        let vault = match (&self.vault, self.passwords) {
            (None, _) => tr!("pas de coffre dans cette sauvegarde").into(),
            (_, Some(n)) => trn!("coffre ouvert, {n} mot(s) de passe lisible(s)", n = n),
            (_, None) => tr!("coffre présent, mais pas ouvert : saisis son mot de passe maître pour le contrôler aussi").into(),
        };
        trn!("Carnet lu en entier, {} fiche(s) ; {vault}.", self.db.entries.len(), vault = vault)
    }

    /// Tout a été lu, coffre compris.
    pub fn complete(&self) -> bool {
        self.vault.is_none() || self.passwords.is_some()
    }
}

/// Lit et contrôle une sauvegarde sans toucher aux données actuelles.
pub fn load(dir: &Path, access: &Access) -> Result<Loaded> {
    let raw = fs::read(dir.join("data.json")).context(tr!("lecture du carnet sauvegardé"))?;
    let opened = match &access.master {
        Some(m) if dir.join("vault.bin").is_file() => Some(Vault::open(&dir.join("vault.bin"), m)?),
        _ => None,
    };
    let (raw, key) = if sealed::is_sealed(&raw) {
        let candidates = opened.iter().filter_map(Key::from_vault).chain(access.key.clone());
        let found = candidates.into_iter().find_map(|k| Some((k.open("data.json", &raw).ok()?, k)));
        let (plain, k) = found.context(tr!("carnet chiffré : saisis le mot de passe maître du jour de cette sauvegarde"))?;
        (plain, Some(k))
    } else {
        (Zeroizing::new(raw), None)
    };
    let mut value: Value = serde_json::from_slice(&raw).context(tr!("carnet sauvegardé illisible"))?;
    if crate::migrate::version_of(&value) > crate::migrate::LATEST {
        bail!(tr!("cette sauvegarde vient d'une version plus récente de Hublot"));
    }
    crate::migrate::migrate_value(&mut value)?;
    let db = serde_json::from_value(value).context(tr!("carnet sauvegardé illisible"))?;
    let optional = |name: &str| {
        let p = dir.join(name);
        p.is_file().then(|| fs::read(&p).with_context(|| tr!("lecture de {name}", name = name))).transpose()
    };
    let vault = optional("vault.bin")?;
    if vault.as_ref().is_some_and(|v| !looks_like_vault(v)) {
        bail!(tr!("le coffre de cette sauvegarde est abîmé"));
    }
    if key.is_some() && vault.is_none() {
        bail!(tr!("ce carnet est chiffré et son coffre manque : la sauvegarde est inutilisable"));
    }
    let passwords = match (&opened, &access.checker, &vault) {
        (Some(v), ..) => Some(v.len()),
        (None, Some(c), Some(raw)) => c.verify(raw).ok(),
        _ => None,
    };
    let scans = optional(scandiff::FILE)?
        .map(|raw| match &key {
            Some(k) if sealed::is_sealed(&raw) => k.open(scandiff::FILE, &raw).map(|p| p.to_vec()),
            _ => Ok(raw),
        })
        .transpose()?;
    let mut icons = Vec::new();
    for f in fs::read_dir(dir.join("icons")).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if crate::icons::is_valid_name(&name) {
            icons.push((name, fs::read(f.path())?));
        }
    }
    Ok(Loaded { db, vault, scans, icons, key, passwords })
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
    fs::create_dir_all(&dir).with_context(|| tr!("création de {}", dir.display()))?;
    let mut names = Vec::new();
    for (name, from) in files.iter().filter(|(_, p)| p.is_file()) {
        let bytes = fs::read(from).with_context(|| tr!("lecture de {name}", name = name))?;
        write_durable(&dir.join(format!("{name}.tmp")), &dir.join(name), &bytes)?;
        if fs::read(dir.join(name))? != bytes {
            bail!(tr!("la copie de {name} diffère de l'original", name = name));
        }
        names.push(name.to_string());
    }
    // Carnet chiffré : son nombre de fiches n'est connu que si sa clé est en service.
    let entries = fs::read(db_path).ok().and_then(|raw| {
        let v: Value = serde_json::from_slice(&sealed::decode(db_path, raw).ok()?).ok()?;
        Some(v["entries"].as_array()?.len())
    });
    Marker::of(&dir, names, entries, now)?.write(&dir)?;
    let _ = prune(&root, SAFETY_KEEP, &name);
    Ok(Some(dir))
}

/// Remplace le carnet, le coffre et les scans. Le journal et les destinations de
/// sauvegarde actuels sont gardés. Un échec remet les fichiers d'avant.
pub fn apply(loaded: Loaded, current: &Database, db_path: &Path, vault: &Path, icons_dir: &Path, now: u64) -> Result<Database> {
    let safety = keep_current(db_path, vault, now).context(tr!("copie de l'état actuel : rien n'a été restauré"))?;
    let mut db = loaded.db;
    if !current.settings.backups.is_empty() {
        db.settings.backups = current.settings.backups.clone();
    }
    db.settings.restore_tested = current.settings.restore_tested.max(db.settings.restore_tested);
    let scans = scandiff::path_for(db_path);
    // Le journal n'est pas restauré : il doit rester lisible avec la clé qui va servir.
    let previous = sealed::key_for(db_path);
    let result = (|| -> Result<()> {
        if loaded.key != previous {
            sealed::rekey_kept(db_path, loaded.key.clone())?;
        }
        if let Some(v) = &loaded.vault {
            write_durable(&vault.with_extension("bin.tmp"), vault, v)?;
        }
        if let Some(s) = &loaded.scans {
            write_durable(&scans.with_extension("json.tmp"), &scans, &sealed::encode(&scans, s)?)?;
        }
        db.save(db_path)
    })();
    if let Err(e) = result {
        if loaded.key != previous {
            sealed::rekey_kept(db_path, previous).with_context(|| format!("{e:#}"))?;
        }
        for (name, to) in [("data.json", db_path), ("vault.bin", vault), (scandiff::FILE, scans.as_path())] {
            if let Some(from) = safety.as_ref().map(|d| d.join(name)).filter(|p| p.is_file()) {
                fs::copy(from, to)
                    .with_context(|| tr!("{e} ; et {name} n'a pas pu être remis en place", e = format_args!("{e:#}"), name = name))?;
            }
        }
        return Err(e.context(tr!("rien n'a été restauré")));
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
            self.restore_with(from, now, &Access { key: sealed::key_for(&self.data()), ..Default::default() })
        }
        fn restore_with(&self, from: &Path, now: u64, access: &Access) -> Result<Database> {
            apply(load(from, access)?, &self.db, &self.data(), &self.vault(), &self.dir.path().join("icons"), now)
        }
        fn safety(&self) -> Vec<Found> {
            find(&self.dir.path().join(SAFETY_DIR))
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
        let info = Inspection { at: 1_700_000_000, entries: Some(1), vault: true, sealed: false, hashed: true, problem: None };
        assert_eq!(found, [Found { dir: saved.clone(), info }]);
        assert_eq!(find(&saved), found, "le dossier de la sauvegarde elle-même convient");
        let db = l.restore(&saved, 1_700_100_000).unwrap();
        assert_eq!((db.entries.len(), db.entries[0].name.as_str()), (1, "ancienne"));
        assert_eq!(db.settings.backups[0].path, "D:/x", "destinations actuelles gardées");
        assert_eq!(Database::load(&l.data()).unwrap(), db);
        assert_eq!(Vault::open(&l.vault(), "maître-1").unwrap().get(db.entries[0].id), Some("un"));
        assert_eq!(fs::read_to_string(journal::path_for(&l.data())).unwrap(), "ligne\nautre\n");

        // La copie de sécurité permet de revenir exactement à l'état d'avant.
        let safety = l.safety();
        assert_eq!((safety.len(), safety[0].info.entries), (1, Some(2)));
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
        let safety = l.safety();
        assert_eq!(safety[0].info.entries, None);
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

    /// Essai de restauration : tout est lu, rien n'est remplacé.
    #[test]
    fn trial_reads_everything_and_changes_nothing() {
        let l = Lab::new();
        let saved = l.backup(1_700_000_000);
        let before = (fs::read(l.data()).unwrap(), fs::read(l.vault()).unwrap());
        let quick = load(&saved, &Access::default()).unwrap();
        assert!(!quick.complete() && quick.summary().contains("pas ouvert"), "{}", quick.summary());
        let checker = Some(Vault::open(&l.vault(), "maître-1").unwrap().checker());
        let full = load(&saved, &Access { checker, ..Default::default() }).unwrap();
        assert!(full.complete() && full.summary().contains("1 fiche ; coffre ouvert, 1 mot"), "{}", full.summary());
        // Coffre d'un autre mot de passe : il faut celui du jour de la sauvegarde.
        let master = |m: &str| Access { master: Some(Zeroizing::new(m.into())), ..Default::default() };
        assert!(load(&saved, &master("maître-1")).unwrap().complete());
        assert!(load(&saved, &master("maître-x")).is_err());
        assert_eq!((fs::read(l.data()).unwrap(), fs::read(l.vault()).unwrap()), before);
        assert!(l.safety().is_empty());
    }

    /// Carnet chiffré : sauvegardé, restauré avec la clé en cours, puis après avoir recréé le coffre.
    #[test]
    fn sealed_notebook_is_backed_up_and_restored() {
        let mut l = Lab::new();
        fs::write(journal::path_for(&l.data()), "{\"end\":{\"id\":\"6f0c1f0e-4c3e-4a55-9a51-0a5c9a1c0001\",\"at\":1}}\n").unwrap();
        let clear = l.backup(1_690_000_000);
        let mut v = Vault::open(&l.vault(), "maître-1").unwrap();
        sealed::protect(&l.db, &l.data(), &mut v).unwrap();
        drop(v);
        let saved = l.backup(1_700_000_000);
        let raw = fs::read(saved.join("data.json")).unwrap();
        assert!(sealed::is_sealed(&raw) && !raw.windows(8).any(|w| w == b"ancienne"));
        let info = &find(&saved)[0].info;
        assert_eq!((info.entries, info.sealed, &info.problem), (Some(1), true, &None));
        l.db.upsert(Entry::new("nouvelle", Protocol::Rdp));
        l.db.save(&l.data()).unwrap();
        assert_eq!(l.restore(&saved, 1_700_100_000).unwrap().entries.len(), 1);
        assert!(sealed::is_sealed_file(&l.data()));

        // Autre PC : ni clé ni coffre d'origine.
        let other = Lab::new();
        assert!(other.restore(&saved, 1).unwrap_err().to_string().contains("mot de passe maître"));
        let access = Access { master: Some(Zeroizing::new("maître-1".into())), ..Default::default() };
        let db = other.restore_with(&saved, 1_700_100_000, &access).unwrap();
        assert_eq!(db.entries[0].name, "ancienne");
        assert!(sealed::is_sealed_file(&other.data()));
        assert_eq!(Database::load(&other.data()).unwrap(), db);

        // Une sauvegarde en clair remet le carnet en clair, et le journal reste lisible.
        l.restore(&clear, 1_700_200_000).unwrap();
        assert!(!sealed::is_sealed_file(&l.data()) && sealed::key_for(&l.data()).is_none());
        assert!(fs::read_to_string(journal::path_for(&l.data())).unwrap().starts_with("{\"end\""));
    }

    #[test]
    fn sealed_backup_without_its_vault_is_flagged() {
        let l = Lab::new();
        sealed::protect(&l.db, &l.data(), &mut Vault::open(&l.vault(), "maître-1").unwrap()).unwrap();
        let saved = l.backup(1_700_000_000);
        fs::remove_file(saved.join("vault.bin")).unwrap();
        assert!(find(&saved)[0].info.problem.is_some());
        assert!(l.restore(&saved, 1).is_err());
    }
}
