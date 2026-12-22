//! Client Grafana, en lecture seule.
use serde::Deserialize;
use serde_json::Value;

use super::{parse_base, Failure, Request, Server, Token, Transport, Verb};

const PAR_PAGE: usize = 1000;
const PAGES_MAX: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dashboard {
    pub uid: String,
    pub title: String,
    pub folder: String,
    /// Adresse complète, sur le serveur configuré.
    pub url: String,
}

/// Résultat de `/api/search`, réduit aux champs utiles.
#[derive(Deserialize)]
struct Hit {
    uid: String,
    title: String,
    url: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, rename = "folderTitle")]
    folder: String,
}

/// Tous les dashboards visibles avec ce jeton, triés par dossier puis titre.
pub fn dashboards(transport: &dyn Transport, server: &Server, token: &Token) -> Result<Vec<Dashboard>, Failure> {
    let base = parse_base(&server.url).ok_or(Failure::Unreachable)?;
    // Origine `schéma://hôte[:port]`, puis chemin éventuel (`/grafana`).
    let hote = base.find("://").map_or(0, |i| i + 3);
    let (origine, chemin) = base.split_at(base[hote..].find('/').map_or(base.len(), |i| hote + i));
    let prefixe = format!("{chemin}/");

    let mut liste = Vec::new();
    for page in 1..=PAGES_MAX {
        let url = format!("{base}/api/search?type=dash-db&limit={PAR_PAGE}&page={page}");
        let request =
            Request { verb: Verb::Get, url, token: Some(token), body: Vec::new(), accept_invalid_cert: server.accept_invalid_cert };
        let response = transport.send(&request)?;
        match response.status {
            200 => {}
            401 => return Err(Failure::Denied),
            403 => return Err(Failure::Forbidden),
            code => return Err(Failure::Http(code)),
        }
        let hits: Vec<Value> = serde_json::from_slice(&response.body).map_err(|_| Failure::Unreadable)?;
        let lus = hits.len();
        // Un résultat abîmé ou hostile est ignoré, les autres sont gardés.
        liste.extend(hits.into_iter().filter_map(|v| Hit::deserialize(v).ok()).filter(|h| h.kind == "dash-db" && chemin_sur(&h.url)).map(
            |h| {
                let racine = if h.url.starts_with(&prefixe) { origine } else { base.as_str() };
                Dashboard { url: format!("{racine}{}", h.url), uid: h.uid, title: h.title, folder: h.folder }
            },
        ));
        if lus < PAR_PAGE {
            break;
        }
    }
    liste.sort_by_cached_key(|d| (d.folder.to_lowercase(), d.title.to_lowercase()));
    Ok(liste)
}

/// Chemin relatif à la racine, qui ne peut ni changer de serveur ni remonter.
fn chemin_sur(url: &str) -> bool {
    let chemin = url.split(['?', '#']).next().unwrap_or_default();
    url.starts_with('/')
        && !url.starts_with("//")
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        // `%2e` vaut `.` pour un navigateur.
        && !chemin.split('/').any(|s| s.to_ascii_lowercase().replace("%2e", ".") == "..")
}

