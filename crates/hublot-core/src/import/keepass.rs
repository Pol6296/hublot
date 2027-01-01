//! Lecture d'une base KeePass (`.kdbx` 3.1 et 4).
//!
//! L'intégrité est vérifiée avant de lire le contenu : HMAC de l'en-tête et des blocs en version 4,
//! empreintes en version 3.1. Format : <https://keepass.info/help/kb/kdbx.html>.

use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use aes::cipher::{BlockCipherEncrypt, BlockModeDecrypt, KeyInit, KeyIvInit, StreamCipher};
use aes::Aes256;
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20::ChaCha20;
use hmac::{Hmac, Mac};
use roxmltree::{Document, Node, NodeId, ParsingOptions};
use salsa20::Salsa20;
use sha2::{Digest, Sha256, Sha512};
use zeroize::{Zeroize, Zeroizing};

use super::{split_host_port, ImportResult, Imported};
use crate::model::{Entry, Protocol};
use crate::rdpfile::b64_decode;

/// Taille maximale d'une base, et de son contenu décompressé.
pub const MAX_FILE: usize = 256 << 20;
const MAX_ARGON2_MEMORY: u64 = 1 << 30;
const MAX_ARGON2_LANES: u32 = 64;
const MAX_ARGON2_PASSES: u64 = 1000;
/// Mémoire × passes : Argon2 ne s'interrompt pas, sa durée doit donc rester de l'ordre de la minute.
const MAX_ARGON2_WORK: u64 = 64 << 30;
const MAX_AES_ROUNDS: u64 = 1_000_000_000;
/// Tours d'AES-KDF entre deux regards sur l'annulation.
const AES_STEP: u64 = 1 << 16;
/// Imbrication au-delà de laquelle le fichier n'est plus pris au sérieux.
const MAX_DEPTH: usize = 64;
const MAX_NODES: u32 = 10_000_000;
/// roxmltree réserve environ 72 octets par « = » avant de lire.
const MAX_EQUALS: usize = 4_000_000;
/// Un fichier-clé XML fait quelques centaines d'octets.
const MAX_KEY_XML: usize = 1 << 20;

const SIGNATURE: [u8; 4] = [0x03, 0xD9, 0xA2, 0x9A];
const KDBX: [u8; 4] = [0x67, 0xFB, 0x4B, 0xB5];
const KDB_1: [u8; 4] = [0x65, 0xFB, 0x4B, 0xB5];

const AES_CBC: [u8; 16] = 0x31C1F2E6_BF714350_BE580521_6AFC5AFF_u128.to_be_bytes();
const CHACHA20: [u8; 16] = 0xD6038A2B_8B6F4CB5_A524339A_31DBB59A_u128.to_be_bytes();
const AES_KDF: [u8; 16] = 0xC9D9F39A_628A4460_BF740D08_C18A4FEA_u128.to_be_bytes();
/// Même calcul, sous l'identifiant que KeePassXC lui donne en version 4.
const AES_KDF_4: [u8; 16] = 0x7C02BB82_79A74AC0_927D114A_00648238_u128.to_be_bytes();
const ARGON2D: [u8; 16] = 0xEF636DDF_8C29444B_91F7A9A4_03E30A0C_u128.to_be_bytes();
const ARGON2ID: [u8; 16] = 0x9E298B19_56DB4773_B23DFC3E_C6F0A1E6_u128.to_be_bytes();
const SALSA20_NONCE: [u8; 8] = [0xE8, 0x30, 0x09, 0x4B, 0x97, 0x20, 0x5D, 0x2A];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Mot de passe ou fichier-clé faux. Un fichier abîmé, ou une YubiKey, donne parfois la même chose.
    WrongKey,
    /// Fichier-clé abîmé.
    KeyFile,
    Damaged,
    /// Réglage que Hublot ne lit pas ; la phrase dit lequel.
    Unsupported(&'static str),
    /// Borne dépassée ; la phrase dit laquelle.
    Limit(&'static str),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::WrongKey => tr!("mot de passe ou fichier-clé incorrect, ou base abîmée. Vérifie-les, puis réessaie. \
                 Hublot n'ouvre pas une base qui demande aussi une YubiKey."),
            Error::KeyFile => tr!("ce fichier-clé est abîmé. Reprends ta copie de secours."),
            Error::Damaged => tr!("cette base est coupée ou abîmée. Reprends une copie saine."),
            Error::Unsupported(why) | Error::Limit(why) => crate::lang::tr(why),
            Error::Cancelled => tr!("ouverture annulée"),
        })
    }
}

impl std::error::Error for Error {}

pub const TOO_BIG: Error = Error::Limit(msg!("cette base dépasse 256 Mo : Hublot ne l'ouvre pas."));
const VERSION: Error =
    Error::Unsupported(msg!("cette version de base KeePass n'est pas gérée. Dans KeePass, enregistre-la au format KDBX 4, puis réessaie."));
const CIPHER: Error = Error::Unsupported(msg!(
    "cette base utilise un chiffrement non géré (Twofish ou autre). Dans KeePass, choisis AES ou ChaCha20, puis réessaie."
));
const KDF: Error =
    Error::Unsupported(msg!("cette base utilise une dérivation de clé non gérée. Dans KeePass, choisis Argon2 ou AES-KDF, puis réessaie."));
const STREAM: Error =
    Error::Unsupported(msg!("cette base protège ses champs d'une façon non gérée. Enregistre-la avec KeePass 2, puis réessaie."));
const TOO_SLOW: Error = Error::Limit(msg!(
    "la dérivation de clé de cette base dépasse les limites de Hublot (1 Gio de mémoire, 64 fils). Dans KeePass, baisse ces réglages, puis réessaie."
));
const NO_MEMORY: Error =
    Error::Limit(msg!("ce PC n'a pas assez de mémoire libre pour ouvrir cette base. Ferme des programmes, puis réessaie."));
const TOO_DEEP: Error = Error::Limit(msg!("les groupes de cette base sont trop imbriqués (64 niveaux au plus)."));
const TOO_MANY: Error =
    Error::Limit(msg!("cette base contient trop d'éléments. Dans KeePass, vide l'historique des entrées, puis réessaie."));

/// Ce que la base contient et que l'import ne reprend pas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Skipped {
    /// Entrées de la corbeille.
    pub recycled: usize,
    /// Anciennes versions d'entrées.
    pub history: usize,
    pub attachments: usize,
    pub fields: usize,
    /// Notes protégées : `data.json` les écrirait en clair.
    pub notes: usize,
}

/// Vrai pour une base KeePass 2 (`.kdbx`), quelle que soit sa version.
pub fn is_kdbx(data: &[u8]) -> bool {
    data.strip_prefix(&SIGNATURE).is_some_and(|d| d.starts_with(&KDBX))
}

/// Ouvre une base. `password` vide n'est pas la même chose que pas de mot de passe.
pub fn read(data: &[u8], password: Option<&str>, key_file: Option<&[u8]>, cancel: &AtomicBool) -> Result<ImportResult, Error> {
    if data.len() > MAX_FILE {
        return Err(TOO_BIG);
    }
    if !is_kdbx(data) {
        let old = data.strip_prefix(&SIGNATURE).is_some_and(|d| d.starts_with(&KDB_1));
        return Err(if old { VERSION } else { Error::Damaged });
    }
    let mut rest = &data[8..];
    take(&mut rest, 2)?;
    let major = u16::from_le_bytes(array(take(&mut rest, 2)?)?);
    if !matches!(major, 3 | 4) {
        return Err(VERSION);
    }
    let fields = Fields::read(&mut rest, major == 4)?;
    let header = &data[..data.len() - rest.len()];
    let key = composite(password, key_file)?;
    if major == 4 {
        let plain = open_4(&fields, header, rest, &key, cancel)?;
        let mut xml = &plain[..];
        let stream = inner_header(&mut xml)?;
        content(xml, stream, header, cancel)
    } else {
        let (plain, stream) = open_3(&fields, rest, &key, cancel)?;
        content(&plain, stream, header, cancel)
    }
}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], Error> {
    let (head, tail) = rest.split_at_checked(n).ok_or(Error::Damaged)?;
    *rest = tail;
    Ok(head)
}

fn array<const N: usize>(bytes: &[u8]) -> Result<[u8; N], Error> {
    bytes.try_into().map_err(|_| Error::Damaged)
}

fn len_u32(rest: &mut &[u8]) -> Result<usize, Error> {
    Ok(u32::from_le_bytes(array(take(rest, 4)?)?) as usize)
}

/// Comparaison en temps constant.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && std::hint::black_box(a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y))) == 0
}

/// Champs de l'en-tête, rangés par numéro.
struct Fields<'a>([Option<&'a [u8]>; 13]);

