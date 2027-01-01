//! Tableau de bord par client : ce que Hublot sait déjà, avec sa date.
//!
//! `releves.json` garde le dernier état lu dans chaque onglet d'hyperviseur, de
//! Veeam ou de santé. Rien n'est demandé au réseau ici : un relevé vieillit, il ne s'invente pas.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::hyper::{Inventory, Power};
use crate::veeam::{Outcome, Overview};
use crate::{Database, Entry};

pub const FILE: &str = "releves.json";

/// Ce qu'un serveur a répondu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    Machines {
        on: usize,
        /// Machines éteintes : un état, pas forcément une erreur.
        stopped: Vec<String>,
        /// Suspendues ou d'état inconnu.
        other: Vec<String>,
        /// Nœuds annoncés hors ligne par l'hyperviseur.
        nodes_down: Vec<String>,
    },
    Backups {
        jobs: usize,
        failed: Vec<String>,
        warnings: Vec<String>,
        /// Travaux dont Veeam ne donne aucun résultat.
        unknown: usize,
        repositories_down: Vec<String>,
    },
    /// Santé d'un serveur, lue sur sa carte de gestion.
    Health {
        model: String,
        serial: String,
        problems: Vec<String>,
        warnings: Vec<String>,
        /// Composants dont la carte ne dit pas l'état.
        unknown: usize,
        ok: usize,
    },
}

impl From<&Inventory> for Content {
    fn from(inv: &Inventory) -> Self {
        let named = |keep: &dyn Fn(Power) -> bool| {
            inv.vms.iter().filter(|v| !v.template && keep(v.power)).map(|v| v.name.clone()).collect::<Vec<_>>()
        };
        Content::Machines {
            on: named(&|p| p == Power::On).len(),
            stopped: named(&|p| p == Power::Off),
            other: named(&|p| matches!(p, Power::Suspended | Power::Unknown)),
            nodes_down: inv.nodes.iter().filter(|n| !n.online).map(|n| n.name.clone()).collect(),
        }
    }
}

impl From<&Overview> for Content {
    fn from(o: &Overview) -> Self {
        let with = |r: Outcome| o.jobs.iter().filter(|j| j.last == r).map(|j| j.name.clone()).collect::<Vec<_>>();
        Content::Backups {
            jobs: o.jobs.len(),
            failed: with(Outcome::Failed),
            warnings: with(Outcome::Warning),
            unknown: with(Outcome::None).len(),
            repositories_down: o.repositories.iter().filter(|r| r.online == Some(false)).map(|r| r.name.clone()).collect(),
        }
    }
}

/// Un certificat est annoncé tant de jours avant sa fin.
const CERT_DAYS: u64 = 30;

/// Certificat présenté par une page web.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CertReading {
    /// Date de la lecture.
    pub at: u64,
    pub expires: u64,
    /// Page lue : une fiche peut changer d'adresse.
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertState {
    Good,
    Soon,
    Expired,
}

impl CertReading {
    pub fn state(&self, now: u64) -> CertState {
        match self.expires {
            e if e <= now => CertState::Expired,
            e if e < now + CERT_DAYS * 86_400 => CertState::Soon,
            _ => CertState::Good,
        }
    }
}

/// « expire le 12/03/2027, dans 70 jours ».
pub fn cert_text(c: &CertReading, now: u64) -> String {
    let [y, m, d, ..] = crate::multiping::local_parts(c.expires);
    let day = crate::lang::date(y.into(), m.into(), d.into());
    match c.expires.saturating_sub(now) / 86_400 {
        _ if c.expires <= now => tr!("expiré depuis le {day}", day = day),
        0 => tr!("expire le {day}, dans moins d'un jour", day = day),
        n => trn!("expire le {day}, dans {} jour(s)", n, day = day),
    }
}

/// Dernier relevé d'une fiche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct Reading {
    /// Dernière lecture réussie et son contenu.
    pub ok: Option<(u64, Content)>,
    /// Lecture ratée depuis : les données affichées datent.
    pub failed: Option<(u64, String)>,
    pub cert: Option<CertReading>,
}

