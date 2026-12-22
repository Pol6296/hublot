//! Supervision (essai) : serveurs Zabbix et Grafana, en lecture seule.
//! Types partagés et configuration `supervision.json`, qui ne contient aucun jeton.
use std::fmt;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

pub mod grafana;
pub mod matching;
pub mod zabbix;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerKind {
    Zabbix,
    Grafana,
}

/// Serveur de supervision. Son jeton est dans le coffre, à l'identifiant `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: Uuid,
    pub kind: ServerKind,
    pub name: String,
    pub url: String,
    /// Dossier du client ; vide = toutes les fiches.
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub accept_invalid_cert: bool,
}

impl Server {
    /// Ce serveur concerne-t-il une fiche rangée dans `folder` ?
    pub fn covers(&self, folder: &str) -> bool {
        self.folder.is_empty() || folder == self.folder || folder.strip_prefix(&self.folder).is_some_and(|r| r.starts_with('/'))
    }
}

/// Hôte Zabbix choisi à la main pour une fiche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub entry: Uuid,
    pub server: Uuid,
    pub hostid: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TvContent {
    Problems,
    /// `url` : adresse complète du dashboard, sans jeton.
    Dashboard {
        server: Uuid,
        title: String,
        url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TvPage {
    pub content: TvContent,
    pub seconds: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub servers: Vec<Server>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub tv: Vec<TvPage>,
}

impl Config {
    /// Fichier absent = aucune supervision. Illisible = erreur, à ne pas écraser.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).with_context(|| format!("{} illisible", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("lecture de {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        crate::store::write_durable(&path.with_extension("json.tmp"), path, &serde_json::to_vec_pretty(self)?)
    }

    pub fn server(&self, id: Uuid) -> Option<&Server> {
        self.servers.iter().find(|s| s.id == id)
    }

    /// Retire un serveur, ses associations et ses pages TV.
    pub fn remove_server(&mut self, id: Uuid) {
        self.servers.retain(|s| s.id != id);
        self.links.retain(|l| l.server != id);
        self.tv.retain(|p| !matches!(&p.content, TvContent::Dashboard { server, .. } if *server == id));
    }

    /// Suit le renommage d'un dossier du carnet. Renvoie `true` si un serveur a changé.
    pub fn rename_folder(&mut self, from: &str, to: &str) -> bool {
        let mut changed = false;
        for s in self.servers.iter_mut().filter(|s| !s.folder.is_empty()) {
            let new = match s.folder.strip_prefix(from) {
                Some("") => to.to_string(),
                Some(rest) if rest.starts_with('/') => format!("{to}{rest}").trim_start_matches('/').to_string(),
                _ => continue,
            };
            changed |= new != s.folder;
            s.folder = new;
        }
        changed
    }
}

/// Jeton d'API : jamais affiché, effacé de la mémoire à sa destruction.
#[derive(Clone)]
pub struct Token(Zeroizing<String>);

impl Token {
    /// `None` si le jeton est vide ou contient un caractère interdit dans un en-tête HTTP.
    pub fn new(s: &str) -> Option<Self> {
        let s = s.trim();
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())).then(|| Self(Zeroizing::new(s.to_string())))
    }

    /// Réservé à l'en-tête `Authorization`.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(***)")
    }
}

/// Échec d'un relevé. Aucun message ne reprend le corps d'une réponse : un serveur pourrait y recopier le jeton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Adresse introuvable ou connexion refusée.
    Unreachable,
    Timeout,
    Certificate,
    Redirected,
    /// Jeton refusé.
    Denied,
    /// Jeton valide mais droits insuffisants.
    Forbidden,
    Http(u16),
    /// Réponse qui n'a pas la forme attendue.
    Unreadable,
    TooLarge,
    /// Version de Zabbix lue, non prise en charge.
    Version(String),
    /// Erreur renvoyée par l'API, par son seul code.
    Api(i64),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => f.write_str("serveur injoignable"),
            Self::Timeout => f.write_str("le serveur ne répond pas à temps"),
            Self::Certificate => f.write_str("certificat non reconnu : connexion refusée"),
            Self::Redirected => f.write_str("le serveur renvoie vers une autre adresse : vérifie l'URL"),
            Self::Denied => f.write_str("jeton refusé"),
            Self::Forbidden => f.write_str("droits du jeton insuffisants"),
            Self::Http(code) => write!(f, "le serveur a répondu {code}"),
            Self::Unreadable => f.write_str("réponse illisible : vérifie l'URL"),
            Self::TooLarge => f.write_str("réponse trop longue"),
            Self::Version(v) => write!(f, "Zabbix {v} n'est pas pris en charge : cet essai demande Zabbix 7.0"),
            Self::Api(code) => write!(f, "erreur {code} renvoyée par l'API"),
        }
    }
}

