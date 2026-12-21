//! Export XML de Remote Desktop Manager. Les enveloppes varient selon les
//! versions (`ArrayOfConnection`, `RDMExport/Connections`…) : on prend tout
//! élément `Connection`, où qu'il soit.

use anyhow::{bail, Result};
use roxmltree::{Document, Node};

use super::{ImportResult, Raw};

pub fn parse_rdm_xml(text: &str) -> Result<ImportResult> {
    let doc = match Document::parse(text.trim_start_matches('\u{feff}')) {
        Ok(d) => d,
        Err(e) => bail!("XML invalide : ce fichier n'est pas un export Remote Desktop Manager lisible ({e})"),
    };
    let connections: Vec<Node> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Connection"))
        .collect();
    if connections.is_empty() {
        bail!("aucune connexion trouvée : ce fichier XML n'est pas un export Remote Desktop Manager");
    }
    let mut out = ImportResult::default();
    for c in connections {
        let f = |names: &[&str]| field(c, names).unwrap_or_default();
        let password = field_with(c, &["Password"], false);
        let encrypted_password = password.is_none() && field(c, &["SafePassword"]).is_some();
        // Sans `ConnectionType`, RDM considère l'entrée comme du RDP (valeur
        // par défaut omise à l'export).
        let kind = field(c, &["ConnectionType"]).unwrap_or_else(|| "RDPConfigured".into());
        Raw {
            name: f(&["Name"]),
            kind,
            folder: f(&["Group"]),
            host: f(&["Url", "Host", "HostName", "WebBrowserUrl"]),
            port: f(&["Port"]),
            username: f(&["UserName", "Username"]),
            domain: f(&["Domain"]),
            notes: f(&["Description", "Notes"]),
            favorite: ["IsFavorite", "Favorite"]
                .iter()
                .any(|n| field(c, &[n]).is_some_and(|v| v.eq_ignore_ascii_case("true"))),
            password,
            encrypted_password,
        }
        .push_into(&mut out);
    }
    Ok(out)
}

/// Première valeur non vide parmi `names` : d'abord dans les enfants directs
/// de la connexion, puis dans ses sous-éléments (`RDP`, `Terminal`, `VNC`…),
/// sans jamais descendre dans une autre `Connection`.
fn field(conn: Node, names: &[&str]) -> Option<String> {
    field_with(conn, names, true)
}

/// Recherche d'un champ ; `trim = false` pour les mots de passe, dont les
/// espaces en bordure comptent.
fn field_with(conn: Node, names: &[&str], trim: bool) -> Option<String> {
    let is_named = |n: &Node| n.is_element() && names.iter().any(|w| n.tag_name().name().eq_ignore_ascii_case(w));
    let text = |n: Node| n.text().map(|t| if trim { t.trim() } else { t }).filter(|t| !t.is_empty()).map(str::to_owned);
    for name in names {
        if let Some(v) = conn
            .children()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name))
            .find_map(text)
        {
            return Some(v);
        }
    }
    let mut stack: Vec<Node> = conn.children().filter(|n| n.is_element()).collect();
    stack.reverse();
    while let Some(n) = stack.pop() {
        if n.tag_name().name().eq_ignore_ascii_case("Connection") {
            continue;
        }
        if is_named(&n) {
            if let Some(v) = text(n) {
                return Some(v);
            }
        }
        let mut kids: Vec<Node> = n.children().filter(|k| k.is_element()).collect();
        kids.reverse();
        stack.extend(kids);
    }
    None
}
