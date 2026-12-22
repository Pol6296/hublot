//! Association d'une fiche à un hôte Zabbix.
use uuid::Uuid;

use super::zabbix::Snapshot;
use super::{Config, Server};
use crate::Entry;

/// Hôte d'un serveur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRef {
    pub server: Uuid,
    pub hostid: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    None,
    One(HostRef),
    /// Plusieurs hôtes possibles : choix à la main.
    Many(Vec<HostRef>),
    /// L'hôte choisi à la main n'existe plus dans Zabbix.
    Lost,
}

/// Hôte de `entry` parmi les derniers relevés des serveurs Zabbix.
pub fn find(_config: &Config, _entry: &Entry, _snapshots: &[(&Server, &Snapshot)]) -> Match {
    Match::None
}
