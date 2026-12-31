//! Contrôle des tables de langue : rien d'oublié, rien de trop, et des valeurs à leur place.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::lang::Lang;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let path = f.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("lang.rs") && !path.ends_with("lang_tests.rs") {
            out.push(path);
        }
    }
}

/// Texte entre guillemets en tête de `s`, et la suite.
fn literal(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start().strip_prefix('"')?;
    let mut end = 0;
    let bytes = s.as_bytes();
    while bytes[end] != b'"' {
        end += 1 + usize::from(bytes[end] == b'\\');
    }
    let mut out = String::new();
    let mut raw = s[..end].chars();
    while let Some(c) = raw.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match raw.next().unwrap() {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            // Ligne poursuivie : les espaces qui la commencent ne comptent pas.
            '\n' => raw = raw.as_str().trim_start().chars(),
            '\r' => raw = raw.as_str().trim_start().chars(),
            'u' => {
                let (hex, rest) = raw.as_str()[1..].split_once('}').unwrap();
                out.push(char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap());
                raw = rest.chars();
            }
            c => out.push(c),
        }
    }
    Some((out, &s[end + 1..]))
}

/// Tous les textes que le code demande à traduire.
fn keys() -> BTreeSet<String> {
    let mut files = Vec::new();
    for name in ["hublot", "hublot-core"] {
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name).join("src"), &mut files);
    }
    let mut out = BTreeSet::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for (i, _) in text.match_indices("!(") {
            let name = text[..i].rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap();
            let rest = &text[i + 2..];
            let found = match name {
                "tr" | "trn" | "msg" => literal(rest),
                "page" => literal(rest).and_then(|(_, r)| literal(r.trim_start_matches([',', ' ']))),
                _ => None,
            };
            out.extend(found.map(|(t, _)| t));
        }
    }
    out
}

fn table(l: Lang) -> BTreeMap<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("lang").join(l.code()).with_extension("json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// Valeurs attendues par un modèle : `{}` devient son rang.
fn holes(text: &str) -> BTreeSet<String> {
    let text = text.replace("{{", "").replace("}}", "");
    let mut next = 0;
    let mut out = BTreeSet::new();
    for part in text.split('{').skip(1) {
        let name = part.split('}').next().unwrap();
        out.insert(if name.is_empty() { (next, next += 1).0.to_string() } else { name.to_string() });
    }
    out
}

fn forms(text: &str) -> Vec<usize> {
    let choice = |p: &str| p.split_once(')').map(|(inside, _)| inside.matches('|').count() + 1);
    text.split('(').skip(1).filter_map(choice).filter(|n| *n > 1).collect()
}

fn others() -> impl Iterator<Item = Lang> {
    Lang::ALL.into_iter().filter(|l| *l != Lang::Fr)
}

#[test]
fn tables_completes() {
    let keys = keys();
    assert!(keys.len() > 1800, "{} textes trouvés dans le code", keys.len());
    let mut wrong = Vec::new();
    for l in others() {
        let t = table(l);
        wrong.extend(keys.iter().filter(|k| !t.contains_key(*k)).map(|k| format!("{} : manque {k:?}", l.code())));
        wrong.extend(t.keys().filter(|k| !keys.contains(*k)).map(|k| format!("{} : inutile {k:?}", l.code())));
    }
    assert!(wrong.is_empty(), "{} écarts\n{}", wrong.len(), wrong[..wrong.len().min(30)].join("\n"));
}

#[test]
fn valeurs_et_formes_respectees() {
    let mut wrong = Vec::new();
    for l in others() {
        for (k, v) in table(l) {
            let edges = |s: &str| (s.len() - s.trim_start().len(), s.len() - s.trim_end().len());
            let want = match l {
                Lang::Ru => 3,
                Lang::Ja | Lang::Zh => 0,
                _ => 2,
            };
            if v.trim().is_empty() || holes(&k) != holes(&v) || edges(&k) != edges(&v) || forms(&v).iter().any(|n| *n != want) {
                wrong.push(format!("{} : {k:?} → {v:?}", l.code()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} textes\n{}", wrong.len(), wrong[..wrong.len().min(30)].join("\n"));
}

/// Une écriture inconnue des langues choisies trahit un texte oublié ou collé dans la mauvaise table.
#[test]
fn chaque_table_dans_son_ecriture() {
    let share = |t: &BTreeMap<String, String>, wanted: fn(char) -> bool| {
        let long: Vec<_> = t.values().filter(|v| v.chars().filter(|c| c.is_alphabetic()).count() > 12).collect();
        let good = long.iter().filter(|v| v.chars().any(wanted)).count();
        (long.len(), long.len() - good)
    };
    for (l, wanted) in [
        (Lang::Ru, (|c| ('а'..='я').contains(&c)) as fn(char) -> bool),
        (Lang::Ja, |c| ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c)),
        (Lang::Zh, |c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
    ] {
        let (n, foreign) = share(&table(l), wanted);
        // Noms de produits et formats techniques restent tels quels.
        assert!(foreign * 25 <= n, "{} : {foreign} textes sur {n} dans une autre écriture", l.code());
    }
    for l in others() {
        let same: Vec<_> = table(l).into_iter().filter(|(k, v)| k == v && k.split(' ').filter(|w| w.len() > 3).count() > 3).collect();
        assert!(same.is_empty(), "{} : resté en français {same:?}", l.code());
    }
}
