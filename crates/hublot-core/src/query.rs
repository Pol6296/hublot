//! Recherche dans le carnet : mots libres, et filtres `client:acme type:ssh`.
//!
//! Tout mot sans filtre reconnu reste une recherche simple, comme avant.
use crate::fuzzy::{contains, score};
use crate::live::Health;
use crate::model::EntryStatus;
use crate::Entry;
use uuid::Uuid;

/// Aide affichée sous une recherche.
pub const HELP: &str = msg!("Filtres : client:acme  type:ssh  nom:srv  hote:10.0  compte:admin  tag:prod  etat:injoignable");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Client,
    Type,
    Name,
    Host,
    Account,
    Tag,
    State,
}

/// Noms français et anglais, dans toutes les langues : l'aide montre les anglais hors du français.
fn field(name: &str) -> Option<Field> {
    Some(match name.to_lowercase().as_str() {
        "client" | "dossier" | "folder" => Field::Client,
        "type" => Field::Type,
        "nom" | "name" => Field::Name,
        "hote" | "hôte" | "ip" | "adresse" | "host" | "address" => Field::Host,
        "compte" | "utilisateur" | "account" | "user" => Field::Account,
        "tag" | "etiquette" | "étiquette" => Field::Tag,
        "etat" | "état" | "state" => Field::State,
        _ => return None,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    filters: Vec<(Field, String)>,
    /// Mots sans filtre, pour la recherche simple.
    pub text: String,
}

impl Query {
    /// Lit la saisie. Une valeur avec des espaces se met entre guillemets : `client:"acme lyon"`.
    pub fn parse(input: &str) -> Self {
        let mut q = Self::default();
        let mut rest = input.trim_start();
        while !rest.is_empty() {
            let word_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let named = rest[..word_end].split_once(':').and_then(|(k, _)| Some((field(k)?, k.len() + 1)));
            let end = match named {
                Some((f, start)) => {
                    let value = &rest[start..];
                    let (v, used) = match value.strip_prefix('"') {
                        Some(q) => q.find('"').map_or((q, value.len()), |i| (&q[..i], i + 2)),
                        None => (&value[..word_end - start], word_end - start),
                    };
                    // `type:` en cours de frappe ne filtre pas encore.
                    if !v.trim().is_empty() {
                        q.filters.push((f, v.trim().to_string()));
                    }
                    start + used
                }
                None => {
                    if !q.text.is_empty() {
                        q.text.push(' ');
                    }
                    q.text.push_str(&rest[..word_end]);
                    word_end
                }
            };
            rest = rest[end..].trim_start();
        }
        q
    }

    pub fn has_filters(&self) -> bool {
        !self.filters.is_empty()
    }

    /// La recherche dépend de l'état en direct : elle change sans que rien ne soit tapé.
    pub fn uses_state(&self) -> bool {
        self.filters.iter().any(|(f, _)| *f == Field::State)
    }

    /// La fiche passe-t-elle les filtres ? Le même filtre répété vaut « ou ».
    pub fn accepts(&self, e: &Entry, health: Health) -> bool {
        self.filters.iter().all(|(f, _)| self.filters.iter().any(|(g, v)| g == f && matches(*f, v, e, health)))
    }

    /// Score de la fiche, `None` si elle ne correspond pas.
    pub fn score(&self, e: &Entry, key: &str, health: Health) -> Option<i32> {
        self.accepts(e, health).then(|| score(&self.text, key)).flatten()
    }

    /// Position des fiches trouvées, la meilleure d'abord.
    pub fn rank(&self, entries: &[Entry], health: impl Fn(Uuid) -> Health) -> Vec<usize> {
        let mut found: Vec<(usize, i32)> =
            entries.iter().enumerate().filter_map(|(i, e)| Some((i, self.score(e, &e.search_key(), health(e.id))?))).collect();
        found.sort_by_key(|(_, s)| std::cmp::Reverse(*s));
        found.into_iter().map(|(i, _)| i).collect()
    }
}

fn matches(f: Field, v: &str, e: &Entry, health: Health) -> bool {
    match f {
        Field::Client => contains(v, &e.folder),
        // « ssh » ne doit pas trouver « Synology » : début du nom seulement.
        Field::Type => [e.type_label(), e.protocol.label()].iter().any(|t| t.to_lowercase().starts_with(&v.to_lowercase())),
        Field::Name => contains(v, &e.name),
        Field::Host => contains(v, &e.host),
        Field::Account => contains(v, &format!("{}\\{}", e.domain, e.username)),
        Field::Tag => e.tags.iter().any(|t| contains(v, t)),
        Field::State => {
            let is = |words: &[&str]| words.iter().any(|w| contains(v, w) && w.chars().next() == plain_first(v));
            is(&["joignable", "en ligne", "up", "online"]) && health == Health::Up
                || is(&["injoignable", "hors ligne", "down", "offline"]) && health == Health::Down
                || is(&["inconnu", "unknown"]) && health == Health::Unknown
                || is(&["favori", "favorite"]) && e.favorite
                || is(&["maintenance"]) && e.status == EntryStatus::Maintenance
                || is(&["hors service", "retired"]) && e.status == EntryStatus::OutOfService
                || is(&["verrouillé", "locked"]) && e.status == EntryStatus::Locked
        }
    }
}

/// « joignable » ne doit pas trouver « injoignable ».
fn plain_first(v: &str) -> Option<char> {
    v.chars().next().and_then(|c| c.to_lowercase().next())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Protocol, WebKind};

    fn entries() -> Vec<Entry> {
        let e = |name: &str, p, folder: &str, host: &str| Entry { folder: folder.into(), host: host.into(), ..Entry::new(name, p) };
        let mut v = vec![
            e("SRV-AD", Protocol::Rdp, "Clients/Acmé Lyon", "10.0.0.5"),
            e("routeur", Protocol::Ssh, "Clients/Acmé Lyon", "10.0.0.1"),
            e("web", Protocol::Ssh, "Clients/Beta", "srv.beta.exemple"),
            e("NAS", Protocol::Web, "Clients/Beta", "10.1.0.9"),
        ];
        v[3].web_kind = WebKind::Synology;
        v[1].tags = vec!["prod".into()];
        (v[2].username, v[2].domain) = ("admin".into(), "BETA".into());
        v[0].status = EntryStatus::Maintenance;
        v
    }

    fn find(q: &str) -> Vec<String> {
        let q = Query::parse(q);
        let health = |e: &Entry| match e.name.as_str() {
            "SRV-AD" => Health::Up,
            "routeur" => Health::Down,
            _ => Health::Unknown,
        };
        let key = |e: &Entry| format!("{} {} {}", e.name, e.host, e.folder);
        entries().iter().filter(|e| q.score(e, &key(e), health(e)).is_some()).map(|e| e.name.clone()).collect()
    }

    #[test]
    fn filters() {
        assert_eq!(find("client:acme"), ["SRV-AD", "routeur"], "sans accent ni casse");
        assert_eq!(find("client:acme type:ssh"), ["routeur"]);
        assert_eq!(find("TYPE:ssh"), ["routeur", "web"]);
        assert_eq!(find("type:synology"), ["NAS"]);
        assert_eq!(find("type:web"), ["NAS"]);
        assert_eq!(find("type:rdp type:web"), ["SRV-AD", "NAS"], "répété : l'un ou l'autre");
        assert_eq!(find("client:\"acme lyon\" nom:rout"), ["routeur"]);
        assert_eq!(find("client:\"acme"), ["SRV-AD", "routeur"], "guillemet pas encore fermé");
        assert_eq!(find("hote:10.0"), ["SRV-AD", "routeur"]);
        assert_eq!(find("ip:10.1 tag:prod"), [""; 0]);
        assert_eq!(find("tag:PROD"), ["routeur"]);
        assert_eq!(find("compte:beta\\adm"), ["web"]);
        assert_eq!(find("client:beta srv"), ["web"], "filtre et mots libres");
    }

    #[test]
    fn states() {
        assert_eq!(find("etat:injoignable"), ["routeur"]);
        assert_eq!(find("état:joignable"), ["SRV-AD"]);
        assert_eq!(find("etat:inconnu"), ["web", "NAS"]);
        assert_eq!(find("etat:maint"), ["SRV-AD"]);
        assert_eq!(find("etat:nimporte"), [""; 0]);
        assert!(Query::parse("etat:up").uses_state() && !Query::parse("type:ssh").uses_state());
    }

    /// Sans filtre reconnu, la saisie passe telle quelle : adresses et ports compris.
    #[test]
    fn plain_search_is_unchanged() {
        for s in ["srv ad", "10.0.0.5:3389", "https://a:b", "fe80::1", "inconnu:x", ":", ""] {
            let q = Query::parse(s);
            assert_eq!((q.text.as_str(), q.has_filters()), (s, false));
        }
        assert_eq!(find("type:").len(), 4, "filtre pas encore rempli");
        assert_eq!(find("").len(), 4);
        assert_eq!(Query::parse("  type:ssh   srv   ad ").text, "srv ad");
    }
}
