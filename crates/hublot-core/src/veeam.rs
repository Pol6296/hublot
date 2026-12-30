//! Client Veeam Backup & Replication (API REST du serveur, port 9419) : travaux,
//! historique et dépôts. Les seules écritures sont démarrer, relancer et arrêter un travail.
use serde_json::Value;
use zeroize::Zeroizing;

use crate::hyper::{encode, Error, Request, Result, Transport};

/// Versions de l'API, de la plus répandue à la plus rare : un serveur récent accepte
/// encore les anciennes, un serveur ancien refuse les nouvelles.
const VERSIONS: [&str; 4] = ["1.1-rev0", "1.2-rev0", "1.3-rev0", "1.0-rev2"];
/// Lignes par page, et pages lues au plus.
const PAGE: usize = 200;
const PAGES: usize = 20;
const HISTORY: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    None,
    Success,
    Warning,
    Failed,
}

impl Outcome {
    fn read(v: &Value) -> Self {
        match v.as_str() {
            Some("Success") => Outcome::Success,
            Some("Warning") => Outcome::Warning,
            Some("Failed") => Outcome::Failed,
            _ => Outcome::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Outcome::None => tr!("Aucun résultat"),
            Outcome::Success => tr!("Réussi"),
            Outcome::Warning => tr!("Avertissement"),
            Outcome::Failed => tr!("Échec"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// État donné par le serveur : `running`, `inactive`, `disabled`…
    pub status: String,
    pub last: Outcome,
    pub last_run: String,
    pub next_run: String,
    pub repository: String,
    pub objects: u64,
    pub progress: Option<u64>,
}

impl Job {
    pub fn running(&self) -> bool {
        ["running", "starting", "stopping", "working"].iter().any(|s| self.status.eq_ignore_ascii_case(s))
    }

    pub fn status_label(&self) -> &str {
        match self.status.to_ascii_lowercase().as_str() {
            "running" | "working" => tr!("En cours"),
            "starting" => tr!("Démarrage"),
            "stopping" => tr!("Arrêt en cours"),
            "disabled" => tr!("Désactivé"),
            "inactive" | "enabled" | "stopped" => tr!("En attente"),
            _ => &self.status,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub name: String,
    pub kind: String,
    pub outcome: Outcome,
    /// Pas encore finie.
    pub running: bool,
    pub start: String,
    pub end: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Repository {
    pub name: String,
    pub host: String,
    pub path: String,
    pub capacity_gb: f64,
    pub free_gb: f64,
    /// `None` : le serveur ne le dit pas.
    pub online: Option<bool>,
}

impl Repository {
    /// Part occupée, de 0 à 1.
    pub fn used(&self) -> Option<f64> {
        (self.capacity_gb > 0.0).then(|| (1.0 - self.free_gb / self.capacity_gb).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overview {
    pub server: String,
    pub version: String,
    pub jobs: Vec<Job>,
    pub sessions: Vec<Session>,
    pub repositories: Vec<Repository>,
    /// Parties que le serveur a refusées à ce compte.
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobOp {
    Start,
    Retry,
    Stop,
}

impl JobOp {
    pub const ALL: [JobOp; 3] = [JobOp::Start, JobOp::Retry, JobOp::Stop];

    pub fn label(self) -> &'static str {
        match self {
            JobOp::Start => tr!("Démarrer"),
            JobOp::Retry => tr!("Relancer les échecs"),
            JobOp::Stop => tr!("Arrêter"),
        }
    }

    pub fn allowed(self, j: &Job) -> bool {
        match self {
            JobOp::Start => !j.running() && !j.status.eq_ignore_ascii_case("disabled"),
            JobOp::Retry => !j.running() && matches!(j.last, Outcome::Failed | Outcome::Warning),
            JobOp::Stop => j.running() && !j.status.eq_ignore_ascii_case("stopping"),
        }
    }
}

pub struct Veeam {
    user: String,
    password: Zeroizing<String>,
    http: Box<dyn Transport>,
    version: Option<&'static str>,
    token: Zeroizing<String>,
}

impl Veeam {
    pub fn new(user: &str, password: Zeroizing<String>, http: Box<dyn Transport>) -> Self {
        Self { user: user.trim().into(), password, http, version: None, token: Default::default() }
    }

    fn send(&self, version: &str, method: &'static str, path: &str, kind: &str, body: Zeroizing<String>) -> Result<(u16, Value)> {
        let mut headers =
            vec![("x-api-version", Zeroizing::new(version.to_string())), ("Accept", Zeroizing::new("application/json".into()))];
        if !self.token.is_empty() {
            headers.push(("Authorization", Zeroizing::new(format!("Bearer {}", self.token.as_str()))));
        }
        if !body.is_empty() {
            headers.push(("Content-Type", Zeroizing::new(kind.into())));
        }
        let r = self.http.send(&Request { method, path: format!("/api{path}"), headers, body })?;
        Ok((r.status, serde_json::from_str(&r.body).unwrap_or(Value::Null)))
    }

    fn call(&self, method: &'static str, path: &str, body: &str) -> Result<Value> {
        let version = self.version.unwrap_or(VERSIONS[0]);
        let (status, v) = self.send(version, method, path, "application/json", Zeroizing::new(body.into()))?;
        match status {
            200..=299 => Ok(v),
            401 => Err(Error::Expired),
            403 => Err(Error::Forbidden(why(&v))),
            404 => Err(Error::Other(tr!("Veeam ne connaît pas cette demande (version trop ancienne ?)").into())),
            s => Err(Error::Other(match why(&v) {
                w if w.is_empty() => tr!("Veeam a répondu par une erreur {s}", s = s),
                w => tr!("Veeam : {w}", w = w),
            })),
        }
    }

    /// Ouvre une session. Le mot de passe n'est renvoyé que si le serveur a refusé la
    /// version de l'API : un refus d'identifiants arrête tout de suite, sans bloquer le compte.
    pub fn login(&mut self) -> Result<()> {
        self.token = Default::default();
        let mut form = Zeroizing::new(String::from("grant_type=password&username="));
        form.push_str(&encode(&self.user));
        form.push_str("&password=");
        form.push_str(&Zeroizing::new(encode(&self.password)));
        let known = self.version;
        for version in VERSIONS.into_iter().filter(|v| known.is_none_or(|k| k == *v)) {
            let (status, mut v) = self.send(version, "POST", "/oauth2/token", "application/x-www-form-urlencoded", form.clone())?;
            let text = why(&v);
            match status {
                200..=299 => {
                    let Value::String(token) = v["access_token"].take() else {
                        return Err(Error::Other(tr!("Réponse inattendue : est-ce bien un serveur Veeam ?").into()));
                    };
                    self.token = Zeroizing::new(token);
                    self.version = Some(version);
                    return Ok(());
                }
                401 => return Err(Error::Login(String::new())),
                403 => return Err(Error::Login(if text.is_empty() { tr!("ce compte n'a pas de rôle dans Veeam").into() } else { text })),
                400 if text.to_lowercase().contains("version") => {}
                400 => return Err(Error::Login(text)),
                404 => return Err(Error::Other(tr!("Aucune API Veeam à cette adresse. Le port habituel est 9419.").into())),
                s => return Err(Error::Other(tr!("Veeam a répondu par une erreur {s}. {text}", s = s, text = text).trim().to_string())),
            }
        }
        Err(Error::Other(tr!("Cette version de Veeam n'est pas prise en charge (Veeam 11 ou plus récent)").into()))
    }

    fn list(&self, path: &str) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        for page in 0..PAGES {
            let mut v = self.call("GET", &format!("{path}?skip={}&limit={PAGE}", page * PAGE), "")?;
            let total = v["pagination"]["total"].as_u64().unwrap_or(0) as usize;
            let Value::Array(data) = v["data"].take() else {
                return Err(Error::Other(tr!("Réponse inattendue du serveur Veeam").into()));
            };
            let n = data.len();
            out.extend(data);
            if n == 0 || out.len() >= total {
                break;
            }
        }
        Ok(out)
    }

    /// Travaux, historique récent et dépôts. Les travaux sont nécessaires ; le reste
    /// peut manquer si le compte n'y a pas droit.
    pub fn overview(&mut self) -> Result<Overview> {
        let mut o = Overview { jobs: self.list("/v1/jobs/states")?.iter().map(job).collect(), ..Default::default() };
        o.jobs.sort_by_cached_key(|j| (!j.running(), j.last != Outcome::Failed, j.last != Outcome::Warning, j.name.to_lowercase()));
        let mut part = |name: &str, r: Result<Value>| match r {
            Ok(v) => Ok(Some(v)),
            Err(e @ (Error::Forbidden(_) | Error::Other(_))) => {
                o.missing.push(tr!("{name} : {e}", name = name, e = e));
                Ok(None)
            }
            Err(e) => Err(e),
        };
        let info = part(tr!("Serveur"), self.call("GET", "/v1/serverInfo", ""))?;
        let sessions = part(
            tr!("Historique"),
            self.call("GET", &format!("/v1/sessions?limit={HISTORY}&orderColumn=CreationTime&orderAsc=false"), ""),
        )?;
        let repos = part(tr!("Dépôts"), self.list("/v1/backupInfrastructure/repositories/states").map(Value::Array))?;
        if let Some(i) = info {
            (o.server, o.version) = (text(&i["name"]), text(&i["buildVersion"]));
        }
        o.sessions = sessions.and_then(|v| v["data"].as_array().map(|a| a.iter().map(session).collect())).unwrap_or_default();
        o.repositories = repos.and_then(|v| v.as_array().map(|a| a.iter().map(repository).collect())).unwrap_or_default();
        Ok(o)
    }

    pub fn act(&mut self, job: &Job, op: JobOp) -> Result<()> {
        let (verb, body) = match op {
            JobOp::Start => ("start", "{}"),
            JobOp::Retry => ("retry", "{}"),
            // Arrêt propre : la machine en cours de sauvegarde est terminée.
            JobOp::Stop => ("stop", r#"{"gracefulStop":true}"#),
        };
        self.call("POST", &format!("/v1/jobs/{}/{verb}", encode(&job.id)), body).map(|_| ())
    }

    pub fn logout(&mut self) {
        if !self.token.is_empty() {
            let _ = self.call("POST", "/oauth2/logout", "");
            self.token = Default::default();
        }
    }
}

/// Message d'erreur du serveur, quel que soit le champ qui le porte.
fn why(v: &Value) -> String {
    let found =
        ["message", "error_description", "title", "error", "errorCode"].iter().find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()));
    found.unwrap_or_default().chars().filter(|c| !c.is_control()).take(300).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// `2026-12-24T02:00:00.1+01:00` → `24/12 02:00`, à l'heure du serveur.
fn date(v: &Value) -> String {
    let s = v.as_str().unwrap_or_default();
    match (s.get(0..4), s.get(5..7), s.get(8..10), s.get(11..16)) {
        // Date vide de .NET : jamais lancé.
        (Some("0001"), ..) => String::new(),
        (Some(_), Some(m), Some(d), Some(t)) if s.get(10..11) == Some("T") => format!("{} {t}", crate::lang::day_month(m, d)),
        _ => String::new(),
    }
}

fn job(v: &Value) -> Job {
    Job {
        id: text(&v["id"]),
        name: text(&v["name"]),
        kind: kind(v["type"].as_str().unwrap_or_default()),
        status: text(&v["status"]),
        last: Outcome::read(&v["lastResult"]),
        last_run: date(&v["lastRun"]),
        next_run: date(&v["nextRun"]),
        repository: text(&v["repositoryName"]),
        objects: v["objectsCount"].as_u64().unwrap_or(0),
        progress: v["progressPercent"].as_u64().or_else(|| v["sessionProgress"]["progressPercent"].as_u64()),
    }
}

/// Types courants en français, les autres comme Veeam les nomme.
fn kind(t: &str) -> String {
    match t {
        "Backup" | "BackupJob" | "VSphereBackup" | "HyperVBackup" => tr!("Sauvegarde"),
        "BackupCopy" | "SimpleBackupCopyPolicy" | "LegacyBackupCopy" => tr!("Copie de sauvegarde"),
        "Replica" | "VSphereReplica" => tr!("Réplication"),
        "WindowsAgentBackup" | "WindowsAgentBackupWorkstation" | "WindowsAgentBackupServer" => tr!("Agent Windows"),
        "LinuxAgentBackup" => tr!("Agent Linux"),
        "FileBackupCopy" | "FileBackup" => tr!("Fichiers"),
        other => other,
    }
    .to_string()
}

fn session(v: &Value) -> Session {
    Session {
        name: text(&v["name"]),
        kind: kind(v["sessionType"].as_str().unwrap_or_default()),
        outcome: Outcome::read(&v["result"]["result"]),
        running: v["state"].as_str().is_some_and(|s| !s.eq_ignore_ascii_case("stopped")),
        start: date(&v["creationTime"]),
        end: date(&v["endTime"]),
        message: text(&v["result"]["message"]),
    }
}

fn repository(v: &Value) -> Repository {
    Repository {
        name: text(&v["name"]),
        host: text(&v["hostName"]),
        path: text(&v["path"]),
        capacity_gb: v["capacityGB"].as_f64().unwrap_or(0.0),
        free_gb: v["freeGB"].as_f64().unwrap_or(0.0),
        online: v["isOnline"].as_bool(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyper::tests::{fail, ok, Fake};

    const JOBS: &str = r#"{"data":[
        {"type":"Backup","id":"j1","name":"Serveurs","status":"inactive","lastResult":"Success","lastRun":"2026-12-24T02:00:00.12+01:00","nextRun":"2026-12-25T02:00:00+01:00","repositoryName":"NAS","objectsCount":4},
        {"type":"BackupCopy","id":"j2","name":"Copie","status":"inactive","lastResult":"Failed","lastRun":"0001-01-01T00:00:00Z"},
        {"type":"Autre","id":"j3","name":"Postes","status":"running","lastResult":"None","progressPercent":42}
    ],"pagination":{"total":3,"count":3,"skip":0,"limit":200}}"#;

    fn server(f: &Fake) -> Veeam {
        Veeam::new("SRV\\sauvegarde", Zeroizing::new("p@ss mot&fictif".into()), Box::new(f.clone()))
    }

    fn answers(r: &Request) -> Result<crate::hyper::Response> {
        match r.path.split('?').next().unwrap() {
            "/api/oauth2/token" => ok(r#"{"access_token":"jeton-fictif","expires_in":900}"#),
            "/api/v1/jobs/states" => ok(JOBS),
            "/api/v1/serverInfo" => ok(r#"{"name":"SRV-VEEAM","buildVersion":"12.1.0.2131"}"#),
            "/api/v1/sessions" => ok(
                r#"{"data":[{"name":"Serveurs","sessionType":"BackupJob","state":"Stopped","creationTime":"2026-12-24T02:00:00Z","endTime":"2026-12-24T02:31:00Z","result":{"result":"Warning","message":"Peu de place"}},{"name":"Postes","state":"Working","result":null}]}"#,
            ),
            "/api/v1/backupInfrastructure/repositories/states" => ok(
                r#"{"data":[{"name":"NAS","hostName":"nas","path":"\\\\nas\\veeam","capacityGB":1000,"freeGB":100}],"pagination":{"total":1}}"#,
            ),
            _ => ok(""),
        }
    }

    #[test]
    fn vue_complete_et_travaux_a_surveiller_en_tete() {
        let f = Fake::new(answers);
        let mut v = server(&f);
        v.login().unwrap();
        let o = v.overview().unwrap();
        assert_eq!((o.server.as_str(), o.version.as_str(), o.missing.len()), ("SRV-VEEAM", "12.1.0.2131", 0));
        assert_eq!(o.jobs.iter().map(|j| j.id.as_str()).collect::<Vec<_>>(), ["j3", "j2", "j1"]);
        let (running, copy, main) = (&o.jobs[0], &o.jobs[1], &o.jobs[2]);
        assert_eq!((running.progress, running.kind.as_str(), running.status_label()), (Some(42), "Autre", "En cours"));
        assert_eq!((copy.last_run.as_str(), copy.kind.as_str()), ("", "Copie de sauvegarde"));
        assert_eq!((main.last_run.as_str(), main.next_run.as_str(), main.objects), ("24/12 02:00", "25/12 02:00", 4));
        assert_eq!(JobOp::ALL.map(|op| op.allowed(running)), [false, false, true]);
        assert_eq!(JobOp::ALL.map(|op| op.allowed(copy)), [true, true, false]);
        assert_eq!(JobOp::ALL.map(|op| op.allowed(main)), [true, false, false]);
        assert_eq!((o.sessions[0].outcome, o.sessions[0].running, o.sessions[1].running), (Outcome::Warning, false, true));
        assert_eq!((o.repositories[0].used(), o.repositories[0].online), (Some(0.9), None));
        let seen = f.seen.lock().unwrap();
        assert_eq!(seen[0].3, "grant_type=password&username=SRV%5Csauvegarde&password=p%40ss%20mot%26fictif");
        assert!(!seen[0].2.contains("Authorization"));
        assert!(seen[1..].iter().all(|s| s.0 == "GET" && s.2.contains("Authorization: Bearer jeton-fictif")));
        assert!(seen.iter().all(|s| s.2.contains("x-api-version: ") && !s.1.contains("fictif")), "aucun secret dans une adresse");
    }

    /// Un mot de passe refusé n'est envoyé qu'une fois : pas de compte bloqué.
    #[test]
    fn refus_envoye_une_seule_fois() {
        for (status, body, want) in [
            (401, "", "Utilisateur ou mot de passe refusé"),
            (400, r#"{"error":"invalid_grant","error_description":"Bad credentials"}"#, "Connexion refusée : Bad credentials"),
        ] {
            let f = Fake::new(move |_| fail(status, "", body));
            let e = server(&f).login().unwrap_err();
            assert_eq!((e.to_string().as_str(), f.calls().len()), (want, 1));
        }
    }

    #[test]
    fn version_de_l_api_cherchee_puis_gardee() {
        let f = Fake::new(|r| match r.headers.iter().any(|(k, v)| *k == "x-api-version" && v.as_str() == "1.3-rev0") {
            true => answers(r),
            false => fail(400, "", r#"{"message":"Unsupported API version"}"#),
        });
        let mut v = server(&f);
        v.login().unwrap();
        assert_eq!(f.calls().len(), 3);
        v.login().unwrap();
        assert_eq!(f.calls().len(), 4, "la version trouvée est réutilisée");
        assert!(v.overview().is_ok());
        let none = Fake::new(|_| fail(400, "", r#"{"message":"Unsupported API version"}"#));
        assert!(server(&none).login().unwrap_err().to_string().contains("pas prise en charge"));
    }

    #[test]
    fn droits_partiels_session_expiree_et_autre_serveur() {
        let f = Fake::new(|r| if r.path.contains("repositories") { fail(403, "", "") } else { answers(r) });
        let mut v = server(&f);
        v.login().unwrap();
        let o = v.overview().unwrap();
        assert_eq!((o.jobs.len(), o.repositories.len(), o.missing.len()), (3, 0, 1));
        assert!(o.missing[0].starts_with("Dépôts : "));
        let f = Fake::new(|r| if r.path.contains("token") { answers(r) } else { fail(401, "", "") });
        let mut v = server(&f);
        v.login().unwrap();
        assert_eq!(v.overview().err(), Some(Error::Expired));
        assert!(server(&Fake::new(|_| ok("<html>"))).login().unwrap_err().to_string().contains("bien un serveur Veeam"));
    }

    /// Coupure, délai, page d'erreur ou réponse coupée : une erreur claire, jamais « aucun travail ».
    #[test]
    fn pannes_pendant_la_lecture_des_travaux() {
        type Reply = fn() -> Result<crate::hyper::Response>;
        let cases: [(Reply, &str); 7] = [
            (|| Err(Error::Timeout), "ne répond pas"),
            (|| Err(Error::Unreachable("connexion interrompue".into())), "injoignable"),
            (|| fail(500, "", r#"{"message":"base indisponible"}"#), "base indisponible"),
            (|| fail(503, "", "<html>"), "erreur 503"),
            (|| ok("<html>mandataire</html>"), "Réponse inattendue"),
            (|| ok(r#"{"data":[{"id":"#), "Réponse inattendue"),
            (|| ok(r#"{"data":null}"#), "Réponse inattendue"),
        ];
        for (reply, want) in cases {
            let f = Fake::new(move |r| if r.path.contains("jobs/states") { reply() } else { answers(r) });
            let mut v = server(&f);
            v.login().unwrap();
            let e = v.overview().unwrap_err().to_string();
            assert!(e.contains(want) && !e.contains("fictif"), "{want} : {e}");
        }
        // Champs absents : le travail reste listé, sans résultat inventé.
        let f = Fake::new(|r| if r.path.contains("jobs/states") { ok(r#"{"data":[{"name":"n"},{}]}"#) } else { answers(r) });
        let mut v = server(&f);
        v.login().unwrap();
        let o = v.overview().unwrap();
        assert!(o.jobs.len() == 2 && o.jobs.iter().all(|j| j.last == Outcome::None && !j.running()));
        // Coupure pendant une partie facultative : l'actualisation échoue en entier, rien n'est mélangé.
        let f = Fake::new(|r| if r.path.contains("sessions") { Err(Error::Timeout) } else { answers(r) });
        let mut v = server(&f);
        v.login().unwrap();
        assert_eq!(v.overview().err(), Some(Error::Timeout));
    }

    #[test]
    fn plusieurs_pages_de_travaux() {
        let f = Fake::new(|r| {
            if !r.path.contains("jobs/states") {
                return answers(r);
            }
            let skip: usize = r.path.split("skip=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
            let rows: Vec<String> = (skip..(skip + 200).min(250)).map(|i| format!(r#"{{"id":"{i}","name":"t{i}"}}"#)).collect();
            ok(&format!(r#"{{"data":[{}],"pagination":{{"total":250}}}}"#, rows.join(",")))
        });
        let mut v = server(&f);
        v.login().unwrap();
        assert_eq!(v.overview().unwrap().jobs.len(), 250);
    }

    #[test]
    fn actions_et_deconnexion() {
        let f = Fake::new(answers);
        let mut v = server(&f);
        v.login().unwrap();
        let j = Job { id: "a/b".into(), ..job(&Value::Null) };
        for op in JobOp::ALL {
            v.act(&j, op).unwrap();
        }
        v.logout();
        v.logout();
        let want = ["/oauth2/token", "/v1/jobs/a%2Fb/start", "/v1/jobs/a%2Fb/retry", "/v1/jobs/a%2Fb/stop", "/oauth2/logout"];
        assert_eq!(f.calls(), want.map(|p| format!("POST /api{p}")));
        assert_eq!(f.seen.lock().unwrap()[3].3, r#"{"gracefulStop":true}"#);
    }
}
