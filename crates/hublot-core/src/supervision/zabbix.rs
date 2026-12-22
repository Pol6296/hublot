//! Client Zabbix 7.0, en lecture seule.
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Value};

use super::{parse_base, Failure, Request, Server, Token, Transport, Verb};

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

/// Seules méthodes que l'application sait envoyer : toutes en lecture.
#[derive(Clone, Copy)]
enum Method {
    ApiVersion,
    HostGet,
    ProblemGet,
    TriggerGet,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Self::ApiVersion => "apiinfo.version",
            Self::HostGet => "host.get",
            Self::ProblemGet => "problem.get",
            Self::TriggerGet => "trigger.get",
        }
    }
}

struct Client<'a> {
    transport: &'a dyn Transport,
    url: String,
    accept_invalid_cert: bool,
}

impl Client<'_> {
    fn call(&self, method: Method, params: Value, token: Option<&Token>) -> Result<Value, Failure> {
        let body = json!({"jsonrpc": "2.0", "method": method.name(), "params": params, "id": 1});
        let response = self.transport.send(&Request {
            verb: Verb::Post,
            url: self.url.clone(),
            token,
            body: body.to_string().into_bytes(),
            accept_invalid_cert: self.accept_invalid_cert,
        })?;
        match response.status {
            200 => {}
            401 => return Err(Failure::Denied),
            403 => return Err(Failure::Forbidden),
            code => return Err(Failure::Http(code)),
        }
        let mut answer: Value = serde_json::from_slice(&response.body).map_err(|_| Failure::Unreadable)?;
        if let Some(error) = answer.get("error") {
            return Err(api_failure(error));
        }
        answer.get_mut("result").map(Value::take).ok_or(Failure::Unreadable)
    }
}

/// Classe une erreur de l'API sans rien en recopier, hormis son code.
fn api_failure(error: &Value) -> Failure {
    let text = ["data", "message"].iter().filter_map(|k| error[*k].as_str()).collect::<Vec<_>>().join(" ").to_lowercase();
    if ["not authori", "re-login", "token expired"].iter().any(|m| text.contains(m)) {
        Failure::Denied
    } else if text.contains("no permissions") {
        Failure::Forbidden
    } else {
        error["code"].as_i64().map_or(Failure::Unreadable, Failure::Api)
    }
}

// Un champ absent ou mal formé fait échouer tout le relevé : rien n'est écarté en silence.
fn list(v: &Value) -> Result<&[Value], Failure> {
    v.as_array().map(Vec::as_slice).ok_or(Failure::Unreadable)
}

fn string(v: &Value) -> Result<String, Failure> {
    v.as_str().map(str::to_string).ok_or(Failure::Unreadable)
}

/// Identifiant reçu en texte ou en nombre.
fn id(v: &Value) -> Result<String, Failure> {
    match v {
        Value::String(s) if !s.is_empty() => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(Failure::Unreadable),
    }
}

/// Entier reçu en nombre ou en texte.
fn int(v: &Value) -> Result<i64, Failure> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok()).ok_or(Failure::Unreadable)
}

fn host(v: &Value) -> Result<Host, Failure> {
    let interfaces = list(&v["interfaces"])?;
    let addresses = |key: &str| interfaces.iter().filter_map(|i| i[key].as_str()).filter(|s| !s.is_empty()).map(str::to_string).collect();
    Ok(Host {
        hostid: id(&v["hostid"])?,
        host: string(&v["host"])?,
        name: string(&v["name"])?,
        ips: addresses("ip"),
        dns: addresses("dns"),
        maintenance: int(&v["maintenance_status"])? == 1,
    })
}

/// Problème et identifiant de son trigger ; les hôtes sont ajoutés ensuite.
fn problem(v: &Value) -> Result<(String, Problem), Failure> {
    let severity = u8::try_from(int(&v["severity"])?).ok().filter(|s| *s <= 5).ok_or(Failure::Unreadable)?;
    let problem = Problem {
        eventid: id(&v["eventid"])?,
        name: string(&v["name"])?,
        severity,
        since: int(&v["clock"])?,
        acknowledged: int(&v["acknowledged"])? == 1,
        hosts: Vec::new(),
    };
    Ok((id(&v["objectid"])?, problem))
}

/// Accepte `7.0` et `7.0.x`. La valeur refusée n'est reprise que si elle ressemble à une version.
fn check_version(v: String) -> Result<String, Failure> {
    let patch = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if v == "7.0" || v.strip_prefix("7.0.").is_some_and(patch) {
        return Ok(v);
    }
    let plausible = v.len() <= 16 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
    Err(Failure::Version(if plausible { v } else { "inconnue".into() }))
}

