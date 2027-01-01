//! Modifier plusieurs fiches d'un coup : aperçu, une seule écriture, annulation.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use anyhow::{bail, Context, Result};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::model::{CredentialMode, Entry, OpenMode, Protocol};
use crate::rdp_options::{DesktopSize, RdpOptions, RdpType, Tri};
use crate::{rdpfile, Database, Vault};

fn yes_no(on: bool) -> String {
    if on { Tri::On } else { Tri::Off }.label().to_string()
}

/// Options RDP modifiables : libellé, champs recopiés, valeur affichée.
macro_rules! rdp_fields {
    ($($field:ident: tr!($label:literal), [$($key:ident),+], $shown:expr;)+) => {
        /// Option des pages « Affichage » et « Ressources locales » d'une fiche RDP.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum RdpField { $($field),+ }

        impl RdpField {
            pub const ALL: &'static [RdpField] = &[$(RdpField::$field),+];

            pub fn label(self) -> &'static str {
                match self { $(RdpField::$field => tr!($label)),+ }
            }

            fn copy(self, from: &RdpOptions, to: &mut RdpOptions) {
                match self { $(RdpField::$field => { $(to.$key.clone_from(&from.$key);)+ }),+ }
            }

            pub fn shown(self, r: &RdpOptions) -> String {
                match self { $(RdpField::$field => { let shown: fn(&RdpOptions) -> String = $shown; shown(r) }),+ }
            }
        }
    };
}

rdp_fields! {
    SmartSizing: tr!("Mode de calibrage d'écran (smart sizing)"), [smart_sizing], |r| r.smart_sizing.label().into();
    Size: tr!("Taille du bureau"), [fullscreen, desktop_size, desktop_width, desktop_height], size;
    Multimon: tr!("Utiliser tous les écrans (multi-écran)"), [multimon], |r| yes_no(r.multimon);
    Zoom: tr!("Zoom"), [desktop_scale], |r| if r.desktop_scale == 0 { tr!("Par défaut").into() } else { format!("{} %", r.desktop_scale) };
    ColorDepth: tr!("Profondeur de couleur"), [color_depth], |r| r.color_depth.label().into();
    HideBar: tr!("Désactiver la barre de connexion en plein écran"), [hide_connection_bar], |r| yes_no(r.hide_connection_bar);
    PinBar: tr!("Épingler la barre de connexion"), [pin_connection_bar], |r| r.pin_connection_bar.label().into();
    Audio: tr!("Son"), [audio_mode], |r| r.audio_mode.label().into();
    AudioQuality: tr!("Qualité audio"), [audio_quality], |r| r.audio_quality.label().into();
    AudioCapture: tr!("Enregistrement audio à distance"), [audio_capture], |r| r.audio_capture.label().into();
    KeyboardHook: tr!("Combinaisons de touches Windows"), [keyboard_hook], |r| r.keyboard_hook.label().into();
    KeyboardLayout: tr!("Disposition du clavier"), [keyboard_layout], |r| r.keyboard_layout.clone();
    Clipboard: tr!("Presse-papiers"), [redirect_clipboard], |r| yes_no(r.redirect_clipboard);
    Printers: tr!("Imprimantes"), [redirect_printers], |r| r.redirect_printers.label().into();
    ComPorts: tr!("Ports série"), [redirect_com_ports], |r| r.redirect_com_ports.label().into();
    SmartCards: tr!("Cartes à puce"), [redirect_smartcards], |r| r.redirect_smartcards.label().into();
    Location: tr!("Emplacement"), [redirect_location], |r| r.redirect_location.label().into();
    WebAuthn: tr!("WebAuthn (Windows Hello, clés de sécurité)"), [redirect_webauthn], |r| r.redirect_webauthn.label().into();
    Cameras: tr!("Caméras"), [redirect_cameras], |r| yes_no(r.redirect_cameras);
    Devices: tr!("Autres périphériques Plug-and-Play"), [redirect_devices], |r| yes_no(r.redirect_devices);
    Drives: tr!("Lecteurs locaux"), [redirect_drives], |r| yes_no(r.redirect_drives);
    DriveList: tr!("Disques"), [drives], |r| r.drives.clone();
    Usb: tr!("Périphériques USB RemoteFX"), [redirect_usb], |r| yes_no(r.redirect_usb);
}

fn size(r: &RdpOptions) -> String {
    match r.desktop_size {
        _ if r.fullscreen => tr!("Plein écran").into(),
        DesktopSize::Custom => format!("{} × {}", r.desktop_width, r.desktop_height),
        other => other.label().into(),
    }
}

