//! Ouvrir le coffre avec Windows Hello, sans changer `vault.bin`.
//!
//! Windows garde une clé qui ne sort jamais du PC et signe après l'empreinte, le visage ou le
//! code PIN. La signature d'un défi fixe donne une clé, qui chiffre celle du coffre dans
//! `hello.bin`. Le mot de passe maître n'est écrit nulle part.
//!
//! ```text
//! "HBLH" | version u8 | défi 32 o | sel 32 o | nonce 24 o | XChaCha20-Poly1305(clé du coffre)
//! ```
//!
//! Tout l'en-tête, et celui de `vault.bin`, sont authentifiés : un autre coffre rend le fichier inutile.
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::vault::{self, Vault};

const MAGIC: &[u8; 4] = b"HBLH";
const VERSION: u8 = 1;
const HEADER_LEN: usize = 5 + 32 + 32;
const NONCE_LEN: usize = 24;
const LEN: usize = HEADER_LEN + NONCE_LEN + 32 + 16;

/// Pourquoi Windows n'a pas signé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Fenêtre fermée, ou « Utiliser le mot de passe ».
    Cancelled,
    /// Clé disparue : code PIN réinitialisé, Windows Hello coupé, autre PC.
    Lost,
    /// Trop d'essais : la puce de sécurité est bloquée.
    Blocked,
    Other(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str(tr!("Windows Hello annulé")),
            Self::Lost => f.write_str(tr!("Windows n'a plus la clé de ce coffre : coupe puis réactive l'option dans les Réglages")),
            Self::Blocked => f.write_str(tr!("Windows Hello est bloqué après trop d'essais")),
            Self::Other(e) => f.write_str(&tr!("Windows Hello a échoué : {e}", e = e)),
        }
    }
}

impl std::error::Error for Refusal {}

/// Clés gardées par Windows. Chaque appel peut attendre l'utilisateur : jamais dans le fil d'affichage.
pub trait Signer: Send + Sync {
    fn available(&self) -> bool;
    /// Crée la clé `name`, à la place d'une ancienne.
    fn create(&self, name: &str) -> Result<(), Refusal>;
    fn sign(&self, name: &str, challenge: &[u8]) -> Result<Zeroizing<Vec<u8>>, Refusal>;
    fn delete(&self, name: &str) -> Result<(), Refusal>;
}

/// `hello.bin`, à côté du coffre. Sa présence dit que l'option est active.
pub fn path_for(vault: &Path) -> PathBuf {
    vault.with_file_name("hello.bin")
}

pub fn enabled(vault: &Path) -> bool {
    path_for(vault).is_file()
}

/// Nom de la clé Windows, propre à ce fichier : le sel n'est pas secret.
fn key_name(header: &[u8]) -> String {
    let salt = &header[HEADER_LEN - 32..HEADER_LEN];
    format!("Hublot-{}", salt.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn cipher(signature: &[u8], header: &[u8]) -> Result<XChaCha20Poly1305> {
    let mut key = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&header[HEADER_LEN - 32..HEADER_LEN]), signature)
        .expand(b"hublot-hello-v1", key.as_mut())
        .map_err(|_| anyhow::anyhow!(tr!("chiffrement impossible")))?;
    Ok(XChaCha20Poly1305::new(&Key::from(*key)))
}

/// Active l'option : le mot de passe maître prouve le droit d'ouvrir ce coffre.
pub fn enable(signer: &dyn Signer, vault_path: &Path, master: &str) -> Result<()> {
    let vault = Vault::open(vault_path, master)?;
    let mut header = MAGIC.to_vec();
    header.push(VERSION);
    header.extend_from_slice(&vault::random::<32>()?);
    header.extend_from_slice(&vault::random::<32>()?);
    let name = key_name(&header);
    signer.create(&name)?;
    let written = write(signer, &vault, &name, &header, &path_for(vault_path));
    if written.is_err() {
        // Rien à moitié : la clé Windows part avec.
        let _ = signer.delete(&name);
    }
    written
}

fn write(signer: &dyn Signer, vault: &Vault, name: &str, header: &[u8], out: &Path) -> Result<()> {
    let challenge = &header[5..37];
    let signature = signer.sign(name, challenge)?;
    // Une signature qui varie ne redonnerait jamais la même clé : le coffre ne se rouvrirait pas.
    if signature.is_empty() || signature != signer.sign(name, challenge)? {
        bail!(tr!("ce PC ne signe pas deux fois de la même façon : Windows Hello ne peut pas ouvrir le coffre"));
    }
    let nonce = vault::random::<NONCE_LEN>()?;
    let aad = [header, &vault.header()].concat();
    let sealed = cipher(&signature, header)?
        .encrypt(&XNonce::from(nonce), Payload { msg: vault.key(), aad: &aad })
        .map_err(|_| anyhow::anyhow!(tr!("chiffrement impossible")))?;
    crate::store::write_durable(&out.with_extension("bin.tmp"), out, &[header, &nonce, &sealed].concat())
}

