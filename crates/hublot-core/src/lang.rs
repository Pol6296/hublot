//! Langue de l'interface. Le texte français écrit dans le code sert de clé : une table par langue
//! (`lang/*.json`) donne sa traduction, et un texte absent reste en français.
//!
//! - `tr!("Fermer")` : texte fixe ; `tr!("Compte {}", nom)` : avec des valeurs.
//! - `trn!("{} fiche(s)", n)` : avec l'accord au nombre. Une traduction écrit ses formes entre
//!   parenthèses, « (record|records) », ou trois en russe « (запись|записи|записей) ».
//! - `msg!("Fermer")` : texte rangé dans une constante, à traduire par `tr` au moment de l'afficher.
//!
//! Le journal technique, les fichiers et les valeurs enregistrées restent en français.
use std::collections::HashMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Fr,
    En,
    De,
    Es,
    Pt,
    Ru,
    Ja,
    Zh,
}

impl Lang {
    pub const ALL: [Lang; 8] = [Lang::Fr, Lang::En, Lang::De, Lang::Es, Lang::Pt, Lang::Ru, Lang::Ja, Lang::Zh];

    pub fn code(self) -> &'static str {
        ["fr", "en", "de", "es", "pt", "ru", "ja", "zh"][self as usize]
    }

    /// Nom de la langue dans cette langue.
    pub fn name(self) -> &'static str {
        ["Français", "English", "Deutsch", "Español", "Português (Brasil)", "Русский", "日本語", "简体中文"][self as usize]
    }

    /// « pt-BR », « zh_CN », « de »…
    pub fn from_code(code: &str) -> Option<Lang> {
        let short = code.trim().split(['-', '_']).next()?.to_ascii_lowercase();
        Self::ALL.into_iter().find(|l| l.code() == short)
    }

    pub fn table(self) -> &'static Table {
        static TABLES: [OnceLock<Table>; 8] = [const { OnceLock::new() }; 8];
        let json = match self {
            Lang::Fr => return EMPTY.get_or_init(Table::new),
            Lang::En => include_str!("../lang/en.json"),
            Lang::De => include_str!("../lang/de.json"),
            Lang::Es => include_str!("../lang/es.json"),
            Lang::Pt => include_str!("../lang/pt.json"),
            Lang::Ru => include_str!("../lang/ru.json"),
            Lang::Ja => include_str!("../lang/ja.json"),
            Lang::Zh => include_str!("../lang/zh.json"),
        };
        TABLES[self as usize].get_or_init(|| {
            let texts: HashMap<String, String> = serde_json::from_str(json).expect("table de langue valide");
            // Une table chargée le reste : ses textes vivent autant que le programme.
            texts.into_iter().map(|(k, v)| (&*k.leak(), &*v.leak())).collect()
        })
    }

    /// Rang de la forme à employer pour `n`.
    fn form(self, n: u64) -> usize {
        match self {
            Lang::Fr | Lang::Pt => (n > 1) as usize,
            Lang::En | Lang::De | Lang::Es => (n != 1) as usize,
            Lang::Ru => match (n % 10, n % 100) {
                (1, r) if r != 11 => 0,
                (2..=4, r) if !(12..=14).contains(&r) => 1,
                _ => 2,
            },
            Lang::Ja | Lang::Zh => 0,
        }
    }
}

pub type Table = HashMap<&'static str, &'static str>;
static EMPTY: OnceLock<Table> = OnceLock::new();
static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static HERE: std::cell::Cell<Option<Lang>> = const { std::cell::Cell::new(None) };
}

pub fn current() -> Lang {
    HERE.get().unwrap_or_else(|| Lang::ALL[CURRENT.load(Relaxed) as usize])
}

/// Exécute `f` dans une langue, pour ce fil seulement : les essais tournent côte à côte.
pub fn with<T>(lang: Lang, f: impl FnOnce() -> T) -> T {
    let before = HERE.replace(Some(lang));
    let out = f();
    HERE.set(before);
    out
}

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Relaxed);
}

/// Traduction d'un texte entier ; à défaut, le texte lui-même.
pub fn tr(text: &str) -> &str {
    match current() {
        Lang::Fr => text,
        l => l.table().get(text).copied().unwrap_or(text),
    }
}

/// Remplit un modèle : `{}` et `{0}` par rang, `{nom}` par nom, `{{` et `}}` pour une accolade.
/// Les « (un|plusieurs) » s'accordent au nombre le plus proche avant eux, ou à défaut après ;
/// les « (s) » aussi, si `count` : sinon, ce sont des parenthèses ordinaires.
pub fn fill(text: &str, args: &[(&str, &dyn Display)], count: bool) -> String {
    fill_from(text, args, count, None)
}

