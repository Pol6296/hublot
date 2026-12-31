//! Coffre portable : `vault.bin`, à côté de l'exe, chiffré par un mot de passe maître.
//!
//! Format (tout l'en-tête est authentifié comme données associées) :
//!
//! ```text
//! "RLVT" | version u8 | m_cost u32 LE | t_cost u32 LE | p_cost u32 LE | sel 16 o | nonce 24 o | chiffré
//! ```
//!
//! Clé : Argon2id(mot de passe maître, sel) → 32 octets.
//! Chiffrement : XChaCha20-Poly1305 d'un JSON `{uuid: mot de passe}`.
//! Chaque sauvegarde tire un nouveau nonce ; le sel ne change qu'avec le mot de passe maître.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 4] = b"RLVT";
const VERSION: u8 = 1;
/// Distingue ce qui est chiffré en mémoire du fichier du coffre.
const MEMORY: &[u8] = b"hublot-memoire";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = 4 + 1 + 12 + SALT_LEN;

/// Paramètres Argon2id, stockés dans l'en-tête pour pouvoir évoluer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Mémoire en Kio.
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl KdfParams {
    /// 64 Mio, 3 passes : ~0,3 s sur un PC récent, coûteux à attaquer.
    pub const DEFAULT: Self = Self { m_cost: 64 * 1024, t_cost: 3, p_cost: 1 };
}

pub struct Vault {
    path: PathBuf,
    params: KdfParams,
    salt: [u8; SALT_LEN],
    key: Zeroizing<[u8; 32]>,
    secrets: BTreeMap<Uuid, String>,
}

impl Drop for Vault {
    fn drop(&mut self) {
        for v in self.secrets.values_mut() {
            v.zeroize();
        }
    }
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!(tr!("aléa système indisponible : {e}", e = e)))?;
    Ok(b)
}

fn derive(master: &str, salt: &[u8], p: KdfParams) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(p.m_cost, p.t_cost, p.p_cost, Some(32))
        .map_err(|e| anyhow::anyhow!(tr!("paramètres Argon2 invalides : {e}", e = e)))?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(master.as_bytes(), salt, key.as_mut())
        .map_err(|e| anyhow::anyhow!(tr!("dérivation de clé : {e}", e = e)))?;
    Ok(key)
}

/// Contenu d'un fichier coffre, en-tête contrôlé.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>> {
    let raw = fs::read(path).with_context(|| tr!("lecture de {}", path.display()))?;
    if raw.len() < HEADER_LEN + NONCE_LEN || &raw[..4] != MAGIC {
        bail!(tr!("ce fichier n'est pas un coffre Hublot"));
    }
    if raw[4] != VERSION {
        bail!(tr!("version de coffre non gérée : {}", raw[4]));
    }
    Ok(raw)
}

/// En-tête authentifié : il ne change qu'avec le mot de passe maître.
pub(crate) fn header_of(raw: &[u8]) -> &[u8] {
    &raw[..HEADER_LEN]
}

fn kdf_of(raw: &[u8]) -> (KdfParams, [u8; SALT_LEN]) {
    let u32_at = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap());
    let params = KdfParams { m_cost: u32_at(5), t_cost: u32_at(9), p_cost: u32_at(13) };
    (params, raw[17..HEADER_LEN].try_into().unwrap())
}

impl Vault {
    /// `vault.bin` à côté de `hublot.exe`.
    pub fn default_path() -> Result<PathBuf> {
        Ok(crate::store::portable_dir()?.join("vault.bin"))
    }

    pub fn exists(path: &Path) -> bool {
        path.is_file()
    }

    /// Crée un coffre vide et l'écrit. Refuse d'écraser un coffre existant.
    pub fn create(path: &Path, master: &str) -> Result<Self> {
        Self::create_with(path, master, KdfParams::DEFAULT)
    }

    pub fn create_with(path: &Path, master: &str, params: KdfParams) -> Result<Self> {
        if path.exists() {
            bail!(tr!("un coffre existe déjà : {}", path.display()));
        }
        if master.chars().count() < 8 {
            bail!(tr!("le mot de passe maître doit faire au moins 8 caractères"));
        }
        let salt = random::<SALT_LEN>()?;
        let vault = Self { path: path.to_path_buf(), params, salt, key: derive(master, &salt, params)?, secrets: BTreeMap::new() };
        vault.save()?;
        Ok(vault)
    }

