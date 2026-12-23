//! VPN d'un client, réglé sur son dossier : établi avant la première session,
//! coupé après la dernière si c'est Hublot qui l'a ouvert.
use serde::{Deserialize, Serialize};

/// Comment établir le VPN.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Vpn {
    /// Connexion VPN de Windows, avec ses identifiants enregistrés par Windows.
    Windows { name: String },
    /// Programme tiers : commande de connexion, puis de déconnexion.
    Command { connect: String, disconnect: String },
}