impl<'a> Fields<'a> {
    fn read(rest: &mut &'a [u8], v4: bool) -> Result<Self, Error> {
        let mut fields = [None; 13];
        loop {
            let id = take(rest, 1)?[0];
            let len = if v4 { len_u32(rest)? } else { usize::from(u16::from_le_bytes(array(take(rest, 2)?)?)) };
            let value = take(rest, len)?;
            if id == 0 {
                return Ok(Self(fields));
            }
            if let Some(f) = fields.get_mut(usize::from(id)) {
                *f = Some(value);
            }
        }
    }

    fn get(&self, id: usize) -> Result<&'a [u8], Error> {
        self.0[id].ok_or(Error::Damaged)
    }

    fn cipher(&self) -> Result<Cipher, Error> {
        match array(self.get(2)?)? {
            AES_CBC => Ok(Cipher::Aes(array(self.get(7)?)?)),
            CHACHA20 => Ok(Cipher::ChaCha20(array(self.get(7)?)?)),
            _ => Err(CIPHER),
        }
    }

    fn gzip(&self) -> Result<bool, Error> {
        match u32::from_le_bytes(array(self.get(3)?)?) {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Damaged),
        }
    }
}

/// Chiffrement du contenu, avec son vecteur initial.
enum Cipher {
    Aes([u8; 16]),
    ChaCha20([u8; 12]),
}

impl Cipher {
    /// Déchiffre sur place. En AES, le remplissage de fin reste à retirer.
    fn decrypt(&self, key: &[u8; 32], data: &mut [u8]) -> Result<(), Error> {
        match self {
            Cipher::Aes(iv) => {
                let (blocks, tail) = aes::Block::slice_as_chunks_mut(data);
                if !tail.is_empty() {
                    return Err(Error::Damaged);
                }
                cbc::Decryptor::<Aes256>::new(key.into(), iv.into()).decrypt_blocks(blocks);
                Ok(())
            }
            Cipher::ChaCha20(iv) => ChaCha20::new(key.into(), iv.into()).try_apply_keystream(data).map_err(|_| Error::Damaged),
        }
    }

    /// Longueur sans le remplissage PKCS#7.
    fn unpadded(&self, data: &[u8]) -> Result<usize, Error> {
        if matches!(self, Cipher::ChaCha20(_)) {
            return Ok(data.len());
        }
        let n = data.last().map_or(0, |n| usize::from(*n));
        let ok = (1..=16).contains(&n) && data.len() >= n && data[data.len() - n..].iter().all(|b| usize::from(*b) == n);
        ok.then(|| data.len() - n).ok_or(Error::Damaged)
    }
}

/// Dérivation de la clé, bornes déjà vérifiées.
enum Kdf<'a> {
    Aes { seed: [u8; 32], rounds: u64 },
    Argon2 { salt: &'a [u8], argon2: Argon2<'static> },
}

impl<'a> Kdf<'a> {
    fn aes(seed: &[u8], rounds: u64) -> Result<Self, Error> {
        if rounds > MAX_AES_ROUNDS {
            return Err(TOO_SLOW);
        }
        Ok(Kdf::Aes { seed: array(seed)?, rounds })
    }

    /// Paramètres de la version 4 : un petit dictionnaire typé.
    fn parse(mut rest: &'a [u8]) -> Result<Self, Error> {
        if take(&mut rest, 2)?[1] != 1 {
            return Err(VERSION);
        }
        let mut items: HashMap<&[u8], &'a [u8]> = HashMap::new();
        while take(&mut rest, 1)?[0] != 0 {
            let n = len_u32(&mut rest)?;
            let name = take(&mut rest, n)?;
            let n = len_u32(&mut rest)?;
            items.insert(name, take(&mut rest, n)?);
        }
        let get = |name: &str| items.get(name.as_bytes()).copied().ok_or(Error::Damaged);
        let u64_of = |name| Ok(u64::from_le_bytes(array(get(name)?)?));
        let u32_of = |name| Ok(u32::from_le_bytes(array(get(name)?)?));
        let algorithm = match array(get("$UUID")?)? {
            AES_KDF | AES_KDF_4 => return Self::aes(get("S")?, u64_of("R")?),
            ARGON2D => Algorithm::Argon2d,
            ARGON2ID => Algorithm::Argon2id,
            _ => return Err(KDF),
        };
        // Clé et données associées d'Argon2 : prévues par le format, écrites par aucun KeePass.
        if ["K", "A"].iter().any(|k| get(k).is_ok_and(|v| !v.is_empty())) {
            return Err(KDF);
        }
        let version = Version::try_from(u32_of("V")?).map_err(|_| KDF)?;
        let (memory, passes, lanes) = (u64_of("M")?, u64_of("I")?, u32_of("P")?);
        if memory > MAX_ARGON2_MEMORY
            || lanes > MAX_ARGON2_LANES
            || passes > MAX_ARGON2_PASSES
            || memory.saturating_mul(passes) > MAX_ARGON2_WORK
        {
            return Err(TOO_SLOW);
        }
        let params = Params::new((memory / 1024) as u32, passes as u32, lanes, Some(32)).map_err(|_| Error::Damaged)?;
        Ok(Kdf::Argon2 { salt: get("S")?, argon2: Argon2::new(algorithm, version, params) })
    }

    fn derive(&self, key: &[u8; 32], cancel: &AtomicBool) -> Result<Zeroizing<[u8; 32]>, Error> {
        let mut out = Zeroizing::new(*key);
        match self {
            Kdf::Aes { seed, rounds } => {
                let cipher = Aes256::new(seed.into());
                let blocks = aes::Block::slice_as_chunks_mut(out.as_mut()).0;
                let mut left = *rounds;
                while left > 0 {
                    check(cancel)?;
                    let n = left.min(AES_STEP);
                    (0..n).for_each(|_| cipher.encrypt_blocks(blocks));
                    left -= n;
                }
                *out = Sha256::digest(*out).into();
            }
            Kdf::Argon2 { salt, argon2 } => {
                // Un calcul abandonné va jusqu'au bout : un seul à la fois, pour ne pas cumuler leur mémoire.
                static ONE: Mutex<()> = Mutex::new(());
                let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
                check(cancel)?;
                let count = argon2.params().block_count();
                let mut memory = Vec::new();
                memory.try_reserve_exact(count).map_err(|_| NO_MEMORY)?;
                memory.resize(count, argon2::Block::new());
                let done = argon2.hash_password_into_with_memory(key, salt, out.as_mut(), &mut memory[..]);
                memory.iter_mut().for_each(|b| b.as_mut().zeroize());
                done.map_err(|_| Error::Damaged)?;
            }
        }
        check(cancel)?;
        Ok(out)
    }
}

/// Mot de passe et fichier-clé réunis en une clé.
fn composite(password: Option<&str>, key_file: Option<&[u8]>) -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut all = Sha256::new();
    if let Some(p) = password {
        all.update(Zeroizing::new(<[u8; 32]>::from(Sha256::digest(p))));
    }
    if let Some(k) = key_file {
        all.update(file_key(k)?);
    }
    Ok(Zeroizing::new(all.finalize().into()))
}

/// Clé d'un fichier-clé : XML 1.0 ou 2.0, 32 octets, 64 chiffres hexadécimaux, sinon empreinte du fichier.
fn file_key(data: &[u8]) -> Result<Zeroizing<[u8; 32]>, Error> {
    if data.is_empty() {
        return Err(Error::KeyFile);
    }
    if let Some(key) = xml_key(data)? {
        return Ok(key);
    }
    if let Ok(raw) = data.try_into() {
        return Ok(Zeroizing::new(raw));
    }
    if let Some(key) = Some(data).filter(|d| d.len() == 64).and_then(unhex) {
        return Ok(Zeroizing::new(array(&key)?));
    }
    Ok(Zeroizing::new(Sha256::digest(data).into()))
}

/// `None` : pas un fichier-clé XML. Un fichier-clé XML abîmé est une erreur, jamais une simple empreinte.
fn xml_key(data: &[u8]) -> Result<Option<Zeroizing<[u8; 32]>>, Error> {
    let Some(text) = Some(data).filter(|d| d.len() <= MAX_KEY_XML).and_then(|d| std::str::from_utf8(d).ok()) else { return Ok(None) };
    let Ok(doc) = Document::parse(text.trim_start_matches('\u{feff}')) else { return Ok(None) };
    let root = doc.root_element();
    if !root.has_tag_name("KeyFile") {
        return Ok(None);
    }
    let node = |parent, name| child(root, parent).and_then(|n| child(n, name));
    let version = node("Meta", "Version").and_then(|n| n.text()).unwrap_or_default().trim();
    let Some(value) = node("Key", "Data") else { return Err(Error::KeyFile) };
    let text = value.text().unwrap_or_default();
    let mut plain = Zeroizing::new(String::with_capacity(text.len()));
    plain.extend(text.chars().filter(|c| !c.is_whitespace()));
    let key = if version.starts_with("1.0") {
        b64_decode(&plain).ok().map(Zeroizing::new)
    } else if version == "2.0" {
        let hash = value.attribute("Hash").and_then(|h| unhex(h.as_bytes())).ok_or(Error::KeyFile)?;
        unhex(plain.as_bytes()).filter(|k| same(&hash, &Sha256::digest(&k[..])[..4]))
    } else {
        None
    };
    let key = key.ok_or(Error::KeyFile)?;
    Ok(Some(Zeroizing::new(array(&key).map_err(|_| Error::KeyFile)?)))
}

