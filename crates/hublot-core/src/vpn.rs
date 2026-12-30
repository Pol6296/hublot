//! VPN d'un client, réglé sur son dossier : établi avant la première session,
//! coupé après la dernière si c'est Hublot qui l'a ouvert.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

/// Répit avant de couper un VPN devenu inutile : le temps de rouvrir une fiche.
const GRACE: Duration = Duration::from_secs(5);

/// Comment établir le VPN.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Vpn {
    /// Connexion VPN de Windows, avec ses identifiants enregistrés par Windows.
    Windows { name: String },
    /// Programme tiers : commande de connexion, puis de déconnexion.
    Command { connect: String, disconnect: String },
}

impl Vpn {
    /// Nom à afficher ; pour une commande, le programme seul, sans ses arguments.
    pub fn label(&self) -> String {
        match self {
            Vpn::Windows { name } => name.trim().to_string(),
            Vpn::Command { connect, .. } => split_command(connect)
                .ok()
                .and_then(|(program, _)| {
                    let file = program.rsplit(['\\', '/']).next()?;
                    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
                    (!stem.is_empty()).then(|| stem.to_string())
                })
                .unwrap_or_else(|| tr!("commande").into()),
        }
    }

    /// Rien à établir : nom ou commande de connexion vide.
    pub fn is_empty(&self) -> bool {
        match self {
            Vpn::Windows { name } => name.trim().is_empty(),
            Vpn::Command { connect, .. } => connect.trim().is_empty(),
        }
    }
}

/// Programme et arguments d'une commande, guillemets doubles pour grouper.
/// Aucun shell n'est impliqué. L'erreur ne cite jamais la commande.
pub fn split_command(cmd: &str) -> Result<(String, Vec<String>)> {
    if !cmd.matches('"').count().is_multiple_of(2) {
        bail!(tr!("commande invalide : guillemet non fermé"));
    }
    let mut args = crate::launch::split_args(cmd).into_iter();
    match args.next() {
        Some(program) if !program.trim().is_empty() => Ok((program, args.collect())),
        _ => bail!(tr!("commande vide")),
    }
}

/// Vrai si la commande contient un des secrets. En dessous de 4 caractères, un
/// secret n'est cherché que comme argument entier : il serait partout sinon.
pub fn contains_secret<'a>(cmd: &str, mut secrets: impl Iterator<Item = &'a str>) -> bool {
    let args = crate::launch::split_args(cmd);
    secrets.any(|s| match s.chars().count() {
        0 => false,
        1..4 => args.iter().any(|a| a == s),
        _ => cmd.contains(s) || args.iter().any(|a| a.contains(s)),
    })
}

struct Open {
    used: bool,
    idle_since: Option<Instant>,
}

/// VPN ouverts par Hublot. Ceux que l'utilisateur a établis lui-même n'y
/// entrent pas : Hublot ne les coupe jamais.
#[derive(Default)]
pub struct Tracker {
    ours: HashMap<Vpn, Open>,
}

impl Tracker {
    /// Le VPN est établi. `by_us` faux n'efface pas une ouverture précédente :
    /// la deuxième fiche d'un client trouve le VPN déjà ouvert par la première.
    pub fn opened(&mut self, vpn: &Vpn, by_us: bool) {
        if by_us {
            self.ours.entry(vpn.clone()).or_insert(Open { used: false, idle_since: None }).idle_since = None;
        }
    }

    pub fn is_ours(&self, vpn: &Vpn) -> bool {
        self.ours.contains_key(vpn)
    }

    /// Un VPN ouvert par Hublot attend la fin de son répit.
    pub fn any_idle(&self) -> bool {
        self.ours.values().any(|o| o.idle_since.is_some())
    }

    /// Hublot se ferme : rend tout de suite ses VPN dont plus rien ne se sert.
    pub fn finish(&mut self, in_use: &[Vpn]) -> Vec<Vpn> {
        self.ours.drain().map(|(v, _)| v).filter(|v| !in_use.contains(v)).collect()
    }

