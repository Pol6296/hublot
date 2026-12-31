//! Ménage des copies `data.json.v<N>.bak`, faites avant chaque changement de schéma.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::migrate::LATEST;

/// Copies gardées, en plus de celle qui permet de revenir à la version précédente.
const KEEP: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldCopy {
    pub path: PathBuf,
    /// Schéma du carnet copié.
    pub schema: u32,
    pub size: u64,
}

/// `N` de `data.json.v<N>.bak`, écrit exactement comme `migrate::backup_path`.
fn schema_of(name: &str, notebook: &str) -> Option<u32> {
    let n = name.strip_prefix(notebook)?.strip_prefix(".v")?.strip_suffix(".bak")?;
    n.parse().ok().filter(|v: &u32| v.to_string() == n)
}

/// Copies en trop à côté du carnet, de la plus récente à la plus ancienne. Rien n'est supprimé.
pub fn removable(notebook: &Path) -> Vec<OldCopy> {
    let (Some(dir), Some(name)) = (notebook.parent(), notebook.file_name().and_then(|n| n.to_str())) else { return Vec::new() };
    let mut all: Vec<OldCopy> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let schema = schema_of(f.file_name().to_str()?, name)?;
            // Ni dossier ni lien : `metadata` d'une entrée ne suit pas les liens.
            let meta = f.metadata().ok().filter(fs::Metadata::is_file)?;
            Some(OldCopy { path: f.path(), schema, size: meta.len() })
        })
        .collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.schema));
    let back = all.iter().map(|c| c.schema).find(|s| *s < LATEST);
    let mut rank = 0;
    all.retain(|c| {
        rank += 1;
        rank > KEEP && Some(c.schema) != back
    });
    all
}

/// Supprime ces copies, si elles sont toujours en trop. Rend celles qui résistent.
pub fn remove(notebook: &Path, chosen: &[OldCopy]) -> Vec<(PathBuf, io::Error)> {
    let now = removable(notebook);
    chosen
        .iter()
        .filter(|c| now.iter().any(|n| n.path == c.path))
        .filter_map(|c| fs::remove_file(&c.path).err().map(|e| (c.path.clone(), e)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(names: &[&str]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for n in names {
            fs::write(dir.path().join(n), "copie").unwrap();
        }
        let notebook = dir.path().join("data.json");
        (dir, notebook)
    }

    fn schemas(notebook: &Path) -> Vec<u32> {
        removable(notebook).iter().map(|c| c.schema).collect()
    }

    #[test]
    fn garde_les_deux_plus_recentes() {
        let (_d, n) = folder(&["data.json", "data.json.v9.bak", "data.json.v18.bak", "data.json.v17.bak", "data.json.v2.bak"]);
        assert_eq!(schemas(&n), [9, 2], "ordre des nombres, pas des lettres");
        assert_eq!(removable(&n)[0].size, 5);
        assert!(remove(&n, &removable(&n)).is_empty());
        let mut left: Vec<_> = fs::read_dir(n.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["data.json", "data.json.v17.bak", "data.json.v18.bak"]);
        assert!(removable(&n).is_empty());
    }

    /// Carnets passés par des versions plus récentes : la copie du retour arrière reste.
    #[test]
    fn garde_le_retour_a_la_version_precedente() {
        let newer = [LATEST + 2, LATEST + 1, LATEST, LATEST - 1, LATEST - 2].map(|v| format!("data.json.v{v}.bak"));
        let (_d, n) = folder(&newer.each_ref().map(String::as_str));
        assert_eq!(schemas(&n), [LATEST, LATEST - 2]);
    }

    #[test]
    fn ne_vise_rien_d_autre() {
        let near = [
            "data.json.bak",
            "data.json.v1.bak.old",
            "data.json.v01.bak",
            "data.json.v+1.bak",
            "data.json.vX.bak",
            "data.json.v.bak",
            "vault.bin.v1.bak",
            "autre-data.json.v1.bak",
            "layout.json",
            "data.json.v1.BAK",
        ];
        let (d, n) = folder(&near);
        fs::create_dir(d.path().join("data.json.v3.bak")).unwrap();
        for v in [16, 17, 18] {
            fs::write(migrated(&n, v), "copie").unwrap();
        }
        assert_eq!(schemas(&n), [16]);
        remove(&n, &removable(&n));
        assert!(near.iter().all(|f| d.path().join(f).exists()) && d.path().join("data.json.v3.bak").is_dir());
    }

    fn migrated(n: &Path, v: u32) -> PathBuf {
        crate::migrate::backup_path(n, v)
    }

    /// Une liste périmée ou étrangère ne supprime rien de plus que ce qui est en trop.
    #[test]
    fn liste_perimee_sans_effet() {
        let (d, n) = folder(&["data.json", "data.json.v17.bak", "data.json.v18.bak"]);
        let foreign = |f: &str| OldCopy { path: d.path().join(f), schema: 1, size: 0 };
        assert!(remove(&n, &[foreign("data.json"), foreign("data.json.v18.bak")]).is_empty());
        assert!(d.path().join("data.json").exists() && d.path().join("data.json.v18.bak").exists());
    }

    #[test]
    fn fichier_verrouille_signale() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_d, n) = folder(&["data.json.v1.bak", "data.json.v2.bak", "data.json.v17.bak", "data.json.v18.bak"]);
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(migrated(&n, 1)).unwrap();
        let failed = remove(&n, &removable(&n));
        assert_eq!(failed.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(), [migrated(&n, 1)]);
        assert!(migrated(&n, 1).exists() && !migrated(&n, 2).exists(), "les autres sont bien supprimées");
        drop(held);
    }
}
