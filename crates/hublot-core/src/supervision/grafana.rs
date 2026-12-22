//! Client Grafana, en lecture seule.
use super::{Failure, Server, Token, Transport};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dashboard {
    pub uid: String,
    pub title: String,
    pub folder: String,
    /// Adresse complète, sur le serveur configuré.
    pub url: String,
}

/// Tous les dashboards visibles avec ce jeton, triés par dossier puis titre.
pub fn dashboards(_transport: &dyn Transport, _server: &Server, _token: &Token) -> Result<Vec<Dashboard>, Failure> {
    Err(Failure::Unreadable)
}

/// Adresse d'affichage sur la TV.
pub fn kiosk_url(url: &str) -> String {
    url.to_string()
}
