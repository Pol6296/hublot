//! Analyse de robustesse d'un mot de passe, 100 % hors ligne (zxcvbn).
//!
//! Le mot de passe n'est ni journalisé ni conservé : l'analyse rend un niveau,
//! des conseils en français et une estimation du temps de cassage.

use std::collections::BTreeSet;

use zxcvbn::feedback::{Suggestion, Warning};
use zxcvbn::time_estimates::CrackTimeSeconds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Faible,
    Moyen,
    Fort,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Faible => "Faible",
            Level::Moyen => "Moyen",
            Level::Fort => "Fort",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Score zxcvbn, de 0 à 4.
    pub score: u8,
    pub level: Level,
    /// Conseils concrets, du plus important au moins important.
    pub advice: Vec<String>,
    /// Temps de cassage estimé (attaque hors ligne, hachage lent).
    pub crack_time: String,
}

/// 0-1 faible, 2 moyen, 3-4 fort.
pub fn level(score: u8) -> Level {
    match score {
        0 | 1 => Level::Faible,
        2 => Level::Moyen,
        _ => Level::Fort,
    }
}

/// Analyse `pw` ; `context` = mots propres à la fiche (nom, hôte, utilisateur)
/// qui ne doivent pas servir de mot de passe. `None` pour un mot de passe vide.
pub fn analyze(pw: &str, context: &[&str]) -> Option<Analysis> {
    if pw.is_empty() {
        return None;
    }
    let inputs: Vec<&str> = context.iter().copied().filter(|s| !s.trim().is_empty()).collect();
    let est = zxcvbn::zxcvbn(pw, &inputs);
    let score = u8::from(est.score());
    let mut advice: Vec<String> = Vec::new();
    fn push(advice: &mut Vec<String>, s: String) {
        if !advice.contains(&s) {
            advice.push(s);
        }
    }
    let chars = pw.chars().count();
    if chars < 14 {
        push(&mut advice, format!("Allonge-le : {chars} caractères, vise au moins 14 (une phrase de 4 ou 5 mots convient)."));
    }
    if let Some(fb) = est.feedback() {
        if let Some(w) = fb.warning() {
            push(&mut advice, warning_fr(w).to_string());
        }
        for s in fb.suggestions() {
            if let Some(t) = suggestion_fr(*s) {
                push(&mut advice, t.to_string());
            }
        }
    }
    if chars < 14 {
        let classes = [
            pw.chars().any(|c| c.is_lowercase()),
            pw.chars().any(|c| c.is_uppercase()),
            pw.chars().any(|c| c.is_ascii_digit()),
            pw.chars().any(|c| !c.is_alphanumeric()),
        ];
        if classes.iter().filter(|b| **b).count() < 3 {
            push(&mut advice, "Mélange minuscules, majuscules, chiffres et symboles.".into());
        }
    }
    if score >= 3 && advice.is_empty() {
        push(&mut advice, "Bon mot de passe. Garde-le unique à cette fiche.".into());
    }
    let crack_time = fmt_duration(est.crack_times().offline_slow_hashing_1e4_per_second());
    Some(Analysis { score, level: level(score), advice, crack_time })
}

/// Noms des autres fiches qui utilisent exactement le même mot de passe.
/// `others` : (nom de la fiche, mot de passe), lus en mémoire depuis le coffre.
pub fn reused_by<'a>(pw: &str, others: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<&'a str> {
    if pw.is_empty() {
        return Vec::new();
    }
    let names: BTreeSet<&str> = others.into_iter().filter(|(_, p)| *p == pw).map(|(n, _)| n).collect();
    names.into_iter().collect()
}

fn warning_fr(w: Warning) -> &'static str {
    match w {
        Warning::StraightRowsOfKeysAreEasyToGuess => "Évite les rangées de touches (azerty, qsdf…).",
        Warning::ShortKeyboardPatternsAreEasyToGuess => "Évite les petits motifs de clavier.",
        Warning::RepeatsLikeAaaAreEasyToGuess => "Évite les répétitions comme « aaa ».",
        Warning::RepeatsLikeAbcAbcAreOnlySlightlyHarderToGuess => "Évite de répéter un motif comme « abcabc ».",
        Warning::ThisIsATop10Password | Warning::ThisIsATop100Password | Warning::ThisIsACommonPassword => {
            "Ce mot de passe fait partie des plus courants : change-le."
        }
        Warning::ThisIsSimilarToACommonlyUsedPassword => "Il ressemble trop à un mot de passe courant.",
        Warning::SequencesLikeAbcAreEasyToGuess => "Évite les suites comme « abc » ou « 1234 ».",
        Warning::RecentYearsAreEasyToGuess => "Évite les années récentes.",
        Warning::AWordByItselfIsEasyToGuess => "Un mot seul se devine facilement : combine plusieurs mots.",
        Warning::DatesAreOftenEasyToGuess => "Évite les dates.",
        Warning::NamesAndSurnamesByThemselvesAreEasyToGuess | Warning::CommonNamesAndSurnamesAreEasyToGuess => {
            "Évite les prénoms et noms de famille."
        }
    }
}

