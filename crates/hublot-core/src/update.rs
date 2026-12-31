//! Mise à jour de Hublot : lecture de la dernière version publiée sur GitHub,
//! contrôle du fichier téléchargé, puis remplacement de l'exe.
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Dépôt officiel et fichier publié : fixes, jamais tirés d'une réponse reçue.
pub const REPO: &str = "Pol6296/hublot";
pub const FILE: &str = "hublot.exe";
/// Un exe plus gros n'est pas Hublot.
pub const MAX_SIZE: u64 = 300 << 20;

/// Version plus récente que celle en cours, avec de quoi contrôler son fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Numéro sans le « v ».
    pub version: String,
    /// Notes de version, sans la mise en forme Markdown.
    pub notes: String,
    pub size: u64,
    /// SHA-256 calculé par GitHub, en hexadécimal minuscule.
    pub sha256: String,
}

impl Release {
    pub fn url(&self) -> String {
        format!("https://github.com/{REPO}/releases/download/v{}/{FILE}", self.version)
    }
}

/// `v1.2.3` ou `1.2.3`, rien d'autre : une préversion (`1.2.3-beta`) n'est pas lue.
fn parts(v: &str) -> Option<[u32; 3]> {
    let digits = |n: &str| n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse().ok()).flatten();
    let mut it = v.strip_prefix('v').unwrap_or(v).split('.').map(digits);
    let out = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(out)
}

/// Lit la réponse de GitHub ; `None` : rien de stable et de plus récent que `current`.
pub fn check(json: &str, current: &str) -> Result<Option<Release>> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        #[serde(default)]
        prerelease: bool,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        body: Option<String>,
        #[serde(default)]
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        #[serde(default)]
        digest: Option<String>,
    }
    let l: Latest = serde_json::from_str(json).context(tr!("réponse de GitHub illisible"))?;
    if l.prerelease || l.draft {
        return Ok(None);
    }
    let new = parts(&l.tag_name).context(tr!("numéro de version illisible"))?;
    if new <= parts(current).context(tr!("numéro de la version en cours illisible"))? {
        return Ok(None);
    }
    let version = new.map(|n| n.to_string()).join(".");
    let file = l.assets.into_iter().find(|a| a.name == FILE);
    let file = file.with_context(|| tr!("la version {version} est publiée sans {FILE}", version = version, FILE = FILE))?;
    ensure!((1..=MAX_SIZE).contains(&file.size), tr!("la taille annoncée pour la version {version} est anormale", version = version));
    let sha256 = file.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(str::to_lowercase);
    let sha256 = sha256.filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    let sha256 = sha256.with_context(|| tr!("la version {version} n'a pas d'empreinte : impossible de la contrôler", version = version))?;
    Ok(Some(Release { version, notes: plain(&l.body.unwrap_or_default()), size: file.size, sha256 }))
}

/// Markdown simple → texte lisible.
fn plain(md: &str) -> String {
    let line = |l: &str| {
        let l = l.trim_end().replace("**", "").replace('`', "");
        match l.strip_prefix("- ") {
            Some(rest) => format!("• {rest}"),
            None => l.trim_start_matches('#').trim_start().to_string(),
        }
    };
    md.lines().map(line).collect::<Vec<_>>().join("\n").trim().to_string()
}

fn beside(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    exe.with_file_name(name)
}

/// Téléchargement en cours, à côté de l'exe : le remplacement est un simple renommage.
pub fn new_path(exe: &Path) -> PathBuf {
    beside(exe, ".nouveau")
}

/// Exe remplacé : Windows refuse de l'effacer tant qu'il tourne.
pub fn old_path(exe: &Path) -> PathBuf {
    beside(exe, ".ancien")
}