/// Champ modifiable, dans l'ordre d'application : le compte décide du sort des identifiants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Account,
    Username,
    Domain,
    Password,
    Port,
    Via,
    AddTags,
    RemoveTags,
    Browser,
    Rdp(RdpField),
}

impl Field {
    pub const COMMON: [Field; 9] = [
        Field::Account,
        Field::Username,
        Field::Domain,
        Field::Password,
        Field::Port,
        Field::Via,
        Field::AddTags,
        Field::RemoveTags,
        Field::Browser,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Account => tr!("Compte partagé"),
            Field::Username => tr!("Utilisateur"),
            Field::Domain => tr!("Domaine"),
            Field::Password => tr!("Mot de passe"),
            Field::Port => tr!("Port"),
            Field::Via => tr!("Passer par"),
            Field::AddTags => tr!("Ajouter des étiquettes"),
            Field::RemoveTags => tr!("Retirer des étiquettes"),
            Field::Browser => tr!("Navigateur"),
            Field::Rdp(f) => f.label(),
        }
    }
}

/// Ce que l'utilisateur demande : tout champ absent de `fields` ne change pas.
pub struct Changes {
    pub fields: BTreeSet<Field>,
    /// Porte les nouvelles valeurs.
    pub model: Entry,
    pub password: Zeroizing<String>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
}

impl Default for Changes {
    fn default() -> Self {
        Self {
            fields: BTreeSet::new(),
            model: Entry::new("", Protocol::Rdp),
            password: Zeroizing::default(),
            add_tags: Vec::new(),
            remove_tags: Vec::new(),
        }
    }
}

/// Une valeur qui change.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub field: Field,
    pub before: String,
    pub after: String,
}

/// Un champ laissé tel quel, pour la même raison sur plusieurs fiches.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub field: Field,
    pub why: &'static str,
    pub names: Vec<String>,
}

/// Ce qui sera écrit. Rien n'est encore changé.
#[derive(Debug, Default)]
pub struct Plan {
    pub lines: Vec<Line>,
    pub skipped: Vec<Skipped>,
    entries: Vec<Entry>,
    passwords: Vec<Uuid>,
}

impl Plan {
    /// Nombre de fiches touchées.
    pub fn touched(&self) -> usize {
        self.entries.len()
    }

    pub fn ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.entries.iter().map(|e| e.id)
    }

    fn skip(&mut self, field: Field, why: &'static str, e: &Entry) {
        match self.skipped.iter_mut().find(|s| s.field == field && s.why == why) {
            Some(s) => s.names.push(e.name.clone()),
            None => self.skipped.push(Skipped { field, why, names: vec![e.name.clone()] }),
        }
    }
}

fn linked(db: &Database, e: &Entry) -> bool {
    e.credentials == CredentialMode::Stored && e.credential.is_some_and(|id| db.credential(id).is_some())
}

/// Pourquoi ce champ n'a pas de sens pour cette fiche. `own` : elle a son mot de passe dans le coffre.
fn refusal(db: &Database, field: Field, e: &Entry, own: bool) -> Option<&'static str> {
    let no_login = matches!(e.protocol, Protocol::OpenVpn | Protocol::Serial);
    match field {
        Field::Account | Field::Username | Field::Domain | Field::Password if no_login => {
            Some(tr!("ce type de fiche n'a pas d'identifiants"))
        }
        Field::Account | Field::Username | Field::Domain | Field::Password if e.bitwarden_item.is_some() => {
            Some(tr!("identifiants pris dans Bitwarden"))
        }
        Field::Username if linked(db, e) => Some(tr!("identifiants d'un compte partagé")),
        // Le compte vient aussi du dossier : un mot de passe propre en détacherait la fiche, sans utilisateur.
        Field::Domain | Field::Password if db.effective(e, own).account.is_some() => Some(tr!("identifiants d'un compte partagé")),
        Field::Password if e.credentials != CredentialMode::Stored => Some(tr!("la fiche ne retient pas de mot de passe")),
        Field::Port if no_login || e.protocol == Protocol::Web || (e.protocol == Protocol::Rdp && e.rdp.rdp_type == RdpType::HyperV) => {
            Some(tr!("ce type de fiche n'a pas de port à part"))
        }
        Field::Via if !e.can_jump() => Some(tr!("ce type de fiche ne passe pas par un rebond")),
        Field::Browser if e.protocol != Protocol::Web || e.only_here() => Some(tr!("ce n'est pas une page web")),
        Field::Rdp(_) if e.protocol != Protocol::Rdp => Some(tr!("ce n'est pas une fiche RDP")),
        _ => None,
    }
}

