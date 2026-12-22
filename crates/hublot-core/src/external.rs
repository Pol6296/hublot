//! Validation des valeurs de fiche passées à un programme de Windows.

use crate::model::Entry;

/// Vrai si l'hôte et l'utilisateur de la fiche peuvent être passés en
/// arguments à un programme externe sans risque d'injection : lettres,
/// chiffres et `. : _ - [ ] %` seulement, et jamais de `-` en tête. Le
/// domaine suit la même règle (il finit dans le `.rdp` et la commande PowerShell).
pub fn safe_target(e: &Entry) -> bool {
    let ok = |s: &str| !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || ".:_-[]%".contains(c));
    ok(&e.host) && ok(&e.username) && ok(&e.domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    fn ssh_entry() -> Entry {
        let mut e = Entry::new("web", Protocol::Ssh);
        e.host = "web01.lan".into();
        e.username = "root".into();
        e.port = 2222;
        e
    }

    #[test]
    fn unsafe_targets_are_rejected() {
        let mut e = ssh_entry();
        assert!(safe_target(&e));
        e.host = "fd00::10".into();
        assert!(safe_target(&e));
        e.host = "a; calc".into();
        assert!(!safe_target(&e));
        e.host = "-oProxyCommand=calc".into();
        assert!(!safe_target(&e));
        e.host = "web01.lan".into();
        e.username = "root&calc".into();
        assert!(!safe_target(&e));
        e.username = "admin".into();
        e.domain = "x'; calc; '".into();
        assert!(!safe_target(&e));
        e.domain = "CORP.LAN".into();
        assert!(safe_target(&e));
    }
}
