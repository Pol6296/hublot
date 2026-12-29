use super::*;
use crate::model::{Entry, Protocol};
use crate::vault::KdfParams;

struct Lab {
    dir: tempfile::TempDir,
    db: Database,
    vault: Vault,
}

impl Lab {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::default();
        let mut e = Entry::new("SRV-SECRET", Protocol::Ssh);
        (e.host, e.username) = ("10.9.8.7".into(), "admin-secret".into());
        db.upsert(e);
        db.settings.ssh_commands.push(crate::SavedCommand { name: "c".into(), command: "commande-secrete".into() });
        let vault =
            Vault::create_with(&dir.path().join("vault.bin"), "maître-fictif", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
        let l = Self { dir, db, vault };
        l.db.save(&l.data()).unwrap();
        journal::begin(&journal::path_for(&l.data()), &journal::Record::new(&l.db.entries[0], false)).unwrap();
        scandiff::save(&scandiff::path_for(&l.data()), &[]).unwrap();
        l
    }
    fn data(&self) -> PathBuf {
        self.dir.path().join("data.json")
    }
    /// Tous les octets des fichiers du dossier.
    fn disk(&self) -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = std::fs::read_dir(self.dir.path())
            .unwrap()
            .flatten()
            .filter(|f| f.path().is_file() && f.file_name() != "vault.bin")
            .map(|f| (f.file_name().to_string_lossy().into_owned(), std::fs::read(f.path()).unwrap()))
            .collect();
        v.sort();
        v
    }
}

fn contains(raw: &[u8], what: &str) -> bool {
    raw.windows(what.len()).any(|w| w == what.as_bytes())
}

#[test]
fn sealed_then_back_to_clear() {
    let mut l = Lab::new();
    let before = l.disk();
    protect(&l.db, &l.data(), &mut l.vault).unwrap();
    for (name, raw) in l.disk() {
        for secret in ["SRV-SECRET", "10.9.8.7", "admin-secret", "commande-secrete"] {
            assert!(!contains(&raw, secret), "{secret} lisible dans {name}");
        }
    }
    assert_eq!(l.disk().len(), before.len(), "aucun fichier temporaire oublié");
    assert_eq!(Database::load(&l.data()).unwrap(), l.db);
    // Le journal continue, ligne chiffrée après ligne chiffrée.
    let j = journal::path_for(&l.data());
    journal::begin(&j, &journal::Record::new(&l.db.entries[0], false)).unwrap();
    assert_eq!(journal::load(&j).unwrap().len(), 2);
    assert!(scandiff::load(&scandiff::path_for(&l.data())).unwrap().is_empty());

    unprotect(&l.db, &l.data()).unwrap();
    let after = l.disk();
    let of = |list: &[(String, Vec<u8>)], n: &str| list.iter().find(|(x, _)| x == n).unwrap().1.clone();
    assert_eq!(of(&after, "data.json"), of(&before, "data.json"));
    assert_eq!(journal::load(&j).unwrap().len(), 2);
    assert!(Key::from_vault(&l.vault).is_some(), "la clé reste, pour les sauvegardes chiffrées");
    assert!(l.db.owns_secret(KEY_ID), "la purge du coffre l'épargne");
}

/// Après un redémarrage : rien sans le coffre, tout avec lui, même mot de passe maître changé.
#[test]
fn opened_again_through_the_vault() {
    let mut l = Lab::new();
    protect(&l.db, &l.data(), &mut l.vault).unwrap();
    set_key(&l.data(), None);
    assert!(is_sealed_file(&l.data()));
    let e = Database::load(&l.data()).unwrap_err();
    assert!(format!("{e:#}").contains("ouvre d'abord le coffre"), "{e:#}");
    assert!(scandiff::save(&scandiff::path_for(&l.data()), &[]).is_err(), "un fichier chiffré n'est pas écrasé en clair");
    l.vault.change_master("autre-maître").unwrap();
    let v = Vault::open(&l.dir.path().join("vault.bin"), "autre-maître").unwrap();
    set_key(&l.data(), Key::from_vault(&v));
    assert_eq!(Database::load(&l.data()).unwrap(), l.db);
}

#[test]
fn tampered_truncated_or_swapped_files_are_refused() {
    let k = Key::random().unwrap();
    let raw = k.seal("data.json", b"contenu").unwrap();
    assert_eq!(k.open("data.json", &raw).unwrap().as_slice(), b"contenu");
    assert_ne!(k.seal("data.json", b"contenu").unwrap(), raw, "nonce neuf à chaque écriture");
    assert!(k.open("scans.json", &raw).is_err(), "un fichier n'en remplace pas un autre");
    assert!(Key::random().unwrap().open("data.json", &raw).is_err());
    for i in 4..raw.len() {
        let mut bad = raw.clone();
        bad[i] ^= 1;
        assert!(k.open("data.json", &bad).is_err(), "octet {i}");
        assert!(k.open("data.json", &raw[..i]).is_err(), "coupé à {i}");
    }
}

/// Écriture impossible : tout revient comme avant, rien ne reste à moitié chiffré.
#[test]
fn failed_conversion_changes_nothing() {
    let mut l = Lab::new();
    let before = l.disk();
    std::fs::create_dir(l.data().with_extension("json.tmp")).unwrap();
    assert!(protect(&l.db, &l.data(), &mut l.vault).is_err());
    assert_eq!(l.disk(), before);
    assert!(key_for(&l.data()).is_none());
}

#[test]
fn clear_copies_are_listed_then_deleted() {
    let mut l = Lab::new();
    std::fs::write(l.dir.path().join("data.json.v13.bak"), "{}").unwrap();
    std::fs::write(l.dir.path().join("mes-notes.bak"), "à garder").unwrap();
    let snap = crate::backup::Snapshot::of(&l.db, &l.dir.path().join("vault.bin"), None).unwrap();
    crate::backup::run(&l.dir.path().join(crate::restore::SAFETY_DIR), &snap, None, 5, 1_700_000_000).unwrap();
    protect(&l.db, &l.data(), &mut l.vault).unwrap();
    let copies = clear_copies(&l.data());
    assert_eq!(copies.len(), 2, "{copies:?}");
    delete_copies(&copies).unwrap();
    assert!(clear_copies(&l.data()).is_empty() && l.dir.path().join("mes-notes.bak").exists() && l.data().exists());
}