fn put(field: Field, c: &Changes, e: &mut Entry) {
    let has = |tags: &[String], t: &str| tags.iter().any(|x| x.to_lowercase() == t.to_lowercase());
    match field {
        Field::Account => {
            e.credential = c.model.credential;
            // Un compte partagé demande ce mode ; le retirer laisse le mode de la fiche.
            if e.credential.is_some() {
                e.credentials = CredentialMode::Stored;
            }
        }
        Field::Username => e.username = c.model.username.trim().to_string(),
        Field::Domain => e.domain = c.model.domain.trim().to_string(),
        Field::Password => {}
        Field::Port => e.port = c.model.port,
        Field::Via => e.via = c.model.via,
        Field::AddTags => {
            for t in &c.add_tags {
                if !has(&e.tags, t) {
                    e.tags.push(t.clone());
                }
            }
        }
        Field::RemoveTags => e.tags.retain(|t| !has(&c.remove_tags, t)),
        Field::Browser => (e.open_mode, e.browser) = (c.model.open_mode, c.model.browser),
        Field::Rdp(f) => f.copy(&c.model.rdp, &mut e.rdp),
    }
}

/// Valeur telle qu'affichée ; jamais un mot de passe.
pub fn shown(db: &Database, field: Field, e: &Entry) -> String {
    match field {
        Field::Account => match e.credential.and_then(|id| db.credential(id)) {
            Some(c) => c.name.clone(),
            None => tr!("Identifiants de la fiche").into(),
        },
        Field::Username => e.username.clone(),
        Field::Domain => e.domain.clone(),
        Field::Password => String::new(),
        Field::Port => e.port.to_string(),
        Field::Via => match e.via {
            None => tr!("Connexion directe").into(),
            Some(id) => db.get(id).map_or_else(|| tr!("Serveur de rebond introuvable").into(), |j| j.name.clone()),
        },
        Field::AddTags | Field::RemoveTags => e.tags.join(", "),
        Field::Browser if e.open_mode == OpenMode::Integrated => "Hublot".into(),
        Field::Browser => e.browser.label().into(),
        Field::Rdp(f) => f.shown(&e.rdp),
    }
}

/// Prépare la modification. `busy` : fiches en cours d'édition dans un onglet, laissées telles quelles.
pub fn plan(db: &Database, vault: Option<&Vault>, ids: &[Uuid], c: &Changes, busy: &HashSet<Uuid>) -> Result<Plan> {
    if c.fields.contains(&Field::Password) {
        if c.password.is_empty() {
            bail!(tr!("saisis le nouveau mot de passe"));
        }
        if vault.is_none() {
            bail!(tr!("le coffre est verrouillé"));
        }
    }
    let mut plan = Plan::default();
    // Copie de travail : les boucles de rebond se jugent avec les fiches déjà modifiées.
    let mut work = db.clone();
    let mut seen = HashSet::new();
    for id in ids.iter().filter(|id| seen.insert(**id)) {
        let Some(old) = db.get(*id) else { continue };
        let mut new = old.clone();
        let mut password = false;
        let own = vault.is_some_and(|v| v.get(*id).is_some());
        for &field in &c.fields {
            if busy.contains(id) {
                plan.skip(field, tr!("fiche en cours de modification dans un onglet"), old);
                continue;
            }
            if let Some(why) = refusal(db, field, &new, own) {
                plan.skip(field, why, old);
                continue;
            }
            if field == Field::Password {
                if vault.and_then(|v| v.get(*id)) != Some(c.password.as_str()) {
                    password = true;
                    let (before, after) = (String::new(), tr!("remplacé").into());
                    plan.lines.push(Line { name: old.name.clone(), field, before, after });
                }
                continue;
            }
            let mut next = new.clone();
            put(field, c, &mut next);
            if next == new {
                continue;
            }
            if new.rdp_file.is_some() && rdpfile::broken_signature(&new).is_empty() && !rdpfile::broken_signature(&next).is_empty() {
                plan.skip(field, tr!("fichier .rdp signé : le modifier casserait sa signature"), old);
                continue;
            }
            if field == Field::Via && next.via.is_some() {
                work.upsert(next.clone());
                let refused = work.jumps(&next).is_err();
                if refused || next.uses_gateway() {
                    work.upsert(new.clone());
                    let why = if refused {
                        tr!("le rebond tournerait en rond ou n'est pas une fiche SSH")
                    } else {
                        tr!("la fiche passe déjà par une passerelle Bureau à distance")
                    };
                    plan.skip(field, why, old);
                    continue;
                }
            }
            let (before, after) = (shown(db, field, &new), shown(db, field, &next));
            plan.lines.push(Line { name: old.name.clone(), field, before, after });
            new = next;
        }
        if password {
            new.password_since = Some(crate::store::now_secs());
            plan.passwords.push(*id);
        }
        if password || new != *old {
            work.upsert(new.clone());
            plan.entries.push(new);
        }
    }
    Ok(plan)
}

