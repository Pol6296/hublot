//! Identifiants `TERMSRV/<hôte>` du Gestionnaire d'identification Windows,
//! lus par mstsc. Le mot de passe passe par l'API (`CredWriteW`) : il
//! n'apparaît ni dans une ligne de commande ni dans un fichier.
//!
//! L'identifiant est créé pour la seule session Windows en cours
//! (`CRED_PERSIST_SESSION`) et retiré après le lancement : s'il en existait
//! déjà un, il est remis tel quel.

use anyhow::Result;
use zeroize::Zeroizing;

/// Identifiant présent avant que Hublot n'écrive le sien.
pub struct Previous {
    target: String,
    saved: Option<sys::Saved>,
}

/// `TERMSRV/<hôte>`, la cible que mstsc consulte.
pub fn target(host: &str) -> String {
    format!("TERMSRV/{}", host.trim())
}

/// Écrit l'identifiant pour mstsc et renvoie de quoi rétablir l'état précédent.
pub fn write(host: &str, user: &str, password: &str) -> Result<Previous> {
    let target = target(host);
    let saved = sys::read(&target);
    sys::write(&target, user, password)?;
    Ok(Previous { target, saved })
}

/// Retire l'identifiant écrit par Hublot, ou remet celui qui existait avant.
pub fn restore(prev: Previous) {
    match prev.saved {
        Some(saved) => sys::rewrite(&prev.target, &saved),
        None => sys::delete(&prev.target),
    }
}

/// Retire tout identifiant `TERMSRV/<hôte>` (fiche « demander à chaque fois »).
pub fn delete(host: &str) {
    sys::delete(&target(host));
}

#[cfg(windows)]
#[allow(non_snake_case, clippy::upper_case_acronyms)]
mod sys {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_SESSION: u32 = 1;

    #[repr(C)]
    struct FILETIME {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct CREDENTIALW {
        flags: u32,
        kind: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FILETIME,
        blob_size: u32,
        blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut c_void,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn CredWriteW(credential: *const CREDENTIALW, flags: u32) -> i32;
        fn CredReadW(target: *const u16, kind: u32, flags: u32, credential: *mut *mut CREDENTIALW) -> i32;
        fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    /// Copie d'un identifiant existant, effacée de la mémoire à la fin.
    pub struct Saved {
        pub(super) user: Vec<u16>,
        pub(super) blob: Zeroizing<Vec<u8>>,
        persist: u32,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn put(target: &str, user: &mut [u16], blob: &mut [u8], persist: u32) -> Result<()> {
        let mut target = wide(target);
        let cred = CREDENTIALW {
            flags: 0,
            kind: CRED_TYPE_GENERIC,
            target_name: target.as_mut_ptr(),
            comment: null_mut(),
            last_written: FILETIME { low: 0, high: 0 },
            blob_size: blob.len() as u32,
            blob: blob.as_mut_ptr(),
            persist,
            attribute_count: 0,
            attributes: null_mut(),
            target_alias: null_mut(),
            user_name: user.as_mut_ptr(),
        };
        // SAFETY : toutes les chaînes vivent jusqu'au retour de l'appel.
        if unsafe { CredWriteW(&cred, 0) } == 0 {
            anyhow::bail!(tr!("le Gestionnaire d'identification a refusé l'identifiant ({})", std::io::Error::last_os_error()));
        }
        Ok(())
    }

    pub fn write(target: &str, user: &str, password: &str) -> Result<()> {
        let mut user = wide(user);
        let mut blob: Zeroizing<Vec<u8>> = Zeroizing::new(password.encode_utf16().flat_map(u16::to_le_bytes).collect());
        put(target, &mut user, &mut blob, CRED_PERSIST_SESSION)
    }

    pub fn read(target: &str) -> Option<Saved> {
        let t = wide(target);
        let mut p: *mut CREDENTIALW = null_mut();
        // SAFETY : `p` est libéré par CredFree après copie.
        if unsafe { CredReadW(t.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) } == 0 || p.is_null() {
            return None;
        }
        let saved = unsafe {
            let c = &*p;
            let blob = if c.blob.is_null() { Vec::new() } else { std::slice::from_raw_parts(c.blob, c.blob_size as usize).to_vec() };
            let mut user = Vec::new();
            if !c.user_name.is_null() {
                let mut i = 0;
                while *c.user_name.add(i) != 0 {
                    user.push(*c.user_name.add(i));
                    i += 1;
                }
            }
            user.push(0);
            if !c.blob.is_null() {
                std::ptr::write_bytes(c.blob, 0, c.blob_size as usize);
            }
            Saved { user, blob: Zeroizing::new(blob), persist: c.persist }
        };
        unsafe { CredFree(p.cast()) };
        Some(saved)
    }

    pub fn rewrite(target: &str, saved: &Saved) {
        let mut user = saved.user.clone();
        let mut blob = saved.blob.clone();
        let _ = put(target, &mut user, &mut blob, saved.persist);
    }

    pub fn delete(target: &str) {
        let t = wide(target);
        // SAFETY : chaîne terminée par un zéro, valide pendant l'appel.
        unsafe { CredDeleteW(t.as_ptr(), CRED_TYPE_GENERIC, 0) };
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;

    pub struct Saved;

    pub fn write(_: &str, _: &str, _: &str) -> Result<()> {
        anyhow::bail!(tr!("Gestionnaire d'identification Windows indisponible"))
    }

    pub fn read(_: &str) -> Option<Saved> {
        None
    }

    pub fn rewrite(_: &str, _: &Saved) {}

    pub fn delete(_: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_name() {
        assert_eq!(target(" srv01.corp.lan "), "TERMSRV/srv01.corp.lan");
    }

    /// Écrit, relit et nettoie un identifiant fictif dans la session courante.
    #[cfg(windows)]
    #[test]
    fn write_then_restore_leaves_nothing() {
        let host = format!("hublot-test-{}.invalid", uuid::Uuid::new_v4());
        let prev = write(&host, "fictif", "pas-un-vrai-mot-de-passe").unwrap();
        assert!(prev.saved.is_none());
        let back = sys::read(&target(&host)).expect("identifiant écrit");
        assert_eq!(back.blob.len(), "pas-un-vrai-mot-de-passe".len() * 2);
        restore(prev);
        assert!(sys::read(&target(&host)).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn existing_credential_is_put_back() {
        let host = format!("hublot-test-{}.invalid", uuid::Uuid::new_v4());
        sys::write(&target(&host), "avant", "ancien").unwrap();
        let prev = write(&host, "pendant", "nouveau").unwrap();
        restore(prev);
        let back = sys::read(&target(&host)).unwrap();
        assert_eq!(String::from_utf16_lossy(&back.user[..back.user.len() - 1]), "avant");
        assert_eq!(back.blob.len(), "ancien".len() * 2);
        delete(&host);
        assert!(sys::read(&target(&host)).is_none());
    }
}
