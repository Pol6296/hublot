//! Analyse de robustesse d'un mot de passe, 100 % hors ligne (zxcvbn).
//!
//! Le mot de passe n'est ni journalisé ni conservé : l'analyse rend un niveau,
//! des conseils en français et une estimation du temps de cassage.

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
            Level::Faible => tr!("Faible"),
            Level::Moyen => tr!("Moyen"),
            Level::Fort => tr!("Fort"),
        }
    }
}

/// Ce que mesure le score, dit à l'utilisateur.
pub const CRITERIA: &str = msg!(
    "De 0 à 4, d'après le nombre d'essais nécessaires pour deviner ce mot de passe : longueur, mots courants, \
                            dates, répétitions et suites de touches. Calculé sur ce PC : Hublot ne sait pas s'il a déjà fuité."
);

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

/// Analyse `pw`, pour lui-même : un même mot de passe a partout le même score.
/// `context` = mots propres à la fiche (nom, hôte, utilisateur), qui ajoutent
/// seulement un conseil. `None` pour un mot de passe vide.
pub fn analyze(pw: &str, context: &[&str]) -> Option<Analysis> {
    if pw.is_empty() {
        return None;
    }
    let est = zxcvbn::zxcvbn(pw, &[]);
    let score = u8::from(est.score());
    let mut advice: Vec<String> = Vec::new();
    fn push(advice: &mut Vec<String>, s: String) {
        if !advice.contains(&s) {
            advice.push(s);
        }
    }
    let lower = pw.to_lowercase();
    if context.iter().map(|c| c.trim().to_lowercase()).any(|c| c.chars().count() >= 4 && lower.contains(&c)) {
        push(&mut advice, tr!("Il contient un mot propre à cette fiche (nom, hôte ou utilisateur) : évite-le.").into());
    }
    let chars = pw.chars().count();
    if chars < 14 {
        push(&mut advice, tr!("Allonge-le : {chars} caractères, vise au moins 14 (une phrase de 4 ou 5 mots convient).", chars = chars));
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
            push(&mut advice, tr!("Mélange minuscules, majuscules, chiffres et symboles.").into());
        }
    }
    if score >= 3 && advice.is_empty() {
        push(&mut advice, tr!("Bon mot de passe.").into());
    }
    let crack_time = fmt_duration(est.crack_times().offline_slow_hashing_1e4_per_second());
    Some(Analysis { score, level: level(score), advice, crack_time })
}

fn warning_fr(w: Warning) -> &'static str {
    match w {
        Warning::StraightRowsOfKeysAreEasyToGuess => tr!("Évite les rangées de touches (azerty, qsdf…)."),
        Warning::ShortKeyboardPatternsAreEasyToGuess => tr!("Évite les petits motifs de clavier."),
        Warning::RepeatsLikeAaaAreEasyToGuess => tr!("Évite les répétitions comme « aaa »."),
        Warning::RepeatsLikeAbcAbcAreOnlySlightlyHarderToGuess => tr!("Évite de répéter un motif comme « abcabc »."),
        Warning::ThisIsATop10Password | Warning::ThisIsATop100Password | Warning::ThisIsACommonPassword => {
            tr!("Ce mot de passe fait partie des plus courants : change-le.")
        }
        Warning::ThisIsSimilarToACommonlyUsedPassword => tr!("Il ressemble trop à un mot de passe courant."),
        Warning::SequencesLikeAbcAreEasyToGuess => tr!("Évite les suites comme « abc » ou « 1234 »."),
        Warning::RecentYearsAreEasyToGuess => tr!("Évite les années récentes."),
        Warning::AWordByItselfIsEasyToGuess => tr!("Un mot seul se devine facilement : combine plusieurs mots."),
        Warning::DatesAreOftenEasyToGuess => tr!("Évite les dates."),
        Warning::NamesAndSurnamesByThemselvesAreEasyToGuess | Warning::CommonNamesAndSurnamesAreEasyToGuess => {
            tr!("Évite les prénoms et noms de famille.")
        }
    }
}

fn suggestion_fr(s: Suggestion) -> Option<&'static str> {
    Some(match s {
        Suggestion::UseAFewWordsAvoidCommonPhrases => tr!("Utilise plusieurs mots sans lien, pas une expression connue."),
        Suggestion::AddAnotherWordOrTwo => tr!("Ajoute un ou deux mots peu courants."),
        Suggestion::CapitalizationDoesntHelpVeryMuch => tr!("Une majuscule en début de mot n'aide presque pas."),
        Suggestion::AllUppercaseIsAlmostAsEasyToGuessAsAllLowercase => tr!("Tout en majuscules n'est pas plus sûr que tout en minuscules."),
        Suggestion::ReversedWordsArentMuchHarderToGuess => tr!("Un mot écrit à l'envers reste facile à deviner."),
        Suggestion::PredictableSubstitutionsDontHelpVeryMuch => tr!("Les substitutions prévisibles (@ pour a, 0 pour o) n'aident pas."),
        Suggestion::UseALongerKeyboardPatternWithMoreTurns => tr!("Un motif de clavier doit être bien plus long et sinueux."),
        Suggestion::AvoidRepeatedWordsAndCharacters => tr!("Évite les mots et caractères répétés."),
        Suggestion::AvoidSequences => tr!("Évite les suites de lettres ou de chiffres."),
        Suggestion::AvoidRecentYears | Suggestion::AvoidYearsThatAreAssociatedWithYou => tr!("Évite les années qui te concernent."),
        Suggestion::AvoidDatesAndYearsThatAreAssociatedWithYou => tr!("Évite les dates qui te concernent."),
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
    type Unit = (f64, fn(u64) -> String);
    let units: [Unit; 6] = [
        (60.0, |n| trn!("{} seconde(s)", n)),
        (3600.0, |n| trn!("{} minute(s)", n)),
        (86_400.0, |n| trn!("{} heure(s)", n)),
        (2_629_800.0, |n| trn!("{} jour(s)", n)),
        (31_557_600.0, |n| tr!("{} mois", n)),
        (3_155_760_000.0, |n| trn!("{} an(s)", n)),
    ];
    if secs < 1.0 {
        return tr!("moins d'une seconde").into();
    }
    let mut base = 1.0;
    for (limit, text) in units {
        if secs < limit {
            return text((secs / base).floor() as u64);
        }
        base = limit;
    }
    tr!("des siècles").into()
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
    fn le_score_ne_depend_que_du_mot_de_passe() {
        let here = analyze("srv-armateur01", &["SRV-ARMATEUR01"]).unwrap();
        let there = analyze("srv-armateur01", &["autre-fiche", ""]).unwrap();
        assert_eq!((here.score, here.level, &here.crack_time), (there.score, there.level, &there.crack_time));
        let hint = |a: &Analysis| a.advice.iter().any(|t| t.contains("propre à cette fiche"));
        assert!(hint(&here) && !hint(&there));
    }

    #[test]
    fn durations_are_readable() {
        assert_eq!(fmt_duration(CrackTimeSeconds::Float(0.2)), "moins d'une seconde");
        assert_eq!(fmt_duration(CrackTimeSeconds::Integer(45)), "45 secondes");
        assert_eq!(fmt_duration(CrackTimeSeconds::Integer(7200)), "2 heures");
        assert_eq!(fmt_duration(CrackTimeSeconds::Float(1e12)), "des siècles");
    }
}