/// Taille et empreinte du fichier sur le disque.
pub fn verify(path: &Path, r: &Release) -> Result<()> {
    let mut f = File::open(path).context(tr!("relecture du fichier téléchargé"))?;
    let size = f.metadata()?.len();
    ensure!(size == r.size, tr!("le fichier téléchargé est incomplet ({size} octets sur {})", r.size, size = size));
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).context(tr!("relecture du fichier téléchargé"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    ensure!(got == r.sha256, tr!("le fichier téléchargé ne correspond pas à l'empreinte publiée par GitHub"));
    Ok(())
}

/// Contrôle le fichier téléchargé puis le met à la place de l'exe, qui peut tourner.
/// En cas d'échec, l'exe en place reste celui d'avant.
pub fn install(exe: &Path, r: &Release) -> Result<()> {
    let (new, old) = (new_path(exe), old_path(exe));
    if let Err(e) = verify(&new, r) {
        let _ = fs::remove_file(&new);
        return Err(e);
    }
    if old.exists() {
        fs::remove_file(&old).context(tr!("une version précédente tourne encore : ferme les autres fenêtres de Hublot"))?;
    }
    fs::rename(exe, &old).context(tr!("Hublot n'a pas le droit de remplacer son fichier"))?;
    if let Err(e) = fs::rename(&new, exe) {
        if let Err(back) = fs::rename(&old, exe) {
            bail!(tr!("remplacement impossible ({e}). Renomme {} en {FILE} ({back})", old.display(), e = e, FILE = FILE, back = back));
        }
        return Err(e).context(tr!("remplacement impossible, la version en place est gardée"));
    }
    Ok(())
}

/// Restes d'une mise à jour. Renvoie `false` si l'ancien exe tourne encore.
pub fn clean(exe: &Path) -> bool {
    let _ = fs::remove_file(new_path(exe));
    let old = old_path(exe);
    !old.exists() || fs::remove_file(old).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA_ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn json(tag: &str, extra: &str, digest: &str) -> String {
        format!(
            r###"{{"tag_name":"{tag}","body":"## Titre\r\n- **Un** `deux`\r\n","id":1{extra},"assets":[
                {{"name":"notes.txt","size":4}},{{"name":"hublot.exe","size":3,"digest":{digest}}}]}}"###
        )
    }

    fn good(tag: &str) -> String {
        json(tag, "", &format!("\"sha256:{SHA_ABC}\""))
    }

    fn release() -> Release {
        Release { version: "0.17.0".into(), notes: "Titre\n• Un deux".into(), size: 3, sha256: SHA_ABC.into() }
    }

    #[test]
    fn propose_seulement_une_version_plus_recente() {
        assert_eq!(check(&good("v0.17.0"), "0.16.0").unwrap(), Some(release()));
        assert_eq!(release().url(), "https://github.com/Pol6296/hublot/releases/download/v0.17.0/hublot.exe");
        assert!(check(&good("v0.10.0"), "0.9.9").unwrap().is_some(), "les nombres, pas les lettres");
        assert_eq!(check(&good("v0.16.0"), "0.16.0").unwrap(), None);
        assert_eq!(check(&good("v0.15.9"), "0.16.0").unwrap(), None);
    }

    #[test]
    fn ignore_les_preversions() {
        for flag in [",\"prerelease\":true", ",\"draft\":true"] {
            assert_eq!(check(&json("v0.17.0-beta", flag, "null"), "0.16.0").unwrap(), None);
        }
        for tag in ["v0.17.0-beta", "v0.17", "v0.17.0.1", "demain", "v0.+17.0", "v0.17.0/../x"] {
            assert!(check(&good(tag), "0.16.0").is_err(), "{tag}");
        }
    }

    #[test]
    fn refuse_une_version_sans_fichier_controlable() {
        for digest in ["null", "\"\"", "\"md5:abc\"", "\"sha256:abc\""] {
            assert!(check(&json("v0.17.0", "", digest), "0.16.0").unwrap_err().to_string().contains("empreinte"), "{digest}");
        }
        let e = check(r#"{"tag_name":"v0.17.0","assets":[]}"#, "0.16.0").unwrap_err();
        assert!(e.to_string().contains("sans hublot.exe"));
        let e = check(&good("v0.17.0").replace("\"size\":3", "\"size\":999999999999"), "0.16.0").unwrap_err();
        assert!(e.to_string().contains("taille") && e.to_string().contains("0.17.0"), "{e}");
        assert!(check("<html>", "0.16.0").is_err() && check(r#"{"message":"Not Found"}"#, "0.16.0").is_err());
    }

    fn dir(new: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("hublot.exe");
        fs::write(&exe, "ancien").unwrap();
        fs::write(new_path(&exe), new).unwrap();
        (d, exe)
    }

    #[test]
    fn installe_puis_nettoie() {
        let (_d, exe) = dir(b"abc");
        fs::write(old_path(&exe), "encore plus ancien").unwrap();
        install(&exe, &release()).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"abc");
        assert_eq!(fs::read(old_path(&exe)).unwrap(), b"ancien");
        assert!(!new_path(&exe).exists());
        assert!(clean(&exe) && !old_path(&exe).exists() && exe.exists());
    }

    #[test]
    fn un_fichier_modifie_ou_tronque_n_est_jamais_installe() {
        for (new, why) in [(&b"abd"[..], "empreinte"), (b"ab", "incomplet"), (b"abcd", "incomplet"), (b"", "incomplet")] {
            let (_d, exe) = dir(new);
            assert!(install(&exe, &release()).unwrap_err().to_string().contains(why));
            assert_eq!(fs::read(&exe).unwrap(), b"ancien");
            assert!(!new_path(&exe).exists() && !old_path(&exe).exists());
        }
    }

    #[test]
    fn sans_telechargement_rien_ne_bouge() {
        let (_d, exe) = dir(b"abc");
        fs::remove_file(new_path(&exe)).unwrap();
        assert!(install(&exe, &release()).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"ancien");
    }

    #[test]
    #[cfg(windows)]
    fn un_exe_verrouille_reste_en_place() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_d, exe) = dir(b"abc");
        // Ouvert sans partage : Windows refuse de le renommer.
        let lock = fs::OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        assert!(install(&exe, &release()).is_err());
        drop(lock);
        assert_eq!(fs::read(&exe).unwrap(), b"ancien");
        // Le nouveau fichier est tenu ouvert : l'ancien reprend sa place.
        let lock = fs::OpenOptions::new().read(true).share_mode(1).open(new_path(&exe)).unwrap();
        let e = format!("{:#}", install(&exe, &release()).unwrap_err());
        assert!(e.contains("est gardée"), "{e}");
        drop(lock);
        assert_eq!(fs::read(&exe).unwrap(), b"ancien");
        assert!(!old_path(&exe).exists());
    }
}