fn unhex(text: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let digit = |b: u8| (b as char).to_digit(16);
    let mut out = Zeroizing::new(Vec::with_capacity(text.len() / 2));
    for pair in text.chunks(2) {
        let [a, b] = pair else { return None };
        out.push((digit(*a)? << 4 | digit(*b)?) as u8);
    }
    Some(out)
}

/// Flux qui masque les champs protégés.
type Stream = Box<dyn StreamCipher>;

fn inner_stream(id: &[u8], key: &[u8]) -> Result<Stream, Error> {
    match u32::from_le_bytes(array(id)?) {
        2 => {
            let key = Zeroizing::new(<[u8; 32]>::from(Sha256::digest(key)));
            Ok(Box::new(Salsa20::new((&*key).into(), &SALSA20_NONCE.into())))
        }
        3 => {
            let hash = Zeroizing::new(<[u8; 64]>::from(Sha512::digest(key)));
            let (key, nonce) = (Zeroizing::new(array::<32>(&hash[..32])?), array::<12>(&hash[32..44])?);
            Ok(Box::new(ChaCha20::new((&*key).into(), &nonce.into())))
        }
        _ => Err(STREAM),
    }
}

/// Version 3.1 : le début attendu dit si la clé est bonne, puis chaque bloc porte son empreinte.
fn open_3(f: &Fields, body: &[u8], key: &[u8; 32], cancel: &AtomicBool) -> Result<(Zeroizing<Vec<u8>>, Stream), Error> {
    let (cipher, gzip, seed, start) = (f.cipher()?, f.gzip()?, f.get(4)?, array::<32>(f.get(9)?)?);
    let stream = inner_stream(f.get(10)?, f.get(8)?)?;
    let kdf = Kdf::aes(f.get(5)?, u64::from_le_bytes(array(f.get(6)?)?))?;
    if body.len() < 32 || matches!(cipher, Cipher::Aes(_)) && body.len() % 16 != 0 {
        return Err(Error::Damaged);
    }
    let derived = kdf.derive(key, cancel)?;
    let key = Zeroizing::new(<[u8; 32]>::from(Sha256::new().chain_update(seed).chain_update(derived).finalize()));
    let mut plain = Zeroizing::new(body.to_vec());
    cipher.decrypt(&key, &mut plain)?;
    if !same(&plain[..32], &start) {
        return Err(Error::WrongKey);
    }
    let mut rest = &plain[32..cipher.unpadded(&plain)?.max(32)];
    let mut out = Zeroizing::new(Vec::with_capacity(rest.len()));
    for i in 0u32.. {
        check(cancel)?;
        let index = u32::from_le_bytes(array(take(&mut rest, 4)?)?);
        let hash = take(&mut rest, 32)?;
        let n = len_u32(&mut rest)?;
        let block = take(&mut rest, n)?;
        let expected = if n == 0 { [0; 32] } else { Sha256::digest(block).into() };
        if index != i || !same(hash, &expected) {
            return Err(Error::Damaged);
        }
        if n == 0 {
            break;
        }
        out.extend_from_slice(block);
    }
    Ok((if gzip { gunzip(&out, cancel)? } else { out }, stream))
}

/// Version 4 : en-tête et blocs sont authentifiés avant tout déchiffrement.
fn open_4(f: &Fields, header: &[u8], mut rest: &[u8], key: &[u8; 32], cancel: &AtomicBool) -> Result<Zeroizing<Vec<u8>>, Error> {
    let hash = take(&mut rest, 32)?;
    let mac = take(&mut rest, 32)?;
    // Vérifiée d'abord : un en-tête abîmé ne doit pas passer pour un mot de passe faux ou une borne dépassée.
    if !same(hash, &Sha256::digest(header)) {
        return Err(Error::Damaged);
    }
    let (cipher, gzip, seed) = (f.cipher()?, f.gzip()?, f.get(4)?);
    let derived = Kdf::parse(f.get(11)?)?.derive(key, cancel)?;
    let key = Zeroizing::new(<[u8; 32]>::from(Sha256::new().chain_update(seed).chain_update(&derived).finalize()));
    let root = Sha512::new().chain_update(seed).chain_update(&derived).chain_update([1]).finalize();
    let root = Zeroizing::new(<[u8; 64]>::from(root));
    // `verify_slice` compare en temps constant.
    let valid = |block: u64, parts: &[&[u8]], mac: &[u8]| {
        let key = Sha512::new().chain_update(block.to_le_bytes()).chain_update(&root).finalize();
        let key = Zeroizing::new(<[u8; 64]>::from(key));
        let mut h = <Hmac<Sha256> as KeyInit>::new_from_slice(&*key).expect("toute longueur de clé convient");
        parts.iter().for_each(|p| h.update(p));
        h.verify_slice(mac).is_ok()
    };
    if !valid(u64::MAX, &[header], mac) {
        return Err(Error::WrongKey);
    }
    let mut plain = Zeroizing::new(Vec::with_capacity(rest.len()));
    for i in 0u64.. {
        check(cancel)?;
        let mac = take(&mut rest, 32)?;
        let size = take(&mut rest, 4)?;
        let block = take(&mut rest, u32::from_le_bytes(array(size)?) as usize)?;
        if !valid(i, &[&i.to_le_bytes(), size, block], mac) {
            return Err(Error::Damaged);
        }
        if block.is_empty() {
            break;
        }
        plain.extend_from_slice(block);
    }
    cipher.decrypt(&key, &mut plain)?;
    let n = cipher.unpadded(&plain)?;
    plain.truncate(n);
    if gzip {
        gunzip(&plain, cancel)
    } else {
        Ok(plain)
    }
}

/// Décompresse dans la limite de [`MAX_FILE`]. Le tampon qui grandit est effacé avant d'être rendu.
fn gunzip(data: &[u8], cancel: &AtomicBool) -> Result<Zeroizing<Vec<u8>>, Error> {
    let mut from = flate2::read::GzDecoder::new(data);
    let mut chunk = Zeroizing::new([0u8; 1 << 16]);
    let mut out = Zeroizing::new(Vec::with_capacity(data.len().saturating_mul(4).clamp(chunk.len(), MAX_FILE)));
    loop {
        check(cancel)?;
        let n = from.read(&mut chunk[..]).map_err(|_| Error::Damaged)?;
        if n == 0 {
            return Ok(out);
        }
        if out.len() + n > MAX_FILE {
            return Err(TOO_BIG);
        }
        if out.len() + n > out.capacity() {
            let mut bigger = Zeroizing::new(Vec::with_capacity((out.capacity() * 2).min(MAX_FILE)));
            bigger.extend_from_slice(&out);
            out = bigger;
        }
        out.extend_from_slice(&chunk[..n]);
    }
}

/// En-tête intérieur de la version 4 : le flux des champs protégés. Les pièces jointes sont sautées.
fn inner_header(rest: &mut &[u8]) -> Result<Stream, Error> {
    let (mut id, mut key) = (None, None);
    loop {
        let kind = take(rest, 1)?[0];
        let n = len_u32(rest)?;
        let value = take(rest, n)?;
        match kind {
            0 => return inner_stream(id.ok_or(Error::Damaged)?, key.ok_or(Error::Damaged)?),
            1 => id = Some(value),
            2 => key = Some(value),
            _ => {}
        }
    }
}

fn child<'a, 'i>(parent: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    parent.children().find(|n| n.has_tag_name(name))
}

