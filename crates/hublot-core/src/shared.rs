//! Comptes partagés et réglages de dossier. Une fiche ne contient que ce qui
//! lui est propre : le reste est complété ici, au moment de l'ouvrir.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::model::{CredentialMode, Entry, Protocol, RdpOptions};
use crate::store::Database;

/// Compte utilisé par plusieurs fiches. Son mot de passe est dans le coffre, sous `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Credential {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub domain: String,
    /// Le mot de passe n'a pas changé depuis cette date (secondes Unix).
    #[serde(default)]
    pub password_since: Option<u64>,
}

impl Credential {
    pub fn new() -> Self {
        let password_since = Some(crate::store::now_secs());
        Self { id: Uuid::new_v4(), name: String::new(), username: String::new(), domain: String::new(), password_since }
    }

    pub fn full_username(&self) -> String {
        if self.domain.is_empty() {
            self.username.clone()
        } else {
            format!("{}\\{}", self.domain, self.username)
        }
    }
}

impl Default for Credential {
    fn default() -> Self {
        Self::new()
    }
}

/// Réglages d'un dossier, repris par ses fiches et ses sous-dossiers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FolderDefaults {
    /// Compte des fiches RDP, SSH et PowerShell sans utilisateur.
    #[serde(default)]
    pub credential: Option<Uuid>,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub rdp: Option<RdpOptions>,
    /// VPN à établir avant d'ouvrir une fiche ; le dossier le plus proche l'emporte.
    #[serde(default)]
    pub vpn: Option<crate::vpn::Vpn>,
    /// Pastille « répond / ne répond pas » sur les fiches du dossier et de ses sous-dossiers.
    #[serde(default)]
    pub live: bool,
}

/// Options RDP d'une fiche neuve : une option restée à cette valeur suit le dossier.
pub fn base_rdp() -> RdpOptions {
    RdpOptions { redirect_clipboard: true, ..Default::default() }
}

/// Fiche complétée, prête à ouvrir.
#[derive(Debug, Clone)]
pub struct Effective {
    pub entry: Entry,
    /// Compte partagé utilisé, s'il y en a un.
    pub account: Option<Uuid>,
    /// Dossier d'où vient ce compte (`None` : choisi dans la fiche).
    pub account_folder: Option<String>,
}

impl Effective {
    /// Identifiant du mot de passe dans le coffre.
    pub fn secret_id(&self) -> Uuid {
        self.account.unwrap_or(self.entry.id)
    }
}

/// Complète les options de `own` restées à leur valeur de départ.
fn fill_rdp(own: &RdpOptions, from: &RdpOptions) -> RdpOptions {
    let map = |r: &RdpOptions| match serde_json::to_value(r) {
        Ok(Value::Object(m)) => m,
        _ => Default::default(),
    };
    let (mut out, from, base) = (map(own), map(from), map(&base_rdp()));
    for (k, v) in &mut out {
        if Some(&*v) == base.get(k) {
            if let Some(f) = from.get(k) {
                *v = f.clone();
            }
        }
    }
    serde_json::from_value(Value::Object(out)).unwrap_or_else(|_| own.clone())
}

impl Database {
    /// Rebonds de `e`, du plus proche de la cible au premier serveur à joindre.
    /// Erreur si l'un manque, n'est pas une fiche SSH, ou si la chaîne boucle.
    pub fn jumps(&self, e: &Entry) -> anyhow::Result<Vec<&Entry>> {
        let mut chain: Vec<&Entry> = Vec::new();
        let mut next = e.jump();
        while let Some(id) = next {
            let Some(j) = self.get(id) else {
                anyhow::bail!(tr!("le serveur de rebond n'existe plus : choisis-en un autre dans la fiche"))
            };
            if j.protocol != Protocol::Ssh {
                anyhow::bail!(tr!("« {} » n'est plus une fiche SSH : rebond impossible", j.name));
            }
            if id == e.id || chain.iter().any(|x| x.id == id) {
                anyhow::bail!(tr!("les rebonds tournent en rond en passant par « {} »", j.name));
            }
            chain.push(j);
            next = j.jump();
        }
        Ok(chain)
    }

    pub fn credential(&self, id: Uuid) -> Option<&Credential> {
        self.credentials.iter().find(|c| c.id == id)
    }

    /// Ajoute ou remplace le compte portant le même identifiant.
    pub fn upsert_credential(&mut self, c: Credential) {
        match self.credentials.iter_mut().find(|x| x.id == c.id) {
            Some(slot) => *slot = c,
            None => self.credentials.push(c),
        }
    }

    /// Supprime un compte ; ses fiches et ses dossiers n'en ont plus.
    pub fn remove_credential(&mut self, id: Uuid) {
        self.credentials.retain(|c| c.id != id);
        self.entries.iter_mut().filter(|e| e.credential == Some(id)).for_each(|e| e.credential = None);
        for m in self.folders.values_mut().filter(|m| m.defaults.credential == Some(id)) {
            m.defaults.credential = None;
        }
        self.folders.retain(|_, m| *m != Default::default());
    }

