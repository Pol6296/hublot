//! Icônes importées (PNG, SVG, ICO), copiées dans `icons/` à côté de l'exe.
//!
//! Le fichier prend le nom de son empreinte SHA-256 tronquée : la même image
//! importée deux fois n'est stockée qu'une fois, et le carnet reste portable.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};

/// Taille maximale d'une image importée.
pub const MAX_ICON_BYTES: u64 = 2 * 1024 * 1024;

/// Formats acceptés.
pub const EXTENSIONS: [&str; 3] = ["png", "svg", "ico"];

/// `icons/` à côté de `hublot.exe`.
pub fn icons_dir() -> Result<PathBuf> {
    Ok(crate::store::portable_dir()?.join("icons"))
}

/// Nom de stockage : 16 caractères hexadécimaux de SHA-256 + extension.
pub fn icon_name(bytes: &[u8], ext: &str) -> String {
    let hash = Sha256::digest(bytes);
    let hex: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{hex}.{}", ext.to_ascii_lowercase())
}

/// Copie `src` dans `dir` et renvoie le nom à enregistrer dans la fiche.
pub fn import_icon(src: &Path, dir: &Path) -> Result<String> {
    let ext = src.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if !EXTENSIONS.contains(&ext.as_str()) {
        bail!("format non pris en charge (PNG, SVG ou ICO)");
    }
    let size = fs::metadata(src).with_context(|| format!("lecture de {}", src.display()))?.len();
    if size > MAX_ICON_BYTES {
        bail!("image trop lourde ({} Ko, 2 Mo au plus)", size / 1024);
    }
    let bytes = fs::read(src).with_context(|| format!("lecture de {}", src.display()))?;
    let name = icon_name(&bytes, &ext);
    fs::create_dir_all(dir)?;
    let dest = dir.join(&name);
    if !dest.exists() {
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, &bytes)?;
        fs::rename(&tmp, &dest).with_context(|| format!("écriture de {}", dest.display()))?;
    }
    Ok(name)
}

/// Un nom de stockage valide (empêche de sortir de `icons/`).
pub fn is_valid_name(name: &str) -> bool {
    let Some((stem, ext)) = name.split_once('.') else { return false };
    stem.len() == 16 && stem.chars().all(|c| c.is_ascii_hexdigit()) && EXTENSIONS.contains(&ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_hash_based_and_stable() {
        let a = icon_name(b"abc", "PNG");
        assert_eq!(a, "ba7816bf8f01cfea.png");
        assert_eq!(icon_name(b"abc", "png"), a);
        assert!(is_valid_name(&a));
        assert!(!is_valid_name("../data.json"));
        assert!(!is_valid_name("ba7816bf8f01cfea.exe"));
    }

    #[test]
    fn import_copies_once_and_checks_format_and_size() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("logo.svg");
        fs::write(&src, "<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
        let out = dir.path().join("icons");
        let n1 = import_icon(&src, &out).unwrap();
        let n2 = import_icon(&src, &out).unwrap();
        assert_eq!(n1, n2);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 1);

        let bad = dir.path().join("x.exe");
        fs::write(&bad, "x").unwrap();
        assert!(import_icon(&bad, &out).is_err());

        let big = dir.path().join("big.png");
        fs::write(&big, vec![0u8; (MAX_ICON_BYTES + 1) as usize]).unwrap();
        assert!(import_icon(&big, &out).unwrap_err().to_string().contains("trop lourde"));
    }
}