fn content(xml: &[u8], mut stream: Stream, header: &[u8], cancel: &AtomicBool) -> Result<ImportResult, Error> {
    check(cancel)?;
    let xml = std::str::from_utf8(xml).map_err(|_| Error::Damaged)?.trim_start_matches('\u{feff}');
    if xml.bytes().filter(|b| *b == b'=').count() > MAX_EQUALS {
        return Err(TOO_MANY);
    }
    let options = ParsingOptions { nodes_limit: MAX_NODES, ..Default::default() };
    let doc = Document::parse_with_options(xml, options).map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => TOO_MANY,
        _ => Error::Damaged,
    })?;
    let file = doc.root_element();
    let (meta, root) = (child(file, "Meta"), child(file, "Root").and_then(|r| child(r, "Group")).ok_or(Error::Damaged)?);
    let meta = |name| meta.and_then(|m| child(m, name)).and_then(|n| n.text()).unwrap_or_default().trim();
    // La version 3.1 n'authentifie son en-tête que par cette empreinte.
    let hash = meta("HeaderHash");
    if !hash.is_empty() && !b64_decode(hash).is_ok_and(|h| same(&h, &Sha256::digest(header))) {
        return Err(Error::Damaged);
    }
    let mut book = Book {
        protected: HashMap::new(),
        bin: Some(meta("RecycleBinUUID")).filter(|id| b64_decode(id).is_ok_and(|b| b.iter().any(|b| *b != 0))),
        skipped: Skipped::default(),
        out: ImportResult::default(),
    };
    // Un seul flux masque tous les champs protégés, dans l'ordre du document : historique et corbeille compris.
    let masked = |n: &Node| n.attribute("Protected").is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
    for n in doc.descendants().filter(masked) {
        check(cancel)?;
        let mut value = Zeroizing::new(b64_decode(n.text().unwrap_or_default().trim()).map_err(|_| Error::Damaged)?);
        stream.try_apply_keystream(&mut value).map_err(|_| Error::Damaged)?;
        if n.parent_element().is_some_and(|p| p.has_tag_name("String")) {
            std::str::from_utf8(&value).map_err(|_| Error::Damaged)?;
            book.protected.insert(n.id(), value);
        }
    }
    book.group(root, "", 0)?;
    check(cancel)?;
    book.out.keepass = Some(book.skipped);
    Ok(book.out)
}

struct Book<'a> {
    /// Champs protégés, en clair.
    protected: HashMap<NodeId, Zeroizing<Vec<u8>>>,
    /// Identifiant de la corbeille.
    bin: Option<&'a str>,
    skipped: Skipped,
    out: ImportResult,
}

impl Book<'_> {
    fn group(&mut self, group: Node, folder: &str, depth: usize) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(TOO_DEEP);
        }
        for n in group.children() {
            if n.has_tag_name("Entry") {
                self.entry(n, folder);
            } else if n.has_tag_name("Group") {
                let text = |name| child(n, name).and_then(|n| n.text()).unwrap_or_default().trim();
                if self.bin == Some(text("UUID")) {
                    let entry = |e: &Node| e.has_tag_name("Entry") && !e.parent_element().is_some_and(|p| p.has_tag_name("History"));
                    self.skipped.recycled += n.descendants().filter(entry).count();
                    continue;
                }
                // Un « / » dans un nom n'est pas un sous-dossier.
                let own = text("Name").replace(['/', '\\'], "-");
                let path = if folder.is_empty() || own.is_empty() { format!("{folder}{own}") } else { format!("{folder}/{own}") };
                self.group(n, &path, depth + 1)?;
            }
        }
        Ok(())
    }

    fn entry(&mut self, entry: Node, folder: &str) {
        let mut standard: [&str; 5] = [""; 5];
        for n in entry.children() {
            if n.has_tag_name("Binary") {
                self.skipped.attachments += 1;
            } else if n.has_tag_name("History") {
                self.skipped.history += n.children().filter(|e| e.has_tag_name("Entry")).count();
            } else if n.has_tag_name("String") {
                let key = child(n, "Key").and_then(|k| k.text()).unwrap_or_default();
                match ["Title", "UserName", "Password", "URL", "Notes"].iter().position(|k| *k == key) {
                    Some(i) => {
                        let value = child(n, "Value");
                        let clear = value.and_then(|v| self.protected.get(&v.id())).and_then(|v| std::str::from_utf8(v).ok());
                        if clear.is_some_and(|c| !c.trim().is_empty()) && *key == *"Notes" {
                            self.skipped.notes += 1;
                            continue;
                        }
                        standard[i] = clear.or_else(|| value.and_then(|v| v.text())).unwrap_or_default();
                    }
                    None => self.skipped.fields += 1,
                }
            }
        }
        // « {REF:P@I:…} » renvoie à une autre entrée : pris tel quel, ce serait un faux mot de passe.
        let is_ref = |v: &str| v.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("{REF:"));
        if standard.iter().any(|v| is_ref(v)) {
            *self.out.dropped.entry(tr!("Champ qui renvoie à une autre entrée KeePass")).or_default() += 1;
        }
        let [title, user, password, url, notes] = standard.map(|v| if is_ref(v) { "" } else { v });
        let (title, url) = (title.trim(), url.trim());
        let address = Address::parse(url);
        let name = [title, &address.host].into_iter().find(|n| !n.is_empty()).unwrap_or(tr!("Entrée KeePass sans titre"));
        if let Kind::Foreign(scheme) = address.kind {
            self.out.unsupported.push(format!("{name} ({scheme})"));
            return;
        }
        let mut e = Entry::new(name, Protocol::Rdp);
        e.folder = folder.to_string();
        e.username = if user.trim().is_empty() { address.user } else { user.trim() }.to_string();
        e.notes = notes.trim().to_string();
        match address.kind {
            Kind::Known(p) => place(&mut e, p, &address.host),
            _ => {
                e.host.clone_from(&address.host);
                self.out.untyped.push((self.out.items.len(), address.host));
            }
        }
        let password = Some(password.to_string()).filter(|p| !p.is_empty());
        self.out.items.push(Imported { entry: e, password, encrypted_password: false, in_rdm: false });
    }
}

enum Kind<'a> {
    Known(Protocol),
    /// Ni schéma ni port connu : à demander.
    Unknown,
    /// Schéma d'un type que Hublot ne gère pas.
    Foreign(&'a str),
}

/// Adresse d'une entrée KeePass.
struct Address<'a> {
    kind: Kind<'a>,
    /// Une page garde son schéma et son chemin.
    host: String,
    user: &'a str,
}

impl<'a> Address<'a> {
    fn parse(url: &'a str) -> Self {
        let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
        let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        // « compte:motdepasse@ » : le mot de passe finirait en clair dans le carnet.
        let (login, authority) = authority.rsplit_once('@').unwrap_or(("", authority));
        let user = login.split(':').next().unwrap_or_default();
        let whole = format!("{authority}{path}");
        let (kind, host) = match scheme.to_ascii_lowercase().as_str() {
            "rdp" => (Kind::Known(Protocol::Rdp), whole),
            "ssh" => (Kind::Known(Protocol::Ssh), whole),
            "vnc" => (Kind::Known(Protocol::Vnc), whole),
            "telnet" => (Kind::Known(Protocol::Telnet), whole),
            web @ ("http" | "https") => (Kind::Known(Protocol::Web), format!("{web}://{whole}")),
            "" => (split_host_port(authority).1.and_then(by_port).map_or(Kind::Unknown, Kind::Known), whole),
            _ => (Kind::Foreign(scheme), whole),
        };
        Self { kind, host, user }
    }
}

fn by_port(port: u16) -> Option<Protocol> {
    if port == 80 {
        return Some(Protocol::Web);
    }
    Protocol::ALL.into_iter().find(|p| port != 0 && p.default_port() == port)
}

/// Donne à la fiche son type, et l'adresse et le port qui vont avec.
fn place(e: &mut Entry, protocol: Protocol, address: &str) {
    let authority = address.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, port) = split_host_port(authority);
    e.protocol = protocol;
    (e.host, e.port) = match (protocol, port) {
        (Protocol::Web, Some(80)) => (format!("http://{address}"), protocol.default_port()),
        (Protocol::Web, _) => (address.to_string(), protocol.default_port()),
        _ => (host, port.unwrap_or(protocol.default_port())),
    };
}