    /// Ouvre le coffre. Un mauvais mot de passe et un fichier altéré donnent
    /// la même erreur : le chiffrement authentifié ne distingue pas les deux.
    pub fn open(path: &Path, master: &str) -> Result<Self> {
        let raw = read(path)?;
        let (params, salt) = kdf_of(&raw);
        let key = derive(master, &salt, params)?;
        Self::open_with_key(path, &raw, key)
    }

    /// Ouvre avec la clé déjà dérivée (Windows Hello). `raw` vient de [`read`].
    pub(crate) fn open_with_key(path: &Path, raw: &[u8], key: Zeroizing<[u8; 32]>) -> Result<Self> {
        let (params, salt) = kdf_of(raw);
        let nonce: [u8; NONCE_LEN] = raw[HEADER_LEN..HEADER_LEN + NONCE_LEN].try_into().unwrap();
        let cipher = XChaCha20Poly1305::new(&Key::from(*key));
        let plain = Zeroizing::new(
            cipher
                .decrypt(&XNonce::from(nonce), Payload { msg: &raw[HEADER_LEN + NONCE_LEN..], aad: &raw[..HEADER_LEN] })
                .map_err(|_| anyhow::anyhow!(tr!("mot de passe maître incorrect (ou coffre altéré)")))?,
        );
        let secrets = serde_json::from_slice(&plain).context(tr!("contenu du coffre illisible"))?;
        Ok(Self { path: path.to_path_buf(), params, salt, key, secrets })
    }

    pub(crate) fn key(&self) -> &[u8; 32] {
        &self.key
    }

    pub(crate) fn header(&self) -> Vec<u8> {
        let mut h = Vec::with_capacity(HEADER_LEN);
        h.extend_from_slice(MAGIC);
        h.push(VERSION);
        for v in [self.params.m_cost, self.params.t_cost, self.params.p_cost] {
            h.extend_from_slice(&v.to_le_bytes());
        }
        h.extend_from_slice(&self.salt);
        h
    }

    /// Chiffre et écrit (fichier temporaire puis renommage).
    /// Vérificateur de copies de ce coffre, utilisable dans un autre fil.
    /// Il garde la clé dérivée en mémoire seulement (effacée à sa destruction).
    pub fn checker(&self) -> VaultChecker {
        VaultChecker { header: self.header(), key: self.key.clone() }
    }

    pub fn save(&self) -> Result<()> {
        let header = self.header();
        let nonce = random::<NONCE_LEN>()?;
        let plain = Zeroizing::new(serde_json::to_vec(&self.secrets)?);
        let cipher = XChaCha20Poly1305::new(&Key::from(*self.key));
        let sealed = cipher
            .encrypt(&XNonce::from(nonce), Payload { msg: &plain, aad: &header })
            .map_err(|_| anyhow::anyhow!(tr!("chiffrement impossible")))?;

        let mut out = header;
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("bin.tmp");
        crate::store::write_durable(&tmp, &self.path, &out)
    }

    pub fn get(&self, id: Uuid) -> Option<&str> {
        self.secrets.get(&id).map(String::as_str)
    }

    /// Enregistre (ou efface si vide) puis sauvegarde.
    pub fn set(&mut self, id: Uuid, password: &str) -> Result<()> {
        if password.is_empty() {
            return self.remove(id);
        }
        if let Some(mut old) = self.secrets.insert(id, password.to_string()) {
            old.zeroize();
        }
        self.save()
    }

