//! Carnet chiffré, au choix : `data.json`, journal des connexions, scans, relevés
//! et disposition.
//!
//! La clé (32 octets tirés au hasard) est rangée dans le coffre, sous [`KEY_ID`] :
//! elle n'est lisible qu'avec le mot de passe maître. Le changer ne demande donc
//! pas de rechiffrer le carnet.
//!
//! ```text
//! "HBLC" | version u8 | nonce 24 o | XChaCha20-Poly1305(contenu)
//! ```
//!
//! L'en-tête et le nom du fichier sont authentifiés. Le journal, écrit ligne par
//! ligne, chiffre chaque ligne à part (en base64).
//!
//! La clé en service est associée à un dossier : les modules qui lisent et écrivent
//! ces fichiers la retrouvent d'après leur chemin.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::{bail, Context, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::rdpfile::{b64_decode, b64_encode};
use crate::{journal, scandiff, Database, Vault};

const MAGIC: &[u8; 4] = b"HBLC";
const VERSION: u8 = 1;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = 5;

/// Place de la clé dans le coffre. Elle n'appartient à aucune fiche.
pub const KEY_ID: Uuid = Uuid::from_u128(0x4855_424c_4f54_4b45_5900_0000_0000_0001);

/// Clé du carnet, effacée de la mémoire à sa destruction.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Zeroizing<[u8; 32]>);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    fn random() -> Result<Self> {
        let mut k = Zeroizing::new([0u8; 32]);
        getrandom::fill(k.as_mut()).map_err(|e| anyhow::anyhow!(tr!("aléa système indisponible : {e}", e = e)))?;
        Ok(Self(k))
    }

    /// Clé rangée dans un coffre ouvert.
    pub fn from_vault(v: &Vault) -> Option<Self> {
        let raw = Zeroizing::new(b64_decode(v.get(KEY_ID)?).ok()?);
        Some(Self(Zeroizing::new(raw.as_slice().try_into().ok()?)))
    }

    fn seal(&self, name: &str, plain: &[u8]) -> Result<Vec<u8>> {
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|e| anyhow::anyhow!(tr!("aléa système indisponible : {e}", e = e)))?;
        let mut out = MAGIC.to_vec();
        out.push(VERSION);
        let aad = [&out[..], name.as_bytes()].concat();
        let sealed = XChaCha20Poly1305::new(&chacha20poly1305::Key::from(*self.0))
            .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: &aad })
            .map_err(|_| anyhow::anyhow!(tr!("chiffrement impossible")))?;
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    /// Déchiffre le contenu du fichier `name`.
    pub fn open(&self, name: &str, raw: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        if !is_sealed(raw) || raw.len() < HEADER_LEN + NONCE_LEN {
            bail!(tr!("{name} est tronqué", name = name));
        }
        if raw[4] != VERSION {
            bail!(tr!("{name} : version de chiffrement non gérée ({})", raw[4], name = name));
        }
        let nonce: [u8; NONCE_LEN] = raw[HEADER_LEN..HEADER_LEN + NONCE_LEN].try_into().unwrap();
        let aad = [&raw[..HEADER_LEN], name.as_bytes()].concat();
        XChaCha20Poly1305::new(&chacha20poly1305::Key::from(*self.0))
            .decrypt(&XNonce::from(nonce), Payload { msg: &raw[HEADER_LEN + NONCE_LEN..], aad: &aad })
            .map(Zeroizing::new)
            .map_err(|_| anyhow::anyhow!(tr!("{name} indéchiffrable : autre clé, ou fichier abîmé", name = name)))
    }
}

pub fn is_sealed(raw: &[u8]) -> bool {
    raw.starts_with(MAGIC)
}

/// Le fichier existe et il est chiffré.
pub fn is_sealed_file(path: &Path) -> bool {
    let mut head = [0u8; 4];
    std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && is_sealed(&head)
}

