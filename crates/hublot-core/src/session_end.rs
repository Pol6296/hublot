//! Pourquoi une session s'est terminée, et quand retenter la connexion.
use std::time::Duration;

/// Cause de la fin d'une session, du point de vue de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// L'utilisateur s'est déconnecté ou a fermé sa session : l'onglet peut se fermer.
    ByUser,
    /// Réseau coupé ou serveur injoignable : on peut retenter.
    Network(String),
    /// Refus, éviction, fermeture par le serveur ou cause inconnue : l'onglet reste, sans nouvel essai.
    Other(String),
}

/// Attente avant chaque nouvel essai après une coupure.
pub const RETRY_DELAYS: [Duration; 5] =
    [Duration::from_secs(2), Duration::from_secs(5), Duration::from_secs(10), Duration::from_secs(20), Duration::from_secs(30)];

/// Traduit les codes du contrôle Bureau à distance de Microsoft : `reason` vient de
/// l'événement OnDisconnected, `extended` de la propriété ExtendedDisconnectReason.
pub fn rdp_end(was_connected: bool, reason: i32, extended: i32) -> End {
    let other = |m: &str| End::Other(m.into());
    match extended {
        11 | 12 if was_connected => return End::ByUser,
        3 => return other(tr!("Session fermée par le serveur : inactive depuis trop longtemps")),
        4 => return other(tr!("Session fermée par le serveur : durée maximale atteinte")),
        5 => return other(tr!("Session reprise depuis un autre poste")),
        7..=9 => return other(tr!("Le serveur refuse la connexion")),
        10 | 768 => return other(tr!("Identifiants refusés")),
        256..=267 => return other(tr!("Le serveur n'a pas de licence Bureau à distance disponible")),
        1 | 2 => return other(tr!("Session fermée par un administrateur")),
        _ => {}
    }
    match reason {
        2 if was_connected => End::ByUser,
        3 => other(tr!("Session fermée par le serveur")),
        2055 | 2567 => other(tr!("Utilisateur ou mot de passe refusé")),
        2823 => other(tr!("Ce compte est désactivé")),
        3079 => other(tr!("Ce compte n'a pas le droit de se connecter")),
        3335 => other(tr!("Ce compte est verrouillé")),
        3591 => other(tr!("Ce compte a expiré")),
        3847 | 4615 => other(tr!("Le mot de passe doit être changé")),
        5639 | 5895 | 6151 | 8455 => other(tr!("Le serveur refuse ces identifiants enregistrés")),
        6919 => other(tr!("Le certificat du serveur a expiré")),
        // Nom introuvable : pas une coupure tant que la session n'a jamais été ouverte.
        260 | 520 | 1288 | 1540 | 776 | 2052 => End::Network(tr!("Serveur introuvable").into()),
        516 | 264 | 1796 => End::Network(tr!("Le serveur ne répond pas").into()),
        772 | 1028 | 2308 => End::Network(tr!("Connexion coupée").into()),
        _ => {
            let what = if was_connected { tr!("Session terminée") } else { tr!("Connexion impossible") };
            End::Other(match (reason, extended) {
                (0 | 1, 0) => what.into(),
                (r, 0) => tr!("{what} (code {r})", what = what, r = r),
                (r, e) => tr!("{what} (code {r}/{e})", what = what, r = r, e = e),
            })
        }
    }
}

/// Nouveaux essais après une coupure : 5 au plus, seulement si la session avait été ouverte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Retry {
    tries: usize,
    opened: bool,
}

impl Retry {
    /// Session réellement ouverte : le compteur repart de zéro.
    pub fn connected(&mut self) {
        *self = Self { tries: 0, opened: true };
    }

    /// Numéro du prochain essai et attente avant lui ; `None` : on s'arrête là.
    pub fn next(&mut self, end: &End) -> Option<(usize, Duration)> {
        if !self.opened || !matches!(end, End::Network(_)) {
            return None;
        }
        let wait = *RETRY_DELAYS.get(self.tries)?;
        self.tries += 1;
        Some((self.tries, wait))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fin_rdp_par_cause() {
        assert_eq!(rdp_end(true, 2, 12), End::ByUser, "fermeture de session");
        assert_eq!(rdp_end(true, 2, 11), End::ByUser, "déconnexion depuis le menu");
        assert_eq!(rdp_end(true, 2, 0), End::ByUser);
        assert!(matches!(rdp_end(true, 2308, 0), End::Network(_)));
        assert!(matches!(rdp_end(false, 516, 0), End::Network(_)));
        for (r, e) in [(3, 5), (2, 5), (3, 2), (3, 3), (2055, 0), (3335, 0), (0, 768), (2308, 5), (1, 0), (0, 0), (9999, 0)] {
            assert!(matches!(rdp_end(true, r, e), End::Other(_)), "{r}/{e}");
        }
        assert!(matches!(rdp_end(false, 2, 11), End::Other(_)), "jamais connecté : l'onglet reste");
    }

    #[test]
    fn cinq_essais_puis_arret() {
        let cut = End::Network("coupure".into());
        let mut r = Retry::default();
        assert_eq!(r.next(&cut), None, "jamais ouverte : pas de nouvel essai");
        r.connected();
        let waits: Vec<_> = std::iter::from_fn(|| r.next(&cut)).collect();
        assert_eq!(waits.len(), 5);
        assert!(waits.windows(2).all(|w| w[0].1 < w[1].1), "délai croissant");
        r.connected();
        assert!(r.next(&cut).is_some(), "une reconnexion réussie remet le compteur à zéro");
        assert_eq!(r.next(&End::Other("refus".into())), None, "jamais après un refus");
        assert_eq!(r.next(&End::ByUser), None);
    }
}