/// Libellé accordé à un nombre affiché à part : `agree(msg!("doublon(s)"), 3)`.
pub fn agree(text: &str, n: usize) -> String {
    fill_from(text, &[], true, Some(n as u64))
}

fn fill_from(text: &str, args: &[(&str, &dyn Display)], count: bool, mut number: Option<u64>) -> String {
    let (lang, template) = (current(), tr(text));
    let mut out = String::with_capacity(template.len() + 16);
    let (mut next, mut rest) = (0, template);
    // Une traduction absente reste en français : ses « (s) » suivent alors la règle française.
    let rule = if std::ptr::eq(template, text) { Lang::Fr } else { lang };
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("{{") {
            out.push('{');
            rest = r;
        } else if let Some(r) = rest.strip_prefix("}}") {
            out.push('}');
            rest = r;
        } else if let Some((name, r)) = rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
            match value(name, args, &mut next) {
                Some(v) => {
                    number = as_number(&v).or(number);
                    out.push_str(&v);
                }
                None => out.push_str(&rest[..name.len() + 2]),
            }
            rest = r;
        } else if let Some((forms, r)) = choices(rest).filter(|(forms, _)| count || forms != &["", "s"]) {
            let n = number.or_else(|| first_number(r, args, next)).unwrap_or(0);
            out.push_str(forms.get(rule.form(n)).or(forms.last()).copied().unwrap_or_default());
            rest = r;
        } else if c.is_ascii_digit() {
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            number = as_number(&rest[..digits]).or(number);
            out.push_str(&rest[..digits]);
            rest = &rest[digits..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn value(name: &str, args: &[(&str, &dyn Display)], next: &mut usize) -> Option<String> {
    let i = match name {
        "" => {
            *next += 1;
            *next - 1
        }
        n => n.parse().ok().or_else(|| args.iter().position(|(k, _)| *k == n))?,
    };
    args.get(i).map(|(_, v)| v.to_string())
}

/// Date dans l'ordre et la ponctuation de la langue. En anglais, l'ordre année-mois-jour n'a qu'une lecture.
pub fn date(year: i64, month: u32, day: u32) -> String {
    match current() {
        Lang::Fr | Lang::Es | Lang::Pt => format!("{day:02}/{month:02}/{year}"),
        Lang::De | Lang::Ru => format!("{day:02}.{month:02}.{year}"),
        Lang::En => format!("{year}-{month:02}-{day:02}"),
        Lang::Ja | Lang::Zh => format!("{year}/{month:02}/{day:02}"),
    }
}

/// Jour et mois, sans l'année.
pub fn day_month(month: &str, day: &str) -> String {
    match current() {
        Lang::Fr | Lang::Es | Lang::Pt => format!("{day}/{month}"),
        Lang::De | Lang::Ru => format!("{day}.{month}."),
        Lang::En => format!("{month}-{day}"),
        Lang::Ja | Lang::Zh => format!("{month}/{day}"),
    }
}

/// « 12.4 » ou « 12,4 », selon la langue.
pub fn decimal(text: String) -> String {
    match current() {
        Lang::En | Lang::Ja | Lang::Zh => text,
        _ => text.replace('.', ","),
    }
}

/// Pour cent, sans décimale : « 45 % », « 45% ».
pub fn percent(value: f64) -> String {
    crate::tr!("{} %", format_args!("{value:.0}"))
}

/// « 12 », « 1 234 » ou « 1.234 » : le nombre qui commande l'accord.
fn as_number(text: &str) -> Option<u64> {
    let digits: String = text.chars().filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '.' | ',')).collect();
    digits.parse().ok()
}

fn first_number(rest: &str, args: &[(&str, &dyn Display)], mut next: usize) -> Option<u64> {
    let mut rest = rest;
    while let Some((name, r)) = rest.split_once('{').and_then(|(_, r)| r.split_once('}')) {
        if let Some(n) = value(name, args, &mut next).as_deref().and_then(as_number) {
            return Some(n);
        }
        rest = r;
    }
    None
}

/// « (s) » ou « (forme|forme…) » en tête de `text`, et la suite.
fn choices(text: &str) -> Option<(Vec<&str>, &str)> {
    let (inside, after) = text.strip_prefix('(')?.split_once(')')?;
    match inside {
        "s" => Some((vec!["", "s"], after)),
        _ if inside.contains('|') => Some((inside.split('|').collect(), after)),
        _ => None,
    }
}

/// Texte traduit : `tr!("Fermer")` ou, avec des valeurs, `tr!("Compte {} de {nom}", a, nom = b)`.
#[macro_export]
macro_rules! tr {
    ($s:literal $(,)?) => { $crate::lang::tr($s) };
    ($s:literal, $($a:tt)+) => { $crate::fill_args!($s, false, [], $($a)+) };
}