/// De quoi revenir en arrière. Les mots de passe y sont chiffrés avec la clé du coffre.
pub struct Undo {
    before: Vec<Entry>,
    after: Vec<Entry>,
    passwords: Option<Vec<u8>>,
}

/// Anciens mots de passe (vide = aucun) et celui qui les a remplacés.
type Secrets = (Vec<(Uuid, Zeroizing<String>)>, Zeroizing<String>);

/// Tout ou rien : le carnet, puis le coffre. Un échec remet ce qui avait changé.
fn commit(
    db: &mut Database,
    vault: Option<&mut Vault>,
    path: &Path,
    entries: &[Entry],
    passwords: Vec<(Uuid, Zeroizing<String>)>,
) -> Result<Vec<(Uuid, Zeroizing<String>)>> {
    let before: Vec<Entry> = entries.iter().filter_map(|e| db.get(e.id).cloned()).collect();
    let put_all = |db: &mut Database, list: &[Entry]| list.iter().for_each(|e| db.upsert(e.clone()));
    put_all(db, entries);
    if let Err(e) = db.save(path) {
        put_all(db, &before);
        return Err(e.context(tr!("carnet non enregistré, rien n'a changé")));
    }
    if passwords.is_empty() {
        return Ok(Vec::new());
    }
    let done = match vault {
        Some(v) => v.replace(passwords),
        None => Err(anyhow::anyhow!(tr!("le coffre est verrouillé"))),
    };
    done.map_err(|e| {
        put_all(db, &before);
        match db.save(path) {
            Ok(()) => e.context(tr!("coffre non enregistré, rien n'a changé")),
            Err(again) => e.context(tr!("coffre non enregistré, et le carnet n'a pas pu être remis : {again}", again = again)),
        }
    })
}

/// Écrit la modification préparée par [`plan`].
pub fn apply(db: &mut Database, mut vault: Option<&mut Vault>, path: &Path, plan: Plan, c: &Changes) -> Result<Undo> {
    let before: Vec<Entry> = plan.entries.iter().filter_map(|e| db.get(e.id).cloned()).collect();
    // Chiffrés avant d'écrire : sans annulation possible, rien ne change.
    let sealed = match vault.as_deref() {
        Some(v) if !plan.passwords.is_empty() => {
            let old = |id: &Uuid| (*id, Zeroizing::new(v.get(*id).unwrap_or_default().to_string()));
            let list: Vec<(Uuid, Zeroizing<String>)> = plan.passwords.iter().map(old).collect();
            let list: Vec<(Uuid, &str)> = list.iter().map(|(id, p)| (*id, p.as_str())).collect();
            Some(v.seal(&Zeroizing::new(serde_json::to_vec(&(list, c.password.as_str()))?))?)
        }
        _ => None,
    };
    let new = plan.passwords.iter().map(|id| (*id, c.password.clone())).collect();
    commit(db, vault.as_deref_mut(), path, &plan.entries, new)?;
    Ok(Undo { before, after: plan.entries, passwords: sealed })
}

impl Undo {
    pub fn touched(&self) -> usize {
        self.after.len()
    }

