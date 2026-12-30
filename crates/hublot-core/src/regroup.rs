//! Comptes répétés chez un même client, à remplacer par un compte partagé.
//! Seules les fiches qui ont le même mot de passe sont regroupées.
use std::collections::BTreeMap;

use anyhow::Result;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::model::{CredentialMode, Entry};
use crate::shared::Credential;
use crate::{Database, Vault};

/// Fiches d'un client qui ont le même utilisateur et le même mot de passe.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    /// Dossier de premier niveau ; vide = racine.
    pub client: String,
    pub username: String,
    pub domain: String,
    /// Nom proposé pour le compte partagé.
    pub name: String,
    /// Compte partagé identique, déjà créé.
    pub existing: Option<Uuid>,
    pub entries: Vec<Uuid>,
}

impl Proposal {
    pub fn full_username(&self) -> String {
        Credential { username: self.username.clone(), domain: self.domain.clone(), ..Credential::new() }.full_username()
    }
}

/// La fiche a son propre compte, enregistré dans le coffre.
fn eligible(e: &Entry) -> bool {
    e.credentials == CredentialMode::Stored && e.credential.is_none() && e.bitwarden_item.is_none() && e.rdp_file.is_none()
}

/// Regroupements possibles, les plus grands d'abord.
pub fn propose(db: &Database, vault: &Vault) -> Vec<Proposal> {
    let mut groups: BTreeMap<(String, String, &str), Proposal> = BTreeMap::new();
    for e in db.entries.iter().filter(|e| eligible(e)) {
        let Some(password) = vault.get(e.id).filter(|p| !p.is_empty()) else { continue };
        // Domaine repris du dossier compris : le compte partagé doit le porter.
        let given = db.effective(e, true).entry;
        if given.username.trim().is_empty() {
            continue;
        }
        let client = e.folder.split('/').next().unwrap_or_default().to_string();
        let key = (client.clone(), given.full_username().to_lowercase(), password);
        let group = groups.entry(key).or_insert_with(|| Proposal {
            client,
            username: given.username.trim().to_string(),
            domain: given.domain.trim().to_string(),
            name: String::new(),
            existing: None,
            entries: Vec::new(),
        });
        group.entries.push(e.id);
    }
    let mut out: Vec<Proposal> = Vec::new();
    let mut names: Vec<String> = db.credentials.iter().map(|c| c.name.to_lowercase()).collect();
    for ((_, user, password), mut p) in groups.into_iter().filter(|(_, p)| p.entries.len() > 1) {
        let same = |c: &&Credential| c.full_username().to_lowercase() == user && vault.get(c.id) == Some(password);
        if let Some(c) = db.credentials.iter().find(same) {
            (p.existing, p.name) = (Some(c.id), c.name.clone());
        } else {
            let base = format!("{} {}", p.username, p.client).trim().to_string();
            p.name = base.clone();
            let mut n = 2;
            while names.contains(&p.name.to_lowercase()) {
                p.name = format!("{base} ({n})");
                n += 1;
            }
            names.push(p.name.to_lowercase());
        }
        out.push(p);
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.entries.len()));
    out
}

/// Fiches avec un utilisateur mais sans mot de passe enregistré : on ne peut pas les comparer.
pub fn without_password(db: &Database, vault: &Vault) -> usize {
    let missing = |e: &&Entry| eligible(e) && !e.username.trim().is_empty() && vault.get(e.id).is_none_or(str::is_empty);
    db.entries.iter().filter(missing).count()
}

