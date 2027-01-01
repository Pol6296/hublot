//! Hyper-V, piloté par WMI (`root\virtualization\v2`). Le lien avec l'hôte est
//! fourni par l'application ([`WmiLink`]) ; requêtes, suivi des tâches et
//! messages d'erreur sont ici. La configuration de l'hôte n'est jamais modifiée.
use std::collections::HashMap;
use std::net::IpAddr;

use uuid::Uuid;

use super::*;
use crate::rdp_options::HYPERV_PORT;

/// Espace de noms à ouvrir sur l'hôte.
pub const NAMESPACE: &str = r"root\virtualization\v2";

const MANAGEMENT: &str = "Msvm_VirtualSystemManagementService";
const SNAPSHOTS: &str = "Msvm_VirtualSystemSnapshotService";
const MB: u64 = 1 << 20;

/// `Task::node` d'un arrêt propre : l'hôte n'en fait pas une tâche, l'état de la machine dit sa fin.
const UNTIL_OFF: &str = "arrêt";

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    /// Texte, date, référence d'objet ou entier de 64 bits : WMI les rend tous ainsi.
    Text(String),
    List(Vec<Value>),
    Object(Row),
}

impl Value {
    fn text(&self) -> &str {
        match self {
            Value::Text(s) => s,
            _ => "",
        }
    }
    fn num(&self) -> Option<u64> {
        match self {
            Value::Int(i) => u64::try_from(*i).ok(),
            Value::Text(s) => s.parse().ok(),
            _ => None,
        }
    }
    fn list(&self) -> &[Value] {
        match self {
            Value::List(l) => l,
            _ => &[],
        }
    }
}

/// Objet WMI : ses propriétés, et `__PATH` quand il en a un.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row(pub HashMap<String, Value>);

impl Row {
    fn get(&self, k: &str) -> &Value {
        self.0.get(k).unwrap_or(&Value::Null)
    }
    pub(crate) fn text(&self, k: &str) -> &str {
        self.get(k).text()
    }
    pub(crate) fn num(&self, k: &str) -> Option<u64> {
        self.get(k).num()
    }
}