/// Comme `tr!`, avec l'accord au nombre.
#[macro_export]
macro_rules! trn {
    ($s:literal, $($a:tt)+) => { $crate::fill_args!($s, true, [], $($a)+) };
}

/// Texte à traduire plus tard, par `lang::tr` : pour les constantes.
#[macro_export]
macro_rules! msg {
    ($s:literal) => {
        $s
    };
}

// Le `let` libère les valeurs avant un éventuel `.await` : `dyn Display` ne change pas de fil.
#[doc(hidden)]
#[macro_export]
macro_rules! fill_args {
    ($s:literal, $n:literal, [$($done:tt)*], $k:ident = $v:expr, $($rest:tt)+) => { $crate::fill_args!($s, $n, [$($done)* (stringify!($k), &$v),], $($rest)+) };
    ($s:literal, $n:literal, [$($done:tt)*], $k:ident = $v:expr $(,)?) => {{
        let s = $crate::lang::fill($s, &[$($done)* (stringify!($k), &$v)], $n);
        s
    }};
    ($s:literal, $n:literal, [$($done:tt)*], $v:expr, $($rest:tt)+) => { $crate::fill_args!($s, $n, [$($done)* ("", &$v),], $($rest)+) };
    ($s:literal, $n:literal, [$($done:tt)*], $v:expr $(,)?) => {{
        let s = $crate::lang::fill($s, &[$($done)* ("", &$v)], $n);
        s
    }};
}

/// Choix de la langue : un petit fichier à côté du carnet, lisible même quand le carnet est chiffré.
pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name("langue.txt")
}

pub fn load(db_path: &Path) -> Option<Lang> {
    Lang::from_code(&std::fs::read_to_string(path_for(db_path)).ok()?)
}

pub fn save(db_path: &Path, lang: Lang) -> std::io::Result<()> {
    std::fs::write(path_for(db_path), lang.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_par_rang_et_par_nom() {
        let nom = "SRV";
        assert_eq!(tr!("Compte {} de {nom}", 3, nom = nom), "Compte 3 de SRV");
        assert_eq!(tr!("{1} avant {0}", "a", "b"), "b avant a");
        assert_eq!(tr!("{{x}} {}", "{y}"), "{x} {y}");
        assert_eq!(tr!("Fermer"), "Fermer");
        assert_eq!((agree("doublon(s)", 1), agree("doublon(s)", 3)), ("doublon".into(), "doublons".into()));
        // Une valeur n'est jamais relue comme un modèle.
        assert_eq!(trn!("{} : {} fiche(s)", "a(b|c)", 2), "a(b|c) : 2 fiches");
    }

    #[test]
    fn accord_francais_inchange() {
        for (n, want) in [(0, "0 mot de passe ajouté"), (1, "1 mot de passe ajouté"), (12, "12 mots de passe ajoutés")] {
            assert_eq!(trn!("{} mot(s) de passe ajouté(s)", n), want);
        }
        assert_eq!(trn!("{} apparu(s) · {} disparu(s)", 1, 10), "1 apparu · 10 disparus");
        assert_eq!(trn!("{} mot(s) de passe (est|sont) chiffré(s)", "1 200"), "1 200 mots de passe sont chiffrés");
        assert_eq!(trn!("Fiche(s) : {}", 4), "Fiches : 4");
    }

    #[test]
    fn formes_par_langue() {
        let ru = |n| Lang::Ru.form(n);
        assert_eq!([1, 2, 5, 11, 12, 21, 22, 25, 111, 0].map(ru), [0, 1, 2, 2, 2, 0, 1, 2, 2, 2]);
        assert_eq!([0, 1, 2].map(|n| Lang::En.form(n)), [1, 0, 1]);
        assert_eq!([0, 1, 2].map(|n| Lang::Pt.form(n)), [0, 0, 1]);
        assert_eq!(Lang::Ja.form(7), 0);
    }

    #[test]
    fn langue_retrouvee() {
        assert_eq!(Lang::from_code("pt-BR"), Some(Lang::Pt));
        assert_eq!(Lang::from_code("zh_TW\n"), Some(Lang::Zh));
        assert_eq!(Lang::from_code("nl-NL"), None);
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("data.json");
        assert_eq!(load(&db), None);
        save(&db, Lang::Ja).unwrap();
        assert_eq!(load(&db), Some(Lang::Ja));
    }

    #[test]
    fn texte_absent_reste_francais() {
        assert_eq!(with(Lang::Ru, || trn!("{} essai(s) sans traduction", 2)), "2 essais sans traduction");
    }
}
