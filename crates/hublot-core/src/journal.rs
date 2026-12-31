//! Journal des connexions : `journal.jsonl`, à côté du carnet. Une ligne au
//! début d'une connexion, une à la fin, jamais réécrites. Aucun mot de passe.
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::Entry;
use crate::netscan::csv_text;

pub const FILE: &str = "journal.jsonl";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: Uuid,
    pub start: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u64>,
    pub entry: Uuid,
    pub name: String,
    pub folder: String,
    pub kind: String,
    pub host: String,
    /// Compte utilisé sur la machine distante.
    pub account: String,
    /// Session Windows de la personne qui s'est connectée.
    pub windows_user: String,
    /// Ouverte hors de Hublot : sa fin n'est pas toujours connue.
    #[serde(default)]
    pub external: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Line {
    Start(Record),
    End { id: Uuid, at: u64 },
}

impl Record {
    pub fn new(e: &Entry, external: bool) -> Self {
        Self {
            id: Uuid::new_v4(),
            start: crate::store::now_secs(),
            end: None,
            entry: e.id,
            name: e.name.clone(),
            folder: e.folder.clone(),
            kind: e.type_label().into(),
            host: e.host.clone(),
            account: e.full_username(),
            windows_user: std::env::var("USERNAME").unwrap_or_default(),
            external,
        }
    }

    pub fn seconds(&self) -> Option<u64> {
        self.end.map(|e| e.saturating_sub(self.start))
    }
}

/// Journal rangé à côté du carnet.
pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name(FILE)
}

/// Écriture en cours : une conversion du journal ne doit pas perdre une ligne.
pub(crate) fn lock() -> std::sync::MutexGuard<'static, ()> {
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    WRITING.lock().unwrap_or_else(|e| e.into_inner())
}

fn append(path: &Path, line: &Line) -> Result<()> {
    let _writing = lock();
    let mut text = crate::sealed::encode_line(path, &serde_json::to_string(line)?)?;
    text.push('\n');
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).with_context(|| tr!("écriture de {}", path.display()))?;
    Ok(f.write_all(text.as_bytes())?)
}

pub fn begin(path: &Path, r: &Record) -> Result<()> {
    append(path, &Line::Start(r.clone()))
}

pub fn end(path: &Path, id: Uuid) -> Result<()> {
    append(path, &Line::End { id, at: crate::store::now_secs() })
}

/// Connexions du journal, la plus récente d'abord. Une ligne abîmée est ignorée.
pub fn parse(text: &str) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    let mut at: HashMap<Uuid, usize> = HashMap::new();
    for line in text.lines() {
        match serde_json::from_str(line) {
            Ok(Line::Start(r)) => {
                at.insert(r.id, out.len());
                out.push(r);
            }
            Ok(Line::End { id, at: when }) => {
                if let Some(r) = at.get(&id).and_then(|i| out.get_mut(*i)) {
                    r.end = Some(when);
                }
            }
            Err(_) => {}
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.start));
    out
}

/// Lit le journal ; vide s'il n'existe pas encore.
pub fn load(path: &Path) -> Result<Vec<Record>> {
    match std::fs::read(path) {
        Ok(raw) => Ok(parse(&crate::sealed::decode_lines(path, &String::from_utf8_lossy(&raw)))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| tr!("lecture de {}", path.display())),
    }
}

/// La connexion est-elle dans ce dossier ou un de ses sous-dossiers ?
pub fn in_folder(r: &Record, folder: &str) -> bool {
    folder.is_empty() || r.folder == folder || r.folder.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// `H:MM:SS`.
pub fn duration(seconds: u64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

pub fn to_csv<'a>(records: impl IntoIterator<Item = &'a Record>) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    w.write_record([
        tr!("Dossier"),
        tr!("Connexion"),
        tr!("Type"),
        tr!("Adresse"),
        tr!("Compte"),
        tr!("Utilisateur Windows"),
        tr!("Début"),
        tr!("Fin"),
        tr!("Durée"),
    ])?;
    for r in records {
        w.write_record([
            csv_text(&r.folder),
            csv_text(&r.name),
            r.kind.clone(),
            csv_text(&r.host),
            csv_text(&r.account),
            csv_text(&r.windows_user),
            crate::multiping::fmt_local(r.start),
            r.end.map(crate::multiping::fmt_local).unwrap_or_default(),
            r.seconds().map(duration).unwrap_or_default(),
        ])?;
    }
    Ok(String::from_utf8(w.into_inner()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    fn record(name: &str, folder: &str) -> Record {
        let e = Entry { folder: folder.into(), host: "10.0.0.1".into(), username: "adm".into(), ..Entry::new(name, Protocol::Rdp) };
        Record::new(&e, false)
    }

    #[test]
    fn begin_then_end_gives_a_duration() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_for(&dir.path().join("data.json"));
        assert!(load(&path).unwrap().is_empty());
        let (a, b) = (Record { start: 100, ..record("a", "X") }, Record { start: 200, ..record("b", "X/Y") });
        begin(&path, &a).unwrap();
        begin(&path, &b).unwrap();
        end(&path, a.id).unwrap();
        let all = load(&path).unwrap();
        assert_eq!(all.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(all[0].seconds(), None);
        assert!(all[1].seconds().unwrap() > 0);
    }

    #[test]
    fn broken_lines_are_skipped() {
        let r = record("a", "");
        let good = serde_json::to_string(&Line::Start(r.clone())).unwrap();
        assert_eq!(parse(&format!("{{\"start\":{{\"id\n{good}\n\nnon")), [r]);
    }

    #[test]
    fn folder_filter_and_csv() {
        let r = Record { start: 1000, end: Some(4661), ..record("=calc", "Clients/Acme/Paris") };
        assert!(in_folder(&r, "") && in_folder(&r, "Clients/Acme") && in_folder(&r, "Clients/Acme/Paris"));
        assert!(!in_folder(&r, "Clients/Acm") && !in_folder(&r, "Paris"));
        let csv = to_csv([&r]).unwrap();
        let line = csv.lines().nth(1).unwrap();
        assert!(line.starts_with("Clients/Acme/Paris;'=calc;RDP;10.0.0.1;adm;"), "{line}");
        assert!(line.ends_with(";1:01:01"), "{line}");
    }
}
