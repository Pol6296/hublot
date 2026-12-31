//! Bilan des mots de passe du coffre : le score de chacun, pour lui-même, et
//! son ancienneté. Hors ligne ; le résultat ne contient aucun mot de passe.

use uuid::Uuid;
use zeroize::Zeroizing;

use crate::pwcheck::{self, Level};
use crate::{Database, Vault};

/// Au-delà, un mot de passe est signalé comme ancien.
pub const OLD_DAYS: u64 = 365;

/// Un mot de passe à examiner, celui d'une fiche ou d'un compte partagé.
pub struct Item {
    pub id: Uuid,
    pub name: String,
    pub folder: String,
    pub shared: bool,
    since: Option<u64>,
    password: Zeroizing<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: Uuid,
    pub name: String,
    pub folder: String,
    /// Compte partagé, et non une fiche.
    pub shared: bool,
    pub level: Level,
    /// De 0 à 4.
    pub score: u8,
    /// Temps estimé pour le deviner.
    pub crack_time: String,
    /// Inchangé depuis au moins ce nombre de jours.
    pub days: Option<u64>,
}

impl Row {
    pub fn weak(&self) -> bool {
        self.level == Level::Faible
    }

    pub fn old(&self) -> bool {
        self.days.is_some_and(|d| d >= OLD_DAYS)
    }

    pub fn issues(&self) -> usize {
        usize::from(self.weak()) + usize::from(self.old())
    }
}

/// Copie en mémoire ce qu'il faut examiner, pour le faire hors du fil de l'interface.
pub fn collect(db: &Database, vault: &Vault) -> Vec<Item> {
    let secret = |id| vault.get(id).filter(|p| !p.is_empty()).map(|p| Zeroizing::new(p.to_string()));
    let entries = db.entries.iter().filter_map(|e| {
        // Le mot de passe d'une fiche liée à un compte n'est plus utilisé.
        let password = secret(e.id).filter(|_| db.effective(e, true).account.is_none())?;
        let (name, folder) = (e.name.clone(), e.folder.clone());
        Some(Item { id: e.id, name, folder, shared: false, since: e.password_since, password })
    });
    let accounts = db.credentials.iter().filter_map(|c| {
        let (name, folder) = (c.name.clone(), String::new());
        Some(Item { id: c.id, name, folder, shared: true, since: c.password_since, password: secret(c.id)? })
    });
    accounts.chain(entries).collect()
}

/// Fiches qui ouvrent avec un mot de passe, mais n'en ont pas dans le coffre : elles n'ont pas de score.
pub fn missing(db: &Database, vault: &Vault) -> usize {
    use crate::{CredentialMode, Protocol};
    let wants = |e: &&crate::Entry| {
        e.credentials == CredentialMode::Stored && e.bitwarden_item.is_none() && !matches!(e.protocol, Protocol::OpenVpn | Protocol::Serial)
    };
    let without = |e: &&crate::Entry| {
        let secret = db.effective(e, vault.get(e.id).is_some()).secret_id();
        vault.get(secret).is_none_or(str::is_empty)
    };
    db.entries.iter().filter(wants).filter(without).count()
}

/// Examine les mots de passe ; les plus préoccupants d'abord.
pub fn analyze(items: &[Item], now: u64) -> Vec<Row> {
    let mut rows: Vec<Row> = items
        .iter()
        .filter_map(|it| {
            let a = pwcheck::analyze(&it.password, &[])?;
            Some(Row {
                id: it.id,
                name: it.name.clone(),
                folder: it.folder.clone(),
                shared: it.shared,
                level: a.level,
                score: a.score,
                crack_time: a.crack_time,
                days: it.since.map(|s| now.saturating_sub(s) / 86_400),
            })
        })
        .collect();
    rows.sort_by_cached_key(|r| (std::cmp::Reverse((r.issues(), r.weak())), r.score, r.name.to_lowercase()));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Protocol};
    use crate::shared::Credential;
    use crate::vault::KdfParams;

    #[test]
    fn chaque_mot_de_passe_est_note_pour_lui_meme() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault =
            Vault::create_with(&dir.path().join("v.bin"), "maître-fictif", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
        let mut db = Database::default();
        let strong = "trombone-Violet7-lagune-carton";
        let now = 1_000 * 86_400;
        for (name, pw, since) in
            [("faible", "azerty", 990), ("a", strong, 990), ("sain", "Quille!Boussole42-ancre-mat", 990), ("sans", "", 1)]
        {
            let e = Entry { password_since: Some(since * 86_400), ..Entry::new(name, Protocol::Rdp) };
            if !pw.is_empty() {
                vault.set(e.id, pw).unwrap();
            }
            db.upsert(e);
        }
        let c = Credential { name: "compte".into(), password_since: Some(100 * 86_400), ..Credential::new() };
        vault.set(c.id, strong).unwrap();
        // Fiche liée au compte : son ancien mot de passe ne compte plus.
        let linked = Entry { credential: Some(c.id), ..Entry::new("liée", Protocol::Rdp) };
        vault.set(linked.id, "azerty").unwrap();
        db.upsert(linked);
        db.upsert_credential(c);

        let rows = analyze(&collect(&db, &vault), now);
        let get = |n: &str| rows.iter().find(|r| r.name == n).unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!((rows[0].name.as_str(), rows[1].name.as_str()), ("faible", "compte"));
        assert!(get("compte").shared && get("compte").old() && !get("compte").weak());
        // Le même mot de passe ailleurs : même score, et rien à signaler.
        let (a, c) = (get("a"), get("compte"));
        assert_eq!((a.score, a.level, &a.crack_time), (c.score, c.level, &c.crack_time));
        assert_eq!(a.issues(), 0);
        assert!(get("faible").weak() && !get("faible").old());
        assert_eq!(missing(&db, &vault), 1, "la fiche « sans » ; la fiche liée a celui de son compte");
        assert_eq!((get("sain").issues(), get("sain").days), (0, Some(10)));
        assert!(!format!("{rows:?}").contains(strong));
    }
}
