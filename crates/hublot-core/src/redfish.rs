//! Santé d'une iLO ou d'une iDRAC, lue par Redfish. Les seules écritures sont
//! l'ouverture et la fermeture de la session : tout le reste est lu.
use std::collections::{HashMap, HashSet};

use serde_json::Value;
use zeroize::Zeroizing;

use crate::hyper::{Error, Request, Response, Result, Transport};
use crate::lang::{decimal, percent};
use crate::overview::Content;

const ROOT: &str = "/redfish/v1/";
/// Adresse prévue par la norme, si la racine n'annonce pas la sienne.
const SESSIONS: &str = "/redfish/v1/SessionService/Sessions";
/// Demandes par relevé, ouverture et fermeture de session comprises.
const MAX_REQUESTS: usize = 200;
const MAX_BODY: usize = 5 << 20;
const REDIRECTS: usize = 3;

/// État annoncé par la carte, du plus grave au moins grave.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Failed,
    Warning,
    /// La carte ne le dit pas : ce n'est jamais « bon ».
    #[default]
    Unknown,
    Good,
    Absent,
}

impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Condition::Failed => tr!("En panne"),
            Condition::Warning => tr!("À surveiller"),
            Condition::Unknown => tr!("Non fourni"),
            Condition::Good => tr!("Bon"),
            Condition::Absent => tr!("Absent"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Component {
    pub name: String,
    pub state: Condition,
    pub detail: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Temperature {
    /// Valeur et seuils sont aussi écrits dans son détail.
    pub part: Component,
    pub celsius: Option<f64>,
    pub warning: Option<f64>,
    pub critical: Option<f64>,
}

/// Textes vides et listes vides : non fournis par la carte.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub overall: Condition,
    pub model: String,
    pub serial: String,
    /// Version de la carte de gestion.
    pub firmware: String,
    pub power: Vec<Component>,
    pub fans: Vec<Component>,
    pub temperatures: Vec<Temperature>,
    pub disks: Vec<Component>,
    /// Contrôleurs et volumes RAID.
    pub volumes: Vec<Component>,
    pub memory: Vec<Component>,
    /// Parties que la carte n'a pas données, avec la raison.
    pub missing: Vec<String>,
}

impl Report {
    pub fn components(&self) -> impl Iterator<Item = &Component> {
        let heat = self.temperatures.iter().map(|t| &t.part);
        self.power.iter().chain(&self.fans).chain(heat).chain(&self.disks).chain(&self.volumes).chain(&self.memory)
    }
}

impl From<&Report> for Content {
    fn from(r: &Report) -> Self {
        let named = |s: Condition| r.components().filter(|c| c.state == s).map(|c| c.name.clone()).collect::<Vec<_>>();
        let count = |s: Condition| r.components().filter(|c| c.state == s).count();
        let (mut problems, mut warnings) = (named(Condition::Failed), named(Condition::Warning));
        // La carte annonce un défaut qu'aucun composant lu n'explique.
        match r.overall {
            Condition::Failed if problems.is_empty() => problems.push(tr!("État global").into()),
            Condition::Warning if warnings.is_empty() => warnings.push(tr!("État global").into()),
            _ => {}
        }
        let unknown = count(Condition::Unknown) + r.missing.len() + usize::from(r.overall == Condition::Unknown);
        Content::Health { model: r.model.clone(), serial: r.serial.clone(), problems, warnings, unknown, ok: count(Condition::Good) }
    }
}

pub struct Redfish {
    user: String,
    password: Zeroizing<String>,
    http: Box<dyn Transport>,
    token: Zeroizing<String>,
    /// Adresse de la session ouverte, à fermer.
    session: Option<String>,
    sent: usize,
    seen: HashSet<String>,
    missing: Vec<String>,
}

impl Redfish {
    pub fn new(user: &str, password: Zeroizing<String>, http: Box<dyn Transport>) -> Self {
        Self {
            user: user.trim().into(),
            password,
            http,
            token: Default::default(),
            session: None,
            sent: 0,
            seen: Default::default(),
            missing: Vec::new(),
        }
    }

    /// Ouvre une session, lit la santé et ferme la session, même après une erreur.
    /// Le mot de passe est envoyé une fois au plus.
    pub fn read(&mut self) -> Result<Report> {
        self.sent = 0;
        self.seen.clear();
        self.missing.clear();
        let root = self.root()?;
        self.open(&root)?;
        let report = self.collect(&root);
        self.close();
        report
    }

    fn send(&mut self, method: &'static str, path: &str, body: Zeroizing<String>) -> Result<Response> {
        // Sans `OData-Version`, une iLO 4 mélange ses anciens noms aux nouveaux.
        let mut headers =
            vec![("Accept", Zeroizing::new("application/json".to_string())), ("OData-Version", Zeroizing::new("4.0".to_string()))];
        if !self.token.is_empty() {
            headers.push(("X-Auth-Token", self.token.clone()));
        }
        if !body.is_empty() {
            headers.push(("Content-Type", Zeroizing::new("application/json".into())));
        }
        self.sent += 1;
        self.http.send(&Request { method, path: path.into(), headers, body })
    }

    /// Lecture, redirections comprises : certaines cartes en font une pour un `/` final.
    fn fetch(&mut self, path: &str) -> Result<Response> {
        let mut path = path.to_string();
        let mut left = REDIRECTS;
        loop {
            // La dernière demande est gardée pour fermer la session.
            if self.sent >= MAX_REQUESTS - 1 {
                return Err(Error::Other(tr!("limite de {} demandes atteinte", MAX_REQUESTS)));
            }
            let r = self.send("GET", &path, Default::default())?;
            match location(&r).filter(|_| (300..400).contains(&r.status) && left > 0) {
                Some(to) => path = to,
                None => return Ok(r),
            }
            left -= 1;
        }
    }

    fn get(&mut self, path: &str) -> Result<Value> {
        let r = self.fetch(path)?;
        match r.status {
            200..=299 => json(&r),
            401 => Err(Error::Expired),
            403 => Err(Error::Forbidden(String::new())),
            404 => Err(Error::Other(tr!("non fourni par la carte").into())),
            s => Err(refused(s)),
        }
    }

    /// Seule page lue sans compte : dit si la carte connaît Redfish, avant d'envoyer le mot de passe.
    fn root(&mut self) -> Result<Value> {
        let none = || {
            Error::Other(tr!("Cette carte ne propose pas Redfish. C'est le cas d'une iLO 3 ou d'une ancienne iDRAC 7 : mets son micrologiciel à jour si c'est possible, sinon ouvre sa page web.").into())
        };
        let r = self.fetch(ROOT)?;
        match r.status {
            200..=299 if !r.body.trim_start().starts_with('{') => Err(none()),
            200..=299 => json(&r).and_then(|v| if link(&v, "Systems").is_some() { Ok(v) } else { Err(none()) }),
            300..=399 | 404 | 405 | 410 | 501 => Err(none()),
            s => Err(refused(s)),
        }
    }

    fn open(&mut self, root: &Value) -> Result<()> {
        #[derive(serde::Serialize)]
        struct Login<'a> {
            #[serde(rename = "UserName")]
            user: &'a str,
            #[serde(rename = "Password")]
            password: &'a str,
        }
        let path = link(root, "Sessions").and_then(|l| local(&l)).unwrap_or_else(|| SESSIONS.into());
        let login = Login { user: &self.user, password: &self.password };
        let body = Zeroizing::new(serde_json::to_string(&login).map_err(|e| Error::Other(e.to_string()))?);
        // Jamais rejouée, même vers une redirection : la carte bloque vite un compte.
        let mut r = self.send("POST", &path, body)?;
        let token = r.headers.iter_mut().find(|(k, _)| *k == "X-Auth-Token").map(|(_, v)| std::mem::take(v)).filter(|t| !t.is_empty());
        match (r.status, token) {
            (200..=299, Some(token)) => {
                let body = || json(&r).ok().and_then(|v| local(v["@odata.id"].as_str()?));
                self.session = location(&r).or_else(body).filter(|p| is_session(p));
                self.token = token;
                if self.session.is_none() {
                    crate::applog::warn("Redfish : la carte n'a pas donné l'adresse de la session, elle expirera seule");
                }
                Ok(())
            }
            (200..=299, None) => Err(Error::Other(tr!("La carte a répondu sans jeton de session").into())),
            _ if ["SessionLimitExceeded", "CreateLimitReached"].iter().any(|id| r.body.contains(id)) => {
                Err(Error::Other(tr!("Trop de sessions ouvertes sur la carte. Fermes-en une ou attends quelques minutes.").into()))
            }
            (400 | 401 | 403, _) => Err(Error::Login(String::new())),
            (s, _) => Err(refused(s)),
        }
    }

    fn close(&mut self) {
        if let Some(path) = self.session.take() {
            match self.send("DELETE", &path, Default::default()) {
                Ok(r) if r.status < 300 => {}
                Ok(r) => crate::applog::warn(&format!("Redfish : session non fermée (réponse {}), elle expirera seule", r.status)),
                Err(e) => crate::applog::warn(&format!("Redfish : session non fermée ({e}), elle expirera seule")),
            }
        }
        self.token = Default::default();
    }

    fn miss(&mut self, name: &str, why: impl std::fmt::Display) {
        let text = tr!("{name} : {why}", name = name, why = why);
        if !self.missing.contains(&text) {
            self.missing.push(text);
        }
    }

    /// Page visée par un lien. `None` : déjà lue, ou absente et notée comme telle.
    /// Une coupure ou une session expirée arrête tout le relevé.
    fn visit(&mut self, name: &str, link: &str) -> Result<Option<Value>> {
        let Some(path) = local(link) else {
            self.miss(name, tr!("lien ignoré, il sort de la carte"));
            return Ok(None);
        };
        if !self.seen.insert(path.trim_end_matches('/').to_string()) {
            return Ok(None);
        }
        match self.get(&path) {
            Ok(v) => Ok(Some(v)),
            Err(e @ (Error::Forbidden(_) | Error::Other(_))) => {
                self.miss(name, e);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn each(&mut self, name: &str, links: &Value) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        for l in items(links) {
            out.extend(self.visit(name, l["@odata.id"].as_str().unwrap_or_default())?);
        }
        Ok(out)
    }

    /// Membres d'une collection, page après page.
    fn list(&mut self, name: &str, collection: Option<String>) -> Result<Vec<Value>> {
        let (mut out, mut next) = (Vec::new(), collection);
        while let Some(url) = next {
            let Some(page) = self.visit(name, &url)? else { break };
            out.extend(self.each(name, &page["Members"])?);
            next = page["Members@odata.nextLink"].as_str().map(Into::into);
        }
        Ok(out)
    }

    fn collect(&mut self, root: &Value) -> Result<Report> {
        let mut r = Report::default();
        let systems = self.list(tr!("Système"), link(root, "Systems"))?;
        if systems.is_empty() && self.missing.is_empty() {
            self.miss(tr!("Système"), tr!("non fourni par la carte"));
        }
        if let Some(s) = systems.first() {
            (r.model, r.serial) = (text(s, &["Model"]), text(s, &["SerialNumber"]));
        }
        let managers = self.list(tr!("Carte de gestion"), link(root, "Managers"))?;
        r.firmware = managers.iter().map(|m| text(m, &["FirmwareVersion"])).find(|v| !v.is_empty()).unwrap_or_else(|| {
            let m = &root["Oem"]["Hp"]["Manager"][0];
            join([text(m, &["ManagerType"]), text(m, &["ManagerFirmwareVersion"])], " ")
        });
        for c in self.list(tr!("Châssis"), link(root, "Chassis"))? {
            if let Some(l) = link(&c, "Power") {
                let page = self.visit(tr!("Alimentations"), &l)?.unwrap_or_default();
                r.power.extend(items(&page["PowerSupplies"]).iter().enumerate().map(|(i, v)| supply(i, v)));
            }
            if let Some(l) = link(&c, "Thermal") {
                let page = self.visit(tr!("Ventilateurs et températures"), &l)?.unwrap_or_default();
                r.fans.extend(items(&page["Fans"]).iter().map(fan));
                r.temperatures.extend(items(&page["Temperatures"]).iter().map(temperature));
            }
        }
        for s in &systems {
            self.storage(s, &mut r)?;
        }
        for s in &systems {
            let dimms = self.list(tr!("Mémoire"), link(s, "Memory"))?;
            r.memory.extend(dimms.iter().map(dimm));
            if dimms.is_empty() && s["MemorySummary"].is_object() {
                let total = s["MemorySummary"]["TotalSystemMemoryGiB"].as_f64().map(|g| tr!("{} Go", number(g)));
                r.memory.push(component(&s["MemorySummary"], tr!("Mémoire").into(), [total.unwrap_or_default()]));
            }
        }
        let healths = systems.iter().flat_map(|s| HEALTH.map(|k| health(&s["Status"][k])));
        r.overall = healths.filter(|c| *c != Condition::Unknown).min().unwrap_or_default();
        if let Some(worst) = r.components().map(|c| c.state).filter(|c| *c <= Condition::Warning).min() {
            // Certaines cartes annoncent un état global bon avec un disque en panne.
            r.overall = r.overall.min(worst);
        }
        r.missing = std::mem::take(&mut self.missing);
        Ok(r)
    }

    fn storage(&mut self, system: &Value, r: &mut Report) -> Result<()> {
        let (disks, raid) = (tr!("Disques"), tr!("RAID"));
        let mut drives = Vec::new();
        for s in self.list(disks, link(system, "Storage"))? {
            r.volumes.extend(items(&s["StorageControllers"]).iter().map(controller));
            drives.extend(self.each(disks, &s["Drives"])?);
            r.volumes.extend(self.list(raid, link(&s, "Volumes"))?.iter().map(volume));
        }
        // Cartes HPE jusqu'à l'iLO 5.
        if let Some(l) = link(system, "SmartStorage") {
            let smart = self.visit(disks, &l)?.unwrap_or_default();
            for c in self.list(raid, link(&smart, "ArrayControllers"))? {
                r.volumes.push(controller(&c));
                drives.extend(self.list(disks, link(&c, "PhysicalDrives").or_else(|| link(&c, "DiskDrives")))?);
                r.volumes.extend(self.list(raid, link(&c, "LogicalDrives"))?.iter().map(volume));
            }
        }
        // Premières versions de Redfish : les disques sont décrits dans leur contrôleur.
        if link(system, "Storage").is_none() {
            for s in self.list(disks, link(system, "SimpleStorage"))? {
                drives.extend_from_slice(items(&s["Devices"]));
            }
        }
        // Une iLO 5 peut décrire le même disque des deux façons.
        let mut serials = HashMap::new();
        for d in &drives {
            let part = drive(d);
            let serial = text(d, &["SerialNumber"]);
            match serials.get(&serial).filter(|_| !serial.is_empty()) {
                Some(i) => {
                    let first: &mut Component = &mut r.disks[*i];
                    first.state = first.state.min(part.state);
                }
                None => {
                    serials.insert(serial, r.disks.len());
                    r.disks.push(part);
                }
            }
        }
        Ok(())
    }
}

fn refused(status: u16) -> Error {
    Error::Other(tr!("La carte a répondu par une erreur {s}", s = status))
}

fn json(r: &Response) -> Result<Value> {
    if r.body.len() > MAX_BODY {
        return Err(Error::Other(tr!("réponse trop volumineuse").into()));
    }
    serde_json::from_str(&r.body).map_err(|_| Error::Other(tr!("réponse incomplète ou illisible").into()))
}

/// Chemin Redfish sur l'hôte de la fiche. Une adresse complète est écartée : elle peut viser une autre machine.
fn local(link: &str) -> Option<String> {
    let path = link.split('#').next()?;
    (path.starts_with("/redfish/") && !path.contains("..") && !path.contains(char::is_control)).then(|| path.to_string())
}

/// Chemin donné par l'en-tête `Location`. La carte y écrit souvent son propre nom, qui n'est
/// pas toujours celui de la fiche : seul le chemin sert, et la demande reste sur l'hôte de la fiche.
fn location(r: &Response) -> Option<String> {
    let to = r.headers.iter().find(|(k, _)| *k == "Location")?.1.as_str();
    local(to.split_once("://").map_or(Some(to), |(_, rest)| rest.find('/').map(|i| &rest[i..]))?)
}

/// `…/Sessions/<numéro>` : la seule adresse que Hublot supprime.
fn is_session(path: &str) -> bool {
    let mut parts = path.trim_end_matches('/').rsplit('/');
    parts.next().is_some_and(|id| !id.is_empty() && !id.contains('?')) && parts.next().is_some_and(|p| p.eq_ignore_ascii_case("sessions"))
}

/// Lien nommé, là où chaque génération le range.
fn link(v: &Value, name: &str) -> Option<String> {
    let places = [v, &v["Oem"]["Hpe"], &v["Oem"]["Hp"]];
    let found = places.into_iter().flat_map(|o| [&o[name], &o["Links"][name], &o["links"][name]]).find_map(|l| l["@odata.id"].as_str());
    found.map(Into::into)
}

fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Premier champ rempli parmi `keys`.
fn text(v: &Value, keys: &[&str]) -> String {
    keys.iter().filter_map(|k| v[*k].as_str()).map(str::trim).find(|s| !s.is_empty()).unwrap_or_default().to_string()
}

fn join<const N: usize>(parts: [String; N], sep: &str) -> String {
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(sep)
}

/// Nombre sans décimale inutile.
fn number(n: f64) -> String {
    decimal(if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.1}") })
}

const HEALTH: [&str; 3] = ["Health", "HealthRollup", "HealthRollUp"];

fn health(v: &Value) -> Condition {
    match v.as_str() {
        Some("OK") => Condition::Good,
        Some("Warning") => Condition::Warning,
        Some("Critical") => Condition::Failed,
        _ => Condition::Unknown,
    }
}

fn status(v: &Value) -> Condition {
    let s = &v["Status"];
    if s["State"] == "Absent" {
        return Condition::Absent;
    }
    HEALTH.map(|k| health(&s[k])).into_iter().find(|c| *c != Condition::Unknown).unwrap_or_default()
}

fn component<const N: usize>(v: &Value, name: String, detail: [String; N]) -> Component {
    Component { name, state: status(v), detail: join(detail, ", ") }
}

fn serial(v: &Value) -> String {
    match text(v, &["SerialNumber"]) {
        s if s.is_empty() => s,
        s => tr!("série {}", s),
    }
}

fn capacity(v: &Value) -> String {
    let bytes = [("CapacityBytes", 1.0), ("CapacityGB", 1e9), ("CapacityMiB", 1_048_576.0)];
    match bytes.into_iter().find_map(|(k, unit)| Some(v[k].as_f64()? * unit)).filter(|b| *b > 0.0) {
        Some(b) if b >= 1e12 => tr!("{} To", number((b / 1e11).round() / 10.0)),
        Some(b) => tr!("{} Go", number((b / 1e9).round())),
        None => String::new(),
    }
}

fn supply(index: usize, v: &Value) -> Component {
    let name = match text(v, &["Name"]) {
        // Les iLO donnent le même nom à toutes.
        n if n.is_empty() || n.ends_with("ServerPowerSupply") => {
            let bay = ["Hpe", "Hp"].iter().find_map(|o| v["Oem"][*o]["BayNumber"].as_u64());
            tr!("Alimentation {}", bay.unwrap_or(index as u64 + 1))
        }
        n => n,
    };
    let watts = |k: &str| v[k].as_f64().map(number);
    let power = match (watts("LastPowerOutputWatts"), watts("PowerCapacityWatts")) {
        (Some(out), Some(max)) => tr!("{out} W sur {max} W", out = out, max = max),
        (Some(w), None) | (None, Some(w)) => tr!("{} W", w),
        _ => String::new(),
    };
    let volts = v["LineInputVoltage"].as_f64().map(|n| tr!("{} V", number(n))).unwrap_or_default();
    component(v, name, [text(v, &["Model"]), power, volts, serial(v)])
}

fn fan(v: &Value) -> Component {
    let speed = ["Reading", "CurrentReading"].iter().find_map(|k| v[*k].as_f64());
    let detail = match (speed, text(v, &["ReadingUnits", "Units"]).as_str()) {
        _ if status(v) == Condition::Absent => String::new(),
        (Some(n), "Percent") => percent(n),
        (Some(n), "RPM") => tr!("{} tr/min", number(n)),
        _ => String::new(),
    };
    component(v, text(v, &["Name", "FanName", "MemberId"]), [detail])
}

fn temperature(v: &Value) -> Temperature {
    let present = status(v) != Condition::Absent;
    let read = |k: &str| v[k].as_f64().filter(|_| present);
    // Un seuil à zéro veut dire « aucun ».
    let limit = |k: &str| read(k).filter(|n| *n > 0.0);
    let celsius = read("ReadingCelsius");
    let (warning, critical) =
        (limit("UpperThresholdNonCritical"), limit("UpperThresholdCritical").or_else(|| limit("UpperThresholdFatal")));
    let detail = [
        celsius.map(|n| tr!("{} °C", number(n))),
        warning.map(|n| tr!("alerte à {} °C", number(n))),
        critical.map(|n| tr!("critique à {} °C", number(n))),
    ];
    let mut part = component(v, text(v, &["Name", "MemberId"]), detail.map(Option::unwrap_or_default));
    if part.state == Condition::Unknown && celsius.zip(warning.or(critical)).is_some_and(|(n, max)| n >= max) {
        part.state = Condition::Warning;
    }
    Temperature { part, celsius, warning, critical }
}

fn drive(v: &Value) -> Component {
    let place = match text(&v["PhysicalLocation"]["PartLocation"], &["ServiceLabel"]) {
        p if p.is_empty() => text(v, &["Location"]),
        p => p,
    };
    let name = if place.is_empty() { text(v, &["Name", "Id"]) } else { tr!("Disque {}", place) };
    let predicted = v["FailurePredicted"] == true;
    let life = v["PredictedMediaLifeLeftPercent"].as_f64().map(|n| tr!("durée de vie restante : {}", percent(n)));
    let detail = [
        text(v, &["Model"]),
        capacity(v),
        text(v, &["MediaType"]),
        text(v, &["Protocol", "InterfaceType"]),
        serial(v),
        life.unwrap_or_default(),
        if predicted { tr!("panne annoncée").into() } else { String::new() },
    ];
    let mut c = component(v, name, detail);
    if predicted && matches!(c.state, Condition::Good | Condition::Unknown) {
        c.state = Condition::Warning;
    }
    c
}

fn controller(v: &Value) -> Component {
    component(v, text(v, &["Model", "Name", "MemberId"]), [serial(v)])
}

fn volume(v: &Value) -> Component {
    let name = match (text(v, &["DisplayName", "LogicalDriveName"]), v["LogicalDriveNumber"].as_u64()) {
        (n, Some(i)) if n.is_empty() => tr!("Volume {}", i),
        (n, _) if n.is_empty() => text(v, &["Name", "Id"]),
        (n, _) => n,
    };
    let level = match text(v, &["Raid"]) {
        l if l.is_empty() => text(v, &["RAIDType"]),
        l => format!("RAID {l}"),
    };
    let rebuild = v["RebuildCompletionPercentage"].as_f64().map(|n| tr!("reconstruction à {}", percent(n)));
    component(v, name, [level, capacity(v), rebuild.unwrap_or_default()])
}

fn dimm(v: &Value) -> Component {
    let size = ["CapacityMiB", "SizeMB"].iter().find_map(|k| v[*k].as_f64()).filter(|n| *n > 0.0);
    let speed = v["OperatingSpeedMhz"].as_f64().filter(|n| *n > 0.0);
    let detail = [
        size.map(|n| tr!("{} Go", number(n / 1024.0))).unwrap_or_default(),
        text(v, &["MemoryDeviceType", "DIMMType"]),
        speed.map(|n| tr!("{} MHz", number(n))).unwrap_or_default(),
    ];
    let mut c = component(v, text(v, &["DeviceLocator", "SocketLocator", "Name", "Id"]), detail);
    if c.state == Condition::Unknown {
        // Anciennes iLO : l'état de la barrette a son propre vocabulaire.
        c.state = match text(v, &["DIMMStatus"]).as_str() {
            "GoodInUse" => Condition::Good,
            "NotPresent" => Condition::Absent,
            "Degraded" => Condition::Warning,
            _ => Condition::Unknown,
        };
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyper::tests::{fail, ok, Fake};
    use serde_json::json;
    use Condition::*;

    const USER: &str = "supervision";
    const PASSWORD: &str = "s3cret \"fictif\"";
    const TOKEN: &str = "jeton-fictif";

    type Pages = Vec<(&'static str, Value)>;

    fn at(path: &str) -> Value {
        json!({ "@odata.id": path })
    }

    fn list(paths: &[&str]) -> Value {
        json!({ "Members": paths.iter().map(|p| at(p)).collect::<Vec<_>>(), "Members@odata.count": paths.len() })
    }

    fn state(health: &str) -> Value {
        json!({ "State": "Enabled", "Health": health })
    }

    /// Carte fictive : tout demande le jeton, sauf la racine. `sessions` : adresse
    /// d'ouverture ; `location` : ce que la carte répond à l'ouverture.
    fn board(pages: Pages, sessions: &'static str, location: &'static str) -> Fake {
        let same = |a: &str, b: &str| a.trim_end_matches('/') == b.trim_end_matches('/');
        Fake::new(move |r| {
            let token = r.headers.iter().any(|(k, v)| *k == "X-Auth-Token" && v.as_str() == TOKEN);
            match r.method {
                "POST" if same(&r.path, sessions) => {
                    let sent: Value = serde_json::from_str(&r.body).unwrap();
                    if sent != json!({ "UserName": USER, "Password": PASSWORD }) {
                        return fail(401, "", "{}");
                    }
                    let headers =
                        vec![("X-Auth-Token", Zeroizing::new(TOKEN.to_string())), ("Location", Zeroizing::new(location.to_string()))];
                    Ok(Response { status: 201, headers, ..Default::default() })
                }
                "GET" if !token && !same(&r.path, ROOT) => fail(401, "", "{}"),
                "GET" => match pages.iter().find(|(p, _)| same(p, &r.path)) {
                    // Un texte brut : page coupée ou d'un autre produit.
                    Some((_, Value::String(raw))) => ok(raw),
                    Some((_, v)) => ok(&v.to_string()),
                    None => fail(404, "", "{}"),
                },
                "DELETE" if token => ok(""),
                _ => fail(405, "", "{}"),
            }
        })
    }

    fn read(f: &Fake) -> Result<Report> {
        Redfish::new(USER, Zeroizing::new(PASSWORD.into()), Box::new(f.clone())).read()
    }

    /// Une seule ouverture, une seule fermeture en dernier, et aucune autre écriture.
    fn clean(f: &Fake, sessions: &str, closed: &str) {
        let seen = f.seen.lock().unwrap();
        let writes: Vec<_> = seen.iter().filter(|s| s.0 != "GET").map(|s| format!("{} {}", s.0, s.1)).collect();
        assert_eq!(writes, [format!("POST {sessions}"), format!("DELETE {closed}")]);
        assert_eq!(seen.last().unwrap().0, "DELETE");
        for (method, path, headers, body) in seen.iter() {
            assert!(path.starts_with("/redfish/"), "toujours sur l'hôte de la fiche : {path}");
            let all = format!("{path} {headers} {body}");
            assert_eq!(all.contains("s3cret"), method == "POST", "le mot de passe ne sert qu'à ouvrir : {method} {path}");
            assert!(!format!("{path} {body}").contains(TOKEN) && !headers.contains("Authorization"));
        }
    }

    fn states(list: &[Component]) -> Vec<(&str, Condition)> {
        list.iter().map(|c| (c.name.as_str(), c.state)).collect()
    }

    /// iLO 4 : adresses en minuscules, anciens noms de propriétés, SmartStorage.
    fn ilo4() -> Pages {
        vec![
            (
                "/redfish/v1/",
                json!({
                    "RedfishVersion": "1.0.0", "Systems": at("/redfish/v1/Systems/"), "Chassis": at("/redfish/v1/Chassis/"),
                    "Links": { "Sessions": at("/redfish/v1/sessions/") },
                    "Oem": { "Hp": { "Manager": [{ "ManagerFirmwareVersion": "2.82", "ManagerType": "iLO 4" }] } }
                }),
            ),
            ("/redfish/v1/Systems/", list(&["/redfish/v1/Systems/1/"])),
            (
                "/redfish/v1/Systems/1/",
                json!({
                    "Model": "ProLiant DL360 Gen9", "SerialNumber": "FICTIF0004 ", "Status": { "Health": "Critical", "State": "Enabled" },
                    "Memory": { "TotalSystemMemoryGB": 32, "Status": { "HealthRollUp": "OK" } },
                    "Oem": { "Hp": { "links": {
                        "SmartStorage": at("/redfish/v1/Systems/1/SmartStorage/"), "Memory": at("/redfish/v1/Systems/1/Memory/")
                    } } }
                }),
            ),
            ("/redfish/v1/Systems/1/Memory/", list(&["/redfish/v1/Systems/1/Memory/a/", "/redfish/v1/Systems/1/Memory/b/"])),
            ("/redfish/v1/Systems/1/Memory/a/", json!({ "SocketLocator": "PROC 1 DIMM 1", "SizeMB": 16384, "DIMMStatus": "GoodInUse" })),
            ("/redfish/v1/Systems/1/Memory/b/", json!({ "SocketLocator": "PROC 1 DIMM 2", "SizeMB": 0, "DIMMStatus": "NotPresent" })),
            (
                "/redfish/v1/Systems/1/SmartStorage/",
                json!({ "Links": { "ArrayControllers": at("/redfish/v1/Systems/1/SmartStorage/ArrayControllers/") } }),
            ),
            ("/redfish/v1/Systems/1/SmartStorage/ArrayControllers/", list(&["/redfish/v1/Systems/1/SmartStorage/ArrayControllers/0/"])),
            (
                "/redfish/v1/Systems/1/SmartStorage/ArrayControllers/0/",
                json!({
                    "Model": "Smart Array P440ar", "Status": state("OK"),
                    "Links": { "LogicalDrives": at("/redfish/v1/x/logicaldrives/"), "PhysicalDrives": at("/redfish/v1/x/diskdrives/") }
                }),
            ),
            ("/redfish/v1/x/logicaldrives/", list(&["/redfish/v1/x/logicaldrives/1/"])),
            (
                "/redfish/v1/x/logicaldrives/1/",
                json!({ "Name": "HpSmartStorageLogicalDrive", "LogicalDriveNumber": 1, "Raid": "5", "CapacityMiB": 1144609,
                        "Status": { "Health": "Warning", "State": "Enabled" } }),
            ),
            ("/redfish/v1/x/diskdrives/", list(&["/redfish/v1/x/diskdrives/0/", "/redfish/v1/x/diskdrives/1/"])),
            (
                "/redfish/v1/x/diskdrives/0/",
                json!({ "Name": "HpSmartStorageDiskDrive", "Location": "1I:1:1", "CapacityGB": 600, "InterfaceType": "SAS",
                        "SerialNumber": "D1", "Status": state("OK") }),
            ),
            (
                "/redfish/v1/x/diskdrives/1/",
                json!({ "Name": "HpSmartStorageDiskDrive", "Location": "1I:1:2", "CapacityGB": 600, "InterfaceType": "SAS",
                        "SerialNumber": "D2", "Status": state("Critical") }),
            ),
            ("/redfish/v1/Chassis/", list(&["/redfish/v1/Chassis/1/"])),
            (
                "/redfish/v1/Chassis/1/",
                json!({ "Links": { "Thermal": at("/redfish/v1/Chassis/1/Thermal/") }, "Power": at("/redfish/v1/Chassis/1/Power/") }),
            ),
            (
                "/redfish/v1/Chassis/1/Thermal/",
                json!({
                    "Fans": [
                        { "FanName": "Fan 1", "CurrentReading": 21, "Units": "Percent", "Status": state("OK") },
                        { "FanName": "Fan 2", "CurrentReading": 0, "Units": "Percent", "Status": { "State": "Absent" } }
                    ],
                    "Temperatures": [
                        { "Name": "01-Inlet Ambient", "ReadingCelsius": 22, "UpperThresholdCritical": 42, "UpperThresholdFatal": 46,
                          "Status": state("OK") },
                        { "Name": "03-CPU 2", "ReadingCelsius": 0, "UpperThresholdCritical": 0, "Status": { "State": "Absent" } }
                    ]
                }),
            ),
            (
                "/redfish/v1/Chassis/1/Power/",
                json!({ "PowerSupplies": [
                    { "Name": "HpServerPowerSupply", "MemberId": "0", "Model": "720478-B21", "PowerCapacityWatts": 500,
                      "LastPowerOutputWatts": 80, "LineInputVoltage": 232, "Status": state("OK") },
                    { "Name": "HpServerPowerSupply", "MemberId": "1", "Status": { "State": "Absent" } }
                ] }),
            ),
        ]
    }

    /// iLO 5 : SmartStorage sous `Oem.Hpe` et Storage normalisé pour le même disque.
    fn ilo5() -> Pages {
        vec![
            (
                "/redfish/v1/",
                json!({
                    "RedfishVersion": "1.6.0", "Systems": at("/redfish/v1/Systems/"), "Chassis": at("/redfish/v1/Chassis/"),
                    "Managers": at("/redfish/v1/Managers/"), "Links": { "Sessions": at("/redfish/v1/SessionService/Sessions/") }
                }),
            ),
            ("/redfish/v1/Managers/", list(&["/redfish/v1/Managers/1/"])),
            ("/redfish/v1/Managers/1/", json!({ "FirmwareVersion": "iLO 5 v2.72" })),
            ("/redfish/v1/Systems/", list(&["/redfish/v1/Systems/1/"])),
            (
                "/redfish/v1/Systems/1/",
                json!({
                    "Model": "ProLiant DL380 Gen10", "SerialNumber": "FICTIF0005", "Status": { "Health": "OK", "HealthRollup": "OK" },
                    "Memory": at("/redfish/v1/Systems/1/Memory/"), "Storage": at("/redfish/v1/Systems/1/Storage/"),
                    "Oem": { "Hpe": { "Links": { "SmartStorage": at("/redfish/v1/Systems/1/SmartStorage/") } } }
                }),
            ),
            ("/redfish/v1/Systems/1/Memory/", list(&["/redfish/v1/Systems/1/Memory/proc1dimm1/"])),
            (
                "/redfish/v1/Systems/1/Memory/proc1dimm1/",
                json!({ "DeviceLocator": "PROC 1 DIMM 1", "CapacityMiB": 32768, "MemoryDeviceType": "DDR4", "OperatingSpeedMhz": 2933,
                        "Status": state("OK") }),
            ),
            ("/redfish/v1/Systems/1/Storage/", list(&["/redfish/v1/Systems/1/Storage/DE00/"])),
            ("/redfish/v1/Systems/1/Storage/DE00/", json!({ "Drives": [at("/redfish/v1/Systems/1/Storage/DE00/Drives/0/")] })),
            (
                "/redfish/v1/Systems/1/Storage/DE00/Drives/0/",
                json!({ "Name": "Drive", "SerialNumber": "D1", "CapacityBytes": 1_200_000_000_000u64, "Status": state("OK"),
                        "PhysicalLocation": { "PartLocation": { "ServiceLabel": "Port=1I:Box=1:Bay=1" } } }),
            ),
            (
                "/redfish/v1/Systems/1/SmartStorage/",
                json!({ "Links": { "ArrayControllers": at("/redfish/v1/Systems/1/SmartStorage/ArrayControllers/") } }),
            ),
            ("/redfish/v1/Systems/1/SmartStorage/ArrayControllers/", list(&["/redfish/v1/Systems/1/SmartStorage/ArrayControllers/0/"])),
            (
                "/redfish/v1/Systems/1/SmartStorage/ArrayControllers/0/",
                json!({ "Model": "HPE Smart Array P408i-a", "Status": state("OK"), "Links": { "PhysicalDrives": at("/redfish/v1/x/dd/") } }),
            ),
            ("/redfish/v1/x/dd/", list(&["/redfish/v1/x/dd/0/"])),
            ("/redfish/v1/x/dd/0/", json!({ "Location": "1I:1:1", "SerialNumber": "D1", "Status": state("Warning") })),
            ("/redfish/v1/Chassis/", list(&["/redfish/v1/Chassis/1/"])),
            (
                "/redfish/v1/Chassis/1/",
                json!({ "Thermal": at("/redfish/v1/Chassis/1/Thermal/"), "Power": at("/redfish/v1/Chassis/1/Power/") }),
            ),
            (
                "/redfish/v1/Chassis/1/Thermal/",
                json!({
                    "Fans": [{ "Name": "Fan 1", "Reading": 24, "ReadingUnits": "Percent", "Status": state("OK") }],
                    "Temperatures": [{ "Name": "02-CPU 1", "ReadingCelsius": 40, "UpperThresholdCritical": 70, "Status": state("OK") }]
                }),
            ),
            (
                "/redfish/v1/Chassis/1/Power/",
                json!({ "PowerSupplies": [{ "Name": "HpeServerPowerSupply", "MemberId": "0", "Status": state("OK") }] }),
            ),
        ]
    }

    /// iLO 6 : plus de SmartStorage, disque annoncé proche de la panne.
    fn ilo6() -> Pages {
        let mut p = ilo5();
        p.retain(|(path, _)| !path.contains("SmartStorage") && !path.contains("/x/"));
        for (path, v) in &mut p {
            match *path {
                "/redfish/v1/Managers/1/" => v["FirmwareVersion"] = json!("iLO 6 v1.55"),
                "/redfish/v1/Systems/1/" => {
                    v["Model"] = json!("ProLiant DL380 Gen11");
                    v["Oem"] = json!({ "Hpe": {} });
                }
                "/redfish/v1/Systems/1/Storage/DE00/" => {
                    v["StorageControllers"] = json!([{ "Name": "HPE MR416i-o Gen11", "Status": state("OK") }]);
                    v["Volumes"] = at("/redfish/v1/Systems/1/Storage/DE00/Volumes/");
                }
                "/redfish/v1/Systems/1/Storage/DE00/Drives/0/" => v["FailurePredicted"] = json!(true),
                _ => {}
            }
        }
        p.push(("/redfish/v1/Systems/1/Storage/DE00/Volumes/", list(&["/redfish/v1/Systems/1/Storage/DE00/Volumes/1/"])));
        p.push((
            "/redfish/v1/Systems/1/Storage/DE00/Volumes/1/",
            json!({ "DisplayName": "Système", "RAIDType": "RAID1", "CapacityBytes": 480_000_000_000u64, "Status": state("OK") }),
        ));
        p
    }

    /// iDRAC 8 : ancienne adresse de session, seulement SimpleStorage et un résumé de la mémoire.
    fn idrac8() -> Pages {
        vec![
            (
                "/redfish/v1/",
                json!({
                    "RedfishVersion": "1.0.2", "Systems": at("/redfish/v1/Systems"), "Chassis": at("/redfish/v1/Chassis"),
                    "Managers": at("/redfish/v1/Managers"), "Links": { "Sessions": at("/redfish/v1/Sessions") }
                }),
            ),
            ("/redfish/v1/Managers", list(&["/redfish/v1/Managers/iDRAC.Embedded.1"])),
            ("/redfish/v1/Managers/iDRAC.Embedded.1", json!({ "FirmwareVersion": "2.85.85.85" })),
            ("/redfish/v1/Systems", list(&["/redfish/v1/Systems/System.Embedded.1"])),
            (
                "/redfish/v1/Systems/System.Embedded.1",
                json!({
                    "Model": "PowerEdge R630", "SerialNumber": "FICTIF0008", "Status": { "Health": "OK", "HealthRollUp": "OK" },
                    "MemorySummary": { "TotalSystemMemoryGiB": 64, "Status": state("OK") },
                    "SimpleStorage": at("/redfish/v1/Systems/System.Embedded.1/Storage/Controllers")
                }),
            ),
            (
                "/redfish/v1/Systems/System.Embedded.1/Storage/Controllers",
                list(&["/redfish/v1/Systems/System.Embedded.1/Storage/Controllers/RAID.Integrated.1-1"]),
            ),
            (
                "/redfish/v1/Systems/System.Embedded.1/Storage/Controllers/RAID.Integrated.1-1",
                json!({ "Devices": [
                    { "Name": "Physical Disk 0:1:0", "Model": "ST600", "Status": state("OK") },
                    { "Name": "Physical Disk 0:1:1", "Model": "ST600", "Status": { "Health": null, "State": "Enabled" } }
                ] }),
            ),
            ("/redfish/v1/Chassis", list(&["/redfish/v1/Chassis/System.Embedded.1"])),
            (
                "/redfish/v1/Chassis/System.Embedded.1",
                json!({ "Thermal": at("/redfish/v1/Chassis/System.Embedded.1/Thermal"), "Power": at("/redfish/v1/Chassis/System.Embedded.1/Power") }),
            ),
            (
                "/redfish/v1/Chassis/System.Embedded.1/Thermal",
                json!({
                    "Fans": [{ "FanName": "System Board Fan1A", "Reading": 5400, "ReadingUnits": "RPM", "Status": state("OK") }],
                    "Temperatures": [{ "Name": "System Board Inlet Temp", "ReadingCelsius": 44, "UpperThresholdNonCritical": 42,
                                       "UpperThresholdCritical": 47, "Status": state("Warning") }]
                }),
            ),
            (
                "/redfish/v1/Chassis/System.Embedded.1/Power",
                json!({ "PowerSupplies": [
                    { "Name": "PS1 Status", "PowerCapacityWatts": 750, "Status": state("OK") },
                    { "Name": "PS2 Status", "Status": { "State": "Absent", "Health": "Critical" } }
                ] }),
            ),
        ]
    }

    /// iDRAC 9 : liens avec fragment, plusieurs châssis, volume sans état.
    fn idrac9() -> Pages {
        let mut p = idrac8();
        p.retain(|(path, _)| !path.contains("Controllers"));
        for (path, v) in &mut p {
            match *path {
                "/redfish/v1/" => v["Links"]["Sessions"] = at("/redfish/v1/SessionService/Sessions"),
                "/redfish/v1/Managers/iDRAC.Embedded.1" => v["FirmwareVersion"] = json!("6.10.30.00"),
                "/redfish/v1/Chassis" => {
                    *v = list(&["/redfish/v1/Chassis/System.Embedded.1", "/redfish/v1/Chassis/Enclosure.Internal.0-1"])
                }
                "/redfish/v1/Systems/System.Embedded.1" => {
                    v["Model"] = json!("PowerEdge R740");
                    v["Storage"] = at("/redfish/v1/Systems/System.Embedded.1/Storage#/Members");
                    v.as_object_mut().unwrap().remove("SimpleStorage");
                }
                _ => {}
            }
        }
        p.extend([
            // Un second châssis qui renvoie vers les mêmes mesures ne les compte pas deux fois.
            ("/redfish/v1/Chassis/Enclosure.Internal.0-1", json!({ "Thermal": at("/redfish/v1/Chassis/System.Embedded.1/Thermal") })),
            ("/redfish/v1/Systems/System.Embedded.1/Storage", list(&["/redfish/v1/Systems/System.Embedded.1/Storage/RAID.1"])),
            (
                "/redfish/v1/Systems/System.Embedded.1/Storage/RAID.1",
                json!({
                    "StorageControllers": [{ "Name": "PERC H740P Mini", "Status": state("OK") }],
                    "Drives": [at("/redfish/v1/d/0"), at("/redfish/v1/d/1")],
                    "Volumes": at("/redfish/v1/v")
                }),
            ),
            (
                "/redfish/v1/d/0",
                json!({ "Name": "Physical Disk 0:1:0", "SerialNumber": "D1", "MediaType": "SSD", "Protocol": "SAS",
                                         "PredictedMediaLifeLeftPercent": 97, "Status": state("OK") }),
            ),
            ("/redfish/v1/d/1", json!({ "Name": "Physical Disk 0:1:1", "SerialNumber": "D2", "Status": state("Critical") })),
            ("/redfish/v1/v", list(&["/redfish/v1/v/0"])),
            ("/redfish/v1/v/0", json!({ "Name": "Virtual Disk 0", "RAIDType": "RAID5", "Status": { "Health": null, "State": "Enabled" } })),
        ]);
        p
    }

    const NEW: &str = "/redfish/v1/SessionService/Sessions";

    fn idrac(pages: Pages) -> Fake {
        board(pages, NEW, "/redfish/v1/SessionService/Sessions/7")
    }

    fn replace(mut pages: Pages, path: &str, v: Value) -> Pages {
        pages.iter_mut().find(|(p, _)| *p == path).unwrap().1 = v;
        pages
    }

    #[test]
    fn ilo_4_anciens_noms_disque_en_panne_et_alimentation_absente() {
        // L'adresse de session porte le nom de la carte, pas forcément celui de la fiche.
        let f = board(ilo4(), "/redfish/v1/sessions/", "https://ilo.exemple/redfish/v1/SessionService/Sessions/supervision01/");
        let r = read(&f).unwrap();
        clean(&f, "/redfish/v1/sessions/", "/redfish/v1/SessionService/Sessions/supervision01/");
        assert_eq!(
            (r.overall, r.model.as_str(), r.serial.as_str(), r.firmware.as_str()),
            (Failed, "ProLiant DL360 Gen9", "FICTIF0004", "iLO 4 2.82")
        );
        assert_eq!(states(&r.power), [("Alimentation 1", Good), ("Alimentation 2", Absent)]);
        assert_eq!(r.power[0].detail, "720478-B21, 80 W sur 500 W, 232 V");
        assert_eq!(states(&r.fans), [("Fan 1", Good), ("Fan 2", Absent)]);
        assert_eq!(r.fans[0].detail, "21 %");
        let t = &r.temperatures[0];
        assert_eq!((t.part.state, t.celsius, t.warning, t.critical), (Good, Some(22.0), None, Some(42.0)));
        assert_eq!(t.part.detail, "22 °C, critique à 42 °C");
        let t = &r.temperatures[1];
        assert_eq!(
            (t.part.state, t.celsius, t.critical, t.part.detail.as_str()),
            (Absent, None, None, ""),
            "un capteur absent n'est pas à 0 °C"
        );
        assert_eq!(states(&r.disks), [("Disque 1I:1:1", Good), ("Disque 1I:1:2", Failed)]);
        assert_eq!(r.disks[1].detail, "600 Go, SAS, série D2");
        assert_eq!(states(&r.volumes), [("Smart Array P440ar", Good), ("Volume 1", Warning)]);
        assert_eq!(r.volumes[1].detail, "RAID 5, 1,2 To");
        assert_eq!(states(&r.memory), [("PROC 1 DIMM 1", Good), ("PROC 1 DIMM 2", Absent)]);
        assert_eq!(r.memory[0].detail, "16 Go");
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let Content::Health { problems, warnings, unknown, ok, .. } = Content::from(&r) else { panic!() };
        assert_eq!((problems, warnings, unknown, ok), (vec!["Disque 1I:1:2".to_string()], vec!["Volume 1".to_string()], 0, 6));
    }

    #[test]
    fn ilo_5_un_disque_vu_deux_fois_garde_le_pire_etat() {
        let f = board(ilo5(), "/redfish/v1/SessionService/Sessions/", "https://ilo.exemple/redfish/v1/SessionService/Sessions/a1/");
        let r = read(&f).unwrap();
        clean(&f, "/redfish/v1/SessionService/Sessions/", "/redfish/v1/SessionService/Sessions/a1/");
        assert_eq!((r.model.as_str(), r.firmware.as_str()), ("ProLiant DL380 Gen10", "iLO 5 v2.72"));
        assert_eq!(states(&r.disks), [("Disque Port=1I:Box=1:Bay=1", Warning)]);
        assert_eq!(r.overall, Warning, "un composant à surveiller l'emporte sur un état global bon");
        assert_eq!(r.memory[0].detail, "32 Go, DDR4, 2933 MHz");
    }

    #[test]
    fn ilo_6_stockage_normalise_et_panne_annoncee() {
        let f = board(ilo6(), "/redfish/v1/SessionService/Sessions/", "/redfish/v1/SessionService/Sessions/a1/");
        let r = read(&f).unwrap();
        clean(&f, "/redfish/v1/SessionService/Sessions/", "/redfish/v1/SessionService/Sessions/a1/");
        assert_eq!((r.model.as_str(), r.firmware.as_str()), ("ProLiant DL380 Gen11", "iLO 6 v1.55"));
        assert_eq!(states(&r.disks), [("Disque Port=1I:Box=1:Bay=1", Warning)]);
        assert_eq!(r.disks[0].detail, "1,2 To, série D1, panne annoncée");
        assert_eq!(states(&r.volumes), [("HPE MR416i-o Gen11", Good), ("Système", Good)]);
        assert_eq!(r.volumes[1].detail, "RAID1, 480 Go");
    }

    #[test]
    fn idrac_8_ancienne_adresse_de_session_et_stockage_simple() {
        let f = board(idrac8(), "/redfish/v1/Sessions", "/redfish/v1/Sessions/12");
        let r = read(&f).unwrap();
        clean(&f, "/redfish/v1/Sessions", "/redfish/v1/Sessions/12");
        assert_eq!((r.model.as_str(), r.serial.as_str(), r.firmware.as_str()), ("PowerEdge R630", "FICTIF0008", "2.85.85.85"));
        assert_eq!(states(&r.disks), [("Physical Disk 0:1:0", Good), ("Physical Disk 0:1:1", Unknown)]);
        assert_eq!(states(&r.power), [("PS1 Status", Good), ("PS2 Status", Absent)]);
        assert_eq!(r.fans[0].detail, "5400 tr/min");
        assert_eq!(r.temperatures[0].part.detail, "44 °C, alerte à 42 °C, critique à 47 °C");
        assert_eq!((states(&r.memory), r.memory[0].detail.as_str()), (vec![("Mémoire", Good)], "64 Go"));
    }

    #[test]
    fn idrac_9_disque_en_panne_et_volume_sans_etat() {
        let f = idrac(idrac9());
        let r = read(&f).unwrap();
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
        assert_eq!((r.overall, r.firmware.as_str()), (Failed, "6.10.30.00"));
        assert_eq!(states(&r.disks), [("Physical Disk 0:1:0", Good), ("Physical Disk 0:1:1", Failed)]);
        assert_eq!(r.disks[0].detail, "SSD, SAS, série D1, durée de vie restante : 97 %");
        assert_eq!(states(&r.volumes), [("PERC H740P Mini", Good), ("Virtual Disk 0", Unknown)]);
        assert_eq!((r.fans.len(), r.temperatures.len()), (1, 1), "mesures communes à deux châssis");
    }

    /// Un champ absent, nul ou inconnu n'est jamais « bon ».
    #[test]
    fn champ_absent_jamais_bon() {
        for s in [
            json!({}),
            json!({ "Status": null }),
            json!({ "Status": { "Health": "" } }),
            json!({ "Status": { "State": "Enabled" } }),
            json!({ "Status": "OK" }),
            json!({ "Status": { "Health": "Peut-être" } }),
            json!({ "Health": "OK" }),
        ] {
            assert_eq!(status(&s), Unknown, "{s}");
        }
        assert_eq!(status(&json!({ "Status": { "Health": null, "HealthRollup": "Critical" } })), Failed);
        let vide = replace(idrac8(), "/redfish/v1/Systems/System.Embedded.1", json!({}));
        let r = read(&idrac_old(vide)).unwrap();
        assert_eq!((r.model.as_str(), r.serial.as_str(), r.disks.len(), r.memory.len()), ("", "", 0, 0));
        assert_eq!(r.overall, Warning, "seule la température lue parle");
        let r = Report::default();
        assert_eq!(r.overall, Unknown);
        assert!(matches!(Content::from(&r), Content::Health { ok: 0, unknown: 1, .. }));
        // Un défaut global que rien n'explique reste visible dans le tableau de bord.
        let r = Report { overall: Failed, ..Default::default() };
        assert!(matches!(Content::from(&r), Content::Health { problems, .. } if problems == ["État global"]));
        // Une valeur au-dessus de son seuil, sans état annoncé, demande un regard.
        let t = temperature(&json!({ "Name": "CPU", "ReadingCelsius": 91.5, "UpperThresholdCritical": 90 }));
        assert_eq!((t.part.state, t.part.detail.as_str()), (Warning, "91,5 °C, critique à 90 °C"));
    }

    fn idrac_old(pages: Pages) -> Fake {
        board(pages, "/redfish/v1/Sessions", "/redfish/v1/Sessions/12")
    }

    #[test]
    fn mot_de_passe_refuse_envoye_une_seule_fois() {
        for status in [400, 401, 403] {
            let f = Fake::new(move |r| match r.method {
                "GET" => ok(&idrac9()[0].1.to_string()),
                _ => fail(status, "", &json!({ "error": { "message": format!("bad value {PASSWORD}") } }).to_string()),
            });
            let e = read(&f).unwrap_err();
            assert_eq!(e, Error::Login(String::new()));
            assert_eq!(f.calls(), ["GET /redfish/v1/".to_string(), format!("POST {NEW}")], "ni rejeu, ni session à fermer");
        }
        // Trop de sessions, redirection ou réponse sans jeton : ni un refus, ni un nouvel essai.
        let limit = r#"{"error":{"@Message.ExtendedInfo":[{"MessageId":"Base.1.0.SessionLimitExceeded"}]}}"#;
        for (status, body, want) in
            [(400, limit, "Trop de sessions"), (503, "", "erreur 503"), (308, "", "erreur 308"), (201, "{}", "sans jeton")]
        {
            let f = Fake::new(move |r| if r.method == "GET" { ok(&idrac9()[0].1.to_string()) } else { fail(status, "", body) });
            let e = read(&f).unwrap_err().to_string();
            assert!(e.contains(want) && !e.contains("s3cret"), "{want} : {e}");
            assert_eq!(f.calls().iter().filter(|c| c.starts_with("POST")).count(), 1);
        }
    }

    #[test]
    fn certificat_inconnu_ou_change() {
        let sha = "ab".repeat(32);
        for e in [Error::Certificate(sha.clone()), Error::CertificateChanged(sha.clone())] {
            let reply = e.clone();
            let f = Fake::new(move |_| Err(reply.clone()));
            assert_eq!(read(&f).unwrap_err(), e);
            assert_eq!(f.calls(), ["GET /redfish/v1/"], "aucun identifiant envoyé");
        }
    }

    /// Une page coupée manque et se dit ; une liaison coupée arrête tout. La session se ferme dans les deux cas.
    #[test]
    fn reponse_coupee() {
        for path in
            ["/redfish/v1/d/1", "/redfish/v1/v", "/redfish/v1/Chassis/System.Embedded.1/Power", "/redfish/v1/Systems/System.Embedded.1"]
        {
            let f = idrac(replace(idrac9(), path, Value::String(r#"{"Status":{"Health":"OK""#.into())));
            let r = read(&f).unwrap();
            clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
            assert_eq!(r.missing.len(), 1, "{path} : {:?}", r.missing);
            assert!(r.missing[0].contains("incomplète"), "{:?}", r.missing);
            assert!(matches!(Content::from(&r), Content::Health { unknown, .. } if unknown > 0));
        }
        for cut in [Error::Timeout, Error::Unreachable("connexion interrompue".into()), Error::CertificateChanged("ab".into())] {
            let inner = idrac(idrac9());
            let reply = cut.clone();
            let f = Fake::new(move |r| if r.path == "/redfish/v1/d/1" { Err(reply.clone()) } else { inner.send(r) });
            assert_eq!(read(&f).unwrap_err(), cut);
            clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
        }
        // Racine coupée : rien n'est envoyé, et ce n'est pas « Redfish absent ».
        let f = Fake::new(|_| ok(r#"{"RedfishVersion":"1.0"#));
        assert!(read(&f).unwrap_err().to_string().contains("incomplète"));
        assert_eq!(f.calls().len(), 1);
    }

    #[test]
    fn session_expiree_droits_partiels_et_fermeture_ratee() {
        let inner = idrac(idrac9());
        let f = Fake::new(move |r| if r.path == "/redfish/v1/d/1" { fail(401, "", "") } else { inner.send(r) });
        assert_eq!(read(&f).unwrap_err(), Error::Expired);
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
        let inner = idrac(idrac9());
        let f = Fake::new(move |r| match r.path.as_str() {
            "/redfish/v1/v" => fail(403, "", ""),
            _ if r.method == "DELETE" => Err(Error::Timeout),
            _ => inner.send(r),
        });
        let r = read(&f).unwrap();
        assert_eq!((r.disks.len(), r.missing.len()), (2, 1), "le reste du relevé est gardé");
        assert!(r.missing[0].starts_with("RAID : "));
    }

    #[test]
    fn liens_en_boucle() {
        let systems = "/redfish/v1/Systems";
        let mut page = list(&["/redfish/v1/Systems/System.Embedded.1", systems, "/redfish/v1/Systems/System.Embedded.1/"]);
        page["Members@odata.nextLink"] = json!("/redfish/v1/Systems?$skip=1");
        let mut pages = replace(idrac9(), systems, page.clone());
        page["Members@odata.nextLink"] = json!("/redfish/v1/Systems");
        pages.push(("/redfish/v1/Systems?$skip=1", page));
        let f = idrac(pages);
        let r = read(&f).unwrap();
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
        assert_eq!((r.model.as_str(), r.disks.len()), ("PowerEdge R740", 2));
        let mut calls = f.calls();
        let all = calls.len();
        calls.sort();
        calls.dedup();
        assert_eq!(calls.len(), all, "aucune page demandée deux fois");
        // Redirection sans fin.
        let f = Fake::new(|r| {
            let to = if r.path.ends_with('/') { "/redfish/v1" } else { "/redfish/v1/" };
            Ok(Response { status: 308, headers: vec![("Location", Zeroizing::new(to.into()))], ..Default::default() })
        });
        assert!(read(&f).is_err() && f.calls().len() <= REDIRECTS + 1);
    }

    #[test]
    fn redirection_suivie_en_lecture_seulement() {
        let inner = idrac(idrac9());
        let f = Fake::new(move |r| match r.path.as_str() {
            "/redfish/v1/d/0" => {
                let to = "https://idrac.exemple/redfish/v1/d/0/";
                Ok(Response { status: 308, headers: vec![("Location", Zeroizing::new(to.into()))], ..Default::default() })
            }
            _ => inner.send(r),
        });
        assert_eq!(read(&f).unwrap().disks.len(), 2);
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
    }

    /// Un lien vers une autre machine n'est jamais suivi, et la session seule peut être supprimée.
    #[test]
    fn liens_vers_un_autre_hote() {
        for bad in [
            "https://autre.exemple/redfish/v1/d/1",
            "//autre.exemple/redfish/v1/d/1",
            "/redfish/../admin",
            "/autre",
            "/redfish/v1/\r\nX: y",
        ] {
            let f = idrac(replace(
                idrac9(),
                "/redfish/v1/Systems/System.Embedded.1/Storage/RAID.1",
                json!({ "Drives": [at("/redfish/v1/d/0"), at(bad)] }),
            ));
            let r = read(&f).unwrap();
            clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
            assert_eq!((r.disks.len(), r.missing.len()), (1, 1), "{bad}");
        }
        for location in ["/redfish/v1/Systems/System.Embedded.1", "/redfish/v1/SessionService/Sessions/", ""] {
            let f = board(idrac9(), NEW, location);
            assert!(read(&f).is_ok());
            assert!(!f.calls().iter().any(|c| c.starts_with("DELETE")), "« {location} » n'est pas une session");
        }
        // Adresse des sessions ailleurs : celle de la norme sert, sur l'hôte de la fiche.
        let mut root = idrac9()[0].1.clone();
        root["Links"]["Sessions"] = at("https://autre.exemple/redfish/v1/Sessions");
        let f = idrac(replace(idrac9(), "/redfish/v1/", root));
        assert!(read(&f).is_ok());
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
    }

    #[test]
    fn deux_cents_demandes_et_cinq_megaoctets_au_plus() {
        let many: Vec<Value> = (0..1000).map(|i| at(&format!("/redfish/v1/m/{i}"))).collect();
        let mut system = idrac9().into_iter().find(|(p, _)| *p == "/redfish/v1/Systems/System.Embedded.1").unwrap().1;
        system["Memory"] = at("/redfish/v1/m");
        let mut pages = replace(idrac9(), "/redfish/v1/Systems/System.Embedded.1", system);
        pages.push(("/redfish/v1/m", json!({ "Members": many })));
        let inner = idrac(pages);
        let f = Fake::new(move |r| if r.path.starts_with("/redfish/v1/m/") { ok(r#"{"Status":{"Health":"OK"}}"#) } else { inner.send(r) });
        let r = read(&f).unwrap();
        clean(&f, NEW, "/redfish/v1/SessionService/Sessions/7");
        assert_eq!(f.calls().len(), MAX_REQUESTS);
        assert!(r.missing.len() == 1 && r.missing[0].contains("200"), "{:?}", r.missing);
        assert!(!r.memory.is_empty() && r.disks.len() == 2, "ce qui est lu est gardé");

        let big = format!("{}{}", json!({ "Name": "gros", "Status": state("OK") }), " ".repeat(MAX_BODY));
        let r = read(&idrac(replace(idrac9(), "/redfish/v1/d/1", Value::String(big)))).unwrap();
        assert_eq!((r.disks.len(), r.missing.len()), (1, 1));
        assert!(r.missing[0].contains("trop volumineuse"));
    }

    #[test]
    fn redfish_absent_explique() {
        let cases: [fn() -> Result<Response>; 5] = [
            || fail(404, "", ""),
            || ok("<html>iLO 3</html>"),
            || ok("{}"),
            || fail(501, "", ""),
            || Ok(Response { status: 302, headers: vec![("Location", Zeroizing::new("/login.html".into()))], ..Default::default() }),
        ];
        for reply in cases {
            let f = Fake::new(move |_| reply());
            let e = read(&f).unwrap_err().to_string();
            assert!(e.contains("ne propose pas Redfish") && e.contains("iLO 3"), "{e}");
            assert_eq!(f.calls().len(), 1, "aucun identifiant envoyé");
        }
        // Une carte qui redémarre n'est pas une carte trop ancienne.
        let f = Fake::new(|_| fail(503, "", ""));
        assert!(read(&f).unwrap_err().to_string().contains("erreur 503"));
    }
}
