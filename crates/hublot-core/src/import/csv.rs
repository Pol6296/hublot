//! Import CSV : une ligne d'en-tête, colonnes reconnues par alias.

use anyhow::{bail, Context, Result};

use super::{ImportResult, Raw};

const NAME: &[&str] = &["name", "nom"];
const FOLDER: &[&str] = &["group", "folder", "dossier", "groupe"];
const HOST: &[&str] = &["host", "url", "hôte", "hote", "hostname"];
const PORT: &[&str] = &["port"];
const USER: &[&str] = &["username", "user", "utilisateur"];
const DOMAIN: &[&str] = &["domain", "domaine"];
const PASSWORD: &[&str] = &["password", "mot de passe"];
const NOTES: &[&str] = &["description", "notes"];
const KIND: &[&str] = &["connectiontype", "type", "protocol", "protocole"];

pub fn parse_csv(text: &str) -> Result<ImportResult> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or_default();
    let delimiter = if first.matches(';').count() > first.matches(',').count() { b';' } else { b',' };
    let mut reader = ::csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .context("CSV illisible")?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let col = |aliases: &[&str]| headers.iter().position(|h| aliases.contains(&h.as_str()));
    let (Some(name), Some(host)) = (col(NAME), col(HOST)) else {
        bail!("CSV non reconnu : il faut au moins les colonnes « Name » (ou « Nom ») et « Host » (ou « Url »)");
    };
    let (folder, port, user, domain, password, notes, kind) =
        (col(FOLDER), col(PORT), col(USER), col(DOMAIN), col(PASSWORD), col(NOTES), col(KIND));

    let mut out = ImportResult::default();
    for (i, record) in reader.records().enumerate() {
        let record = record.with_context(|| format!("CSV illisible à la ligne {}", i + 2))?;
        let get = |c: Option<usize>| c.and_then(|c| record.get(c)).unwrap_or_default().trim().to_string();
        if record.iter().all(|f| f.trim().is_empty()) {
            continue;
        }
        let kind = get(kind);
        Raw {
            name: get(Some(name)),
            kind: if kind.is_empty() { "RDP".into() } else { kind },
            folder: get(folder),
            host: get(Some(host)),
            port: get(port),
            username: get(user),
            domain: get(domain),
            notes: get(notes),
            favorite: false,
            // Le mot de passe est repris tel quel : ses espaces en bordure comptent.
            password: Some(password.and_then(|c| record.get(c)).unwrap_or_default().to_string()),
            encrypted_password: false,
            rdp: None,
        }
        .push_into(&mut out);
    }
    Ok(out)
}