impl std::error::Error for Failure {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Get,
    Post,
}

#[derive(Debug)]
pub struct Request<'a> {
    pub verb: Verb,
    pub url: String,
    pub token: Option<&'a Token>,
    /// JSON ; vide pour un `GET`.
    pub body: Vec<u8>,
    pub accept_invalid_cert: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Envoi HTTP : WinHTTP dans l'application, faux dans les tests.
/// Ne suit aucune redirection (`Failure::Redirected`) et borne la durée et la taille.
pub trait Transport {
    fn send(&self, request: &Request) -> Result<Response, Failure>;
}

/// Adresse saisie → racine sans `/` final. Refuse tout ce qui n'est pas `http(s)://hôte[:port][/chemin]` :
/// pas d'identifiant, de paramètre ni d'ancre, donc pas de jeton dans une URL.
pub fn parse_base(input: &str) -> Option<String> {
    let s = input.trim();
    let (scheme, rest) = s.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https") || !rest.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    if rest.contains(['?', '#', '@', '\\', '"', '<', '>']) || rest.starts_with(['/', ':']) || rest.is_empty() {
        return None;
    }
    let rest = rest.trim_end_matches('/').trim_end_matches("/api_jsonrpc.php").trim_end_matches('/');
    Some(format!("{scheme}://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(folder: &str) -> Server {
        let (id, url) = (Uuid::new_v4(), "https://zbx.exemple.test".into());
        Server { id, kind: ServerKind::Zabbix, name: "Z".into(), url, folder: folder.into(), accept_invalid_cert: false }
    }

    #[test]
    fn portee_d_un_dossier_client() {
        let s = server("Clients/Acme");
        assert!(s.covers("Clients/Acme") && s.covers("Clients/Acme/Paris"));
        assert!(!s.covers("Clients/Acme2") && !s.covers("Clients") && !s.covers(""));
        assert!(server("").covers("") && server("").covers("Clients/Acme"));
    }

    #[test]
    fn adresses_acceptees_et_refusees() {
        assert_eq!(parse_base(" https://zbx.lan/zabbix/ ").as_deref(), Some("https://zbx.lan/zabbix"));
        assert_eq!(parse_base("HTTP://10.0.0.1:8080/api_jsonrpc.php").as_deref(), Some("http://10.0.0.1:8080"));
        for bad in
            ["zbx.lan", "ftp://x", "https://", "https:///x", "https://moi:secret@zbx", "https://zbx?token=x", "https://a b", "https://z#x"]
        {
            assert_eq!(parse_base(bad), None, "{bad}");
        }
    }

    #[test]
    fn configuration_relue_et_fichier_illisible_garde() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("supervision.json");
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        let s = server("Clients/Acme");
        let dash = TvContent::Dashboard { server: s.id, title: "Réseau".into(), url: "https://g/d/a".into() };
        let mut c = Config {
            links: vec![Link { entry: Uuid::new_v4(), server: s.id, hostid: "10".into() }],
            tv: vec![TvPage { content: TvContent::Problems, seconds: 30 }, TvPage { content: dash, seconds: 60 }],
            servers: vec![s.clone()],
        };
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), c);
        assert!(c.rename_folder("Clients/Acme", "Clients/Beta") && c.servers[0].folder == "Clients/Beta");
        assert!(c.rename_folder("Clients", "Tous") && c.servers[0].folder == "Tous/Beta");
        assert!(!c.rename_folder("Tous/Be", "X"));
        c.remove_server(s.id);
        assert!(c.servers.is_empty() && c.links.is_empty() && c.tv.len() == 1);
        std::fs::write(&path, "{abîmé").unwrap();
        assert!(Config::load(&path).is_err());
    }

    #[test]
    fn jeton_jamais_affiche() {
        let t = Token::new(" secret-123\n").unwrap();
        assert_eq!(t.expose(), "secret-123");
        let r = Request { verb: Verb::Get, url: "https://x".into(), token: Some(&t), body: vec![], accept_invalid_cert: false };
        assert!(!format!("{t:?} {r:?}").contains("secret"));
        assert!(Token::new("a\r\nX-Autre: b").is_none() && Token::new("  ").is_none());
    }
}