/// Adresse d'affichage sur la TV.
pub fn kiosk_url(url: &str) -> String {
    let (avant, ancre) = url.split_at(url.find('#').unwrap_or(url.len()));
    let mut adresse = avant.to_string();
    for ajout in ["kiosk", "refresh=1m"] {
        let cle = |p: &str| p.split('=').next().map(str::to_string);
        let present = adresse.split_once('?').is_some_and(|(_, q)| q.split('&').any(|p| cle(p) == cle(ajout)));
        if !present {
            if !adresse.contains('?') {
                adresse.push('?');
            } else if !adresse.ends_with(['?', '&']) {
                adresse.push('&');
            }
            adresse.push_str(ajout);
        }
    }
    adresse + ancre
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::{json, Value};

    use super::super::{Request, Response, ServerKind, Verb};
    use super::*;

    const JETON: &str = "glsa-secret-123";

    /// Verbe, URL, bon jeton, corps vide, certificat accepté.
    type Vue = (Verb, String, bool, bool, bool);

    /// Rend les réponses dans l'ordre et note les requêtes.
    struct Faux {
        reponses: RefCell<Vec<Response>>,
        vues: RefCell<Vec<Vue>>,
    }

    impl Faux {
        fn new(reponses: Vec<(u16, Vec<u8>)>) -> Self {
            let reponses = reponses.into_iter().rev().map(|(status, body)| Response { status, body }).collect();
            Self { reponses: RefCell::new(reponses), vues: RefCell::default() }
        }

        fn avec(hits: Value) -> Self {
            Self::new(vec![(200, hits.to_string().into_bytes())])
        }

        fn urls(&self) -> Vec<String> {
            self.vues.borrow().iter().map(|v| v.1.clone()).collect()
        }
    }

    impl Transport for Faux {
        fn send(&self, r: &Request) -> Result<Response, Failure> {
            let jeton = r.token.is_some_and(|t| t.expose() == JETON);
            self.vues.borrow_mut().push((r.verb, r.url.clone(), jeton, r.body.is_empty(), r.accept_invalid_cert));
            self.reponses.borrow_mut().pop().ok_or(Failure::Unreachable)
        }
    }

    fn serveur(url: &str) -> Server {
        let (id, url) = (uuid::Uuid::new_v4(), url.to_string());
        Server { id, kind: ServerKind::Grafana, name: "G".into(), url, folder: String::new(), accept_invalid_cert: false }
    }

    fn lire(faux: &Faux, url: &str) -> Result<Vec<Dashboard>, Failure> {
        dashboards(faux, &serveur(url), &Token::new(JETON).unwrap())
    }

    fn hit(uid: &str, titre: &str, url: &str) -> Value {
        json!({ "uid": uid, "title": titre, "url": url, "type": "dash-db", "tags": [] })
    }

    fn dans(mut hit: Value, dossier: &str) -> Value {
        hit["folderTitle"] = dossier.into();
        hit
    }

    #[test]
    fn reponse_normale_filtree_et_triee() {
        let mut dossier = hit("f", "Réseau", "/dashboards/f/f/reseau");
        dossier["type"] = "dash-folder".into();
        let faux = Faux::avec(json!([
            dans(hit("c", "zeta", "/d/c/zeta"), "Réseau"),
            dossier,
            dans(hit("b", "Alpha", "/d/b/alpha"), "réseau"),
            dans(hit("d", "Disques", "/d/d/disques"), "Baies"),
            hit("a", "Vue", "/d/a/vue"),
        ]));
        let d = lire(&faux, "https://g.exemple.test:3000").unwrap();
        assert_eq!(d.iter().map(|d| d.uid.as_str()).collect::<Vec<_>>(), ["a", "d", "b", "c"]);
        let attendu =
            Dashboard { uid: "a".into(), title: "Vue".into(), folder: String::new(), url: "https://g.exemple.test:3000/d/a/vue".into() };
        assert_eq!(d[0], attendu);
        assert_eq!(d[1].folder, "Baies");
        assert_eq!(faux.urls(), ["https://g.exemple.test:3000/api/search?type=dash-db&limit=1000&page=1"]);
    }

    #[test]
    fn aucun_dashboard() {
        assert_eq!(lire(&Faux::avec(json!([])), "https://g.test"), Ok(vec![]));
    }

    fn page(n: usize, debut: usize) -> (u16, Vec<u8>) {
        let hits: Vec<Value> = (debut..debut + n).map(|i| hit(&i.to_string(), &format!("T{i:05}"), "/d/x/y")).collect();
        (200, Value::from(hits).to_string().into_bytes())
    }

    #[test]
    fn deux_pages_puis_arret() {
        let faux = Faux::new(vec![page(1000, 0), page(3, 1000)]);
        assert_eq!(lire(&faux, "https://g.test").unwrap().len(), 1003);
        let urls = faux.urls();
        assert_eq!(urls.len(), 2);
        assert!(urls[1].ends_with("&page=2"));
    }

    #[test]
    fn cinq_pages_au_plus() {
        let faux = Faux::new((0..6).map(|p| page(1000, p * 1000)).collect());
        assert_eq!(lire(&faux, "https://g.test").unwrap().len(), 5000);
        assert_eq!(faux.urls().len(), 5);
    }

    #[test]
    fn erreurs_sans_jeton() {
        let cas: [(u16, &str, Failure); 5] = [
            (401, JETON, Failure::Denied),
            (403, JETON, Failure::Forbidden),
            (500, JETON, Failure::Http(500)),
            (200, "<html>glsa-secret-123", Failure::Unreadable),
            (200, r#"{"message":"glsa-secret-123"}"#, Failure::Unreadable),
        ];
        for (status, corps, attendu) in cas {
            let e = lire(&Faux::new(vec![(status, corps.into())]), "https://g.test").unwrap_err();
            assert!(!format!("{e} {e:?}").contains(JETON));
            assert_eq!(e, attendu);
        }
        // Échec à la deuxième page : pas de liste partielle.
        assert_eq!(lire(&Faux::new(vec![page(1000, 0)]), "https://g.test"), Err(Failure::Unreachable));
    }

    #[test]
    fn seulement_des_get_jeton_hors_des_url() {
        let faux = Faux::new(vec![page(1000, 0), page(0, 0)]);
        let mut s = serveur("https://g.test");
        s.accept_invalid_cert = true;
        dashboards(&faux, &s, &Token::new(JETON).unwrap()).unwrap();
        for (verbe, url, jeton, corps_vide, cert) in faux.vues.borrow().iter() {
            assert_eq!((*verbe, *jeton, *corps_vide, *cert), (Verb::Get, true, true, true));
            assert!(!url.contains(JETON));
        }
    }

    #[test]
    fn url_hostile_ou_abimee_ignoree() {
        let mauvaises = [
            "https://autre.test/d/a",
            "//autre.test/d/a",
            "/\\autre.test",
            "\\\\autre.test",
            "javascript:alert(1)",
            "@autre.test/d/a",
            "d/a",
            "",
            "/d/a b",
            "/d/a\n",
            "/d/a\u{0}",
            "/d/a\u{a0}",
            "/d/../../x",
            "/d/%2e%2E/x",
            "/d/.%2e?x=1",
            "/d/..",
        ];
        let mut hits: Vec<Value> = mauvaises.iter().map(|u| hit("x", "x", u)).collect();
        hits.extend([json!({ "uid": "x", "title": "x", "type": "dash-db" }), json!(null), json!(12)]);
        hits.push(json!({ "uid": "x", "title": "x", "url": 3, "type": "dash-db" }));
        hits.push(hit("ok", "ok", "/d/ok/a..b?from=now-1h..now"));
        for base in ["https://g.test", "https://g.test/grafana"] {
            let d = lire(&Faux::avec(hits.clone().into()), base).unwrap();
            assert_eq!(d.len(), 1, "{d:?}");
            assert_eq!(d[0].url, format!("{base}/d/ok/a..b?from=now-1h..now"));
        }
    }

    #[test]
    fn grafana_sous_un_chemin() {
        for url in ["/grafana/d/a/vue", "/d/a/vue"] {
            let faux = Faux::avec(json!([hit("a", "a", url)]));
            let d = lire(&faux, "https://g.test:8443/grafana/").unwrap();
            assert_eq!(d[0].url, "https://g.test:8443/grafana/d/a/vue");
            assert_eq!(faux.urls(), ["https://g.test:8443/grafana/api/search?type=dash-db&limit=1000&page=1"]);
        }
        // `/grafana2` n'est pas sous `/grafana`.
        let d = lire(&Faux::avec(json!([hit("a", "a", "/grafana2/d/a")])), "https://g.test/grafana").unwrap();
        assert_eq!(d[0].url, "https://g.test/grafana/grafana2/d/a");
    }

    #[test]
    fn adresse_de_serveur_invalide_sans_appel() {
        let faux = Faux::avec(json!([]));
        assert_eq!(lire(&faux, "ftp://g.test"), Err(Failure::Unreachable));
        assert!(faux.urls().is_empty());
    }

    #[test]
    fn adresse_kiosque() {
        for (avant, apres) in [
            ("https://g.test/d/a", "https://g.test/d/a?kiosk&refresh=1m"),
            ("https://g.test/d/a?orgId=2", "https://g.test/d/a?orgId=2&kiosk&refresh=1m"),
            ("https://g.test/d/a?refresh=5s", "https://g.test/d/a?refresh=5s&kiosk"),
            ("https://g.test/d/a?kiosk=tv", "https://g.test/d/a?kiosk=tv&refresh=1m"),
            ("https://g.test/d/a?", "https://g.test/d/a?kiosk&refresh=1m"),
            ("https://g.test/d/a#p", "https://g.test/d/a?kiosk&refresh=1m#p"),
        ] {
            assert_eq!(kiosk_url(avant), apres);
            assert_eq!(kiosk_url(apres), apres);
        }
    }
}
