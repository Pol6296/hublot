//! Accord au nombre : « 1 fiche », « 3 fiches ».

/// Accorde les « (s) » et les « (un|plusieurs) » avec le nombre qui les précède.
pub fn accord(text: &str) -> String {
    let (mut out, mut many, mut rest) = (String::with_capacity(text.len()), false, text);
    while let Some(c) = rest.chars().next() {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 {
            many = rest[..digits].trim_start_matches('0').len() > 1 || rest[..digits].ends_with(|c| c > '1');
            out.push_str(&rest[..digits]);
            rest = &rest[digits..];
            continue;
        }
        let choice = rest.strip_prefix('(').and_then(|r| r.split_once(')')).and_then(|(inside, after)| {
            let forms = if inside == "s" { Some(("", "s")) } else { inside.split_once('|') };
            forms.map(|(one, more)| (if many { more } else { one }, after))
        });
        match choice {
            Some((form, after)) => {
                out.push_str(form);
                rest = after;
            }
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// `format!`, puis l'accord au nombre.
#[macro_export]
macro_rules! accord {
    ($($t:tt)*) => { $crate::accord::accord(&format!($($t)*)) };
}

#[cfg(test)]
mod tests {
    use super::accord;

    #[test]
    fn singulier_et_pluriel() {
        for (text, want) in [
            ("0 fiche(s)", "0 fiche"),
            ("1 mot(s) de passe ajouté(s)", "1 mot de passe ajouté"),
            ("12 mot(s) de passe (est|sont) chiffré(s)", "12 mots de passe sont chiffrés"),
            ("1 apparu(s) · 10 disparu(s) · 0 modifié(s)", "1 apparu · 10 disparus · 0 modifié"),
            ("sans nombre (essai)", "sans nombre (essai)"),
            ("parenthèse ouverte (", "parenthèse ouverte ("),
        ] {
            assert_eq!(accord(text), want);
        }
    }
}