fn keys() -> std::sync::MutexGuard<'static, HashMap<PathBuf, Key>> {
    static KEYS: OnceLock<Mutex<HashMap<PathBuf, Key>>> = OnceLock::new();
    KEYS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// Clé des fichiers rangés à côté de `path` ; `None` : ils s'écrivent en clair.
pub fn key_for(path: &Path) -> Option<Key> {
    keys().get(path.parent()?).cloned()
}

/// Met une clé en service à côté de `path`, ou la retire. Rend la précédente.
pub fn set_key(path: &Path, key: Option<Key>) -> Option<Key> {
    let dir = path.parent()?.to_path_buf();
    match key {
        Some(k) => keys().insert(dir, k),
        None => keys().remove(&dir),
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Contenu à écrire dans `path` : chiffré si une clé est en service.
pub fn encode(path: &Path, plain: &[u8]) -> Result<Vec<u8>> {
    match key_for(path) {
        Some(k) => k.seal(&name_of(path), plain),
        None => Ok(plain.to_vec()),
    }
}

/// Contenu lisible de `path`, qu'il soit chiffré ou non.
pub fn decode(path: &Path, raw: Vec<u8>) -> Result<Zeroizing<Vec<u8>>> {
    if !is_sealed(&raw) {
        return Ok(Zeroizing::new(raw));
    }
    let key = key_for(path).context(tr!("fichier chiffré : ouvre d'abord le coffre"))?;
    key.open(&name_of(path), &raw)
}

/// Ligne d'un fichier écrit à la suite, sans retour à la ligne.
pub fn encode_line(path: &Path, line: &str) -> Result<String> {
    match key_for(path) {
        Some(k) => Ok(b64_encode(&k.seal(&name_of(path), line.as_bytes())?)),
        None => Ok(line.to_string()),
    }
}

/// Début de toute ligne chiffrée : « HBLC » et la version en base64.
const LINE_PREFIX: &str = "SEJMQ";

/// Texte lisible ; une ligne chiffrée illisible est rendue telle quelle, le lecteur l'ignore.
pub fn decode_lines(path: &Path, text: &str) -> String {
    let (key, name) = (key_for(path), name_of(path));
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let plain = key
            .as_ref()
            .filter(|_| line.starts_with(LINE_PREFIX))
            .and_then(|k| k.open(&name, &b64_decode(line).ok()?).ok())
            .and_then(|b| String::from_utf8(b.to_vec()).ok());
        out.push_str(plain.as_deref().unwrap_or(line));
        out.push('\n');
    }
    out
}

/// Fichiers convertis avec le carnet, en plus de lui.
fn companions(db_path: &Path) -> [PathBuf; 3] {
    [scandiff::path_for(db_path), crate::overview::path_for(db_path), db_path.with_file_name("layout.json")]
}

/// Chiffre le carnet. Tout est relu et comparé ; un échec remet les fichiers d'avant.
pub fn protect(db: &Database, db_path: &Path, vault: &mut Vault) -> Result<()> {
    let key = match Key::from_vault(vault) {
        Some(k) => k,
        None => {
            let k = Key::random()?;
            vault.set(KEY_ID, &Zeroizing::new(b64_encode(k.0.as_ref()))).context(tr!("clé du carnet non enregistrée dans le coffre"))?;
            k
        }
    };
    convert(db, db_path, Some(key))
}

/// Remet le carnet en clair. La clé reste dans le coffre : d'anciennes sauvegardes en ont besoin.
pub fn unprotect(db: &Database, db_path: &Path) -> Result<()> {
    convert(db, db_path, None)
}

fn convert(db: &Database, db_path: &Path, key: Option<Key>) -> Result<()> {
    change_key(db_path, key, || {
        // Le carnet en dernier : c'est lui qui dit au démarrage si tout est chiffré.
        db.save(db_path)?;
        if Database::load(db_path)? != *db {
            bail!(tr!("carnet relu différent de l'original"));
        }
        Ok(())
    })
}

/// Change la clé en service et réécrit les fichiers qu'une restauration garde.
pub(crate) fn rekey_kept(db_path: &Path, key: Option<Key>) -> Result<()> {
    change_key(db_path, key, || Ok(()))
}

fn write(p: &Path, bytes: &[u8]) -> Result<()> {
    crate::store::write_durable(&p.with_extension("chiffre.tmp"), p, bytes)
}

fn change_key(db_path: &Path, key: Option<Key>, notebook: impl FnOnce() -> Result<()>) -> Result<()> {
    let _writing = journal::lock();
    let journal = journal::path_for(db_path);
    let read = |p: &Path| p.is_file().then(|| std::fs::read(p).with_context(|| tr!("lecture de {}", p.display()))).transpose();
    // Contenu lisible de chaque fichier, avant de changer de clé.
    let mut before = vec![(db_path.to_path_buf(), read(db_path)?)];
    let mut plain = Vec::new();
    for p in companions(db_path) {
        let Some(raw) = read(&p)? else { continue };
        plain.push((p.clone(), decode(&p, raw.clone())?));
        before.push((p, Some(raw)));
    }
    let lines = read(&journal)?.map(|raw| (decode_lines(&journal, &String::from_utf8_lossy(&raw)), raw));
    if let Some((_, raw)) = &lines {
        before.push((journal.clone(), Some(raw.clone())));
    }
    let previous = set_key(db_path, key);
    let result = (|| -> Result<()> {
        for (p, text) in &plain {
            write(p, &encode(p, text)?)?;
            if *decode(p, std::fs::read(p)?)? != **text {
                bail!(tr!("{} relu différent de l'original", p.display()));
            }
        }
        if let Some((text, _)) = &lines {
            let mut out = String::new();
            for l in text.lines() {
                out.push_str(&encode_line(&journal, l)?);
                out.push('\n');
            }
            write(&journal, out.as_bytes())?;
            if decode_lines(&journal, &std::fs::read_to_string(&journal)?) != *text {
                bail!(tr!("journal relu différent de l'original"));
            }
        }
        notebook()
    })();
    if let Err(e) = result {
        set_key(db_path, previous);
        for (p, raw) in before {
            if let Some(raw) = raw {
                write(&p, &raw)
                    .with_context(|| tr!("{e} ; et {} n'a pas pu être remis en place", p.display(), e = format_args!("{e:#}")))?;
            }
        }
        return Err(e.context(tr!("rien n'a changé")));
    }
    Ok(())
}

/// Copies encore en clair laissées par Hublot à côté du carnet : avant une conversion
/// de format, ou avant une restauration.
pub fn clear_copies(db_path: &Path) -> Vec<PathBuf> {
    let Some(dir) = db_path.parent() else { return Vec::new() };
    let name = name_of(db_path);
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().strip_prefix(&name).is_some_and(|r| r.starts_with(".v") && r.ends_with(".bak")))
        .map(|f| f.path())
        .filter(|p| !is_sealed_file(p))
        .collect();
    out.extend(clear_backups(&dir.join(crate::restore::SAFETY_DIR)));
    out.sort();
    out
}

/// Sauvegardes de `dir` dont le carnet est en clair.
pub fn clear_backups(dir: &Path) -> Vec<PathBuf> {
    let clear = |d: &PathBuf| d.join("data.json").is_file() && !is_sealed_file(&d.join("data.json"));
    crate::backup::list(dir).into_iter().map(|n| dir.join(n)).filter(clear).collect()
}

/// Supprime les copies rendues par [`clear_copies`].
pub fn delete_copies(copies: &[PathBuf]) -> Result<()> {
    for c in copies {
        let r = if c.is_dir() { std::fs::remove_dir_all(c) } else { std::fs::remove_file(c) };
        r.with_context(|| tr!("suppression de {}", c.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