    pub fn ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.after.iter().map(|e| e.id)
    }

    pub fn needs_vault(&self) -> bool {
        self.passwords.is_some()
    }

    /// Aucune de ces fiches n'a rechangé, et leurs anciens compte et rebond existent encore.
    /// S'y connecter n'est pas un changement.
    pub fn possible(&self, db: &Database) -> bool {
        let now: HashMap<Uuid, &Entry> = db.entries.iter().map(|e| (e.id, e)).collect();
        self.after.iter().all(|a| now.get(&a.id).is_some_and(|e| Entry { last_used: a.last_used, ..(*e).clone() } == *a))
            && self
                .before
                .iter()
                .all(|b| b.credential.is_none_or(|c| db.credential(c).is_some()) && b.via.is_none_or(|v| now.contains_key(&v)))
    }

    /// Remet les fiches et leurs mots de passe comme avant.
    pub fn apply(&self, db: &mut Database, vault: Option<&mut Vault>, path: &Path) -> Result<()> {
        if !self.possible(db) {
            bail!(tr!("une de ces fiches a changé depuis"));
        }
        let mut old = Vec::new();
        if let Some(sealed) = &self.passwords {
            let v = vault.as_deref().context(tr!("le coffre est verrouillé"))?;
            let raw = v.unseal(sealed).context(tr!("le mot de passe maître a changé depuis"))?;
            let (list, new): (Vec<(Uuid, String)>, String) = serde_json::from_slice(&raw)?;
            let (list, new): Secrets = (list.into_iter().map(|(id, p)| (id, Zeroizing::new(p))).collect(), Zeroizing::new(new));
            if list.iter().any(|(id, _)| v.get(*id) != Some(new.as_str())) {
                bail!(tr!("un de ces mots de passe a changé depuis"));
            }
            old = list;
        }
        let back: Vec<Entry> =
            self.before.iter().map(|e| Entry { last_used: db.get(e.id).and_then(|x| x.last_used), ..e.clone() }).collect();
        commit(db, vault, path, &back, old).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Browser, WebKind};
    use crate::shared::Credential;
    use crate::vault::KdfParams;

    struct Lab {
        dir: tempfile::TempDir,
        db: Database,
        vault: Vault,
    }

    impl Lab {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let vault =
                Vault::create_with(&dir.path().join("vault.bin"), "maître-fictif", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
            Self { dir, db: Database::default(), vault }
        }

        fn path(&self) -> std::path::PathBuf {
            self.dir.path().join("data.json")
        }

        fn add(&mut self, e: Entry) -> Uuid {
            let id = e.id;
            self.db.upsert(e);
            id
        }

        fn plan(&self, ids: &[Uuid], c: &Changes) -> Plan {
            plan(&self.db, Some(&self.vault), ids, c, &HashSet::new()).unwrap()
        }

        fn apply(&mut self, ids: &[Uuid], c: &Changes) -> Result<Undo> {
            let p = self.plan(ids, c);
            let path = self.path();
            apply(&mut self.db, Some(&mut self.vault), &path, p, c)
        }

        /// Empêche la prochaine écriture du fichier : son nom temporaire est pris par un dossier.
        fn block(&self, tmp: &str) {
            std::fs::create_dir(self.dir.path().join(tmp)).unwrap();
        }
    }

    fn asks(fields: &[Field]) -> Changes {
        Changes { fields: fields.iter().copied().collect(), ..Default::default() }
    }

    fn many() -> (Lab, Vec<Uuid>, Changes) {
        let mut lab = Lab::new();
        let ids: Vec<Uuid> = (0..200)
            .map(|i| lab.add(Entry { username: format!("adm{i}"), last_used: Some(i), ..Entry::new(format!("srv{i:03}"), Protocol::Rdp) }))
            .collect();
        for (i, id) in ids.iter().enumerate().skip(100) {
            lab.vault.set(*id, &format!("ancien-{i}")).unwrap();
        }
        lab.db.save(&lab.path()).unwrap();
        let mut c = asks(&[Field::Username, Field::Password, Field::Port, Field::AddTags, Field::Rdp(RdpField::Clipboard)]);
        c.model.username = "commun".into();
        c.model.port = 3390;
        c.model.rdp.redirect_clipboard = !lab.db.entries[0].rdp.redirect_clipboard;
        c.password = Zeroizing::new("nouveau-fictif".into());
        c.add_tags = vec!["prod".into()];
        (lab, ids, c)
    }

    #[test]
    fn deux_cents_fiches_puis_annulation_exacte() {
        let (mut lab, ids, c) = many();
        let (db, file) = (lab.db.clone(), std::fs::read(lab.path()).unwrap());
        let preview = lab.plan(&ids, &c);
        assert_eq!((preview.touched(), preview.lines.len()), (200, 1000));
        assert!(!format!("{:?}{:?}", preview.lines, preview.skipped).contains("fictif"), "jamais le mot de passe");
        let undo = lab.apply(&ids, &c).unwrap();
        assert!(lab.db.entries.iter().all(|e| e.username == "commun" && e.port == 3390 && e.tags == ["prod"]));
        assert!(ids.iter().all(|id| lab.vault.get(*id) == Some("nouveau-fictif")));
        assert_eq!(Database::load(&lab.path()).unwrap(), lab.db);

        assert!(undo.needs_vault());
        let secret = undo.passwords.clone().unwrap();
        assert!(!secret.windows(7).any(|w| w == b"ancien-"), "gardés chiffrés");
        let path = lab.path();
        undo.apply(&mut lab.db, Some(&mut lab.vault), &path).unwrap();
        assert_eq!(lab.db, db);
        assert_eq!(std::fs::read(&path).unwrap(), file);
        let back = Vault::open(&lab.dir.path().join("vault.bin"), "maître-fictif").unwrap();
        for (i, id) in ids.iter().enumerate() {
            let old = format!("ancien-{i}");
            let want = (i >= 100).then_some(old.as_str());
            assert_eq!((lab.vault.get(*id), back.get(*id)), (want, want));
        }
    }

    /// Un mot de passe propre couperait la fiche du compte de son dossier, sans utilisateur pour le remplacer.
    #[test]
    fn compte_du_dossier_garde() {
        let mut lab = Lab::new();
        let account = Credential { name: "Compte client".into(), username: "svc".into(), ..Credential::new() };
        let defaults = crate::shared::FolderDefaults { credential: Some(account.id), ..Default::default() };
        lab.db.upsert_credential(account);
        lab.db.set_folder_meta("Client", crate::store::FolderMeta { defaults, ..Default::default() });
        let id = lab.add(Entry { folder: "Client".into(), ..Entry::new("srv", Protocol::Rdp) });
        let mut c = asks(&[Field::Domain, Field::Password]);
        c.model.domain = "CLIENT".into();
        c.password = Zeroizing::new("nouveau-fictif".into());
        let p = lab.plan(&[id], &c);
        assert_eq!((p.touched(), p.skipped.len()), (0, 2), "{:?}", p.skipped);
        // Un utilisateur donné en même temps remplace le compte : le mot de passe va avec.
        c.fields.insert(Field::Username);
        c.model.username = "local".into();
        assert_eq!(lab.plan(&[id], &c).lines.len(), 3);
    }

    /// La console Hyper-V passe toujours par le port de l'hôte : le changer fausserait l'état et le diagnostic.
    #[test]
    fn port_d_une_console_hyperv_garde() {
        let mut lab = Lab::new();
        let mut e = Entry::new("console", Protocol::Rdp);
        (e.port, e.rdp.rdp_type) = (2179, crate::rdp_options::RdpType::HyperV);
        let ids = [lab.add(e), lab.add(Entry::new("bureau", Protocol::Rdp))];
        let mut c = asks(&[Field::Port]);
        c.model.port = 3390;
        let p = lab.plan(&ids, &c);
        assert_eq!((p.ids().collect::<Vec<_>>(), &p.skipped[0].names), (vec![ids[1]], &vec!["console".to_string()]));
    }

    #[test]
    fn carnet_impossible_a_ecrire_rien_ne_change() {
        let (mut lab, ids, c) = many();
        let (db, file) = (lab.db.clone(), std::fs::read(lab.path()).unwrap());
        lab.block("data.json.tmp");
        assert!(lab.apply(&ids, &c).is_err());
        assert_eq!((&lab.db, std::fs::read(lab.path()).unwrap()), (&db, file));
        assert_eq!((lab.vault.get(ids[0]), lab.vault.get(ids[150])), (None, Some("ancien-150")));
    }

    #[test]
    fn coffre_impossible_a_ecrire_rien_ne_change() {
        let (mut lab, ids, c) = many();
        let (db, file) = (lab.db.clone(), std::fs::read(lab.path()).unwrap());
        let vault = std::fs::read(lab.dir.path().join("vault.bin")).unwrap();
        lab.block("vault.bin.tmp");
        assert!(lab.apply(&ids, &c).is_err());
        assert_eq!((&lab.db, std::fs::read(lab.path()).unwrap()), (&db, file));
        assert_eq!((lab.vault.get(ids[0]), lab.vault.get(ids[150])), (None, Some("ancien-150")));
        assert_eq!(std::fs::read(lab.dir.path().join("vault.bin")).unwrap(), vault);
    }

    #[test]
    fn boucle_de_rebond_refusee() {
        let mut lab = Lab::new();
        let target = lab.add(Entry::new("bastion", Protocol::Ssh));
        let a = lab.add(Entry { via: Some(target), ..Entry::new("a", Protocol::Ssh) });
        let b = lab.add(Entry::new("b", Protocol::Ssh));
        let mut c = asks(&[Field::Via]);
        c.model.via = Some(a);
        // a passe par bastion : ni a ni bastion ne peuvent passer par a.
        let p = lab.plan(&[target, a, b], &c);
        assert_eq!(p.ids().collect::<Vec<_>>(), [b]);
        assert_eq!(p.skipped[0].names, ["bastion", "a"]);
        lab.apply(&[target, a, b], &c).unwrap();
        assert!(lab.db.entries.iter().all(|e| lab.db.jumps(e).is_ok()));
        // Un rebond qui n'est pas SSH, ou qui n'existe plus.
        c.model.via = Some(lab.add(Entry::new("bureau", Protocol::Rdp)));
        assert_eq!(lab.plan(&[b], &c).touched(), 0);
        c.model.via = Some(Uuid::from_u128(1));
        assert_eq!(lab.plan(&[b], &c).touched(), 0);
        c.model.via = None;
        assert_eq!(lab.plan(&[b], &c).touched(), 1);
    }

    #[test]
    fn champs_sans_objet_ignores_avec_leur_raison() {
        let mut lab = Lab::new();
        let account = Credential { name: "Compte".into(), username: "partage".into(), ..Credential::new() };
        let shared = account.id;
        lab.db.upsert_credential(account);
        let web = lab.add(Entry::new("web", Protocol::Web));
        let hyperv = lab.add(Entry { web_kind: WebKind::HyperV, ..Entry::new("hyperv", Protocol::Web) });
        let vpn = lab.add(Entry::new("vpn", Protocol::OpenVpn));
        let serial = lab.add(Entry::new("série", Protocol::Serial));
        let linked = lab.add(Entry { credential: Some(shared), ..Entry::new("lié", Protocol::Ssh) });
        let bw = lab.add(Entry { bitwarden_item: Some("x".into()), ..Entry::new("bw", Protocol::Ssh) });
        let ask = lab.add(Entry { credentials: CredentialMode::AskEachTime, ..Entry::new("demande", Protocol::Ssh) });
        let busy = lab.add(Entry::new("ouverte", Protocol::Ssh));
        let all = [web, hyperv, vpn, serial, linked, bw, ask, busy];
        let mut c = asks(&[Field::Username, Field::Password, Field::Port, Field::Browser, Field::Rdp(RdpField::Multimon)]);
        (c.model.username, c.model.port, c.password) = ("u".into(), 2222, Zeroizing::new("p".into()));
        (c.model.open_mode, c.model.browser) = (OpenMode::External, Browser::Edge);
        let p = plan(&lab.db, Some(&lab.vault), &all, &c, &HashSet::from([busy])).unwrap();
        let changed = |f: Field| p.lines.iter().filter(|l| l.field == f).map(|l| l.name.as_str()).collect::<Vec<_>>();
        assert_eq!(changed(Field::Username), ["web", "hyperv", "demande"]);
        assert_eq!(changed(Field::Password), ["web", "hyperv"]);
        assert_eq!(changed(Field::Port), ["lié", "bw", "demande"]);
        assert_eq!(changed(Field::Browser), ["web"]);
        assert!(changed(Field::Rdp(RdpField::Multimon)).is_empty());
        assert_eq!(p.skipped.iter().map(|s| s.names.len()).sum::<usize>() + p.lines.len(), all.len() * c.fields.len());
    }

    #[test]
    fn compte_partage_puis_retire() {
        let mut lab = Lab::new();
        let account = Credential { name: "Compte".into(), ..Credential::new() };
        let shared = account.id;
        lab.db.upsert_credential(account);
        let id = lab.add(Entry { credentials: CredentialMode::AskEachTime, username: "moi".into(), ..Entry::new("a", Protocol::Rdp) });
        let mut c = asks(&[Field::Account, Field::Username]);
        c.model.credential = Some(shared);
        c.model.username = "autre".into();
        lab.apply(&[id], &c).unwrap();
        let e = lab.db.get(id).unwrap();
        assert_eq!((e.credential, e.credentials, e.username.as_str()), (Some(shared), CredentialMode::Stored, "moi"));
        c.model.credential = None;
        lab.apply(&[id], &c).unwrap();
        let e = lab.db.get(id).unwrap();
        assert_eq!((e.credential, e.username.as_str()), (None, "autre"));
    }

    #[test]
    fn etiquettes_sans_doublon_ni_casse() {
        let mut lab = Lab::new();
        let id = lab.add(Entry { tags: vec!["Prod".into(), "vieux".into()], ..Entry::new("a", Protocol::Ssh) });
        let mut c = asks(&[Field::AddTags, Field::RemoveTags]);
        c.add_tags = vec!["prod".into(), "neuf".into()];
        c.remove_tags = vec!["VIEUX".into()];
        lab.apply(&[id], &c).unwrap();
        assert_eq!(lab.db.get(id).unwrap().tags, ["Prod", "neuf"]);
        assert_eq!(lab.plan(&[id, id], &c).touched(), 0, "rien à refaire");
    }

    #[test]
    fn annulation_refusee_apres_un_autre_changement() {
        let (mut lab, ids, c) = many();
        let undo = lab.apply(&ids, &c).unwrap();
        let path = lab.path();
        lab.db.get_mut(ids[0]).unwrap().last_used = Some(999);
        assert!(undo.possible(&lab.db), "s'y connecter ne compte pas");
        assert!(undo.apply(&mut lab.db, None, &path).is_err(), "coffre verrouillé");
        lab.vault.set(ids[3], "encore-autre").unwrap();
        assert!(undo.apply(&mut lab.db, Some(&mut lab.vault), &path).is_err());
        lab.vault.set(ids[3], "nouveau-fictif").unwrap();
        undo.apply(&mut lab.db, Some(&mut lab.vault), &path).unwrap();
        assert_eq!(lab.db.get(ids[0]).unwrap().last_used, Some(999), "la dernière connexion reste");
        let undo = lab.apply(&ids, &c).unwrap();
        lab.db.get_mut(ids[7]).unwrap().notes = "x".into();
        assert!(!undo.possible(&lab.db));
        assert!(undo.apply(&mut lab.db, Some(&mut lab.vault), &path).is_err());
    }

    /// Remettre une fiche vers un compte ou un rebond supprimé la laisserait sans identifiant.
    #[test]
    fn annulation_refusee_si_le_compte_ou_le_rebond_a_disparu() {
        let mut lab = Lab::new();
        let account = Credential { name: "Compte".into(), ..Credential::new() };
        let old = account.id;
        lab.db.upsert_credential(account);
        let jump = lab.add(Entry::new("rebond", Protocol::Ssh));
        let id = lab.add(Entry { credential: Some(old), via: Some(jump), ..Entry::new("a", Protocol::Ssh) });
        let undo = lab.apply(&[id], &asks(&[Field::Account, Field::Via])).unwrap();
        assert!(undo.possible(&lab.db));
        let mut without = lab.db.clone();
        without.entries.retain(|e| e.id != jump);
        assert!(!undo.possible(&without), "rebond supprimé");
        lab.db.remove_credential(old);
        assert!(!undo.possible(&lab.db), "compte supprimé");
    }

    #[test]
    fn mot_de_passe_vide_ou_coffre_ferme() {
        let mut lab = Lab::new();
        let id = lab.add(Entry::new("a", Protocol::Ssh));
        let mut c = asks(&[Field::Password]);
        assert!(plan(&lab.db, Some(&lab.vault), &[id], &c, &HashSet::new()).is_err());
        c.password = Zeroizing::new("x".into());
        assert!(plan(&lab.db, None, &[id], &c, &HashSet::new()).is_err());
    }

    /// Chaque option RDP recopie bien la sienne, et rien d'autre.
    #[test]
    fn chaque_option_rdp_recopiee() {
        use crate::rdp_options as o;
        let full = RdpOptions {
            smart_sizing: Tri::On,
            fullscreen: true,
            desktop_size: DesktopSize::Custom,
            desktop_width: 800,
            desktop_height: 600,
            multimon: true,
            desktop_scale: 150,
            color_depth: o::ColorDepth::Bpp16,
            hide_connection_bar: true,
            pin_connection_bar: Tri::On,
            audio_mode: o::AudioMode::Off,
            audio_quality: o::AudioQuality::High,
            audio_capture: Tri::On,
            keyboard_hook: o::KeyboardHook::Remote,
            keyboard_layout: "0000040C".into(),
            redirect_clipboard: true,
            redirect_printers: Tri::On,
            redirect_com_ports: Tri::On,
            redirect_smartcards: Tri::On,
            redirect_location: Tri::On,
            redirect_webauthn: Tri::On,
            redirect_cameras: true,
            redirect_devices: true,
            redirect_drives: true,
            drives: "C:".into(),
            redirect_usb: true,
            ..Default::default()
        };
        let mut all = RdpOptions::default();
        for f in RdpField::ALL {
            let mut one = RdpOptions::default();
            f.copy(&full, &mut one);
            assert_ne!(one, RdpOptions::default(), "{f:?}");
            assert_ne!(f.shown(&one), f.shown(&RdpOptions::default()), "{f:?}");
            f.copy(&full, &mut all);
        }
        assert_eq!(all, full);
    }
}
