//! Profils de carte réseau : adresse, passerelle et DNS IPv4 à appliquer en un clic.
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub ip: Ipv4Addr,
    pub prefix: u8,
}

/// Réglages IPv4 d'une carte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetConfig {
    /// Vide : adresse, masque et passerelle donnés par le DHCP.
    pub addresses: Vec<Address>,
    pub gateway: Option<Ipv4Addr>,
    /// Vide : DNS donnés par le DHCP.
    pub dns: Vec<Ipv4Addr>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetProfile {
    pub id: Uuid,
    pub name: String,
    pub config: NetConfig,
}