    /// Enregistre plusieurs mots de passe (vides ignorés) avec une seule sauvegarde.
    pub fn set_many<'a>(&mut self, items: impl IntoIterator<Item = (Uuid, &'a str)>) -> Result<()> {
        for (id, password) in items.into_iter().filter(|(_, p)| !p.is_empty()) {
            if let Some(mut old) = self.secrets.insert(id, password.to_string()) {
                old.zeroize();
            }
        }
        self.save()
    }

    /// Remplace plusieurs mots de passe (vide = aucun) en une écriture, et rend les anciens.
    /// Si elle échoue, rien ne change, en mémoire non plus.
    pub fn replace(&mut self, items: Vec<(Uuid, Zeroizing<String>)>) -> Result<Vec<(Uuid, Zeroizing<String>)>> {
        let old = self.swap(items);
        match self.save() {
            Ok(()) => Ok(old),
            Err(e) => {
                self.swap(old);
                Err(e)
            }
        }
    }

    fn swap(&mut self, items: Vec<(Uuid, Zeroizing<String>)>) -> Vec<(Uuid, Zeroizing<String>)> {
        let mut old: Vec<_> = items
            .into_iter()
            .map(|(id, p)| {
                let before = if p.is_empty() { self.secrets.remove(&id) } else { self.secrets.insert(id, p.to_string()) };
                (id, Zeroizing::new(before.unwrap_or_default()))
            })
            .collect();
        // Remis dans l'autre sens : un identifiant répété retrouve sa première valeur.
        old.reverse();
        old
    }

    /// Chiffre des données gardées en mémoire, lisibles seulement coffre ouvert.
    pub(crate) fn seal(&self, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<NONCE_LEN>()?;
        let sealed = XChaCha20Poly1305::new(&Key::from(*self.key))
            .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: MEMORY })
            .map_err(|_| anyhow::anyhow!(tr!("chiffrement impossible")))?;
        Ok([&nonce[..], &sealed].concat())
    }

    pub(crate) fn unseal(&self, raw: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let (nonce, msg) = raw.split_first_chunk::<NONCE_LEN>().context(tr!("contenu du coffre illisible"))?;
        XChaCha20Poly1305::new(&Key::from(*self.key))
            .decrypt(&XNonce::from(*nonce), Payload { msg, aad: MEMORY })
            .map(Zeroizing::new)
            .map_err(|_| anyhow::anyhow!(tr!("contenu du coffre illisible")))
    }

    pub fn remove(&mut self, id: Uuid) -> Result<()> {
        if let Some(mut old) = self.secrets.remove(&id) {
            old.zeroize();
            self.save()?;
        }
        Ok(())
    }

    /// Supprime les mots de passe des entrées qui n'existent plus.
    pub fn retain(&mut self, keep: impl Fn(Uuid) -> bool) -> Result<usize> {
        let orphans: Vec<Uuid> = self.secrets.keys().copied().filter(|id| !keep(*id)).collect();
        for id in &orphans {
            if let Some(mut old) = self.secrets.remove(id) {
                old.zeroize();
            }
        }
        if !orphans.is_empty() {
            self.save()?;
        }
        Ok(orphans.len())
    }

    /// Nombre de mots de passe : la clé du carnet chiffré n'en est pas un.
    pub fn len(&self) -> usize {
        passwords(&self.secrets)
    }

    pub fn is_empty(&self) -> bool {
        self.secrets.is_empty()
    }

    /// Nouveau mot de passe maître : nouveau sel, nouvelle clé, réécriture.
    pub fn change_master(&mut self, new_master: &str) -> Result<()> {
        if new_master.chars().count() < 8 {
            bail!(tr!("le mot de passe maître doit faire au moins 8 caractères"));
        }
        let salt = random::<SALT_LEN>()?;
        self.key = derive(new_master, &salt, self.params)?;
        self.salt = salt;
        self.save()
    }
}

fn passwords(secrets: &BTreeMap<Uuid, String>) -> usize {
    secrets.keys().filter(|id| **id != crate::sealed::KEY_ID).count()
}

/// Déchiffre en mémoire une copie du coffre pour s'assurer qu'elle est lisible.
pub struct VaultChecker {
    header: Vec<u8>,
    key: Zeroizing<[u8; 32]>,
}