/// Ouvre le coffre. Toute erreur laisse le mot de passe maître comme avant.
pub fn open(signer: &dyn Signer, vault_path: &Path) -> Result<Vault> {
    let path = path_for(vault_path);
    let raw = fs::read(&path).with_context(|| tr!("lecture de {}", path.display()))?;
    if raw.len() != LEN || &raw[..4] != MAGIC || raw[4] != VERSION {
        bail!(tr!("hello.bin est abîmé : coupe puis réactive Windows Hello dans les Réglages"));
    }
    let (header, rest) = raw.split_at(HEADER_LEN);
    let (nonce, sealed) =
        rest.split_first_chunk::<NONCE_LEN>().context(tr!("hello.bin est abîmé : coupe puis réactive Windows Hello dans les Réglages"))?;
    let vault_raw = vault::read(vault_path)?;
    let signature = signer.sign(&key_name(header), &header[5..37])?;
    let aad = [header, vault::header_of(&vault_raw)].concat();
    let key = cipher(&signature, header)?.decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: &aad }).map(Zeroizing::new).map_err(
        |_| {
            anyhow::anyhow!(tr!("ce coffre a changé depuis l'activation de Windows Hello : coupe puis réactive l'option dans les Réglages"))
        },
    )?;
    let key: [u8; 32] = key.as_slice().try_into().context(tr!("contenu du coffre illisible"))?;
    Vault::open_with_key(vault_path, &vault_raw, Zeroizing::new(key))
}

/// Coupe l'option en supprimant le fichier. Rend le nom de la clé Windows, à supprimer
/// ensuite hors du fil d'affichage : sans le fichier, elle n'ouvre plus rien.
pub fn disable(vault_path: &Path) -> Result<Option<String>> {
    let path = path_for(vault_path);
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| tr!("lecture de {}", path.display())),
    };
    fs::remove_file(&path).with_context(|| tr!("suppression de {}", path.display()))?;
    Ok((raw.len() >= HEADER_LEN).then(|| key_name(&raw)))
}

/// Windows Hello simulé, pour les essais.
#[doc(hidden)]
pub mod fake {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct Fake {
        pub keys: Mutex<BTreeMap<String, u8>>,
        pub refuse: Mutex<Option<Refusal>>,
        /// Signature différente à chaque appel, comme RSA-PSS.
        pub random: bool,
        pub signed: Mutex<u8>,
    }

    impl Signer for Fake {
        fn available(&self) -> bool {
            true
        }

        fn create(&self, name: &str) -> Result<(), Refusal> {
            self.refusal()?;
            self.keys.lock().unwrap().insert(name.into(), 7);
            Ok(())
        }

        fn sign(&self, name: &str, challenge: &[u8]) -> Result<Zeroizing<Vec<u8>>, Refusal> {
            self.refusal()?;
            let key = *self.keys.lock().unwrap().get(name).ok_or(Refusal::Lost)?;
            let mut n = self.signed.lock().unwrap();
            *n += 1;
            let salt = if self.random { *n } else { 0 };
            Ok(Zeroizing::new([name.as_bytes(), challenge, &[key, salt]].concat()))
        }

        fn delete(&self, name: &str) -> Result<(), Refusal> {
            self.keys.lock().unwrap().remove(name).map(|_| ()).ok_or(Refusal::Lost)
        }
    }