fn suggestion_fr(s: Suggestion) -> Option<&'static str> {
    Some(match s {
        Suggestion::UseAFewWordsAvoidCommonPhrases => "Utilise plusieurs mots sans lien, pas une expression connue.",
        Suggestion::AddAnotherWordOrTwo => "Ajoute un ou deux mots peu courants.",
        Suggestion::CapitalizationDoesntHelpVeryMuch => "Une majuscule en début de mot n'aide presque pas.",
        Suggestion::AllUppercaseIsAlmostAsEasyToGuessAsAllLowercase => "Tout en majuscules n'est pas plus sûr que tout en minuscules.",
        Suggestion::ReversedWordsArentMuchHarderToGuess => "Un mot écrit à l'envers reste facile à deviner.",
        Suggestion::PredictableSubstitutionsDontHelpVeryMuch => "Les substitutions prévisibles (@ pour a, 0 pour o) n'aident pas.",
        Suggestion::UseALongerKeyboardPatternWithMoreTurns => "Un motif de clavier doit être bien plus long et sinueux.",
        Suggestion::AvoidRepeatedWordsAndCharacters => "Évite les mots et caractères répétés.",
        Suggestion::AvoidSequences => "Évite les suites de lettres ou de chiffres.",
        Suggestion::AvoidRecentYears | Suggestion::AvoidYearsThatAreAssociatedWithYou => "Évite les années qui te concernent.",
        Suggestion::AvoidDatesAndYearsThatAreAssociatedWithYou => "Évite les dates qui te concernent.",
        // « Pas besoin de symboles » : conseil zxcvbn qu'on ne relaie pas, il
        // contredit les politiques de mots de passe des serveurs Windows.
        _ => return None,
    })
}

/// Durée lisible : « moins d'une seconde », « 3 heures », « des siècles »…
pub fn fmt_duration(t: CrackTimeSeconds) -> String {
    let secs = match t {
        CrackTimeSeconds::Integer(i) => i as f64,
        CrackTimeSeconds::Float(f) => f,
    };
    let units: [(f64, &str, &str); 6] = [
        (60.0, "seconde", "secondes"),
        (3600.0, "minute", "minutes"),
        (86_400.0, "heure", "heures"),
        (2_629_800.0, "jour", "jours"),
        (31_557_600.0, "mois", "mois"),
        (3_155_760_000.0, "an", "ans"),
    ];
    if secs < 1.0 {
        return "moins d'une seconde".into();
    }
    let mut base = 1.0;
    for (limit, one, many) in units {
        if secs < limit {
            let n = (secs / base).floor() as u64;
            return format!("{n} {}", if n > 1 { many } else { one });
        }
        base = limit;
    }
    "des siècles".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lvl(pw: &str) -> Level {
        analyze(pw, &[]).unwrap().level
    }

    #[test]
    fn empty_password_has_no_analysis() {
        assert_eq!(analyze("", &[]), None);
    }

    #[test]
    fn scores_fall_in_expected_buckets() {
        assert_eq!(lvl("password"), Level::Faible);
        assert_eq!(lvl("azerty123"), Level::Faible);
        assert_eq!(lvl("P@ssw0rd2024"), Level::Faible);
        assert_eq!(lvl("Bonjour123!"), Level::Moyen);
        assert_eq!(lvl("correct horse battery staple"), Level::Fort);
        assert_eq!(lvl("q7#Vm2!pXz9@Lr4$Kd8w"), Level::Fort);
    }

    #[test]
    fn score_maps_to_level() {
        assert_eq!(level(0), Level::Faible);
        assert_eq!(level(1), Level::Faible);
        assert_eq!(level(2), Level::Moyen);
        assert_eq!(level(3), Level::Fort);
        assert_eq!(level(4), Level::Fort);
    }

    #[test]
    fn weak_password_gets_concrete_french_advice() {
        let a = analyze("password", &[]).unwrap();
        assert!(a.advice.iter().any(|s| s.contains("plus courants")), "{:?}", a.advice);
        assert!(a.advice.iter().any(|s| s.contains("14")), "{:?}", a.advice);
        assert_eq!(a.crack_time, "moins d'une seconde");
    }

    #[test]
    fn entry_context_lowers_the_score() {
        let with = analyze("srv-armateur01", &["srv-armateur01"]).unwrap();
        let without = analyze("srv-armateur01", &[]).unwrap();
        assert!(with.score <= without.score);
        assert_eq!(with.level, Level::Faible);
    }

    #[test]
    fn reuse_lists_other_entries_sorted_and_unique() {
        let others = [("SRV-B", "Secr3t!"), ("SRV-A", "Secr3t!"), ("SRV-C", "autre"), ("SRV-A", "Secr3t!")];
        assert_eq!(reused_by("Secr3t!", others), vec!["SRV-A", "SRV-B"]);
        assert!(reused_by("", others).is_empty());
        assert!(reused_by("inconnu", others).is_empty());
    }

    #[test]
    fn durations_are_readable() {
        assert_eq!(fmt_duration(CrackTimeSeconds::Float(0.2)), "moins d'une seconde");
        assert_eq!(fmt_duration(CrackTimeSeconds::Integer(45)), "45 secondes");
        assert_eq!(fmt_duration(CrackTimeSeconds::Integer(7200)), "2 heures");
        assert_eq!(fmt_duration(CrackTimeSeconds::Float(1e12)), "des siècles");
    }
}
