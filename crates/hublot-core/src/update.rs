//! Nouvelle version publiée : lecture de la réponse de GitHub et comparaison.

use anyhow::{Context, Result};
use serde::Deserialize;

/// Version publiée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Numéro sans le « v ».
    pub version: String,
    /// Nouveautés, sans la mise en forme Markdown.
    pub notes: String,
}

fn parts(v: &str) -> Option<[u32; 3]> {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|n| n.parse().ok());
    let out = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(out)
}

/// `other` est-elle plus récente que `current` ? Un numéro illisible ne l'est jamais.
pub fn is_newer(other: &str, current: &str) -> bool {
    matches!((parts(other), parts(current)), (Some(o), Some(c)) if o > c)
}

/// Lit la réponse de `/releases/latest`.
pub fn parse(json: &str) -> Result<Release> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        #[serde(default)]
        body: Option<String>,
    }
    let l: Latest = serde_json::from_str(json).context("réponse de GitHub illisible")?;
    parts(&l.tag_name).context("numéro de version illisible")?;
    Ok(Release { version: l.tag_name.trim().trim_start_matches('v').to_string(), notes: plain(&l.body.unwrap_or_default()) })
}

/// Markdown simple → texte lisible.
fn plain(md: &str) -> String {
    let line = |l: &str| {
        let l = l.trim_end().replace("**", "").replace('`', "");
        match l.strip_prefix("- ") {
            Some(rest) => format!("• {rest}"),
            None => l.trim_start_matches('#').trim_start().to_string(),
        }
    };
    md.lines().map(line).collect::<Vec<_>>().join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_les_numeros_et_pas_les_lettres() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.8.0"));
        assert!(!is_newer("0.8.0", "0.8.0"));
        assert!(!is_newer("0.7.9", "0.8.0"));
        for odd in ["", "0.9", "0.9.0.1", "0.9.0-beta", "demain"] {
            assert!(!is_newer(odd, "0.8.0"), "{odd}");
        }
    }

    #[test]
    fn lit_la_reponse_de_github() {
        let r = parse("{\"tag_name\":\"v0.9.0\",\"body\":\"## Titre\\r\\n- **Un** `deux`\\r\\n\",\"id\":1}").unwrap();
        assert_eq!(r, Release { version: "0.9.0".into(), notes: "Titre\n• Un deux".into() });
        assert_eq!(parse("{\"tag_name\":\"v0.9.0\",\"body\":null}").unwrap().notes, "");
        assert!(parse("{\"message\":\"Not Found\"}").is_err());
        assert!(parse("<html>").is_err());
    }
}