    impl Fake {
        fn refusal(&self) -> Result<(), Refusal> {
            self.refuse.lock().unwrap().clone().map_or(Ok(()), Err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;
    use crate::vault::KdfParams;
    use uuid::Uuid;

    const MASTER: &str = "maître-fictif";

    fn lab() -> (tempfile::TempDir, PathBuf, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.bin");
        let mut v = Vault::create_with(&path, MASTER, KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
        v.set(Uuid::from_u128(1), "secret-fictif").unwrap();
        (dir, path, v)
    }

    fn why(r: Result<Vault>) -> String {
        format!("{:#}", r.err().expect("refus attendu"))
    }

    #[test]
    fn active_ouvre_puis_coupe_sans_toucher_au_coffre() {
        let (_d, path, _v) = lab();
        let before = fs::read(&path).unwrap();
        let hello = Fake::default();
        assert!(!enabled(&path));
        enable(&hello, &path, MASTER).unwrap();
        assert!(enabled(&path));
        let v = open(&hello, &path).unwrap();
        assert_eq!(v.get(Uuid::from_u128(1)), Some("secret-fictif"));
        assert_eq!(fs::read(&path).unwrap(), before, "vault.bin identique à l'octet près");
        let key = disable(&path).unwrap().unwrap();
        hello.delete(&key).unwrap();
        assert!(!enabled(&path) && hello.keys.lock().unwrap().is_empty());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(disable(&path).unwrap(), None);
    }

    /// Fichier illisible : dire « coupé » serait faux, il ouvre encore le coffre.
    #[test]
    fn coupure_impossible_annoncee() {
        let (_d, path, _v) = lab();
        fs::create_dir(path_for(&path)).unwrap();
        assert!(disable(&path).is_err());
    }

    /// Le coffre ouvert par Windows Hello s'enregistre et se rouvre avec le mot de passe maître.
    #[test]
    fn enregistre_comme_un_coffre_ouvert_normalement() {
        let (_d, path, _v) = lab();
        let hello = Fake::default();
        enable(&hello, &path, MASTER).unwrap();
        let mut v = open(&hello, &path).unwrap();
        v.set(Uuid::from_u128(2), "autre").unwrap();
        assert_eq!(Vault::open(&path, MASTER).unwrap().get(Uuid::from_u128(2)), Some("autre"));
        assert_eq!(open(&hello, &path).unwrap().get(Uuid::from_u128(2)), Some("autre"));
    }

    #[test]
    fn mauvais_mot_de_passe_maitre_n_active_rien() {
        let (_d, path, _v) = lab();
        let hello = Fake::default();
        assert!(enable(&hello, &path, "faux-maître").is_err());
        assert!(!enabled(&path) && hello.keys.lock().unwrap().is_empty());
    }

    #[test]
    fn signature_variable_refusee() {
        let (_d, path, _v) = lab();
        let hello = Fake { random: true, ..Default::default() };
        let e = enable(&hello, &path, MASTER).unwrap_err().to_string();
        assert!(e.contains("deux fois"), "{e}");
        assert!(!enabled(&path) && hello.keys.lock().unwrap().is_empty());
    }

    #[test]
    fn refus_annulation_et_cle_perdue() {
        let (_d, path, _v) = lab();
        let hello = Fake::default();
        *hello.refuse.lock().unwrap() = Some(Refusal::Cancelled);
        assert!(enable(&hello, &path, MASTER).is_err() && !enabled(&path));
        *hello.refuse.lock().unwrap() = None;
        enable(&hello, &path, MASTER).unwrap();
        for r in [Refusal::Cancelled, Refusal::Blocked, Refusal::Other("0x80090016".into())] {
            *hello.refuse.lock().unwrap() = Some(r.clone());
            assert_eq!(why(open(&hello, &path)), r.to_string());
        }
        *hello.refuse.lock().unwrap() = None;
        assert!(open(&hello, &path).is_ok(), "un refus ne casse rien");
        hello.keys.lock().unwrap().clear();
        assert_eq!(why(open(&hello, &path)), Refusal::Lost.to_string());
        assert!(Vault::open(&path, MASTER).is_ok());
    }

    #[test]
    fn fichier_altere_refuse() {
        let (_d, path, _v) = lab();
        let hello = Fake::default();
        enable(&hello, &path, MASTER).unwrap();
        let file = path_for(&path);
        let good = fs::read(&file).unwrap();
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 1;
            fs::write(&file, &bad).unwrap();
            assert!(open(&hello, &path).is_err(), "octet {i}");
        }
        for n in [0, 4, HEADER_LEN, good.len() - 1] {
            fs::write(&file, &good[..n]).unwrap();
            assert!(open(&hello, &path).is_err(), "{n} octets");
            disable(&path).unwrap();
        }
    }

    #[test]
    fn autre_coffre_ou_mot_de_passe_maitre_change() {
        let (_d, path, mut v) = lab();
        let hello = Fake::default();
        enable(&hello, &path, MASTER).unwrap();
        v.change_master("nouveau-maître").unwrap();
        assert!(why(open(&hello, &path)).contains("a changé"));
        let (_d2, other, _v) = lab();
        fs::copy(&other, &path).unwrap();
        assert!(why(open(&hello, &path)).contains("a changé"));
    }

    #[test]
    fn aucun_secret_en_clair_dans_le_fichier() {
        let (_d, path, v) = lab();
        let hello = Fake::default();
        enable(&hello, &path, MASTER).unwrap();
        let raw = fs::read(path_for(&path)).unwrap();
        for secret in [&v.key()[..], MASTER.as_bytes(), b"secret-fictif"] {
            assert!(!raw.windows(secret.len()).any(|w| w == secret));
        }
    }

    #[test]
    fn hors_des_sauvegardes() {
        let (dir, path, v) = lab();
        enable(&Fake::default(), &path, MASTER).unwrap();
        let dest = dir.path().join("dest");
        let snap = crate::backup::Snapshot::of(&crate::Database::default(), &path, None).unwrap();
        let name = crate::backup::run(&dest, &snap, Some(&v.checker()), 3, 1_766_000_000).unwrap();
        let mut files: Vec<_> = fs::read_dir(dest.join(name)).unwrap().map(|f| f.unwrap().file_name()).collect();
        files.sort();
        assert!(files.contains(&"vault.bin".into()) && !files.contains(&"hello.bin".into()), "{files:?}");
    }
}