impl ImportResult {
    /// Donne ce type à toutes les entrées dont l'adresse ne le disait pas. Peut être rappelé avec un autre type.
    pub fn set_untyped(&mut self, protocol: Protocol) {
        for (i, address) in &self.untyped {
            place(&mut self.items[*i].entry, protocol, address);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rdpfile::b64_encode;
    use aes::cipher::{block_padding::Pkcs7, BlockModeEncrypt};
    use std::io::Write;

    const KEY: &str = "clé fictive";
    /// Bases écrites en Python par `hashlib` et `cryptography`, sans rien du code ci-dessus. Mot de passe : [`KEY`].
    const PY_ARGON2ID: &str = "\
        A9mimmf7S7UAAAQAAhAAAADWA4ori29MtaUkM5ox27WaAwQAAAABAAAABCAAAACXEjFcjy8AklsKoCmk/HZMgqGfqABHIRIZKIaMGfv+ygcMAAAACrMGgjA1\
        Zhu426IcC4sAAAAAAUIFAAAAJFVVSUQQAAAAnimLGVbbR3OyPfw+xvCh5kIBAAAAUyAAAABpEQzvv+oBjf755Gat/BgXT4VTmuKBcRglwcGGy0SDhAQBAAAA\
        UAQAAAACAAAABQEAAABNCAAAAAAAAQAAAAAABQEAAABJCAAAAAIAAAAAAAAABAEAAABWBAAAABMAAAAAAAQAAAANCg0K/I+sdteZFsne3JV/pTam2RbMiN8r\
        6zvGy2RC7PtRT4te1gT42uOE37aAoKEAKyzIHUAhAxDp4U/pAPzkdAl0WoDccPM3kTIAzOwZNCvZl7qrnvwjIp5QnlWVmRjOOCjALAEAAP4rG2hpPs2IB3Yc\
        24Mf+GIM7LGvOMJQ8q2HYdpP4PXx6gnHqW5iDBpuPdQPFGGmOyMVkgwI1BUyMPlgmdgEZtLm9xMBDOees216x8b3MXiutCXw2Pg9S49FY//jzs3XTsEtL752\
        6WW2FMaCva7gEXKW5ctAR6+HAELCmI/IxID6wiNzVP6Hd0V0l6ec9VP4gGCm+duRb8h/Kk8X7k6RzcFsy2KMaF+h7ZZbgKDtcHh/mGWhzwm5DvkLwl234K0d\
        r6WPIOJvlcW20Na46KrMOZ1C+b8fPmgVmT1IcWVPDimhAZpWvoRGgB5QPh04Fz6Gi3V8VA+Uf2B1yFdjwPsryLj6uxkc4K3Nfn55w5gLrA7AE1YQyzsdoZ/i\
        /I/ZKYtGvX6O8PMAf+i+bDlZGvgZJMflUv2qa9FQfFWsibu2F8huE+sfoZOVnZxCdUoXbQAAABRcbHL+ocML223TApYZMgZhxFrnkI/DGRq2ABZqny6P4shQ\
        TqQVZ+U9xZw9hWexXw7r/ohtElK0GD8ciMJB9YjeI3Vow1KhVEAA5MP1OOwLPaT7G1ywQ8XVWURdrjqBCIkL/1ocCDNrc2/2EAUsK7+w0U3crALmsIHxrKdE\
        zoB8Ts2wKuTmLhAFgBmcPgAAAAA=";
    const PY_ARGON2D: &str = "\
        A9mimmf7S7UAAAQAAhAAAADWA4ori29MtaUkM5ox27WaAwQAAAABAAAABCAAAACXEjFcjy8AklsKoCmk/HZMgqGfqABHIRIZKIaMGfv+ygcMAAAACrMGgjA1\
        Zhu426IcC4sAAAAAAUIFAAAAJFVVSUQQAAAA72Nt34wpREuR96mkA+MKDEIBAAAAUyAAAABpEQzvv+oBjf755Gat/BgXT4VTmuKBcRglwcGGy0SDhAQBAAAA\
        UAQAAAACAAAABQEAAABNCAAAAAAAAQAAAAAABQEAAABJCAAAAAIAAAAAAAAABAEAAABWBAAAABMAAAAAAAQAAAANCg0Ke3xZyhX4vRmCcIy3QQ5GSwctQe90\
        tr06ey59iId4jgYJ8hMpon5ziCH4Iw0Q5SQ0V2IT5akUiE6CXgyaPOsELVeIc8CqsrTGJ6x06zzqnplSeRDQpA+vrScgKnUhSHQfLAEAAKQtOLJTMEH9tnc6\
        TSFVGgrhyfIsftN3ylDTtFF9r56atbOAL0pddgmHCh9ASiuEnXewfYrMHUsiBoMa1VWbii9OYD2SMrHGw7bBEAaILmhorzGXTYOyZTVnSDHfwyR7L0wpKgQT\
        zLvaAfGrSeyUoDUBC3C3fhmSk8FRPARaNkjtyqDANU64ZkOo3JgjlncyzB9oBq969fVQxgVty40t7CFUgcWXTgVRN6DJRo7rR//UCzycDYs05QKPTnlrKCvK\
        Y8T1xRKT8yWlWlkdC5mrFZ6tDo+uTrf5LaPCXn4H+FBwTgywhQQfxX3l5CbKfbFur+sYYVbFz8w5y+amTDBIVbbtItG03Xj2RPmuX0+j9mx3KVuIb+pRaG0f\
        f2/6nbsEWVY0nOzFOfGVst//cxtjRxiNvfZHg8hmv0pR19ske5FbA75ROfrT+xJ58undbQAAANTF9+fNS8II/AuuvtRUaSn0V+N7b4S9BSAkPXeVSYFhdZ0k\
        P163pIrrTl0qcUnPMrJjWXUUQy2izwDamF/rlU9E+9H9r6ycy/k4YH43NkB4z5IEVBWf6sNxE2qXq0P+7/qM/j2LcbmASiGB94U0qbTpIOqG2aFGFgaBTuD0\
        PsR4PENo6w67ppFmEZU7rAAAAAA=";
    fn open(data: &[u8], password: &str) -> Result<ImportResult, Error> {
        read(data, Some(password), None, &AtomicBool::new(false))
    }

    /// Ce qui compte à la fin d'une lecture : nom, dossier, adresse, compte, mot de passe.
    fn rows(r: &ImportResult) -> Vec<String> {
        let row = |i: &Imported| {
            let e = &i.entry;
            format!("{}|{}|{}:{}|{}|{}", e.name, e.folder, e.host, e.port, e.username, i.password.as_deref().unwrap_or("-"))
        };
        r.items.iter().map(row).collect()
    }

    /// Petit écrivain réservé aux essais ; les bases en Python et les fichiers de KeePassXC contrôlent le lecteur sans lui.
    #[derive(Clone)]
    struct Make {
        v4: bool,
        chacha: bool,
        gzip: bool,
        /// Flux intérieur : 2 Salsa20, 3 ChaCha20.
        stream: u32,
        kdf: Vec<(u8, &'static str, Vec<u8>)>,
        rounds: u64,
        key: [u8; 32],
        /// `[[texte]]` : valeur protégée.
        xml: String,
    }

    fn argon2(uuid: [u8; 16], memory: u64, passes: u64, lanes: u32) -> Vec<(u8, &'static str, Vec<u8>)> {
        vec![
            (0x42, "$UUID", uuid.to_vec()),
            (0x42, "S", vec![7; 32]),
            (0x05, "M", memory.to_le_bytes().into()),
            (0x05, "I", passes.to_le_bytes().into()),
            (0x04, "P", lanes.to_le_bytes().into()),
            (0x04, "V", 0x13u32.to_le_bytes().into()),
        ]
    }

    fn aes_kdf(uuid: [u8; 16], rounds: u64) -> Vec<(u8, &'static str, Vec<u8>)> {
        vec![(0x42, "$UUID", uuid.to_vec()), (0x42, "S", vec![7; 32]), (0x05, "R", rounds.to_le_bytes().into())]
    }

    fn entry(fields: &[(&str, &str)], more: &str) -> String {
        let one = |(k, v): &(&str, &str)| format!("<String><Key>{k}</Key><Value>{v}</Value></String>");
        format!("<Entry>{}{more}</Entry>", fields.iter().map(one).collect::<String>())
    }

    fn group(name: &str, uuid: u8, inside: &str) -> String {
        format!("<Group><UUID>{}</UUID><Name>{name}</Name>{inside}</Group>", b64_encode(&[uuid; 16]))
    }

    fn book() -> String {
        let old =
            format!("<History>{}{}</History>", entry(&[("Password", "[[ancien-1]]")], ""), entry(&[("Password", "[[ancien-2]]")], ""));
        let files = "<Binary><Key>plan.pdf</Key><Value Ref=\"0\"/></Binary>";
        let bastion = [
            ("Title", "Bastion"),
            ("UserName", "[[root]]"),
            ("Password", "[[fictif é 1]]"),
            ("URL", "ssh://bastion.exemple:2222"),
            ("Notes", "A &amp; B"),
            ("Code", "[[42]]"),
        ];
        let bureau = [("Title", "Bureau"), ("UserName", ""), ("Password", "[[ fictif-2 ]]"), ("URL", "srv.exemple:3389")];
        let clients =
            group("Clients", 2, &(entry(&bureau, "") + &group("Acme / Lyon", 3, &entry(&[("Title", "Vide"), ("Password", "")], ""))));
        let bin = group("Corbeille", 9, &(entry(&[("Password", "[[jeté]]")], &old) + &group("x", 4, &entry(&[("Title", "y")], ""))));
        entry(&bastion, &(old.clone() + files)) + &bin + &clients
    }

    impl Make {
        fn new(v4: bool) -> Self {
            Self {
                v4,
                chacha: false,
                gzip: true,
                stream: if v4 { 3 } else { 2 },
                kdf: argon2(ARGON2D, 64 << 10, 2, 2),
                rounds: 10,
                key: composite(Some(KEY), None).map(|k| *k).unwrap(),
                xml: book(),
            }
        }

        fn protect(&self, key: &[u8], header_hash: &str) -> String {
            let mut stream = inner_stream(&self.stream.to_le_bytes(), key).unwrap();
            let bin = b64_encode(&[9; 16]);
            let xml = format!(
                "<?xml version=\"1.0\"?><KeePassFile><Meta><HeaderHash>{header_hash}</HeaderHash><RecycleBinUUID>{bin}</RecycleBinUUID></Meta><Root>{}</Root></KeePassFile>",
                group("Racine", 1, &self.xml)
            );
            let mut parts = xml.split("<Value>[[");
            let mut out = parts.next().unwrap().to_string();
            for part in parts {
                let (clear, after) = part.split_once("]]").unwrap();
                let mut bytes = clear.as_bytes().to_vec();
                stream.try_apply_keystream(&mut bytes).unwrap();
                out += &format!("<Value Protected=\"True\">{}{after}", b64_encode(&bytes));
            }
            out
        }

        fn encrypt(&self, key: [u8; 32], iv: &[u8], plain: &[u8]) -> Vec<u8> {
            if self.chacha {
                let mut data = plain.to_vec();
                ChaCha20::new(&key.into(), &array::<12>(iv).unwrap().into()).try_apply_keystream(&mut data).unwrap();
                return data;
            }
            let mut data = plain.to_vec();
            data.resize(plain.len() / 16 * 16 + 16, 0);
            let cipher = cbc::Encryptor::<Aes256>::new(&key.into(), &array::<16>(iv).unwrap().into());
            cipher.encrypt_padded::<Pkcs7>(&mut data, plain.len()).unwrap();
            data
        }

        fn pack(&self, plain: Vec<u8>) -> Vec<u8> {
            if !self.gzip {
                return plain;
            }
            let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
            z.write_all(&plain).unwrap();
            z.finish().unwrap()
        }

        fn build(&self) -> Vec<u8> {
            let (seed, iv) = ([5u8; 32], vec![6u8; if self.chacha { 12 } else { 16 }]);
            let mut out = [SIGNATURE, KDBX].concat();
            out.extend(if self.v4 { [0, 0, 4, 0] } else { [1, 0, 3, 0] });
            let field = |out: &mut Vec<u8>, id: u8, value: &[u8], wide: bool| {
                out.push(id);
                let n = (value.len() as u32).to_le_bytes();
                out.extend(&n[..if wide { 4 } else { 2 }]);
                out.extend(value);
            };
            let mut fields = vec![
                (2, if self.chacha { CHACHA20 } else { AES_CBC }.to_vec()),
                (3, u32::from(self.gzip).to_le_bytes().into()),
                (4, seed.to_vec()),
                (7, iv.clone()),
            ];
            if self.v4 {
                let mut dict = vec![0, 1];
                for (kind, name, value) in &self.kdf {
                    dict.push(*kind);
                    dict.extend((name.len() as u32).to_le_bytes());
                    dict.extend(name.as_bytes());
                    dict.extend((value.len() as u32).to_le_bytes());
                    dict.extend(value);
                }
                dict.push(0);
                fields.push((11, dict));
            } else {
                fields.extend([(5, vec![7; 32]), (6, self.rounds.to_le_bytes().into()), (8, vec![8; 32]), (9, vec![3; 32])]);
                fields.push((10, self.stream.to_le_bytes().into()));
            }
            fields.push((0, b"\r\n\r\n".to_vec()));
            fields.iter().for_each(|(id, v)| field(&mut out, *id, v, self.v4));

            let derived = |kdf: Kdf| *kdf.derive(&self.key, &AtomicBool::new(false)).unwrap();
            if !self.v4 {
                let key = Sha256::digest([seed, derived(Kdf::aes(&[7; 32], self.rounds).unwrap())].concat());
                let xml = self.pack(self.protect(&[8; 32], &b64_encode(&Sha256::digest(&out))).into_bytes());
                let mut plain = vec![3; 32];
                for (i, block) in xml.chunks(700).chain([&[][..]]).enumerate() {
                    plain.extend((i as u32).to_le_bytes());
                    plain.extend(if block.is_empty() { [0; 32] } else { Sha256::digest(block).into() });
                    plain.extend((block.len() as u32).to_le_bytes());
                    plain.extend(block);
                }
                out.extend(self.encrypt(key.into(), &iv, &plain));
                return out;
            }
            let mut inner = vec![];
            field(&mut inner, 1, &self.stream.to_le_bytes(), true);
            field(&mut inner, 2, &[8; 64], true);
            field(&mut inner, 3, b"\x01piece jointe", true);
            field(&mut inner, 0, b"", true);
            inner.extend(self.protect(&[8; 64], "").into_bytes());
            let t = derived(Kdf::parse(&fields[4].1).unwrap());
            let body = self.encrypt(Sha256::digest([seed, t].concat()).into(), &iv, &self.pack(inner));
            let root = Sha512::digest([&seed[..], &t, &[1]].concat());
            let mac = |i: u64, data: &[u8]| {
                let key = Sha512::digest([&i.to_le_bytes()[..], &root].concat());
                <Hmac<Sha256> as KeyInit>::new_from_slice(&key).unwrap().chain_update(data).finalize().into_bytes()
            };
            let header = out.clone();
            out.extend(Sha256::digest(&header));
            out.extend(mac(u64::MAX, &header));
            for (i, block) in body.chunks(700).chain([&[][..]]).enumerate() {
                let n = (block.len() as u32).to_le_bytes();
                out.extend(mac(i as u64, &[&(i as u64).to_le_bytes()[..], &n, block].concat()));
                out.extend(n);
                out.extend(block);
            }
            out
        }
    }

    const EXPECTED: [&str; 3] = [
        "Bastion||bastion.exemple:2222|root|fictif é 1",
        "Bureau|Clients|srv.exemple:3389|| fictif-2 ",
        "Vide|Clients/Acme - Lyon|:3389||-",
    ];

    #[test]
    fn bases_ecrites_par_un_autre_programme() {
        for file in [PY_ARGON2ID, PY_ARGON2D] {
            let data = b64_decode(file).unwrap();
            let r = open(&data, KEY).unwrap();
            assert_eq!(rows(&r), ["Bastion||bastion.exemple:22||fictif-é-1", "Bureau||bureau.exemple:3389||fictif-2"]);
            assert_eq!(r.keepass, Some(Skipped { history: 1, ..Default::default() }));
            assert_eq!(open(&data, "autre").unwrap_err(), Error::WrongKey);
        }
    }

    /// Valeurs calculées par OpenSSL (3 tours) et par `cryptography` (1000 tours).
    #[test]
    fn aes_kdf_connu() {
        let bytes: [u8; 64] = std::array::from_fn(|i| i as u8);
        let hash = |rounds| {
            let t = Kdf::aes(&bytes[32..], rounds).unwrap().derive(&array(&bytes[..32]).unwrap(), &AtomicBool::new(false)).unwrap();
            t.iter().map(|b| format!("{b:02x}")).collect::<String>()
        };
        assert_eq!(hash(3), "315ae03c84686e1d4973e71725947d22c0e4c8f08ade5b93678febadc1cebeac");
        assert_eq!(hash(1000), "b66182a0c7acd3f37a5864872aa9951022319c0e78719442322a6e87834b5059");
    }

    #[test]
    fn deux_versions_tous_les_chiffrements() {
        let kdfs = [argon2(ARGON2D, 64 << 10, 2, 2), argon2(ARGON2ID, 64 << 10, 1, 1), aes_kdf(AES_KDF, 10), aes_kdf(AES_KDF_4, 10)];
        for (v4, kdf) in kdfs.iter().map(|k| (true, k)).chain([(false, &kdfs[0])]) {
            for (chacha, gzip, stream) in [(false, true, 2), (true, true, 3), (true, false, 2), (false, false, 3)] {
                let data = Make { chacha, gzip, stream, kdf: kdf.clone(), ..Make::new(v4) }.build();
                assert!(is_kdbx(&data));
                let r = open(&data, KEY).unwrap();
                assert_eq!(rows(&r), EXPECTED);
                assert_eq!(r.items[0].entry.notes, "A & B");
                assert_eq!(r.items.iter().map(|i| i.entry.protocol).collect::<Vec<_>>(), [Protocol::Ssh, Protocol::Rdp, Protocol::Rdp]);
                assert_eq!(r.keepass, Some(Skipped { recycled: 2, history: 2, attachments: 1, fields: 1, notes: 0 }));
                assert_eq!(r.untyped, [(2, String::new())]);
                assert_eq!(open(&data, "autre").unwrap_err(), Error::WrongKey);
                assert_eq!(open(&data, "").unwrap_err(), Error::WrongKey);
            }
        }
    }

    /// Un fichier modifié ou coupé n'importe où ne donne jamais un autre contenu, et ne fait jamais planter.
    #[test]
    fn octet_modifie_ou_fichier_coupe() {
        for v4 in [true, false] {
            let make = Make { kdf: argon2(ARGON2ID, 8 << 10, 1, 1), ..Make::new(v4) };
            let data = make.build();
            // En 3.1, rien ne protège le nombre de tours avant le calcul : ses octets forts le rendraient trop long ici.
            let rounds = data.windows(8).position(|w| w == 10u64.to_le_bytes()).filter(|_| !v4).map_or(0..0, |i| i + 1..i + 8);
            let verify = |bad: &[u8], what: &str| match open(bad, KEY) {
                Err(e) => assert!(!matches!(e, Error::Cancelled | Error::KeyFile), "{what} : {e:?}"),
                // Seul le remplissage de fin d'AES n'est couvert par aucune empreinte en 3.1.
                Ok(r) => assert!(!v4 && rows(&r) == EXPECTED, "{what} accepté"),
            };
            for i in (0..data.len()).filter(|i| !rounds.contains(i)) {
                let mut bad = data.clone();
                bad[i] ^= 1;
                verify(&bad, &format!("octet {i}"));
            }
            for n in 0..data.len() {
                verify(&data[..n], &format!("coupé à {n}"));
            }
        }
        let v4 = Make::new(true).build();
        let change = |i: usize| {
            let mut bad = v4.clone();
            bad[i] ^= 1;
            open(&bad, KEY).unwrap_err()
        };
        assert_eq!(change(40), Error::Damaged, "en-tête abîmé : pas « mot de passe faux »");
        assert_eq!(change(v4.len() - 50), Error::Damaged, "bloc abîmé");
        assert_eq!(open(&v4[..v4.len() - 1], KEY).unwrap_err(), Error::Damaged);
    }

    #[test]
    fn bornes_depassees() {
        let limit = |kdf| {
            let mut dict = vec![0, 1];
            for (kind, name, value) in kdf {
                let (name, value): (&str, Vec<u8>) = (name, value);
                dict.push(kind);
                dict.extend((name.len() as u32).to_le_bytes());
                dict.extend(name.as_bytes());
                dict.extend((value.len() as u32).to_le_bytes());
                dict.extend(value);
            }
            dict.push(0);
            Kdf::parse(&dict).map(|_| ())
        };
        assert_eq!(limit(argon2(ARGON2ID, 1 << 30, 10, 64)), Ok(()));
        for (memory, passes, lanes) in [((1 << 30) + 1024, 1, 1), (u64::MAX, 1, 1), (1 << 20, 1001, 1), (1 << 30, 65, 1), (1 << 20, 1, 65)]
        {
            assert_eq!(limit(argon2(ARGON2D, memory, passes, lanes)), Err(TOO_SLOW));
        }
        assert_eq!(limit(aes_kdf(AES_KDF, MAX_AES_ROUNDS + 1)), Err(TOO_SLOW));
        assert_eq!(limit(argon2(ARGON2D, 0, 0, 0)), Err(Error::Damaged));

        let mut data = Make::new(false).build();
        let at = data.windows(8).position(|w| w == 10u64.to_le_bytes()).unwrap();
        data[at..at + 8].fill(0xFF);
        assert_eq!(open(&data, KEY).unwrap_err(), TOO_SLOW, "3.1");

        let deep = |n: usize| Make { xml: "<Group>".repeat(n) + &"</Group>".repeat(n), ..Make::new(true) }.build();
        assert!(open(&deep(MAX_DEPTH), KEY).is_ok());
        assert_eq!(open(&deep(50_000), KEY).unwrap_err(), TOO_DEEP);
        assert_eq!(open(&vec![0; MAX_FILE + 1], KEY).unwrap_err(), TOO_BIG);
    }

    /// 257 Mo de zéros tiennent dans 256 Ko compressés.
    #[test]
    fn bombe_de_decompression() {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        let zeros = vec![0; 1 << 20];
        (0..257).for_each(|_| z.write_all(&zeros).unwrap());
        assert_eq!(gunzip(&z.finish().unwrap(), &AtomicBool::new(false)).unwrap_err(), TOO_BIG);
    }

    #[test]
    fn annulation() {
        let stop = AtomicBool::new(true);
        for v4 in [true, false] {
            assert_eq!(read(&Make::new(v4).build(), Some(KEY), None, &stop).unwrap_err(), Error::Cancelled);
        }
        // En cours de dérivation : ce nombre de tours prendrait des minutes.
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            let slow = s.spawn(|| Kdf::aes(&[7; 32], MAX_AES_ROUNDS).unwrap().derive(&[0; 32], &stop).unwrap_err());
            stop.store(true, Ordering::Relaxed);
            assert_eq!(slow.join().unwrap(), Error::Cancelled);
        });
    }

    #[test]
    fn non_geres() {
        let with = |from: &[u8], to: &[u8]| {
            let mut data = Make::new(false).build();
            let at = data.windows(from.len()).position(|w| w == from).unwrap();
            data[at..at + to.len()].copy_from_slice(to);
            open(&data, KEY).unwrap_err()
        };
        let twofish = 0xAD68F29F_576F4BB9_A36AD47A_F965346C_u128.to_be_bytes();
        assert_eq!(with(&AES_CBC, &twofish), CIPHER);
        assert_eq!(with(&KDBX, &KDB_1), VERSION, "KeePass 1.x");
        assert_eq!(with(&[1, 0, 3, 0], &[1, 0, 5, 0]), VERSION);
        assert_eq!(open(b"un simple texte", KEY).unwrap_err(), Error::Damaged);
        assert!(!is_kdbx(b"") && !is_kdbx(&SIGNATURE));
        let kdf = Make { kdf: aes_kdf(AES_KDF, 1), ..Make::new(true) };
        assert_eq!(Kdf::parse(&[0, 2, 0]).map(|_| ()), Err(VERSION));
        assert!(open(&kdf.build(), KEY).is_ok());
    }

    #[test]
    fn fichiers_cles() {
        let raw = [0xABu8; 32];
        let hex = "ab".repeat(32);
        let sum: String = Sha256::digest(raw)[..4].iter().map(|b| format!("{b:02X}")).collect();
        let v1 = format!(
            "<?xml version=\"1.0\"?><KeyFile><Meta><Version>1.00</Version></Meta><Key><Data>{}</Data></Key></KeyFile>",
            b64_encode(&raw)
        );
        let v2 = |hash: &str, data: &str| {
            format!(
                "\u{feff}<KeyFile><Meta><Version>2.0</Version></Meta><Key><Data Hash=\"{hash}\">\r\n  {data}\r\n</Data></Key></KeyFile>"
            )
        };
        let good = v2(&sum, &format!("{} {}", &hex[..32], &hex[32..]));
        for file in [&raw[..], hex.as_bytes(), v1.as_bytes(), good.as_bytes()] {
            assert_eq!(*file_key(file).unwrap(), raw);
        }
        let other = b"n'importe quel fichier";
        assert_eq!(file_key(other).unwrap()[..], Sha256::digest(other)[..]);
        let not_hex = "zz".repeat(32);
        assert_eq!(file_key(not_hex.as_bytes()).unwrap()[..], Sha256::digest(&not_hex)[..]);
        // Abîmé : refusé, jamais pris pour un fichier quelconque.
        for bad in [
            v1.replace("q6ur", "q!ur"),
            v1.replace("1.00", "3.0"),
            v2("00000000", &hex),
            v2(&sum, &hex[2..]),
            v2(&sum, "xy"),
            String::new(),
        ] {
            assert_eq!(file_key(bad.as_bytes()).unwrap_err(), Error::KeyFile, "{bad}");
        }

        let cancel = AtomicBool::new(false);
        for (password, v4) in [(Some(KEY), true), (Some(""), true), (None, true), (None, false)] {
            let key = *composite(password, Some(&raw)).unwrap();
            let data = Make { key, ..Make::new(v4) }.build();
            assert_eq!(rows(&read(&data, password, Some(good.as_bytes()), &cancel).unwrap()), EXPECTED);
            assert_eq!(read(&data, password, None, &cancel).unwrap_err(), Error::WrongKey);
            assert_eq!(read(&data, password, Some(other), &cancel).unwrap_err(), Error::WrongKey);
        }
    }

    #[test]
    fn type_deduit_de_l_adresse() {
        let see = |url: &str| {
            let xml = entry(&[("Title", "x"), ("URL", url)], "");
            let mut r = open(&Make { xml, ..Make::new(true) }.build(), KEY).unwrap();
            if let [(_, address)] = &r.untyped[..] {
                return format!("? {address}");
            }
            if let Some(u) = r.unsupported.pop() {
                return u;
            }
            let e = &r.items[0].entry;
            format!("{} {} {} {}", e.protocol.label(), e.host, e.port, e.username).trim_end().to_string()
        };
        for (url, expected) in [
            ("rdp://srv.exemple", "RDP srv.exemple 3389"),
            ("RDP://srv.exemple:3390/", "RDP srv.exemple 3390"),
            ("ssh://root@[2001:db8::1]:2222", "SSH 2001:db8::1 2222 root"),
            ("vnc://10.0.0.1", "VNC 10.0.0.1 5900"),
            ("telnet://10.0.0.1/", "Telnet 10.0.0.1 23"),
            ("http://nas.exemple:5000/ui?a=1", "Web http://nas.exemple:5000/ui?a=1 443"),
            // Le mot de passe d'une adresse n'entre jamais dans le carnet.
            ("https://admin:secret@fw.exemple/login", "Web https://fw.exemple/login 443 admin"),
            ("srv.exemple:22", "SSH srv.exemple 22"),
            ("srv.exemple:443/x", "Web srv.exemple:443/x 443"),
            ("srv.exemple:80", "Web http://srv.exemple:80 443"),
            ("srv.exemple:8006", "? srv.exemple:8006"),
            ("srv.exemple", "? srv.exemple"),
            ("", "? "),
            ("ftp://srv.exemple", "x (ftp)"),
        ] {
            assert_eq!(see(url), expected, "{url}");
        }
    }

    #[test]
    fn un_seul_type_pour_tout_le_lot() {
        let one = |t, url| entry(&[("Title", t), ("URL", url)], "");
        let xml = one("a", "srv-a.exemple/x") + &one("b", "ssh://srv-b.exemple") + &one("c", "srv-c.exemple:2022");
        let mut r = open(&Make { xml, ..Make::new(true) }.build(), KEY).unwrap();
        let state = |r: &ImportResult| {
            r.items.iter().map(|i| format!("{} {} {}", i.entry.protocol.label(), i.entry.host, i.entry.port)).collect::<Vec<_>>()
        };
        r.set_untyped(Protocol::Web);
        assert_eq!(state(&r), ["Web srv-a.exemple/x 443", "SSH srv-b.exemple 22", "Web srv-c.exemple:2022 443"]);
        r.set_untyped(Protocol::Telnet);
        assert_eq!(state(&r), ["Telnet srv-a.exemple 23", "SSH srv-b.exemple 22", "Telnet srv-c.exemple 2022"]);
    }

    /// Un renvoi vers une autre entrée n'est pas un mot de passe.
    /// Une note protégée peut contenir un secret : elle ne finit pas en clair dans le carnet.
    #[test]
    fn note_protegee_ecartee() {
        for v4 in [true, false] {
            let xml = entry(&[("Title", "a"), ("Notes", "[[code-fictif]]")], "") + &entry(&[("Title", "b"), ("Notes", "[[]]")], "");
            let r = open(&Make { xml, ..Make::new(v4) }.build(), KEY).unwrap();
            assert!(r.items.iter().all(|i| i.entry.notes.is_empty()));
            assert_eq!(r.keepass, Some(Skipped { notes: 1, ..Default::default() }));
        }
    }

    /// Chaque « = » fait réserver un attribut avant même la lecture du texte.
    #[test]
    fn trop_de_signes_egal() {
        let data = Make { xml: "=".repeat(MAX_EQUALS + 1), ..Make::new(true) }.build();
        assert_eq!(open(&data, KEY).unwrap_err(), TOO_MANY);
        let key = format!("<KeyFile>{}</KeyFile>", "=".repeat(MAX_KEY_XML));
        assert_eq!(file_key(key.as_bytes()).unwrap()[..], Sha256::digest(&key)[..], "trop grand pour un fichier-clé XML");
    }

    #[test]
    fn renvois_ecartes() {
        let xml = entry(&[("Title", "a"), ("Password", "[[{REF:P@I:46C9B1FFBD4ABC4BBB260C6190BAD20C}]]"), ("URL", "ssh://a")], "");
        let r = open(&Make { xml, ..Make::new(true) }.build(), KEY).unwrap();
        assert_eq!(rows(&r), ["a||a:22||-"]);
        assert_eq!(r.dropped.values().sum::<usize>(), 1);
    }

    /// Aucun secret dans ce qui peut finir au journal.
    #[test]
    fn rien_de_secret_dans_debug() {
        let shown = format!("{:?}", open(&Make::new(true).build(), KEY).unwrap());
        assert!(shown.contains("Bastion") && !shown.contains("fictif"), "{shown}");
    }

    /// Fichiers d'essai publics de KeePassXC (`tests/data`), jamais ajoutés au dépôt :
    /// `HUBLOT_KEEPASS_DATA=<dossier> cargo test -p hublot-core keepassxc -- --ignored`.
    #[test]
    #[ignore = "demande les fichiers d'essai de KeePassXC"]
    fn fichiers_de_keepassxc() {
        let dir = std::path::PathBuf::from(std::env::var("HUBLOT_KEEPASS_DATA").expect("HUBLOT_KEEPASS_DATA"));
        let file = |name: &str| std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name} : {e}"));
        let open = |name: &str, password: Option<&str>, key: Option<&str>| {
            let (mut data, key) = (file(name), key.map(file));
            // Les bases « FileKey » sont en 2.4, refusé par Hublot mais de même structure que 3.0 :
            // le numéro est changé en mémoire pour contrôler les fichiers-clés.
            if name.starts_with("FileKey") && data[10] == 2 {
                data[10] = 3;
            }
            read(&data, password, key.as_deref(), &AtomicBool::new(false))
        };
        let secret = |r: &ImportResult, title: &str| {
            let i = r.items.iter().find(|i| i.entry.name == title).unwrap_or_else(|| panic!("{title} absent"));
            (i.entry.username.clone(), i.password.clone().unwrap_or_default())
        };
        let r = open("Format400.kdbx", Some("t"), None).unwrap();
        assert_eq!((r.items.len(), secret(&r, "Format400").0.as_str()), (1, "Format400"));
        assert_eq!(r.keepass.unwrap().attachments, 1);
        assert_eq!(open("Format300.kdbx", Some("a"), None).unwrap().items.len(), 1);
        let r = open("ProtectedStrings.kdbx", Some("masterpw"), None).unwrap();
        assert_eq!(secret(&r, "Sample Entry"), ("Protected User Name".into(), "ProtectedPassword".into()));
        assert_eq!(r.keepass.unwrap().fields, 2);
        assert!(open("NonAscii.kdbx", Some("\u{394}\u{f6}\u{636}"), None).is_ok());
        assert!(open("Compressed.kdbx", Some(""), None).is_ok());
        assert_eq!(open("BrokenHeaderHash.kdbx", Some(""), None).unwrap_err(), Error::Damaged);
        for (name, key) in
            [("FileKeyXml", "key"), ("FileKeyXmlV2", "keyx"), ("FileKeyBinary", "key"), ("FileKeyHex", "key"), ("FileKeyHashed", "key")]
        {
            let base = format!("{name}.kdbx");
            assert!(open(&base, None, Some(&format!("{name}.{key}"))).is_ok(), "{name}");
            assert_eq!(open(&base, None, Some("FileKeyHashed2.key")).unwrap_err(), Error::WrongKey, "{name}");
        }
        for key in ["FileKeyXmlBrokenBase64.key", "FileKeyXmlV2HashFail.keyx", "FileKeyXmlV2BrokenHex.keyx"] {
            assert_eq!(open("FileKeyXml.kdbx", None, Some(key)).unwrap_err(), Error::KeyFile, "{key}");
        }
        assert!(open("KeyFileProtected.kdbx", Some("a"), Some("KeyFileProtected.key")).is_ok());
        assert!(open("KeyFileProtectedNoPassword.kdbx", None, Some("KeyFileProtectedNoPassword.key")).is_ok());
        assert!(open("RecycleBinWithData.kdbx", Some("123"), None).unwrap().keepass.unwrap().recycled > 0);
        assert!(open("NewDatabase.kdbx", Some("a"), None).is_ok());
        assert_eq!(open("NewDatabase.kdbx", Some("b"), None).unwrap_err(), Error::WrongKey);
        assert_eq!(open("Format200.kdbx", Some("a"), None).unwrap_err(), VERSION);
        assert_eq!(open("basic.kdb", Some("masterpw"), None).unwrap_err(), VERSION);
    }
}