    /// Le mot de passe `id` du coffre appartient-il à une fiche ou à un compte ?
    pub fn owns_secret(&self, id: Uuid) -> bool {
        self.get(id).is_some() || self.credential(id).is_some() || [crate::sealed::KEY_ID, crate::vault::HISTORY_ID].contains(&id)
    }

    /// Réglages des dossiers de `folder`, du plus proche à la racine.
    fn defaults_of<'a>(&'a self, folder: &'a str) -> impl Iterator<Item = (&'a str, &'a FolderDefaults)> {
        let up = |f: &&'a str| f.rsplit_once('/').map(|(parent, _)| parent);
        std::iter::successors(Some(folder).filter(|f| !f.is_empty()), up).filter_map(|f| Some((f, &self.folders.get(f)?.defaults)))
    }

    /// VPN des fiches de `folder` et dossier où il est réglé.
    pub fn vpn_of<'a>(&'a self, folder: &'a str) -> Option<(&'a str, &'a crate::vpn::Vpn)> {
        self.defaults_of(folder).find_map(|(f, d)| Some((f, d.vpn.as_ref()?)))
    }

    /// L'état en direct est-il activé pour les fiches de `folder` ?
    pub fn is_live(&self, folder: &str) -> bool {
        self.defaults_of(folder).any(|(_, d)| d.live)
    }

    /// Fiche complétée par son compte partagé et par ses dossiers.
    /// `own_password` : la fiche a déjà son mot de passe dans le coffre, elle le garde.
    pub fn effective(&self, e: &Entry, own_password: bool) -> Effective {
        let mut entry = e.clone();
        // Un fichier .rdp importé fait foi : le compléter pourrait casser sa signature.
        let inherit = e.inherit && e.rdp_file.is_none();
        let mut account = None;
        let mut account_folder = None;
        if e.credentials == CredentialMode::Stored && e.bitwarden_item.is_none() {
            account = e.credential.and_then(|id| self.credential(id));
            // Jamais pour le web ni VNC : le compte du client partirait vers n'importe quelle page.
            let wants = matches!(e.protocol, Protocol::Rdp | Protocol::Ssh | Protocol::PowerShell);
            if account.is_none() && inherit && wants && e.username.trim().is_empty() && !own_password {
                let found = self.defaults_of(&e.folder).find_map(|(f, d)| Some((f, self.credential(d.credential?)?)));
                if let Some((f, c)) = found {
                    account = Some(c);
                    account_folder = Some(f.to_string());
                }
            }
        }
        if let Some(c) = account {
            entry.username = c.username.clone();
            entry.domain = c.domain.clone();
        } else if inherit && matches!(e.protocol, Protocol::Rdp | Protocol::PowerShell) {
            let user = e.username.trim();
            if e.domain.trim().is_empty() && !user.is_empty() && !user.contains(['\\', '@']) {
                if let Some((_, d)) = self.defaults_of(&e.folder).find(|(_, d)| !d.domain.is_empty()) {
                    entry.domain = d.domain.clone();
                }
            }
        }
        if inherit && e.protocol == Protocol::Rdp {
            for rdp in self.defaults_of(&e.folder).filter_map(|(_, d)| d.rdp.as_ref()) {
                entry.rdp = fill_rdp(&entry.rdp, rdp);
            }
        }
        Effective { entry, account: account.map(|c| c.id), account_folder }
    }

    /// Fiches qui utilisent chaque compte, directement ou par leur dossier.
    pub fn credential_uses(&self, id: Uuid, own_password: impl Fn(Uuid) -> bool) -> usize {
        self.entries.iter().filter(|e| self.effective(e, own_password(e.id)).account == Some(id)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rdp_options::GatewayUsage;
    use crate::store::FolderMeta;

    fn db() -> (Database, Uuid) {
        let mut db = Database::default();
        let c = Credential { name: "Admin Acme".into(), username: "adm".into(), domain: "ACME".into(), ..Credential::new() };
        let id = c.id;
        db.upsert_credential(c);
        (db, id)
    }

    fn entry(folder: &str, p: Protocol) -> Entry {
        Entry { folder: folder.into(), host: "h".into(), ..Entry::new("srv", p) }
    }

    fn defaults(db: &mut Database, folder: &str, d: FolderDefaults) {
        db.set_folder_meta(folder, FolderMeta { defaults: d, ..Default::default() });
    }

    #[test]
    fn linked_account_replaces_user_and_secret() {
        let (mut db, id) = db();
        let mut e = entry("", Protocol::Web);
        e.username = "ancien".into();
        e.credential = Some(id);
        let x = db.effective(&e, true);
        assert_eq!((x.entry.full_username().as_str(), x.secret_id()), ("ACME\\adm", id));
        e.credentials = CredentialMode::AskEachTime;
        assert_eq!(db.effective(&e, true).secret_id(), e.id);
        // Compte supprimé : la fiche retrouve ses propres identifiants.
        e.credentials = CredentialMode::Stored;
        db.upsert(e.clone());
        db.remove_credential(id);
        assert_eq!(db.entries[0].credential, None);
        assert_eq!(db.effective(&e, true).entry.username, "ancien");
        assert!(!db.owns_secret(id) && db.owns_secret(e.id));
    }

    #[test]
    fn folder_account_is_for_entries_without_their_own() {
        let (mut db, id) = db();
        defaults(&mut db, "Clients/Acme", FolderDefaults { credential: Some(id), ..Default::default() });
        let e = entry("Clients/Acme/Paris", Protocol::Rdp);
        let x = db.effective(&e, false);
        assert_eq!((x.account, x.account_folder.as_deref()), (Some(id), Some("Clients/Acme")));
        assert_eq!(db.effective(&e, true).account, None, "elle a son mot de passe");
        assert_eq!(db.effective(&Entry { username: "local".into(), ..e.clone() }, false).account, None);
        assert_eq!(db.effective(&Entry { inherit: false, ..e.clone() }, false).account, None);
        for p in [Protocol::Web, Protocol::Vnc] {
            assert_eq!(db.effective(&entry("Clients/Acme", p), false).account, None, "{p:?}");
        }
        // « Clients/Acme 2 » n'est pas dans « Clients/Acme ».
        assert_eq!(db.effective(&entry("Clients/Acme 2", Protocol::Rdp), false).account, None);
        db.upsert(e);
        assert_eq!(db.credential_uses(id, |_| false), 1);
    }

    #[test]
    fn nearest_folder_wins_field_by_field() {
        let mut db = Database::default();
        let gw = |host: &str| RdpOptions { gateway_host: host.into(), gateway_usage: GatewayUsage::Use, ..base_rdp() };
        let far = RdpOptions { fullscreen: true, redirect_clipboard: false, ..gw("loin") };
        defaults(&mut db, "Clients", FolderDefaults { domain: "LOIN".into(), rdp: Some(far), ..Default::default() });
        defaults(&mut db, "Clients/Acme", FolderDefaults { domain: "ACME".into(), rdp: Some(gw("proche")), ..Default::default() });
        let mut e = entry("Clients/Acme", Protocol::Rdp);
        e.username = "pol".into();
        let x = db.effective(&e, true).entry;
        assert_eq!((x.domain.as_str(), x.rdp.gateway_host.as_str()), ("ACME", "proche"));
        assert!(x.rdp.fullscreen && !x.rdp.redirect_clipboard);
        // Ce que la fiche précise l'emporte.
        e.rdp.gateway_host = "la mienne".into();
        e.domain = "AUTRE".into();
        let x = db.effective(&e, true).entry;
        assert_eq!((x.domain.as_str(), x.rdp.gateway_host.as_str()), ("AUTRE", "la mienne"));
        e.inherit = false;
        assert_eq!(db.effective(&e, true).entry, e);
        for user in ["ACME\\pol", "pol@acme.lan", ""] {
            let e = Entry { username: user.into(), ..entry("Clients/Acme", Protocol::Rdp) };
            assert_eq!(db.effective(&e, true).entry.domain, "", "{user}");
        }
    }

    #[test]
    fn imported_rdp_file_is_left_alone() {
        let mut db = Database::default();
        let rdp = RdpOptions { fullscreen: true, ..base_rdp() };
        defaults(&mut db, "A", FolderDefaults { domain: "D".into(), rdp: Some(rdp), ..Default::default() });
        let mut e = crate::rdpfile::import("x", b"full address:s:h\r\nusername:s:pol\r\n").unwrap();
        e.folder = "A".into();
        assert_eq!(db.effective(&e, true).entry, e);
    }

    #[test]
    fn jumps_are_followed_and_never_skipped() {
        let mut db = Database::default();
        let far = entry("", Protocol::Ssh);
        let near = Entry { via: Some(far.id), ..entry("", Protocol::Ssh) };
        let e = Entry { via: Some(near.id), ..entry("", Protocol::Rdp) };
        db.upsert(far.clone());
        db.upsert(near.clone());
        assert_eq!(db.jumps(&e).unwrap().iter().map(|j| j.id).collect::<Vec<_>>(), [near.id, far.id]);
        assert!(e.probe().is_none() && far.probe().is_some());
        // Une fiche VNC ne passe pas par un rebond.
        assert!(db.jumps(&Entry { protocol: Protocol::Vnc, ..e.clone() }).unwrap().is_empty());
        db.get_mut(far.id).unwrap().via = Some(near.id);
        assert!(db.jumps(&e).unwrap_err().to_string().contains("tournent en rond"));
        db.get_mut(far.id).unwrap().protocol = Protocol::Rdp;
        assert!(db.jumps(&e).unwrap_err().to_string().contains("n'est plus une fiche SSH"));
        db.remove(far.id);
        assert!(db.jumps(&e).unwrap_err().to_string().contains("n'existe plus"));
    }

    #[test]
    fn renaming_a_folder_keeps_its_settings() {
        let (mut db, id) = db();
        defaults(&mut db, "A", FolderDefaults { credential: Some(id), ..Default::default() });
        db.upsert(entry("A", Protocol::Ssh));
        db.rename_folder("A", "B/C");
        assert_eq!(db.effective(&db.entries[0], false).account, Some(id));
    }
}
