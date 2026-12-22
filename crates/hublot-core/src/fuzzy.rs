//! Recherche floue : les caractères de la requête doivent apparaître dans
//! l'ordre dans le texte. Insensible à la casse et aux accents.

const MATCH: i32 = 16;
const START_BONUS: i32 = 24;
const WORD_BONUS: i32 = 12;
const CONSECUTIVE_BONUS: i32 = 16;
const LEADING_GAP_MAX: i32 = 8;

/// Minuscule sans accent (é → e, Ç → c...).
fn fold(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
        'ý' | 'ÿ' => 'y',
        'š' | 'ś' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ł' => 'l',
        'ř' => 'r',
        'ď' => 'd',
        'ť' => 't',
        _ => c,
    }
}

/// `text` contient-il `query`, sans tenir compte de la casse ni des accents ?
pub fn contains(query: &str, text: &str) -> bool {
    let plain = |s: &str| s.trim().chars().map(fold).collect::<String>();
    plain(text).contains(&plain(query))
}

/// Début de mot : après un séparateur, une transition minuscule → Majuscule
/// ou une frontière chiffre/lettre.
fn is_word_start(prev: Option<char>, c: char) -> bool {
    let Some(p) = prev else { return true };
    matches!(p, ' ' | '-' | '_' | '/' | '.' | '\\')
        || (p.is_lowercase() && c.is_uppercase())
        || (p.is_alphanumeric() && c.is_alphanumeric() && p.is_numeric() != c.is_numeric())
}

/// Score de `query` dans `text`, ou `None` si la requête n'est pas une
/// sous-séquence du texte. Plus le score est élevé, meilleure est la
/// correspondance. Une requête vide donne `Some(0)`.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).map(fold).collect();
    if q.is_empty() {
        return Some(0);
    }
    let mut t = Vec::new();
    let mut bonus = Vec::new();
    let mut prev = None;
    for (i, c) in text.chars().enumerate() {
        t.push(fold(c));
        bonus.push(if i == 0 {
            START_BONUS
        } else if is_word_start(prev, c) {
            WORD_BONUS
        } else {
            0
        });
        prev = Some(c);
    }
    if q.len() > t.len() {
        return None;
    }

    // best[j] : meilleur score avec le caractère courant de la requête placé en j.
    let mut best: Vec<Option<i32>> =
        t.iter().enumerate().map(|(j, &c)| (c == q[0]).then(|| MATCH + bonus[j] - (j as i32).min(LEADING_GAP_MAX))).collect();
    for &qc in &q[1..] {
        let mut next = vec![None; t.len()];
        // max sur k < j - 1 de best[k] + k (pénalité de trou = j - k - 1).
        let mut gap_best: Option<i32> = None;
        for j in 1..t.len() {
            if j >= 2 {
                if let Some(v) = best[j - 2] {
                    let cand = v + (j as i32 - 2);
                    gap_best = Some(gap_best.map_or(cand, |g| g.max(cand)));
                }
            }
            if t[j] != qc {
                continue;
            }
            let consecutive = best[j - 1].map(|v| v + CONSECUTIVE_BONUS);
            let gapped = gap_best.map(|g| g - j as i32 + 1);
            let prev = match (consecutive, gapped) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            next[j] = prev.map(|p| p + MATCH + bonus[j]);
        }
        best = next;
    }
    best.into_iter().flatten().max()
}

/// Garde les éléments qui correspondent, triés par score décroissant ;
/// à score égal, l'ordre d'origine est conservé.
pub fn rank<'a, T>(query: &str, items: &'a [T], key: impl Fn(&T) -> String) -> Vec<(&'a T, i32)> {
    let mut out: Vec<(&'a T, i32)> = items.iter().filter_map(|it| score(query, &key(it)).map(|s| (it, s))).collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_matches() {
        assert!(score("srvad", "SRV-AD01").is_some());
        assert!(score("ad01", "SRV-AD01").is_some());
        assert!(score("s a d", "SRV-AD01").is_some());
    }

    #[test]
    fn no_match_returns_none() {
        assert_eq!(score("xyz", "SRV-AD01"), None);
        assert_eq!(score("das", "SRV-AD01"), None);
        assert_eq!(score("a", ""), None);
    }

    #[test]
    fn prefix_beats_middle() {
        let prefix = score("ad", "adserver").unwrap();
        let middle = score("ad", "srvbadge").unwrap();
        assert!(prefix > middle, "{prefix} <= {middle}");
        let word = score("ad", "srv-ad").unwrap();
        assert!(word > middle, "{word} <= {middle}");
    }

    #[test]
    fn case_and_accents_ignored() {
        assert!(contains("regie", "Régie du lundi") && !contains("regie", "SRV-EXCH messagerie x"));
        assert!(score("ecole", "École").is_some());
        assert!(score("ÉCOLE", "ecole").is_some());
        assert!(score("garcon", "Garçon à Noël").is_some());
        assert!(score("noel", "Garçon à Noël").is_some());
        assert_eq!(score("ecole", "École"), score("ecole", "ecole"));
    }

    #[test]
    fn empty_and_single_char_queries() {
        assert_eq!(score("", "abc"), Some(0));
        assert_eq!(score("   ", ""), Some(0));
        assert!(score("a", "abc").is_some());
        assert!(score("é", "e").is_some());
        let items = ["zeta", "alpha", "beta"];
        let all = rank("", &items, |s| s.to_string());
        assert_eq!(all.iter().map(|(s, _)| **s).collect::<Vec<_>>(), items);
        let none: [&str; 0] = [];
        assert!(rank("a", &none, |s| s.to_string()).is_empty());
        let a = rank("a", &items, |s| s.to_string());
        assert_eq!(a.len(), 3);
        assert_eq!(*a[0].0, "alpha");
        // Ordre stable à score égal.
        let same = ["x1", "x2", "x3"];
        let r = rank("x", &same, |s| s.to_string());
        assert_eq!(r.iter().map(|(s, _)| **s).collect::<Vec<_>>(), same);
    }

    #[test]
    fn rank_prefers_prefix_match() {
        let items = ["srv-px", "backup", "proxmox-01"];
        let r = rank("prox", &items, |s| s.to_string());
        assert_eq!(*r[0].0, "proxmox-01");
        assert!(r.iter().all(|(s, _)| **s != "backup"));
        let r = rank("px", &items, |s| s.to_string());
        assert_eq!(r.len(), 2);
    }
}