impl VaultChecker {
    /// Nombre de mots de passe lus dans la copie ; erreur si elle est illisible.
    pub fn verify(&self, raw: &[u8]) -> Result<usize> {
        if raw.len() < HEADER_LEN + NONCE_LEN || raw[..HEADER_LEN] != self.header[..] {
            bail!(tr!("copie du coffre : en-tête différent du coffre ouvert"));
        }
        let nonce: [u8; NONCE_LEN] = raw[HEADER_LEN..HEADER_LEN + NONCE_LEN].try_into().unwrap();
        let cipher = XChaCha20Poly1305::new(&Key::from(*self.key));
        let plain = Zeroizing::new(
            cipher
                .decrypt(&XNonce::from(nonce), Payload { msg: &raw[HEADER_LEN + NONCE_LEN..], aad: &raw[..HEADER_LEN] })
                .map_err(|_| anyhow::anyhow!(tr!("copie du coffre indéchiffrable")))?,
        );
        let mut secrets: BTreeMap<Uuid, String> = serde_json::from_slice(&plain).context(tr!("copie du coffre illisible"))?;
        let n = passwords(&secrets);
        secrets.values_mut().for_each(Zeroize::zeroize);
        Ok(n)
    }
}

/// Contrôle d'en-tête d'un fichier coffre, sans mot de passe.
pub fn looks_like_vault(raw: &[u8]) -> bool {
    raw.len() >= HEADER_LEN + NONCE_LEN + 16 && &raw[..4] == MAGIC && raw[4] == VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    // Paramètres faibles : uniquement pour que les tests restent rapides.
    const FAST: KdfParams = KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };

    fn new_vault(dir: &tempfile::TempDir) -> (PathBuf, Vault) {
        let path = dir.path().join("vault.bin");
        let v = Vault::create_with(&path, "maître-123", FAST).unwrap();
        (path, v)
    }

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut v) = new_vault(&dir);
        let id = Uuid::new_v4();
        v.set(id, "s3cret").unwrap();
        drop(v);
        let mut v = Vault::open(&path, "maître-123").unwrap();
        assert_eq!(v.get(id), Some("s3cret"));
        assert_eq!(v.len(), 1);
        v.set(crate::sealed::KEY_ID, "clé").unwrap();
        assert_eq!(v.len(), 1, "la clé du carnet n'est pas un mot de passe");
        v.remove(crate::sealed::KEY_ID).unwrap();
    }

    #[test]
    fn wrong_master_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let (path, _v) = new_vault(&dir);
        let err = Vault::open(&path, "pas-le-bon").err().unwrap();
        assert!(err.to_string().contains("incorrect"));
    }

    #[test]
    fn tampering_is_detected() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut v) = new_vault(&dir);
        v.set(Uuid::new_v4(), "x").unwrap();
        let clean = fs::read(&path).unwrap();
        // Un octet du chiffré, puis un octet de l'en-tête (le sel).
        for i in [clean.len() - 1, 20] {
            let mut raw = clean.clone();
            raw[i] ^= 1;
            fs::write(&path, &raw).unwrap();
            assert!(Vault::open(&path, "maître-123").is_err(), "octet {i}");
        }
    }

    #[test]
    fn file_does_not_contain_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut v) = new_vault(&dir);
        v.set(Uuid::new_v4(), "MotDePasseVisible").unwrap();
        let raw = fs::read(&path).unwrap();
        assert!(!raw.windows(17).any(|w| w == b"MotDePasseVisible"));
    }

    #[test]
    fn change_master_keeps_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut v) = new_vault(&dir);
        let id = Uuid::new_v4();
        v.set(id, "abc").unwrap();
        v.change_master("nouveau-456").unwrap();
        drop(v);
        assert!(Vault::open(&path, "maître-123").is_err());
        assert_eq!(Vault::open(&path, "nouveau-456").unwrap().get(id), Some("abc"));
    }

    #[test]
    fn create_refuses_short_master_and_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.bin");
        assert!(Vault::create_with(&path, "court", FAST).is_err());
        Vault::create_with(&path, "assez-long", FAST).unwrap();
        assert!(Vault::create_with(&path, "assez-long", FAST).is_err());
    }

    #[test]
    fn empty_password_removes_and_retain_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let (_path, mut v) = new_vault(&dir);
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        v.set(a, "1").unwrap();
        v.set(b, "2").unwrap();
        v.set(a, "").unwrap();
        assert_eq!(v.get(a), None);
        assert_eq!(v.retain(|id| id != b).unwrap(), 1);
        assert!(v.is_empty());
    }

    #[test]
    fn garbage_file_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.bin");
        fs::write(&path, b"pas un coffre du tout, juste du texte").unwrap();
        assert!(Vault::open(&path, "peu-importe").is_err());
    }
}
