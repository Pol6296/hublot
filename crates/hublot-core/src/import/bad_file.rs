//! Pourquoi un fichier `.rdm` ou `.xml` ne peut pas être importé.
//!
//! Devolutions dit qu'une clé maîtresse chiffre « l'intégralité du contenu » d'un export, sans en
//! décrire le format. Est donc tenu pour chiffré ce qui a l'allure de données chiffrées (octets sans
//! ordre, base64 à la place des connexions) et ne porte la marque d'aucun autre format.

use std::fmt;

use roxmltree::{Document, Node};

use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadFile {
    /// Chiffré en entier, par une clé maîtresse de RDM le plus souvent.
    Encrypted,
    Empty,
    /// XML coupé ou abîmé.
    Damaged,
    /// Vient d'un autre logiciel.
    Foreign,
    /// Export RDM sans aucune connexion.
    NoEntries,
}

impl fmt::Display for BadFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BadFile::Encrypted => tr!("ce fichier a l'air chiffré en entier : Hublot ne peut pas le lire"),
            BadFile::Empty => tr!("ce fichier est vide"),
            BadFile::Damaged => tr!("ce fichier est coupé ou abîmé"),
            BadFile::Foreign => tr!("ce fichier ne vient ni de Remote Desktop Manager ni de mRemoteNG"),
            BadFile::NoEntries => tr!("cet export de RDM ne contient aucune connexion"),
        })
    }
}

impl std::error::Error for BadFile {}

/// Contenu qui n'est pas du texte.
pub(super) fn binary(bytes: &[u8]) -> BadFile {
    // Zip et Office, PDF, PNG, JPEG, programme, SQLite, gzip, 7-Zip.
    const KNOWN: [&[u8]; 8] = [b"PK", b"%PDF", b"\x89PNG", b"\xFF\xD8\xFF", b"MZ", b"SQLite format 3", b"\x1F\x8B", b"7z\xBC\xAF"];
    if !KNOWN.iter().any(|k| bytes.starts_with(k)) && looks_random(bytes) {
        BadFile::Encrypted
    } else {
        BadFile::Foreign
    }
}

/// Texte qui ne peut pas être du XML ; `None` : il commence comme du XML.
pub(super) fn text(t: &str) -> Option<BadFile> {
    let t = t.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\0' | '\u{feff}'));
    match t.chars().next() {
        None => Some(BadFile::Empty),
        Some('<') => None,
        Some(_) if looks_base64(t) => Some(BadFile::Encrypted),
        Some(_) => Some(binary(t.as_bytes())),
    }
}

/// XML lisible, mais sans connexion de RDM.
pub(super) fn xml(doc: &Document) -> BadFile {
    let named = |n: Node, names: &[&str]| names.iter().any(|w| n.tag_name().name().eq_ignore_ascii_case(w));
    let root = doc.root_element();
    let rdm = named(root, &["RDMExport", "ArrayOfConnection", "Connections"]);
    let sealed = |n: Node| named(n, &["EncryptedData", "CipherData"]) || n.text().is_some_and(|t| looks_base64(t.trim()));
    if named(root, &["EncryptedData"]) || rdm && root.descendants().filter(Node::is_element).any(sealed) {
        BadFile::Encrypted
    } else if rdm {
        BadFile::NoEntries
    } else {
        BadFile::Foreign
    }
}

/// Octets répartis presque au hasard : contenu chiffré (ou compressé), jamais du texte.
fn looks_random(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(1 << 16)];
    if sample.len() < 64 {
        return false;
    }
    let mut counts = [0u32; 256];
    sample.iter().for_each(|b| counts[*b as usize] += 1);
    let n = sample.len() as f64;
    let entropy: f64 = counts.iter().filter(|c| **c > 0).map(|c| f64::from(*c) / n).map(|p| -p * p.log2()).sum();
    entropy >= 0.85 * n.log2().min(8.0)
}

/// Long bloc de base64 : une seule ligne, ou des lignes toutes de même longueur sauf la dernière.
fn looks_base64(t: &str) -> bool {
    let lines: Vec<&str> = t.lines().collect();
    let Some((last, full)) = lines.split_last() else { return false };
    let alphabet = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=');
    t.len() >= 64
        && lines.iter().all(|l| l.bytes().all(alphabet))
        && full.windows(2).all(|w| w[0].len() == w[1].len())
        && full.first().is_none_or(|l| l.len() >= last.len())
        && [u8::is_ascii_uppercase, u8::is_ascii_lowercase, u8::is_ascii_digit].iter().all(|kind| t.bytes().any(|b| kind(&b)))
}