/// Relevé complet d'un serveur. Un seul appel en échec fait échouer le relevé.
pub fn fetch(transport: &dyn Transport, server: &Server, token: &Token) -> Result<Snapshot, Failure> {
    let base = parse_base(&server.url).ok_or(Failure::Unreadable)?;
    let client = Client { transport, url: format!("{base}/api_jsonrpc.php"), accept_invalid_cert: server.accept_invalid_cert };
    // Sans jeton : il ne part qu'une fois la version acceptée.
    let version = check_version(string(&client.call(Method::ApiVersion, json!([]), None)?)?)?;

    let params = json!({
        "output": ["hostid", "host", "name", "maintenance_status"],
        "selectInterfaces": ["ip", "dns"],
        "monitored_hosts": true,
    });
    let hosts = list(&client.call(Method::HostGet, params, Some(token))?)?.iter().map(host).collect::<Result<_, _>>()?;

    let params = json!({
        "output": ["eventid", "objectid", "name", "severity", "clock", "acknowledged"],
        "source": 0,
        "object": 0,
        "suppressed": false,
    });
    let raw = list(&client.call(Method::ProblemGet, params, Some(token))?)?.iter().map(problem).collect::<Result<Vec<_>, _>>()?;

    // `problem.get` ne donne pas les hôtes : ils viennent du trigger.
    let mut triggers: HashMap<String, Vec<(String, String)>> = HashMap::new();
    if !raw.is_empty() {
        let ids: BTreeSet<&str> = raw.iter().map(|(trigger, _)| trigger.as_str()).collect();
        let params = json!({"output": ["triggerid"], "triggerids": ids, "selectHosts": ["hostid", "name"], "monitored": true});
        for t in list(&client.call(Method::TriggerGet, params, Some(token))?)? {
            let hosts = list(&t["hosts"])?.iter().map(|h| Ok((id(&h["hostid"])?, string(&h["name"])?))).collect::<Result<_, Failure>>()?;
            triggers.insert(id(&t["triggerid"])?, hosts);
        }
    }
    // Trigger non renvoyé : désactivé ou hôte non supervisé.
    let mut problems: Vec<Problem> =
        raw.into_iter().filter_map(|(trigger, p)| Some(Problem { hosts: triggers.get(&trigger)?.clone(), ..p })).collect();
    problems.sort_by_key(|p| Reverse((p.severity, p.since)));

    Ok(Snapshot { version, hosts, problems })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use uuid::Uuid;

    use super::super::{Response, ServerKind};
    use super::*;

    const JETON: &str = "jeton-tres-secret-0123";

    /// Requête notée : méthode, présence du jeton, corps.
    struct Vue {
        url: String,
        method: String,
        token: bool,
        body: Value,
    }

    /// Faux Zabbix : une réponse par méthode, et le journal des requêtes.
    struct Faux {
        answers: Vec<(&'static str, Result<Response, Failure>)>,
        seen: RefCell<Vec<Vue>>,
    }

    impl Transport for Faux {
        fn send(&self, r: &Request) -> Result<Response, Failure> {
            assert_eq!(r.verb, Verb::Post);
            let body: Value = serde_json::from_slice(&r.body).unwrap();
            let method = body["method"].as_str().unwrap().to_string();
            let answer = self.answers.iter().find(|a| a.0 == method).unwrap_or_else(|| panic!("méthode imprévue : {method}")).1.clone();
            self.seen.borrow_mut().push(Vue { url: r.url.clone(), method, token: r.token.is_some(), body });
            answer
        }
    }

    fn http(status: u16, body: &str) -> Result<Response, Failure> {
        Ok(Response { status, body: body.as_bytes().to_vec() })
    }

    fn ok(result: Value) -> Result<Response, Failure> {
        http(200, &json!({"jsonrpc": "2.0", "result": result, "id": 1}).to_string())
    }

    fn error(message: &str, data: &str) -> Result<Response, Failure> {
        http(200, &json!({"jsonrpc": "2.0", "error": {"code": -32602, "message": message, "data": data}, "id": 1}).to_string())
    }

    fn host(id: &str) -> Value {
        json!({"hostid": id, "host": format!("srv{id}"), "name": format!("Serveur {id}"), "maintenance_status": "0",
               "interfaces": [{"ip": "192.0.2.1", "dns": ""}]})
    }

    fn problem(event: u32, trigger: &str, severity: &str, clock: &str) -> Value {
        json!({"eventid": event.to_string(), "objectid": trigger, "name": format!("P{event}"), "severity": severity,
               "clock": clock, "acknowledged": "0"})
    }

    fn trigger(id: &str) -> Value {
        json!({"triggerid": id, "hosts": [{"hostid": "10", "name": "Serveur 10"}]})
    }

    fn normal() -> Faux {
        Faux {
            answers: vec![
                ("apiinfo.version", ok(json!("7.0.5"))),
                ("host.get", ok(json!([host("10")]))),
                ("problem.get", ok(json!([problem(1, "100", "2", "1000"), problem(2, "100", "5", "900"), problem(3, "101", "2", "2000")]))),
                ("trigger.get", ok(json!([trigger("100"), trigger("101")]))),
            ],
            seen: RefCell::default(),
        }
    }

    fn with(method: &str, answer: Result<Response, Failure>) -> Faux {
        let mut f = normal();
        f.answers.iter_mut().find(|a| a.0 == method).unwrap().1 = answer;
        f
    }

    fn run(f: &Faux) -> Result<Snapshot, Failure> {
        let server = Server {
            id: Uuid::new_v4(),
            kind: ServerKind::Zabbix,
            name: "Z".into(),
            url: "https://zbx.exemple.test/zabbix".into(),
            folder: String::new(),
            accept_invalid_cert: false,
        };
        fetch(f, &server, &Token::new(JETON).unwrap())
    }

    #[test]
    fn releve_normal() {
        let f = normal();
        let s = run(&f).unwrap();
        assert_eq!(s.version, "7.0.5");
        let h = &s.hosts[0];
        assert_eq!((h.hostid.as_str(), h.host.as_str(), h.name.as_str(), h.maintenance), ("10", "srv10", "Serveur 10", false));
        assert_eq!((h.ips.as_slice(), h.dns.len()), (&["192.0.2.1".to_string()][..], 0));
        assert_eq!(s.problems.iter().map(|p| p.eventid.as_str()).collect::<Vec<_>>(), ["2", "3", "1"]);
        assert_eq!(s.problems[0].hosts, [("10".to_string(), "Serveur 10".to_string())]);
        assert_eq!((s.problems[0].severity, s.problems[0].since, s.problems[0].acknowledged), (5, 900, false));
    }

    #[test]
    fn requetes_en_lecture_seule() {
        let f = normal();
        run(&f).unwrap();
        let seen = f.seen.borrow();
        assert_eq!(
            seen.iter().map(|v| v.method.as_str()).collect::<Vec<_>>(),
            ["apiinfo.version", "host.get", "problem.get", "trigger.get"]
        );
        assert!(seen.iter().all(|v| v.url == "https://zbx.exemple.test/zabbix/api_jsonrpc.php" && v.body["jsonrpc"] == "2.0"));
        assert!(seen.iter().all(|v| !v.body.to_string().contains(JETON) && !v.url.contains(JETON)));
        assert_eq!(seen.iter().map(|v| v.token).collect::<Vec<_>>(), [false, true, true, true]);
        assert_eq!(seen[0].body["params"], json!([]));
        assert_eq!(
            seen[1].body["params"],
            json!({"output": ["hostid", "host", "name", "maintenance_status"], "selectInterfaces": ["ip", "dns"], "monitored_hosts": true})
        );
        assert_eq!(
            seen[2].body["params"],
            json!({"output": ["eventid", "objectid", "name", "severity", "clock", "acknowledged"],
                   "source": 0, "object": 0, "suppressed": false})
        );
        assert_eq!(
            seen[3].body["params"],
            json!({"output": ["triggerid"], "triggerids": ["100", "101"], "selectHosts": ["hostid", "name"], "monitored": true})
        );
    }

    #[test]
    fn liste_vide_sans_trigger_get() {
        let f = with("problem.get", ok(json!([])));
        assert!(run(&f).unwrap().problems.is_empty());
        assert_eq!(f.seen.borrow().len(), 3);
    }

    #[test]
    fn cinq_cents_problemes() {
        let many: Vec<Value> = (0..500).map(|i| problem(i, "100", "3", "1")).collect();
        assert_eq!(run(&with("problem.get", ok(json!(many)))).unwrap().problems.len(), 500);
    }

    #[test]
    fn probleme_sans_trigger_ignore() {
        let s = run(&with("trigger.get", ok(json!([trigger("101")])))).unwrap();
        assert_eq!(s.problems.iter().map(|p| p.eventid.as_str()).collect::<Vec<_>>(), ["3"]);
    }

    #[test]
    fn identifiants_et_dates_en_nombre() {
        let mut f = with(
            "host.get",
            ok(json!([{"hostid": 10, "host": "a", "name": "A", "maintenance_status": 1, "interfaces": [{"ip": "", "dns": "a.test"}]}])),
        );
        f.answers[2].1 = ok(json!([{"eventid": 7, "objectid": 100, "name": "P", "severity": 4, "clock": 1234, "acknowledged": 1}]));
        f.answers[3].1 = ok(json!([{"triggerid": 100, "hosts": [{"hostid": 10, "name": "A"}]}]));
        let s = run(&f).unwrap();
        assert_eq!((s.hosts[0].hostid.as_str(), s.hosts[0].maintenance, s.hosts[0].ips.len()), ("10", true, 0));
        assert_eq!(s.hosts[0].dns, ["a.test"]);
        let p = &s.problems[0];
        assert_eq!((p.eventid.as_str(), p.severity, p.since, p.acknowledged, p.hosts[0].0.as_str()), ("7", 4, 1234, true, "10"));
    }

    #[test]
    fn jeton_refuse_et_droits_insuffisants() {
        for (message, data) in [
            ("Invalid params.", "Not authorized."),
            ("Invalid params.", "Not authorised."),
            ("Invalid params.", "Session terminated, re-login, please."),
            ("Invalid params.", "API token expired."),
            ("NOT AUTHORIZED", ""),
        ] {
            assert_eq!(run(&with("host.get", error(message, data))), Err(Failure::Denied), "{data}");
        }
        let f = with("host.get", error("No permissions to call \"host.get\".", ""));
        assert_eq!(run(&f), Err(Failure::Forbidden));
        assert_eq!(run(&with("host.get", error("Invalid params.", "autre"))), Err(Failure::Api(-32602)));
    }

    #[test]
    fn statuts_http() {
        for (status, attendu) in [(401, Failure::Denied), (403, Failure::Forbidden), (500, Failure::Http(500)), (204, Failure::Http(204))] {
            assert_eq!(run(&with("apiinfo.version", http(status, ""))), Err(attendu));
        }
    }

    #[test]
    fn delai_et_certificat_transmis() {
        for e in [Failure::Timeout, Failure::Certificate, Failure::Unreachable] {
            assert_eq!(run(&with("apiinfo.version", Err(e.clone()))), Err(e));
        }
    }

    #[test]
    fn reponses_illisibles() {
        for body in ["<html>", "{}", "[]", r#"{"error":{}}"#] {
            assert_eq!(run(&with("host.get", http(200, body))), Err(Failure::Unreadable), "{body}");
        }
        assert_eq!(run(&with("host.get", ok(json!({})))), Err(Failure::Unreadable));
        assert_eq!(run(&with("host.get", ok(json!([{"hostid": "1"}])))), Err(Failure::Unreadable));
        assert_eq!(run(&with("problem.get", ok(json!([problem(1, "100", "9", "1")])))), Err(Failure::Unreadable));
        assert_eq!(run(&with("trigger.get", ok(json!([{"triggerid": "100"}])))), Err(Failure::Unreadable));
    }

    #[test]
    fn versions() {
        for v in ["7.0", "7.0.0", "7.0.12"] {
            assert_eq!(run(&with("apiinfo.version", ok(json!(v)))).unwrap().version, v);
        }
        for v in ["6.4.0", "7.2.1", "7.00", "7.0.", "7.0.x", "70"] {
            let f = with("apiinfo.version", ok(json!(v)));
            assert_eq!(run(&f), Err(Failure::Version(v.into())));
            assert_eq!(f.seen.borrow().len(), 1, "le jeton ne part pas vers une version refusée");
        }
        // Une « version » bavarde n'est pas recopiée dans le message.
        let f = with("apiinfo.version", ok(json!(JETON)));
        assert_eq!(run(&f), Err(Failure::Version("inconnue".into())));
    }

    #[test]
    fn echec_partiel_jamais_aucun_probleme() {
        for method in ["problem.get", "trigger.get"] {
            assert_eq!(run(&with(method, Err(Failure::Timeout))), Err(Failure::Timeout));
            assert_eq!(run(&with(method, http(500, ""))), Err(Failure::Http(500)));
        }
    }

    #[test]
    fn jeton_absent_des_messages_d_erreur() {
        let echo = format!("Authorization: Bearer {JETON}");
        for message in ["Invalid params.", "Not authorized.", "No permissions."] {
            let e = run(&with("host.get", error(message, &echo))).unwrap_err();
            assert!(!format!("{e} {e:?}").contains(JETON));
        }
    }
}