pub trait WmiLink: Send {
    fn query(&mut self, wql: &str) -> Result<Vec<Row>>;
    /// Appelle une méthode de l'objet `path` et rend ses valeurs de sortie, `ReturnValue` compris.
    fn call(&mut self, path: &str, method: &str, args: &[(&'static str, Value)]) -> Result<Row>;
}

/// GUID vérifié et réécrit : la seule valeur extérieure insérée dans une requête WQL.
fn guid(s: &str) -> Option<String> {
    // `parse_str` accepte aussi les formes sans tirets, entre accolades ou en URN.
    let id = Uuid::parse_str(s).ok().filter(|_| s.len() == 36)?;
    Some(id.to_string().to_uppercase())
}

/// GUID de `Microsoft:GUID\…`, ou de la clé d'un chemin `Classe.InstanceID="…"`.
fn guid_in(s: &str) -> Option<String> {
    let key = s.trim_end_matches('"').rsplit('"').next()?;
    guid(key.strip_prefix("Microsoft:").unwrap_or(key).split('\\').next()?)
}

fn vm_guid(vm: &Vm) -> Result<String> {
    guid(&vm.id).ok_or_else(gone)
}

fn gone() -> Error {
    Error::Other(tr!("Machine introuvable : actualise la liste").into())
}

fn group() -> String {
    tr!("demande le groupe « Administrateurs Hyper-V » de l'hôte").into()
}

/// Message pour un code d'erreur de Windows ou de WMI (`HRESULT`).
pub fn failure(code: u32) -> Error {
    match code {
        0x8007_0005 | 0x8007_052E => Error::Login(
            tr!("accès refusé par l'hôte. Vérifie le mot de passe, puis que ce compte est dans ses groupes « Administrateurs Hyper-V » et « Utilisateurs du modèle COM distribué ». Hôte hors domaine : écris l'utilisateur sous la forme HÔTE\\nom").into(),
        ),
        // Aucun contrôleur de domaine, relation d'approbation absente ou erreur Kerberos.
        0x8007_051F | 0x8007_06FD | 0x8007_0721 => Error::Login(
            tr!("Windows n'a pas pu vérifier ce compte auprès de l'hôte. Hôte hors domaine : écris l'utilisateur sous la forme HÔTE\\nom").into(),
        ),
        0x8004_1003 | 0x8004_1062 => Error::Forbidden(group()),
        0x8007_06BA => Error::Unreachable(
            tr!("RPC (port 135) ne répond pas. Vérifie l'adresse, puis la règle « Infrastructure de gestion Windows (WMI) » du pare-feu de l'hôte").into(),
        ),
        0x8007_06BE | 0x8007_06BF | 0x8001_0108 | 0x8004_01FD | 0x8004_1015 | 0x8004_1086 => {
            Error::Unreachable(tr!("la liaison WMI avec l'hôte est coupée").into())
        }
        0x8001_0002 | 0x8004_1069 | 0x8004_1088 => Error::Timeout,
        0x8004_100E => Error::Other(tr!("Hyper-V est absent de cet hôte, ou antérieur à Windows Server 2012 : vérifie l'adresse").into()),
        0x8004_1004 | 0x8004_100A | 0x8004_1013 | 0x8004_1014 | 0x8004_1033 | 0x8007_0422 => {
            Error::Other(tr!("Le service Hyper-V (vmms) ou WMI (winmgmt) de l'hôte est arrêté ou en panne : redémarre-le sur l'hôte").into())
        }
        0x8004_1002 | 0x8004_102E | 0x8004_1055 => {
            Error::Other(tr!("Cet hôte ne connaît pas cette action, ou l'objet n'existe plus : actualise la liste").into())
        }
        _ => Error::Other(tr!("Hyper-V : erreur {code}", code = format_args!("0x{code:08X}"))),
    }
}

/// Suite d'une méthode : terminée, tâche à suivre ou refus.
fn outcome(out: &Row) -> Started {
    let code = out.num("ReturnValue").unwrap_or(2);
    Err(Error::Other(match code {
        0 => return Ok(None),
        4096 => match guid_in(out.text("Job")) {
            Some(id) => return Ok(Some(Task { node: String::new(), id })),
            None => tr!("L'opération est lancée, mais l'hôte n'en donne pas le suivi : actualise la liste").into(),
        },
        32769 => return Err(Error::Forbidden(group())),
        3 | 32772 => tr!("L'hôte n'a pas fini l'opération à temps : actualise la liste").into(),
        5 | 32775 => tr!("L'état actuel de la machine ne permet pas cette action : actualise la liste").into(),
        32774 => tr!("La machine est occupée par une autre opération : réessaie dans un instant").into(),
        1 | 32770 => tr!("Cet hôte ne prend pas en charge cette action").into(),
        _ => tr!("Hyper-V a refusé l'opération (code {code})", code = code),
    }))
}

fn power(state: Option<u64>) -> Power {
    match state {
        Some(2) => Power::On,
        Some(3) => Power::Off,
        // Enregistrée ou en pause.
        Some(6 | 9 | 32768 | 32769) => Power::Suspended,
        _ => Power::Unknown,
    }
}

/// Ce que l'hôte est en train de faire de la machine.
fn doing(system: &Row) -> &'static str {
    match (system.get("OperationalStatus").list().get(1).and_then(Value::num), system.num("EnabledState")) {
        (Some(32768), _) => tr!("création d'un snapshot"),
        (Some(32769), _) => tr!("restauration d'un snapshot"),
        (Some(32770), _) => tr!("suppression d'un snapshot"),
        (Some(32772), _) => tr!("fusion des disques"),
        (_, Some(4)) => tr!("arrêt en cours"),
        (_, Some(10)) => tr!("démarrage en cours"),
        _ => "",
    }
}

fn os(name: &str) -> Os {
    if name.is_empty() {
        Os::Other
    } else if name.to_lowercase().contains("windows") {
        Os::Windows
    } else {
        Os::Linux
    }
}

/// Ce que le système de la machine annonce de lui-même : à ne croire qu'après contrôle.
fn guest(items: &Value) -> Details {
    let mut said = HashMap::new();
    for item in items.list() {
        let Ok(doc) = roxmltree::Document::parse(item.text()) else { continue };
        let read = |name: &str| {
            let p = doc.root_element().children().find(|n| n.attribute("NAME") == Some(name))?;
            Some(p.children().find(|n| n.has_tag_name("VALUE"))?.text()?.trim().to_string())
        };
        if let (Some(name), Some(data)) = (read("Name"), read("Data")) {
            said.insert(name, data);
        }
    }
    let get = |k: &str| said.get(k).map_or("", String::as_str);
    let mut ips: Vec<String> = Vec::new();
    for ip in get("NetworkAddressIPv4").split(';').chain(get("NetworkAddressIPv6").split(';')) {
        let useful = match ip.trim().parse() {
            Ok(IpAddr::V4(a)) => !a.is_loopback() && !a.is_link_local() && !a.is_unspecified(),
            Ok(IpAddr::V6(a)) => !a.is_loopback() && !a.is_unicast_link_local() && !a.is_unspecified(),
            Err(_) => false,
        };
        if useful && !ips.iter().any(|i| i == ip.trim()) {
            ips.push(ip.trim().into());
        }
    }
    let host = get("FullyQualifiedDomainName");
    let sane = !host.starts_with('-') && host.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    Details { ips, hostname: if sane { host.into() } else { String::new() }, os: os(get("OSName")) }
}

/// Date WMI `20261209213000.000000-000` : lisible, avec « UTC » quand c'en est.
fn date(s: &str) -> String {
    let Some(d) = s.get(..12).filter(|d| d.bytes().all(|b| b.is_ascii_digit())) else { return String::new() };
    let utc = if s.ends_with("+000") || s.ends_with("-000") { " UTC" } else { "" };
    format!("{}-{}-{} {}:{}{utc}", &d[..4], &d[4..6], &d[6..8], &d[8..10], &d[10..])
}

/// Nouveau nom d'un snapshot, au format attendu par `ModifySystemSettings` : ce qui n'y est pas ne change pas.
fn renamed(id: &str, name: &str, description: &str) -> String {
    let safe = |s: &str| {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    };
    let text = |k: &str, v: &str| format!(r#"<PROPERTY NAME="{k}" TYPE="string"><VALUE>{}</VALUE></PROPERTY>"#, safe(v));
    let notes = match description {
        "" => String::new(),
        d => {
            format!(r#"<PROPERTY.ARRAY NAME="Notes" TYPE="string"><VALUE.ARRAY><VALUE>{}</VALUE></VALUE.ARRAY></PROPERTY.ARRAY>"#, safe(d))
        }
    };
    let (id, name) = (text("InstanceID", &format!("Microsoft:{id}")), text("ElementName", name));
    format!(r#"<INSTANCE CLASSNAME="Msvm_VirtualSystemSettingData">{id}{name}{notes}</INSTANCE>"#)
}

/// Hyper-V nomme un snapshot après sa création, par une deuxième opération.
enum Naming {
    Wanted {
        name: String,
        description: String,
    },
    /// Tâche du changement de nom.
    Running(Task),
}

pub struct HyperV {
    link: Box<dyn WmiLink>,
    /// Snapshots en cours de création, par tâche.
    naming: HashMap<String, Naming>,
}

impl HyperV {
    pub fn new(link: Box<dyn WmiLink>) -> Self {
        Self { link, naming: HashMap::new() }
    }

    /// L'hôte et ses machines. Aucune ligne, pas même l'hôte : droits manquants ou service arrêté.
    fn systems(&mut self) -> Result<Vec<Row>> {
        let rows = self.link.query("SELECT * FROM Msvm_ComputerSystem")?;
        if rows.is_empty() {
            return Err(Error::Other(
                tr!("L'hôte ne montre rien de Hyper-V. Vérifie que ce compte est dans son groupe « Administrateurs Hyper-V », puis que son service Hyper-V (vmms) tourne").into(),
            ));
        }
        Ok(rows)
    }

    fn system(&mut self, id: &str) -> Result<Row> {
        self.link.query(&format!("SELECT * FROM Msvm_ComputerSystem WHERE Name='{id}'"))?.pop().ok_or_else(gone)
    }

    /// Appelle une méthode d'un service de Hyper-V, présent en un seul exemplaire.
    fn service(&mut self, class: &str, method: &str, args: &[(&'static str, Value)]) -> Result<Row> {
        let row = self.link.query(&format!("SELECT * FROM {class}"))?.pop().ok_or_else(|| failure(0x8004_1013))?;
        self.link.call(row.text("__PATH"), method, args)
    }

    fn change_state(&mut self, id: &str, state: i64) -> Started {
        let vm = self.system(id)?;
        outcome(&self.link.call(vm.text("__PATH"), "RequestStateChange", &[("RequestedState", Value::Int(state))])?)
    }

    /// Demande passée au système de la machine par les services d'intégration.
    fn ask_guest(&mut self, id: &str, method: &str) -> Result<()> {
        let deaf =
            || Error::Other(tr!("Les services d'intégration ne répondent pas dans cette machine : seul l'arrêt forcé est possible").into());
        let part = self.link.query(&format!("SELECT * FROM Msvm_ShutdownComponent WHERE SystemName='{id}'"))?.pop().ok_or_else(deaf)?;
        if !matches!(part.get("OperationalStatus").list().first().and_then(Value::num), None | Some(2 | 3)) {
            return Err(deaf());
        }
        // Sans forcer : un travail non enregistré n'est jamais perdu par un arrêt « propre ».
        let args = [("Force", Value::Bool(false)), ("Reason", Value::Text("Hublot".into()))];
        let out = self.link.call(part.text("__PATH"), method, &args)?;
        match out.num("ReturnValue") {
            Some(4096) => Ok(()),
            Some(32768 | 32777 | 32780) => Err(deaf()),
            Some(32781) => {
                Err(Error::Other(tr!("Une session verrouillée empêche l'arrêt propre : ferme-la dans la machine, ou force l'arrêt").into()))
            }
            Some(32782) => Err(Error::Other(tr!("La machine est déjà en train de s'arrêter").into())),
            _ => outcome(&out).map(|_| ()),
        }
    }

    fn job_done(&mut self, id: &str) -> Result<bool> {
        let wql =
            format!("SELECT InstanceID, JobState, ErrorCode, ErrorDescription, ErrorSummaryDescription FROM Msvm_ConcreteJob WHERE InstanceID='{id}'");
        let Some(job) = self.link.query(&wql)?.pop() else {
            return Err(Error::Other(tr!("L'hôte ne suit plus cette opération : actualise la liste pour voir son résultat").into()));
        };
        match job.num("JobState") {
            // 32768 : terminée, avec des avertissements.
            Some(7 | 32768) => Ok(true),
            Some(2..=6) => Ok(false),
            _ => {
                let why = [job.text("ErrorDescription"), job.text("ErrorSummaryDescription")].into_iter().find(|s| !s.trim().is_empty());
                Err(Error::Other(match why {
                    Some(why) => tr!("Hyper-V : {}", why.trim()),
                    None => tr!("Hyper-V : l'opération a échoué (code {code})", code = job.num("ErrorCode").unwrap_or(0)),
                }))
            }
        }
    }

    /// Snapshot créé par la tâche `job` : jamais la machine elle-même, que la tâche touche aussi.
    fn created_by(&mut self, job: &str) -> Result<Option<String>> {
        let wql = format!(
            r#"ASSOCIATORS OF {{Msvm_ConcreteJob.InstanceID="{job}"}} WHERE AssocClass=Msvm_AffectedJobElement ResultClass=Msvm_VirtualSystemSettingData"#
        );
        Ok(self.link.query(&wql)?.iter().find(|r| is_snapshot(r)).and_then(|r| guid_in(r.text("InstanceID"))))
    }

    fn rename(&mut self, snapshot: Option<String>, name: &str, description: &str) -> Started {
        let done = match snapshot {
            Some(id) => self
                .service(MANAGEMENT, "ModifySystemSettings", &[("SystemSettings", Value::Text(renamed(&id, name, description)))])
                .and_then(|out| outcome(&out)),
            None => Err(gone()),
        };
        done.map_err(|e| match e {
            Error::Timeout | Error::Unreachable(_) => e,
            e => unnamed(e),
        })
    }
}

fn unnamed(e: Error) -> Error {
    Error::Other(tr!("Le snapshot est créé, mais il garde le nom donné par Hyper-V ({e})", e = e))
}

fn is_snapshot(r: &Row) -> bool {
    r.text("VirtualSystemType").starts_with("Microsoft:Hyper-V:Snapshot:")
}

impl Hypervisor for HyperV {
    /// Le lien est déjà ouvert : reste à savoir si ce compte voit Hyper-V.
    fn login(&mut self, _code: Option<&str>) -> Result<()> {
        self.systems().map(|_| ())
    }

    fn inventory(&mut self) -> Result<Inventory> {
        let systems = self.systems()?;
        // Name, NumberOfProcessors, ProcessorLoad, MemoryUsage et GuestOperatingSystem de toutes les machines.
        let wanted = Value::List([0, 4, 101, 103, 106].map(Value::Int).to_vec());
        let out = self.service(MANAGEMENT, "GetSummaryInformation", &[("RequestedInformation", wanted)])?;
        outcome(&out)?;
        let mut summary: HashMap<String, &Row> = HashMap::new();
        for v in out.get("SummaryInformation").list() {
            if let Value::Object(r) = v {
                summary.extend(guid(r.text("Name")).map(|id| (id, r)));
            }
        }
        let memory: HashMap<String, u64> = self
            .link
            .query("SELECT InstanceID, VirtualQuantity FROM Msvm_MemorySettingData")?
            .iter()
            .filter_map(|r| Some((guid_in(r.text("InstanceID"))?, r.num("VirtualQuantity")?)))
            .collect();
        let mut guests: HashMap<String, Details> = self
            .link
            .query("SELECT InstanceID, SystemName, GuestIntrinsicExchangeItems FROM Msvm_KvpExchangeComponent")?
            .iter()
            .filter_map(|r| Some((guid(r.text("SystemName"))?, guest(r.get("GuestIntrinsicExchangeItems")))))
            .collect();
        // Le nom d'une machine est un GUID, celui de l'hôte son nom d'ordinateur.
        let (vms, hosts): (Vec<&Row>, Vec<&Row>) = systems.iter().partition(|s| guid(s.text("Name")).is_some());
        let node = hosts.first().map_or("", |h| h.text("ElementName")).to_string();
        let none = Row::default();
        let vms = vms.into_iter().filter_map(|s| {
            let id = guid(s.text("Name"))?;
            let info = summary.get(&id).copied().unwrap_or(&none);
            let power = power(s.num("EnabledState"));
            let on = power == Power::On;
            let used = info.num("MemoryUsage").filter(|_| on);
            let said = guests.remove(&id).unwrap_or(Details { ips: vec![], hostname: String::new(), os: Os::Other });
            Some(Vm {
                name: s.text("ElementName").into(),
                node: node.clone(),
                container: false,
                template: false,
                power,
                cpus: info.num("NumberOfProcessors").unwrap_or(0) as f64,
                cpu: info.num("ProcessorLoad").filter(|_| on).map(|p| p as f64 / 100.0),
                mem: used.map(|m| m * MB),
                // Mémoire dynamique : la machine peut dépasser sa valeur de démarrage.
                mem_max: memory.get(&id).copied().max(used).unwrap_or(0) * MB,
                uptime: s.num("OnTimeInMilliseconds").unwrap_or(0) / 1000,
                lock: doing(s).into(),
                ips: said.ips,
                hostname: said.hostname,
                os: if said.os == Os::Other { os(info.text("GuestOperatingSystem")) } else { said.os },
                id,
            })
        });
        let mut inv = Inventory { product: "Microsoft Hyper-V".into(), vms: vms.collect(), ..Default::default() };
        if !node.is_empty() {
            inv.nodes.push(Node { name: node, online: true, cpu: None, mem: 0, mem_max: 0 });
        }
        Ok(inv)
    }

    fn details(&mut self, _vm: &Vm) -> Option<Result<Details>> {
        None
    }

    fn power(&mut self, vm: &Vm, op: PowerOp) -> Started {
        let id = vm_guid(vm)?;
        match op {
            PowerOp::Start => self.change_state(&id, 2),
            PowerOp::Stop => self.change_state(&id, 3),
            PowerOp::Shutdown => {
                self.ask_guest(&id, "InitiateShutdown")?;
                Ok(Some(Task { node: UNTIL_OFF.into(), id }))
            }
            // Rien ne dit quand le système a fini de redémarrer.
            PowerOp::Reboot => self.ask_guest(&id, "InitiateReboot").map(|_| None),
        }
    }

    fn finished(&mut self, task: &Task) -> Result<bool> {
        if task.node == UNTIL_OFF {
            return Ok(power(self.system(&task.id)?.num("EnabledState")) == Power::Off);
        }
        let (name, description) = match self.naming.get(&task.id) {
            None => return self.job_done(&task.id),
            Some(Naming::Running(t)) => {
                let id = t.id.clone();
                let done = self.job_done(&id).map_err(|e| match e {
                    Error::Timeout | Error::Unreachable(_) => e,
                    e => unnamed(e),
                });
                if done == Ok(true) {
                    self.naming.remove(&task.id);
                }
                return done;
            }
            Some(Naming::Wanted { name, description }) => (name.clone(), description.clone()),
        };
        if !self.job_done(&task.id)? {
            return Ok(false);
        }
        let made = self.created_by(&task.id)?;
        match self.rename(made, &name, &description)? {
            Some(t) => {
                self.naming.insert(task.id.clone(), Naming::Running(t));
                Ok(false)
            }
            None => {
                self.naming.remove(&task.id);
                Ok(true)
            }
        }
    }

    fn snapshots(&mut self, vm: &Vm) -> Result<Vec<Snapshot>> {
        let id = vm_guid(vm)?;
        let rows = self.link.query(&format!("SELECT * FROM Msvm_VirtualSystemSettingData WHERE VirtualSystemIdentifier='{id}'"))?;
        // Les réglages actuels de la machine ont pour parent le dernier snapshot créé ou restauré.
        let live = rows.iter().find(|r| r.text("VirtualSystemType") == "Microsoft:Hyper-V:System:Realized");
        let current = live.and_then(|r| guid_in(r.text("Parent")));
        let mut all: Vec<(String, Option<String>, &Row)> = rows
            .iter()
            .filter(|r| is_snapshot(r))
            .filter_map(|r| Some((guid_in(r.text("InstanceID"))?, guid_in(r.text("Parent")), r)))
            .collect();
        all.sort_by(|a, b| a.2.text("CreationTime").cmp(b.2.text("CreationTime")));
        let mut out = Vec::new();
        // Pile parcourue par la fin : les plus anciens d'abord, chaque enfant sous son parent.
        let orphan = |p: &Option<String>| !all.iter().any(|(id, _, _)| Some(id) == p.as_ref());
        let mut todo: Vec<(usize, usize)> = (0..all.len()).rev().filter(|i| orphan(&all[*i].1)).map(|i| (i, 0)).collect();
        while let Some((i, depth)) = todo.pop() {
            let (id, _, r) = &all[i];
            let notes: Vec<&str> = r.get("Notes").list().iter().map(Value::text).collect();
            out.push(Snapshot {
                id: r.text("__PATH").into(),
                name: r.text("ElementName").into(),
                description: notes.join("\n"),
                created: date(r.text("CreationTime")),
                depth,
                current: current.as_ref() == Some(id),
            });
            todo.extend((0..all.len()).rev().filter(|j| all[*j].1.as_ref() == Some(id)).map(|j| (j, depth + 1)));
        }
        Ok(out)
    }

    /// `memory` est sans effet : c'est la machine qui porte son type de snapshot, standard ou de production.
    fn snapshot_create(&mut self, vm: &Vm, name: &str, description: &str, _memory: bool) -> Started {
        let system = self.system(&vm_guid(vm)?)?;
        let args = [
            ("AffectedSystem", Value::Text(system.text("__PATH").into())),
            ("SnapshotSettings", Value::Text(String::new())),
            // Snapshot complet.
            ("SnapshotType", Value::Int(2)),
        ];
        let out = self.service(SNAPSHOTS, "CreateSnapshot", &args)?;
        match outcome(&out)? {
            Some(t) => {
                self.naming.insert(t.id.clone(), Naming::Wanted { name: name.into(), description: description.into() });
                Ok(Some(t))
            }
            None => self.rename(guid_in(out.text("ResultingSnapshot")), name, description),
        }
    }

    fn snapshot_restore(&mut self, _vm: &Vm, snap: &Snapshot) -> Started {
        let out = self.service(SNAPSHOTS, "ApplySnapshot", &[("Snapshot", Value::Text(snap.id.clone()))])?;
        match out.num("ReturnValue") {
            Some(5 | 32775) => Err(Error::Other(tr!("Hyper-V ne restaure pas une machine dans cet état : éteins-la d'abord").into())),
            _ => outcome(&out),
        }
    }

    fn snapshot_delete(&mut self, _vm: &Vm, snap: &Snapshot) -> Started {
        outcome(&self.service(SNAPSHOTS, "DestroySnapshot", &[("AffectedSnapshot", Value::Text(snap.id.clone()))])?)
    }

    /// Hyper-V n'a pas de console web : voir [`console_entry`].
    fn console(&mut self, _vm: &Vm) -> Result<Page> {
        Err(Error::Other(tr!("La console de Hyper-V s'ouvre en RDP").into()))
    }

    fn web(&mut self) -> Page {
        Page { path: String::new(), cookie: None }
    }

    fn logout(&mut self) {}
}

/// Écran de la machine, servi en RDP par l'hôte lui-même, avec le compte de sa fiche.
pub fn console_entry(hyper: &Entry, vm: &Vm, folder: &str) -> Entry {
    let mut e = entry_for(vm, Protocol::Rdp, folder);
    (e.host, e.port) = (hyper.host.trim().into(), HYPERV_PORT);
    (e.rdp.rdp_type, e.rdp.vm_id) = (RdpType::HyperV, vm.id.clone());
    (e.username, e.domain) = (hyper.username.clone(), hyper.domain.clone());
    (e.credentials, e.credential, e.bitwarden_item) = (hyper.credentials, hyper.credential, hyper.bitwarden_item.clone());
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hyper::tests::{vm, wait};
    use std::sync::{Arc, Mutex};

    const AD: &str = "11111111-AAAA-4000-8000-000000000001";
    const WEB: &str = "22222222-BBBB-4000-8000-000000000002";
    const JOB: &str = "33333333-CCCC-4000-8000-000000000003";
    const SNAP: &str = "44444444-DDDD-4000-8000-000000000004";
    const OLD: &str = "55555555-EEEE-4000-8000-000000000005";

    /// Hôte simulé : requêtes et appels gardés, réponses prévues.
    #[derive(Clone)]
    struct Fake {
        seen: Arc<Mutex<Vec<String>>>,
        #[allow(clippy::type_complexity)]
        reply: Arc<Mutex<dyn FnMut(&str) -> Result<Vec<Row>> + Send>>,
    }

    impl Fake {
        /// `reply` reçoit la requête WQL, ou « Méthode(arguments) ».
        fn new(reply: impl FnMut(&str) -> Result<Vec<Row>> + Send + 'static) -> Self {
            Self { seen: Default::default(), reply: Arc::new(Mutex::new(reply)) }
        }
        fn answer(&self, what: String) -> Result<Vec<Row>> {
            let r = (self.reply.lock().unwrap())(&what);
            self.seen.lock().unwrap().push(what);
            r
        }
        fn seen(&self) -> Vec<String> {
            self.seen.lock().unwrap().clone()
        }
        /// Méthodes appelées, sans les lectures.
        fn calls(&self) -> Vec<String> {
            self.seen().into_iter().filter(|s| !s.starts_with("SELECT") && !s.starts_with("ASSOCIATORS")).collect()
        }
        fn hyperv(&self) -> HyperV {
            HyperV::new(Box::new(self.clone()))
        }
    }

    impl WmiLink for Fake {
        fn query(&mut self, wql: &str) -> Result<Vec<Row>> {
            self.answer(wql.into())
        }
        fn call(&mut self, path: &str, method: &str, args: &[(&'static str, Value)]) -> Result<Row> {
            let args: Vec<String> = args.iter().map(|(k, v)| format!("{k}={v:?}")).collect();
            Ok(self.answer(format!("{method}({}) sur {path}", args.join(", ")))?.pop().unwrap_or_default())
        }
    }

    fn row(props: &[(&str, Value)]) -> Row {
        Row(props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())
    }
    fn t(s: &str) -> Value {
        Value::Text(s.into())
    }
    fn nums(l: &[i64]) -> Value {
        Value::List(l.iter().copied().map(Value::Int).collect())
    }

    fn system(name: &str, label: &str, state: i64) -> Row {
        row(&[
            ("Name", t(name)),
            ("ElementName", t(label)),
            ("EnabledState", Value::Int(state)),
            ("OnTimeInMilliseconds", t("7200000")),
            ("OperationalStatus", nums(&[2])),
            ("__PATH", t(&format!("VM:{name}"))),
        ])
    }

    fn kvp(name: &str, data: &str) -> Value {
        t(&format!(
            r#"<INSTANCE CLASSNAME="Msvm_KvpExchangeDataItem"><PROPERTY NAME="Caption" TYPE="string"></PROPERTY><PROPERTY NAME="Data" TYPE="string"><VALUE>{data}</VALUE></PROPERTY><PROPERTY NAME="Name" TYPE="string"><VALUE>{name}</VALUE></PROPERTY></INSTANCE>"#
        ))
    }

    fn done(code: i64) -> Result<Vec<Row>> {
        Ok(vec![row(&[("ReturnValue", Value::Int(code))])])
    }

    fn started() -> Result<Vec<Row>> {
        let job = format!(r#"\\HV01\root\virtualization\v2:Msvm_ConcreteJob.InstanceID="{JOB}""#);
        Ok(vec![row(&[("ReturnValue", Value::Int(4096)), ("Job", t(&job))])])
    }

    fn job(state: i64, why: &str) -> Result<Vec<Row>> {
        Ok(vec![row(&[("JobState", Value::Int(state)), ("ErrorCode", Value::Int(32768)), ("ErrorDescription", t(why))])])
    }

    /// Hôte à deux machines ; `more` répond d'abord, `None` laisse la réponse habituelle.
    fn host(mut more: impl FnMut(&str) -> Option<Result<Vec<Row>>> + Send + 'static) -> Fake {
        Fake::new(move |what| {
            if let Some(r) = more(what) {
                return r;
            }
            let class = |c: &str| what.contains(&format!("FROM {c}"));
            if class("Msvm_ComputerSystem") {
                let mut all = vec![system("HV01", "HV01", 2), system(AD, "SRV-AD01", 2), system(WEB, "web' OR Name<>'", 3)];
                if let Some((_, id)) = what.split_once("WHERE Name='") {
                    all.retain(|r| r.text("Name") == id.trim_end_matches('\''));
                }
                Ok(all)
            } else if class("Msvm_VirtualSystemManagementService") || class("Msvm_VirtualSystemSnapshotService") {
                Ok(vec![row(&[("__PATH", t("SERVICE"))])])
            } else if what.starts_with("GetSummaryInformation") {
                done(0)
            } else if class("Msvm_ShutdownComponent") {
                Ok(vec![row(&[("__PATH", t("ARRET")), ("OperationalStatus", nums(&[2]))])])
            } else {
                Ok(vec![])
            }
        })
    }

    fn ad() -> Vm {
        Vm { id: AD.into(), ..vm("SRV-AD01", &[]) }
    }

    #[test]
    fn inventaire() {
        let link = host(|what| {
            let info = |id: &str, cpu: i64, mem: i64| {
                Value::Object(row(&[
                    ("Name", t(id)),
                    ("NumberOfProcessors", Value::Int(4)),
                    ("ProcessorLoad", Value::Int(cpu)),
                    ("MemoryUsage", Value::Int(mem)),
                    ("GuestOperatingSystem", Value::Null),
                ]))
            };
            if what.starts_with("GetSummaryInformation(RequestedInformation=") {
                let all = Value::List(vec![info(AD, 12, 6144), info(WEB, 0, 0)]);
                Some(Ok(vec![row(&[("ReturnValue", Value::Int(0)), ("SummaryInformation", all)])]))
            } else if what.contains("Msvm_MemorySettingData") {
                let m = |id: &str, mb: &str| row(&[("InstanceID", t(&format!(r"Microsoft:{id}\4764334d"))), ("VirtualQuantity", t(mb))]);
                Some(Ok(vec![m("Definition", "1"), m(AD, "4096"), m(&WEB.to_lowercase(), "2048")]))
            } else if what.contains("Msvm_KvpExchangeComponent") {
                let items = Value::List(vec![
                    t("<pas du xml"),
                    kvp("NetworkAddressIPv4", "127.0.0.1;169.254.3.4;10.20.0.11;' OR 1=1"),
                    kvp("NetworkAddressIPv6", "fe80::1;2001:db8::11;::1"),
                    kvp("FullyQualifiedDomainName", "srv-ad01.exemple.lan"),
                    kvp("OSName", "Windows Server 2022 Standard"),
                ]);
                Some(Ok(vec![row(&[("SystemName", t(AD)), ("GuestIntrinsicExchangeItems", items)])]))
            } else {
                None
            }
        });
        let inv = link.hyperv().inventory().unwrap();
        assert_eq!(inv.vms.len(), 2, "l'hôte n'est pas une machine");
        let v = &inv.vms[0];
        assert_eq!((v.id.as_str(), v.name.as_str(), v.node.as_str(), v.power), (AD, "SRV-AD01", "HV01", Power::On));
        assert_eq!((v.cpus, v.cpu, v.mem, v.mem_max, v.uptime), (4.0, Some(0.12), Some(6144 * MB), 6144 * MB, 7200));
        assert_eq!(
            (v.ips.clone(), v.hostname.as_str(), v.os),
            (vec!["10.20.0.11".into(), "2001:db8::11".into()], "srv-ad01.exemple.lan", Os::Windows)
        );
        let off = &inv.vms[1];
        assert_eq!((off.power, off.cpu, off.mem, off.mem_max), (Power::Off, None, None, 2048 * MB));
        assert_eq!(inv.nodes[0].name, "HV01");
        assert!(link.calls().iter().all(|c| c.starts_with("GetSummaryInformation")), "lire ne change rien");
    }

    #[test]
    fn etats() {
        for (state, want) in [
            (2, Power::On),
            (3, Power::Off),
            (6, Power::Suspended),
            (32768, Power::Suspended),
            (32769, Power::Suspended),
            (4, Power::Unknown),
            (99, Power::Unknown),
        ] {
            assert_eq!(power(Some(state)), want, "{state}");
        }
        let mut s = system(AD, "a", 2);
        assert_eq!(doing(&s), "");
        s.0.insert("OperationalStatus".into(), nums(&[2, 32772]));
        assert_eq!(doing(&s), "fusion des disques");
    }

    /// Démarrage et arrêt forcé : suivis jusqu'à la fin de leur tâche.
    #[test]
    fn alimentation_suivie() {
        for (op, state) in [(PowerOp::Start, 2), (PowerOp::Stop, 3)] {
            let mut polls = 0;
            let link = host(move |what| match what {
                w if w.starts_with("RequestStateChange") => Some(started()),
                w if w.contains("Msvm_ConcreteJob") => {
                    polls += 1;
                    Some(job([2, 3, 4, 7][polls - 1], ""))
                }
                _ => None,
            });
            let mut h = link.hyperv();
            let r = h.power(&ad(), op);
            wait(&mut h, r).unwrap();
            assert_eq!(link.calls(), [format!("RequestStateChange(RequestedState=Int({state})) sur VM:{AD}")]);
            assert_eq!(link.seen().iter().filter(|s| s.contains("ConcreteJob")).count(), 4);
            assert!(link.seen().last().unwrap().ends_with(&format!("WHERE InstanceID='{JOB}'")));
        }
    }

    /// L'arrêt propre n'est fini que machine éteinte, et ne force jamais.
    #[test]
    fn arret_propre_et_redemarrage() {
        let mut asked = false;
        let mut polls = 0;
        let link = host(move |what| {
            asked |= what.starts_with("InitiateShutdown");
            if what.starts_with("Initiate") {
                return Some(done(0));
            }
            if asked && what.contains("Msvm_ComputerSystem") {
                polls += 1;
                return Some(Ok(vec![system(AD, "SRV-AD01", [2, 4, 3][polls - 1])]));
            }
            None
        });
        let mut h = link.hyperv();
        let r = h.power(&ad(), PowerOp::Shutdown);
        wait(&mut h, r).unwrap();
        assert_eq!(link.calls(), [r#"InitiateShutdown(Force=Bool(false), Reason=Text("Hublot")) sur ARRET"#]);
        assert_eq!(link.seen().iter().filter(|s| s.contains("ComputerSystem")).count(), 3);
        assert_eq!(h.power(&ad(), PowerOp::Reboot), Ok(None));
        assert!(link.calls()[1].starts_with("InitiateReboot(Force=Bool(false)"));
    }

    #[test]
    fn machine_sans_services_d_integration() {
        let link = host(|what| {
            what.contains("Msvm_ShutdownComponent").then(|| Ok(vec![row(&[("__PATH", t("ARRET")), ("OperationalStatus", nums(&[12]))])]))
        });
        let e = link.hyperv().power(&ad(), PowerOp::Shutdown).unwrap_err().to_string();
        assert!(e.contains("seul l'arrêt forcé"), "{e}");
        assert!(link.calls().is_empty(), "rien n'est demandé à une machine sourde");
        let locked = host(|what| what.starts_with("InitiateShutdown").then(|| done(32781)));
        assert!(locked.hyperv().power(&ad(), PowerOp::Shutdown).unwrap_err().to_string().contains("verrouillée"));
    }

    #[test]
    fn tache_en_echec() {
        let failing = |state, why: &'static str| {
            host(move |what| match what {
                w if w.starts_with("RequestStateChange") => Some(started()),
                w if w.contains("Msvm_ConcreteJob") => Some(job(state, why)),
                _ => None,
            })
        };
        let run = |link: Fake| {
            let mut h = link.hyperv();
            let r = h.power(&ad(), PowerOp::Start);
            wait(&mut h, r).unwrap_err().to_string()
        };
        assert_eq!(run(failing(10, "Mémoire insuffisante")), "Hyper-V : Mémoire insuffisante");
        for state in [8, 9, 10, 11, 99] {
            assert_eq!(run(failing(state, "")), "Hyper-V : l'opération a échoué (code 32768)", "{state}");
        }
        // Tâche oubliée par l'hôte : ni réussie, ni ratée.
        let lost = host(|what| what.starts_with("RequestStateChange").then(started));
        assert!(run(lost).contains("ne suit plus"));
        // Refus immédiats, et tâche annoncée sans référence.
        for (code, want) in [(32775, "L'état actuel"), (32774, "occupée"), (32768, "code 32768"), (4096, "pas le suivi")] {
            let e = run(host(move |what| what.starts_with("RequestStateChange").then(|| done(code))));
            assert!(e.contains(want), "{code} : {e}");
        }
    }

    #[test]
    fn acces_refuse() {
        let link = host(|what| what.starts_with("RequestStateChange").then(|| done(32769)));
        let e = link.hyperv().power(&ad(), PowerOp::Stop).unwrap_err();
        assert!(matches!(&e, Error::Forbidden(m) if m.contains("Administrateurs Hyper-V")));
        // Un compte sans droits ne voit rien, pas même l'hôte : pas une liste vide.
        let mut blind = Fake::new(|_| Ok(vec![])).hyperv();
        assert!(blind.login(None).unwrap_err().to_string().contains("Administrateurs Hyper-V"));
        assert!(blind.inventory().is_err());
        // Mot de passe refusé : l'onglet redemande les identifiants au lieu d'insister.
        assert!(matches!(failure(0x8007_0005), Error::Login(m) if m.contains("mot de passe") && m.contains("hors domaine")));
        assert!(matches!(failure(0x8004_1003), Error::Forbidden(_)));
    }

    #[test]
    fn hote_muet() {
        let mut h = Fake::new(|_| Err(failure(0x8004_1069))).hyperv();
        assert_eq!(h.login(None), Err(Error::Timeout));
        assert_eq!(h.inventory(), Err(Error::Timeout));
        assert_eq!(h.power(&ad(), PowerOp::Start), Err(Error::Timeout));
        assert_eq!(h.finished(&Task { node: String::new(), id: JOB.into() }), Err(Error::Timeout), "le suivi reprendra");
    }

    #[test]
    fn messages_d_erreur() {
        for (code, want) in [
            (0x8007_06BA, "pare-feu"),
            (0x8001_0108, "coupée"),
            (0x8004_100E, "Hyper-V est absent"),
            (0x8004_1013, "vmms"),
            (0x8007_0422, "winmgmt"),
            (0x8007_0721, "hors domaine"),
            (0x8004_1055, "ne connaît pas"),
            (0x8000_FFFF, "0x8000FFFF"),
        ] {
            let m = failure(code).to_string();
            assert!(m.contains(want), "{code:08X} : {m}");
        }
        assert!(matches!(failure(0x8007_06BA), Error::Unreachable(_)), "le suivi d'une tâche survit à une coupure");
    }

    /// Ni un nom de machine ni un faux identifiant n'entre dans une requête.
    #[test]
    fn noms_pieges() {
        let link = host(|_| None);
        let mut h = link.hyperv();
        for id in ["' OR Name<>'", "", "qemu/100", &format!("{AD}'"), &format!("{{{AD}}}"), &AD.replace('-', "")] {
            let bad = Vm { id: id.into(), ..vm("x", &[]) };
            assert!(PowerOp::ALL.into_iter().all(|op| h.power(&bad, op).is_err()), "{id}");
            assert!(h.snapshots(&bad).is_err() && h.snapshot_create(&bad, "a", "", false).is_err(), "{id}");
        }
        assert!(link.seen().is_empty(), "refusé avant tout échange");
        let trap = h.inventory();
        assert_eq!(trap.unwrap().vms[1].name, "web' OR Name<>'", "affiché tel quel");
        let _ = h.power(&Vm { id: WEB.into(), ..vm("web' OR Name<>'", &[]) }, PowerOp::Start);
        assert!(link.seen().iter().all(|q| !q.contains("OR Name")));
    }

    fn setting(id: &str, kind: &str, name: &str, parent: &str, at: &str) -> Row {
        let parent = if parent.is_empty() {
            Value::Null
        } else {
            t(&format!(r#"\\HV01\root\virtualization\v2:Msvm_VirtualSystemSettingData.InstanceID="Microsoft:{parent}""#))
        };
        row(&[
            ("InstanceID", t(&format!("Microsoft:{id}"))),
            ("VirtualSystemType", t(&format!("Microsoft:Hyper-V:{kind}"))),
            ("ElementName", t(name)),
            ("Parent", parent),
            ("CreationTime", t(at)),
            ("Notes", Value::List(vec![t("note")])),
            ("__PATH", t(&format!("REGLAGE:{id}"))),
        ])
    }

    #[test]
    fn snapshots_en_arbre() {
        let link = host(|what| {
            what.contains("Msvm_VirtualSystemSettingData").then(|| {
                Ok(vec![
                    setting(AD, "System:Realized", "SRV-AD01", SNAP, "20260101000000.000000-000"),
                    setting(SNAP, "Snapshot:Realized", "avant maj", OLD, "20261209213000.000000-000"),
                    setting(WEB, "Snapshot:Recovery", "autre branche", "", "20261224080000.000000+060"),
                    setting(OLD, "Snapshot:Realized", "installation", "", "20261102180400.000000-000"),
                ])
            })
        });
        let all = link.hyperv().snapshots(&ad()).unwrap();
        let brief: Vec<_> = all.iter().map(|s| (s.name.as_str(), s.created.as_str(), s.depth, s.current)).collect();
        assert_eq!(
            brief,
            [
                ("installation", "2026-11-02 18:04 UTC", 0, false),
                ("avant maj", "2026-12-09 21:30 UTC", 1, true),
                ("autre branche", "2026-12-24 08:00", 0, false)
            ]
        );
        assert_eq!((all[1].id.as_str(), all[1].description.as_str()), (&*format!("REGLAGE:{SNAP}"), "note"));
        assert!(link.seen()[0].ends_with(&format!("WHERE VirtualSystemIdentifier='{AD}'")));
    }

    /// Création, puis changement de nom : l'opération n'est finie qu'après les deux.
    #[test]
    fn snapshot_cree_puis_nomme() {
        let mut cut = true;
        let link = host(move |what| match what {
            w if w.starts_with("CreateSnapshot") || w.starts_with("ModifySystemSettings") => Some(started()),
            w if w.starts_with("ASSOCIATORS") => {
                // Coupure passagère : le nom demandé n'est pas oublié.
                if std::mem::take(&mut cut) {
                    return Some(Err(Error::Timeout));
                }
                Some(Ok(vec![setting(AD, "System:Realized", "SRV-AD01", "", ""), setting(SNAP, "Snapshot:Realized", "auto", "", "")]))
            }
            w if w.contains("Msvm_ConcreteJob") => Some(job(7, "")),
            _ => None,
        });
        let mut h = link.hyperv();
        let task = h.snapshot_create(&ad(), "R&D <avant>", "note \"1\"", true).unwrap().unwrap();
        assert_eq!(h.finished(&task), Err(Error::Timeout));
        assert_eq!(h.finished(&task), Ok(false), "le nom reste à changer");
        assert_eq!(h.finished(&task), Ok(true));
        let calls = link.calls();
        assert_eq!(calls.len(), 2);
        assert!(
            calls[0].contains(&format!("AffectedSystem=Text(\"VM:{AD}\")")) && calls[0].contains("SnapshotType=Int(2)"),
            "{}",
            calls[0]
        );
        assert!(calls[1].contains(&format!("Microsoft:{SNAP}")) && !calls[1].contains(AD), "la machine garde son nom : {}", calls[1]);
        let xml = renamed(SNAP, "R&D <avant>\u{7}", "note \"1\"");
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let values: Vec<_> = doc.descendants().filter(|n| n.has_tag_name("VALUE")).filter_map(|n| n.text()).collect();
        assert_eq!(values, [&*format!("Microsoft:{SNAP}"), "R&D <avant>", "note \"1\""]);
    }

    #[test]
    fn snapshot_cree_mais_pas_nomme() {
        let link = host(|what| match what {
            w if w.starts_with("CreateSnapshot") => Some(started()),
            w if w.contains("Msvm_ConcreteJob") && w.starts_with("SELECT") => Some(job(7, "")),
            _ => None,
        });
        let mut h = link.hyperv();
        let r = h.snapshot_create(&ad(), "avant maj", "", false);
        let e = wait(&mut h, r).unwrap_err().to_string();
        assert!(e.starts_with("Le snapshot est créé"), "{e}");
        assert_eq!(link.calls().len(), 1, "rien d'autre n'est renommé à sa place");
    }

    #[test]
    fn snapshot_restaure_et_supprime() {
        let snap = Snapshot {
            id: "REGLAGE".into(),
            name: "a".into(),
            description: String::new(),
            created: String::new(),
            depth: 0,
            current: false,
        };
        let link = host(|what| match what {
            w if w.starts_with("ApplySnapshot") || w.starts_with("DestroySnapshot") => Some(started()),
            w if w.contains("Msvm_ConcreteJob") => Some(job(7, "")),
            _ => None,
        });
        let mut h = link.hyperv();
        for r in [h.snapshot_restore(&ad(), &snap), h.snapshot_delete(&ad(), &snap)] {
            wait(&mut h, r).unwrap();
        }
        assert_eq!(
            link.calls(),
            [r#"ApplySnapshot(Snapshot=Text("REGLAGE")) sur SERVICE"#, r#"DestroySnapshot(AffectedSnapshot=Text("REGLAGE")) sur SERVICE"#]
        );
        let on = host(|what| what.starts_with("ApplySnapshot").then(|| done(32775)));
        assert!(on.hyperv().snapshot_restore(&ad(), &snap).unwrap_err().to_string().contains("éteins-la"));
    }

    #[test]
    fn fiche_de_console_sans_doublon() {
        let hyper = Entry {
            host: " hv01.exemple.lan ".into(),
            username: "admin".into(),
            domain: "HV01".into(),
            folder: "Clients/A".into(),
            web_kind: WebKind::HyperV,
            ..Entry::new("HV01", Protocol::Web)
        };
        let e = console_entry(&hyper, &ad(), "Clients/A");
        assert_eq!(
            (e.host.as_str(), e.port, e.rdp.vm_id.as_str(), e.full_username().as_str()),
            ("hv01.exemple.lan", 2179, AD, "HV01\\admin")
        );
        let rdp = crate::launch::rdp_file(&e);
        assert!(rdp.contains("full address:s:hv01.exemple.lan:2179") && rdp.contains(&format!("pcb:s:{AD}")), "{rdp}");
        // Même renommée, elle reste la fiche de cette machine, et d'elle seule.
        let mut db = Database::default();
        let id = e.id;
        db.upsert(Entry { name: "Console AD".into(), ..e });
        assert_eq!(matches(&db, &hyper, &ad()).near, [id]);
        let other = Vm { id: WEB.into(), hostname: "hv01".into(), ..vm("Console AD", &[]) };
        assert_eq!(matches(&db, &hyper, &other), Matches::default());
    }
}