/// Forme enregistrée. La santé a son champ à part : avant la 0.19.0, `ok` refuse un contenu
/// inconnu, et le fichier entier serait illisible.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    ok: Option<(u64, Content)>,
    failed: Option<(u64, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    health: Option<(u64, Content)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cert: Option<CertReading>,
}

impl From<Stored> for Reading {
    fn from(s: Stored) -> Self {
        Self { ok: s.ok.or(s.health), failed: s.failed, cert: s.cert }
    }
}

impl From<Reading> for Stored {
    fn from(r: Reading) -> Self {
        let (health, ok) = if matches!(r.ok, Some((_, Content::Health { .. }))) { (r.ok, None) } else { (None, r.ok) };
        Self { ok, failed: r.failed, health, cert: r.cert }
    }
}

pub type Readings = BTreeMap<Uuid, Reading>;

pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name(FILE)
}

/// Relevés enregistrés ; vide si le fichier n'existe pas encore.
pub fn load(path: &Path) -> Result<Readings> {
    match std::fs::read(path) {
        Ok(raw) => serde_json::from_slice(&crate::sealed::decode(path, raw)?).with_context(|| tr!("JSON invalide dans {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Readings::new()),
        Err(e) => Err(e).with_context(|| tr!("lecture de {}", path.display())),
    }
}

pub fn save(path: &Path, r: &Readings) -> Result<()> {
    crate::store::write_durable(&path.with_extension("json.tmp"), path, &crate::sealed::encode(path, &serde_json::to_vec(r)?)?)
}

/// `il y a 3 h`, à la minute près.
pub fn age(now: u64, at: u64) -> String {
    match now.saturating_sub(at) {
        s if s < 60 => tr!("à l'instant").into(),
        s if s < 3600 => tr!("il y a {} min", s / 60),
        s if s < 86_400 => tr!("il y a {} h", s / 3600),
        s if s < 2 * 86_400 => tr!("hier").into(),
        s => tr!("il y a {} jours", s / 86_400),
    }
}

/// Dossier du client auquel appartient `folder`, sur `level` niveaux au plus.
pub fn client_of(folder: &str, level: u8) -> &str {
    let end = folder.match_indices('/').nth(usize::from(level.max(1)) - 1).map_or(folder.len(), |(i, _)| i);
    &folder[..end]
}

/// Niveau des dossiers de client : 2 quand la plupart des fiches sont rangées sous un
/// dossier qui n'en contient aucune lui-même (« Clients/Acme »), sinon 1.
pub fn guess_level(db: &Database) -> u8 {
    let direct: std::collections::BTreeSet<&str> = db.entries.iter().map(|e| e.folder.as_str()).filter(|f| !f.contains('/')).collect();
    let nested = |e: &&Entry| e.folder.contains('/') && !direct.contains(client_of(&e.folder, 1));
    let filed = db.entries.iter().filter(|e| !e.folder.is_empty()).count();
    1 + u8::from(db.entries.iter().filter(nested).count() * 2 > filed)
}

/// Fiches de chaque client, dossiers triés sans casse ; les fiches sans dossier à la fin.
pub fn clients(db: &Database, level: u8) -> Vec<(String, Vec<Uuid>)> {
    let level = if level == 0 { guess_level(db) } else { level };
    let mut map: BTreeMap<(bool, String), (String, Vec<Uuid>)> = BTreeMap::new();
    for e in &db.entries {
        let c = client_of(&e.folder, level);
        map.entry((c.is_empty(), c.to_lowercase())).or_insert_with(|| (c.to_string(), Vec::new())).1.push(e.id);
    }
    map.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    fn db(folders: &[&str]) -> Database {
        let mut db = Database::default();
        for (i, f) in folders.iter().enumerate() {
            db.upsert(Entry { folder: (*f).into(), ..Entry::new(format!("e{i}"), Protocol::Ssh) });
        }
        db
    }

    #[test]
    fn clients_from_folders() {
        let names = |db: &Database, level| clients(db, level).into_iter().map(|(n, ids)| (n, ids.len())).collect::<Vec<_>>();
        let nested = db(&["Clients/Zeta", "Clients/acme/Paris", "Clients/acme", "Interne", ""]);
        assert_eq!(guess_level(&nested), 2);
        let want = [("Clients/acme", 2), ("Clients/Zeta", 1), ("Interne", 1), ("", 1)].map(|(n, c)| (n.to_string(), c));
        assert_eq!(names(&nested, 0), want);
        assert_eq!(names(&nested, 1)[0], ("Clients".into(), 3), "choix explicite");
        let flat = db(&["Acme", "Acme/Paris", "Beta", "Beta/Lyon", "Beta/Nice"]);
        assert_eq!(names(&flat, 0), [("Acme".to_string(), 2), ("Beta".to_string(), 3)]);
        assert!(clients(&Database::default(), 0).is_empty());
    }

    #[test]
    fn ages() {
        let ages = [0, 59, 60, 3599, 3600, 86_399, 86_400, 172_800].map(|s| age(1_000_000, 1_000_000 - s));
        let want = ["à l'instant", "à l'instant", "il y a 1 min", "il y a 59 min", "il y a 1 h", "il y a 23 h", "hier", "il y a 2 jours"];
        assert_eq!(ages, want);
        assert_eq!(age(10, 20), "à l'instant", "horloge reculée");
    }

    #[test]
    fn readings_survive_a_restart_and_a_broken_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_for(&dir.path().join("data.json"));
        assert!(load(&path).unwrap().is_empty());
        let content = Content::Backups { jobs: 2, failed: vec!["Nuit".into()], warnings: vec![], unknown: 0, repositories_down: vec![] };
        let r = Readings::from([(Uuid::from_u128(1), Reading { ok: Some((5, content)), failed: Some((9, "délai".into())), cert: None })]);
        save(&path, &r).unwrap();
        assert_eq!(load(&path).unwrap(), r);
        std::fs::write(&path, "{").unwrap();
        assert!(load(&path).is_err());
    }

    /// La 0.18.2 ne connaît pas la santé : elle doit relire le fichier, sans perdre les autres relevés.
    #[test]
    fn health_does_not_break_an_older_version() {
        let health = Content::Health { model: "M".into(), serial: "S".into(), problems: vec![], warnings: vec![], unknown: 0, ok: 3 };
        let cert = Some(CertReading { at: 6, expires: 7, url: "https://a".into() });
        let r = Reading { ok: Some((5, health)), failed: None, cert };
        let json = serde_json::to_value(&r).unwrap();
        assert!(json["ok"].is_null() && json["health"][0] == 5, "{json}");
        assert_eq!(serde_json::from_value::<Reading>(json).unwrap(), r);
    }

    #[test]
    fn certificates_are_announced_a_month_before() {
        let now = 1_773_576_000;
        let cert = |expires| CertReading { at: now, expires, url: String::new() };
        let day = 86_400;
        assert_eq!(cert(now + 31 * day).state(now), CertState::Good);
        assert_eq!(cert(now + 29 * day).state(now), CertState::Soon);
        assert_eq!(cert(now).state(now), CertState::Expired);
        assert_eq!(cert_text(&cert(now + 29 * day + 5), now), "expire le 13/04/2026, dans 29 jours");
        assert_eq!(cert_text(&cert(now + day + 5), now), "expire le 16/03/2026, dans 1 jour");
        assert_eq!(cert_text(&cert(now + 60), now), "expire le 15/03/2026, dans moins d'un jour");
        assert_eq!(cert_text(&cert(now - 2 * day), now), "expiré depuis le 13/03/2026");
    }

    /// Une machine éteinte n'est pas une panne ; un état inconnu n'est pas « éteinte ».
    #[test]
    fn machines_and_jobs_are_sorted_by_state() {
        let vm = |name: &str, power, template| crate::hyper::Vm { power, template, ..crate::hyper::tests::vm(name, &[]) };
        let inv = Inventory {
            vms: vec![vm("a", Power::On, false), vm("b", Power::Off, false), vm("c", Power::Unknown, false), vm("d", Power::Off, true)],
            ..Default::default()
        };
        let want = Content::Machines { on: 1, stopped: vec!["b".into()], other: vec!["c".into()], nodes_down: vec![] };
        assert_eq!(Content::from(&inv), want, "un modèle n'est pas une machine éteinte");
    }
}