/// Crée le compte partagé et y relie les fiches. Chacune garde son utilisateur et
/// son mot de passe d'origine : supprimer le compte les lui rend.
pub fn apply(db: &mut Database, vault: &mut Vault, p: &Proposal) -> Result<usize> {
    let known = p.existing.filter(|id| db.credential(*id).is_some());
    let account = match known {
        Some(id) => id,
        None => {
            let first = p.entries.iter().find_map(|id| vault.get(*id));
            let password = Zeroizing::new(first.ok_or_else(|| anyhow::anyhow!(tr!("mot de passe introuvable")))?.to_string());
            // « Inchangé depuis » : la date la plus ancienne connue.
            let since = p.entries.iter().filter_map(|id| db.get(*id)?.password_since).min();
            let c = Credential {
                name: p.name.trim().to_string(),
                username: p.username.clone(),
                domain: p.domain.clone(),
                password_since: since,
                ..Credential::new()
            };
            let id = c.id;
            vault.set(id, &password)?;
            db.upsert_credential(c);
            id
        }
    };
    let mut linked = 0;
    for id in &p.entries {
        if let Some(e) = db.get_mut(*id).filter(|e| eligible(e)) {
            e.credential = Some(account);
            linked += 1;
        }
    }
    Ok(linked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;
    use crate::store::FolderMeta;
    use crate::vault::KdfParams;
    use crate::FolderDefaults;

    fn lab() -> (tempfile::TempDir, Database, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::create_with(&dir.path().join("v.bin"), "maître-fictif", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
        (dir, Database::default(), v)
    }

    fn add(db: &mut Database, v: &mut Vault, folder: &str, user: &str, pw: &str) -> Uuid {
        let e = Entry { folder: folder.into(), username: user.into(), ..Entry::new("srv", Protocol::Rdp) };
        let id = e.id;
        if !pw.is_empty() {
            v.set(id, pw).unwrap();
        }
        db.upsert(e);
        id
    }

    #[test]
    fn same_client_user_and_password_only() {
        let (_d, mut db, mut v) = lab();
        let a = add(&mut db, &mut v, "Acme/Paris", "adm", "un");
        let b = add(&mut db, &mut v, "Acme/Lyon", "ADM", "un");
        add(&mut db, &mut v, "Acme", "adm", "deux"); // autre mot de passe
        add(&mut db, &mut v, "Acme", "adm", ""); // mot de passe inconnu
        add(&mut db, &mut v, "Autre", "adm", "un"); // autre client
        let bw = add(&mut db, &mut v, "Acme", "adm", "un");
        db.get_mut(bw).unwrap().bitwarden_item = Some("x".into());
        let ask = add(&mut db, &mut v, "Acme", "adm", "un");
        db.get_mut(ask).unwrap().credentials = CredentialMode::AskEachTime;

        let list = propose(&db, &v);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].entries.as_slice(), list[0].name.as_str()), ([a, b].as_slice(), "adm Acme"));
        assert_eq!(without_password(&db, &v), 1);
    }

    #[test]
    fn applied_then_undone() {
        let (_d, mut db, mut v) = lab();
        let defaults = FolderDefaults { domain: "ACME".into(), ..Default::default() };
        db.set_folder_meta("Acme", FolderMeta { defaults, ..Default::default() });
        let a = add(&mut db, &mut v, "Acme", "adm", "un");
        let b = add(&mut db, &mut v, "Acme", "adm", "un");
        db.get_mut(b).unwrap().password_since = Some(5);
        let before = db.clone();
        let p = propose(&db, &v).remove(0);
        assert_eq!(p.full_username(), "ACME\\adm", "le domaine du dossier suit");
        assert_eq!(apply(&mut db, &mut v, &p).unwrap(), 2);
        let account = db.credentials[0].id;
        for id in [a, b] {
            let x = db.effective(db.get(id).unwrap(), true);
            assert_eq!((x.secret_id(), x.entry.full_username().as_str()), (account, "ACME\\adm"));
        }
        assert_eq!((v.get(account), db.credentials[0].password_since), (Some("un"), Some(5)));
        assert!(propose(&db, &v).is_empty(), "déjà regroupées");

        // Le même compte resservira aux prochaines fiches identiques.
        let c = add(&mut db, &mut v, "Acme", "adm", "un");
        let d = add(&mut db, &mut v, "Acme", "adm", "un");
        let again = propose(&db, &v).remove(0);
        assert_eq!(again.existing, Some(account));
        apply(&mut db, &mut v, &again).unwrap();
        assert_eq!(db.credentials.len(), 1);

        db.remove(c);
        db.remove(d);
        db.remove_credential(account);
        assert_eq!(db, before, "supprimer le compte rend tout");
        assert_eq!(v.get(a), Some("un"));
    }
}