    /// À appeler à chaque image avec les VPN des sessions ouvertes, en
    /// reconnexion ou en attente. Rend, une seule fois, ceux à couper.
    pub fn sync(&mut self, in_use: &[Vpn], now: Instant) -> Vec<Vpn> {
        let mut done = Vec::new();
        self.ours.retain(|vpn, open| {
            if in_use.contains(vpn) {
                *open = Open { used: true, idle_since: None };
                return true;
            }
            let expired = open.used && now.saturating_duration_since(*open.idle_since.get_or_insert(now)) >= GRACE;
            if expired {
                done.push(vpn.clone());
            }
            !expired
        });
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(name: &str) -> Vpn {
        Vpn::Windows { name: name.into() }
    }

    fn cmd(connect: &str) -> Vpn {
        Vpn::Command { connect: connect.into(), disconnect: String::new() }
    }

    #[test]
    fn labels_never_show_arguments() {
        assert_eq!(win(" Client A ").label(), "Client A");
        assert_eq!(cmd(r#""C:\Program Files\OpenVPN\openvpn-gui.exe" --connect a.ovpn"#).label(), "openvpn-gui");
        assert_eq!(cmd("wg up").label(), "wg");
        assert_eq!(cmd(r#""cassé secret"#).label(), "commande");
    }

    #[test]
    fn blank_vpn_is_empty() {
        assert!(win("  ").is_empty() && cmd(" ").is_empty());
        assert!(!win("a").is_empty() && !cmd("a").is_empty());
    }

    #[test]
    fn command_is_split_without_shell() {
        let (program, args) = split_command(r#" "C:\Program Files\v.exe"  -c "mon client.ovpn" "" & calc"#).unwrap();
        assert_eq!(program, r"C:\Program Files\v.exe");
        assert_eq!(args, ["-c", "mon client.ovpn", "", "&", "calc"]);
        assert_eq!(split_command("wg").unwrap(), ("wg".into(), vec![]));
        for bad in ["", "   ", r#""" -c"#] {
            assert!(split_command(bad).is_err());
        }
        let e = split_command(r#"v.exe -p "hunter2"#).unwrap_err();
        assert!(!format!("{e:#}").contains("hunter2"));
    }

    #[test]
    fn secrets_are_found_in_commands() {
        let has = |c: &str, s: &str| contains_secret(c, [s].into_iter());
        assert!(has("v.exe -phunter2", "hunter2"));
        assert!(has(r#"v.exe "-pmot de passe""#, "mot de passe"));
        assert!(has(r#"v.exe hun"ter"2"#, "hunter2"));
        assert!(has(r#"v.exe a"b cd"#, r#"a"b cd"#));
        assert!(has("v.exe -p abc", "abc"));
        assert!(!has("v.exe -p abcd", "abc"));
        assert!(!has("v.exe -c a.ovpn", "hunter2"));
        assert!(!has(r#"v.exe """#, ""));
        assert!(contains_secret("v.exe hunter2", ["", "autre", "hunter2"].into_iter()));
        assert!(!contains_secret("v.exe", std::iter::empty()));
    }

    #[test]
    fn closed_once_after_grace() {
        let (a, t0, s) = (win("a"), Instant::now(), Duration::from_secs);
        let mut t = Tracker::default();
        t.opened(&a, true);
        assert!(t.is_ours(&a));
        assert!(t.sync(std::slice::from_ref(&a), t0).is_empty());
        assert!(t.sync(&[], t0 + s(60)).is_empty());
        assert!(t.sync(&[], t0 + s(64)).is_empty());
        assert_eq!(t.sync(&[], t0 + s(65)), std::slice::from_ref(&a));
        assert!(!t.is_ours(&a));
        assert!(t.sync(&[], t0 + s(99)).is_empty());
    }

    #[test]
    fn finish_closes_ours_unless_in_use() {
        let (a, b) = (win("a"), win("b"));
        let mut t = Tracker::default();
        t.opened(&a, true);
        t.opened(&b, true);
        t.opened(&win("c"), false);
        assert_eq!(t.finish(std::slice::from_ref(&b)), [a]);
        assert!(!t.is_ours(&b));
    }

    #[test]
    fn reuse_restarts_grace() {
        let (a, t0, s) = (win("a"), Instant::now(), Duration::from_secs);
        let mut t = Tracker::default();
        t.opened(&a, true);
        t.sync(std::slice::from_ref(&a), t0);
        t.sync(&[], t0 + s(1));
        t.sync(std::slice::from_ref(&a), t0 + s(4));
        assert!(t.sync(&[], t0 + s(7)).is_empty());
        assert!(t.sync(&[], t0 + s(11)).is_empty());
        assert_eq!(t.sync(&[], t0 + s(12)).len(), 1);
    }

    #[test]
    fn unused_vpn_is_kept() {
        let (a, t0) = (win("a"), Instant::now());
        let mut t = Tracker::default();
        t.opened(&a, true);
        t.sync(&[], t0);
        assert!(t.sync(&[], t0 + Duration::from_secs(60)).is_empty());
        assert!(t.is_ours(&a));
    }

    #[test]
    fn foreign_vpn_is_never_closed() {
        let (a, b, t0) = (win("a"), win("b"), Instant::now());
        let mut t = Tracker::default();
        t.opened(&a, false);
        t.opened(&b, true);
        // Deuxième fiche : le VPN est déjà là, mais reste le nôtre.
        t.opened(&b, false);
        assert!(!t.is_ours(&a) && t.is_ours(&b));
        t.sync(&[a.clone(), b.clone()], t0);
        t.sync(&[], t0);
        assert_eq!(t.sync(&[], t0 + GRACE), [b]);
    }
}
