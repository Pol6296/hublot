//! Client Zabbix 7.0, en lecture seule.
use super::{Failure, Server, Token, Transport};

/// Hôte supervisé.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Host {
    pub hostid: String,
    /// Nom technique.
    pub host: String,
    /// Nom affiché.
    pub name: String,
    pub ips: Vec<String>,
    pub dns: Vec<String>,
    pub maintenance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub eventid: String,
    pub name: String,
    /// 0 non classé, 1 information, 2 avertissement, 3 moyen, 4 haut, 5 désastre.
    pub severity: u8,
    /// Début, en secondes depuis l'epoch Unix.
    pub since: i64,
    pub acknowledged: bool,
    /// Hôtes concernés : identifiant et nom affiché.
    pub hosts: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub version: String,
    pub hosts: Vec<Host>,
    /// Du plus grave au moins grave, puis du plus récent au plus ancien.
    pub problems: Vec<Problem>,
}

pub fn severity_label(severity: u8) -> &'static str {
    ["Non classé", "Information", "Avertissement", "Moyen", "Haut", "Désastre"].get(severity as usize).copied().unwrap_or("Non classé")
}

/// Relevé complet d'un serveur.
pub fn fetch(_transport: &dyn Transport, _server: &Server, _token: &Token) -> Result<Snapshot, Failure> {
    Err(Failure::Unreadable)
}
