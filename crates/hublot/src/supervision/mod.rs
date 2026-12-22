//! Supervision Zabbix et Grafana (essai), en lecture seule.
use uuid::Uuid;

pub mod http;
pub mod settings;
pub mod state;
pub mod tv;
pub mod view;
pub mod wall;

/// Au-delà, un relevé réussi ne dit plus rien de l'état actuel.
pub const STALE_AFTER: i64 = 150;

/// Un serveur Zabbix vu par la page Problèmes et la TV.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerView {
    pub name: String,
    pub failure: Option<String>,
    /// Dernier relevé réussi, en secondes depuis l'epoch Unix.
    pub last_ok: Option<i64>,
}

impl ServerView {
    /// L'état affiché est-il celui d'aujourd'hui ?
    pub fn known(&self, now: i64) -> bool {
        self.failure.is_none() && self.last_ok.is_some_and(|t| now - t <= STALE_AFTER)
    }
}

/// Un problème, prêt à afficher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Rang de son serveur dans `Board::servers`.
    pub server: usize,
    pub severity: u8,
    pub host: String,
    pub client: String,
    pub name: String,
    pub since: i64,
    pub acknowledged: bool,
    /// Fiche à laquelle un double-clic connecte.
    pub entry: Option<Uuid>,
}

/// Problèmes de tous les serveurs Zabbix, du plus grave au moins grave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Board {
    pub servers: Vec<ServerView>,
    pub rows: Vec<Row>,
}

impl Board {
    /// La ligne vient-elle d'un serveur dont l'état est connu ?
    pub fn current(&self, r: &Row, now: i64) -> bool {
        self.servers.get(r.server).is_some_and(|s| s.known(now))
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// « 45 s », « 12 min », « 3 h 05 », « 2 j 4 h ».
pub fn duration(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        3600..86_400 => format!("{} h {:02}", s / 3600, s % 3600 / 60),
        _ => format!("{} j {} h", s / 86_400, s % 86_400 / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durees_et_fraicheur() {
        let shown = [45, 725, 11_100, 187_200, -5].map(duration);
        assert_eq!(shown, ["45 s", "12 min", "3 h 05", "2 j 4 h", "0 s"]);
        let mut v = ServerView { name: "Z".into(), failure: None, last_ok: Some(1000) };
        assert!(v.known(1150) && !v.known(1151));
        v.failure = Some("serveur injoignable".into());
        assert!(!v.known(1000) && !ServerView::default().known(0));
    }
}
