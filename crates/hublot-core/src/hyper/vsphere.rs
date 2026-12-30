//! Client vSphere par son API web `/sdk` (SOAP `urn:vim25`) : la même pour
//! vCenter et pour un ESXi seul, et la seule à couvrir liste, charge,
//! snapshots et console sur toutes les versions encore utilisées.
use std::collections::HashMap;

use roxmltree::{Document, Node as Xml};
use zeroize::Zeroizing;

use super::*;

const VM_PROPS: [&str; 17] = [
    "name",
    "config.template",
    "config.guestId",
    "summary.config.numCpu",
    "summary.config.memorySizeMB",
    "runtime.powerState",
    "runtime.host",
    "summary.runtime.maxCpuUsage",
    "summary.quickStats.overallCpuUsage",
    "summary.quickStats.guestMemoryUsage",
    "summary.quickStats.uptimeSeconds",
    "guest.ipAddress",
    "guest.hostName",
    "guest.guestId",
    "guest.net",
    "guest.toolsRunningStatus",
    "disabledMethod",
];
const HOST_PROPS: [&str; 7] = [
    "name",
    "runtime.connectionState",
    "summary.hardware.cpuMhz",
    "summary.hardware.numCpuCores",
    "summary.hardware.memorySize",
    "summary.quickStats.overallCpuUsage",
    "summary.quickStats.overallMemoryUsage",
];
const STORE_PROPS: [&str; 3] = ["name", "summary.capacity", "summary.freeSpace"];

/// Points d'entrée annoncés par le serveur.
#[derive(Default, Clone)]
struct Service {
    root: String,
    collector: String,
    views: String,
    sessions: String,
    setting: String,
    product: String,
    guid: String,
    vcenter: bool,
}

pub struct Vsphere {
    user: String,
    password: Zeroizing<String>,
    http: Box<dyn Transport>,
    session: Zeroizing<String>,
    service: Service,
}

/// Objet renvoyé par le serveur : référence et propriétés brutes.
struct Object {
    kind: String,
    id: String,
    props: HashMap<String, Value>,
}

#[derive(Default)]
struct Value {
    text: String,
    /// Adresses de `guest.net`.
    ips: Vec<String>,
}

impl Object {
    fn text(&self, k: &str) -> &str {
        self.props.get(k).map_or("", |v| v.text.as_str())
    }
    fn num(&self, k: &str) -> Option<u64> {
        self.text(k).parse().ok()
    }
}

fn xml(s: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(s.len() + 16));
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn this(kind: &str, id: &str) -> String {
    format!(r#"<_this type="{kind}">{}</_this>"#, xml(id).as_str())
}

fn child<'a>(n: Xml<'a, 'a>, name: &str) -> Option<Xml<'a, 'a>> {
    n.children().find(|c| c.tag_name().name() == name)
}

fn text(n: Xml, path: &str) -> String {
    let mut at = Some(n);
    for p in path.split('/') {
        at = at.and_then(|n| n.children().find(|c| c.tag_name().name() == p));
    }
    at.and_then(|n| n.text()).unwrap_or_default().trim().to_string()
}

fn unexpected() -> Error {
    Error::Other(tr!("Réponse inattendue : est-ce bien un serveur vCenter ou ESXi ?").into())
}

impl Vsphere {
    pub fn new(user: &str, password: Zeroizing<String>, http: Box<dyn Transport>) -> Self {
        Self { user: user.trim().into(), password, http, session: Default::default(), service: Default::default() }
    }

    /// Appelle `method` et passe le contenu de sa réponse à `read`.
    fn call<T>(&mut self, method: &str, args: &str, read: impl FnOnce(Xml) -> Result<T>) -> Result<T> {
        let mut body = Zeroizing::new(String::with_capacity(args.len() + 512));
        body.push_str(
            r#"<?xml version="1.0" encoding="UTF-8"?><soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><soapenv:Body>"#,
        );
        body.push_str(&format!(r#"<{method} xmlns="urn:vim25">"#));
        body.push_str(args);
        body.push_str(&format!("</{method}></soapenv:Body></soapenv:Envelope>"));
        let mut headers = vec![
            ("Content-Type", Zeroizing::new("text/xml; charset=utf-8".to_string())),
            ("SOAPAction", Zeroizing::new("urn:vim25/6.5".to_string())),
        ];
        if !self.session.is_empty() {
            headers.push(("Cookie", self.session.clone()));
        }
        let r = self.http.send(&Request { method: "POST", path: "/sdk".into(), headers, body })?;
        for c in &r.cookies {
            if c.starts_with("vmware_soap_session=") {
                self.session = Zeroizing::new(c.split(';').next().unwrap_or_default().to_string());
            }
        }
        // Une erreur vSphere arrive en XML, même avec un code 500 ; une page HTML, non.
        let doc = Document::parse(&r.body).map_err(|_| match r.status {
            503 => Error::Other(tr!("Le serveur répond « service indisponible » (503) : ses services démarrent peut-être encore").into()),
            s @ 500.. => Error::Other(tr!("Le serveur a répondu par une erreur {s}", s = s)),
            _ => unexpected(),
        })?;
        let body = doc.descendants().find(|n| n.tag_name().name() == "Body").ok_or_else(unexpected)?;
        if let Some(f) = child(body, "Fault") {
            return Err(fault(f));
        }
        let answer = body.children().find(|n| n.is_element()).ok_or_else(unexpected)?;
        read(answer)
    }

    fn retrieve(&mut self, specs: &str, objects: &str) -> Result<Vec<Object>> {
        let pc = self.service.collector.clone();
        let args = format!("{}<specSet>{specs}{objects}</specSet><options/>", this("PropertyCollector", &pc));
        let (mut all, mut token) = self.call("RetrievePropertiesEx", &args, page)?;
        while !token.is_empty() {
            let args = format!("{}<token>{}</token>", this("PropertyCollector", &pc), xml(&token).as_str());
            let (more, next) = self.call("ContinueRetrievePropertiesEx", &args, page)?;
            all.extend(more);
            token = next;
        }
        Ok(all)
    }

    /// Propriétés d'un seul objet.
    fn object(&mut self, kind: &str, id: &str, props: &[&str]) -> Result<Object> {
        let objects = format!(r#"<objectSet><obj type="{kind}">{}</obj></objectSet>"#, xml(id).as_str());
        self.retrieve(&spec(kind, props), &objects)?
            .pop()
            .ok_or_else(|| Error::Other(tr!("Machine introuvable : actualise la liste").into()))
    }

    /// Appel qui renvoie une tâche à suivre.
    fn task(&mut self, method: &str, args: &str) -> Started {
        let id = self.call(method, args, |a| Ok(text(a, "returnval")))?;
        Ok((!id.is_empty()).then(|| Task { node: String::new(), id }))
    }
}

fn spec(kind: &str, props: &[&str]) -> String {
    let paths: String = props.iter().map(|p| format!("<pathSet>{p}</pathSet>")).collect();
    format!("<propSet><type>{kind}</type><all>false</all>{paths}</propSet>")
}

/// Une page de résultats et le jeton de la suivante.
fn page(a: Xml) -> Result<(Vec<Object>, String)> {
    let Some(ret) = child(a, "returnval") else { return Ok((Vec::new(), String::new())) };
    let mut out = Vec::new();
    for o in ret.children().filter(|n| n.tag_name().name() == "objects") {
        let Some(obj) = child(o, "obj") else { continue };
        let mut props = HashMap::new();
        for p in o.children().filter(|n| n.tag_name().name() == "propSet") {
            let Some(val) = child(p, "val") else { continue };
            let mut v = Value { text: val.text().unwrap_or_default().trim().to_string(), ..Default::default() };
            let name = text(p, "name");
            match name.as_str() {
                "info.error" => v.text = text(val, "localizedMessage"),
                "guest.net" => {
                    v.ips = val
                        .descendants()
                        .filter(|n| n.tag_name().name() == "ipAddress")
                        .filter_map(|n| n.text())
                        .map(String::from)
                        .collect()
                }
                "disabledMethod" => {
                    v.text = val.descendants().filter_map(|n| n.text()).map(str::trim).collect::<Vec<_>>().join(" ");
                }
                _ => {}
            }
            props.insert(name, v);
        }
        out.push(Object {
            kind: obj.attribute("type").unwrap_or_default().to_string(),
            id: obj.text().unwrap_or_default().trim().to_string(),
            props,
        });
    }
    Ok((out, text(ret, "token")))
}

fn fault(f: Xml) -> Error {
    let detail = child(f, "detail").and_then(|d| d.children().find(|n| n.is_element()));
    let kind = detail.map(|d| d.tag_name().name().trim_end_matches("Fault").to_string()).unwrap_or_default();
    let why = text(f, "faultstring");
    match kind.as_str() {
        "InvalidLogin" => Error::Login(String::new()),
        "NoPermission" => Error::Forbidden(detail.map(|d| text(d, "privilegeId")).unwrap_or_default()),
        "NotAuthenticated" => Error::Expired,
        "ToolsUnavailable" => Error::Other(tr!("VMware Tools ne répond pas dans cette machine : seul l'arrêt forcé est possible").into()),
        _ => Error::Other(tr!("vSphere : {}", if why.is_empty() { kind } else { why })),
    }
}

fn os(guest_id: &str) -> Os {
    let g = guest_id.to_lowercase();
    if g.starts_with("win") {
        Os::Windows
    } else if ["linux", "ubuntu", "debian", "rhel", "centos", "sles", "suse", "fedora", "rocky", "alma", "photon"]
        .iter()
        .any(|k| g.contains(k))
    {
        Os::Linux
    } else {
        Os::Other
    }
}

const MB: u64 = 1 << 20;

impl Hypervisor for Vsphere {
    fn login(&mut self, _code: Option<&str>) -> Result<()> {
        self.session = Default::default();
        self.service = self.call("RetrieveServiceContent", &this("ServiceInstance", "ServiceInstance"), |a| {
            let r = child(a, "returnval").ok_or_else(unexpected)?;
            let about = child(r, "about").ok_or_else(unexpected)?;
            Ok(Service {
                root: text(r, "rootFolder"),
                collector: text(r, "propertyCollector"),
                views: text(r, "viewManager"),
                sessions: text(r, "sessionManager"),
                setting: text(r, "setting"),
                product: format!("{} {}", text(about, "name"), text(about, "version")),
                guid: text(about, "instanceUuid"),
                vcenter: text(about, "apiType") == "VirtualCenter",
            })
        })?;
        let mut args = Zeroizing::new(this("SessionManager", &self.service.sessions));
        args.push_str("<userName>");
        args.push_str(&xml(&self.user));
        args.push_str("</userName><password>");
        args.push_str(&xml(&self.password));
        args.push_str("</password>");
        self.call("Login", &args, |_| Ok(()))
    }

    fn inventory(&mut self) -> Result<Inventory> {
        let s = self.service.clone();
        let args = format!(
            r#"{}<container type="Folder">{}</container><type>VirtualMachine</type><type>HostSystem</type><type>Datastore</type><recursive>true</recursive>"#,
            this("ViewManager", &s.views),
            xml(&s.root).as_str()
        );
        let view = self.call("CreateContainerView", &args, |a| Ok(text(a, "returnval")))?;
        let specs = [spec("VirtualMachine", &VM_PROPS), spec("HostSystem", &HOST_PROPS), spec("Datastore", &STORE_PROPS)].concat();
        let objects = format!(
            r#"<objectSet><obj type="ContainerView">{}</obj><skip>true</skip><selectSet xsi:type="TraversalSpec"><name>v</name><type>ContainerView</type><path>view</path><skip>false</skip></selectSet></objectSet>"#,
            xml(&view).as_str()
        );
        let all = self.retrieve(&specs, &objects);
        // La vue occupe le serveur tant qu'elle n'est pas détruite, même après une erreur.
        let _ = self.call("DestroyView", &this("ContainerView", &view), |_| Ok(()));
        let all = all?;
        let hosts: HashMap<&str, &str> = all.iter().filter(|o| o.kind == "HostSystem").map(|o| (o.id.as_str(), o.text("name"))).collect();
        let mut inv = Inventory { product: s.product, ..Default::default() };
        for o in &all {
            match o.kind.as_str() {
                "VirtualMachine" => {
                    let power = match o.text("runtime.powerState") {
                        "poweredOn" => Power::On,
                        "poweredOff" => Power::Off,
                        "suspended" => Power::Suspended,
                        _ => Power::Unknown,
                    };
                    let on = power == Power::On;
                    let share = |k: &str, max: Option<u64>| Some(o.num(k)? as f64 / max.filter(|m| *m > 0)? as f64);
                    let mut ips: Vec<String> = Some(o.text("guest.ipAddress").to_string()).filter(|i| !i.is_empty()).into_iter().collect();
                    for ip in o.props.get("guest.net").into_iter().flat_map(|v| &v.ips) {
                        if !ips.contains(ip) && !ip.to_lowercase().starts_with("fe80") {
                            ips.push(ip.clone());
                        }
                    }
                    let guest = o.text("guest.guestId");
                    inv.vms.push(Vm {
                        id: o.id.clone(),
                        // vSphere garde « / » et « % » encodés dans les noms.
                        name: o.text("name").replace("%2f", "/").replace("%5c", "\\").replace("%25", "%"),
                        node: hosts.get(o.text("runtime.host")).copied().unwrap_or_default().to_string(),
                        container: false,
                        template: o.text("config.template") == "true",
                        power,
                        cpus: o.num("summary.config.numCpu").unwrap_or(0) as f64,
                        cpu: share("summary.quickStats.overallCpuUsage", o.num("summary.runtime.maxCpuUsage")).filter(|_| on),
                        mem: o.num("summary.quickStats.guestMemoryUsage").filter(|_| on).map(|m| m * MB),
                        mem_max: o.num("summary.config.memorySizeMB").unwrap_or(0) * MB,
                        uptime: o.num("summary.quickStats.uptimeSeconds").unwrap_or(0),
                        lock: String::new(),
                        ips,
                        hostname: o.text("guest.hostName").to_string(),
                        os: os(if guest.is_empty() { o.text("config.guestId") } else { guest }),
                    });
                }
                "HostSystem" => {
                    let mhz = o.num("summary.hardware.cpuMhz").unwrap_or(0) * o.num("summary.hardware.numCpuCores").unwrap_or(0);
                    inv.nodes.push(Node {
                        name: o.text("name").to_string(),
                        online: o.text("runtime.connectionState") == "connected",
                        cpu: o.num("summary.quickStats.overallCpuUsage").filter(|_| mhz > 0).map(|u| u as f64 / mhz as f64),
                        mem: o.num("summary.quickStats.overallMemoryUsage").unwrap_or(0) * MB,
                        mem_max: o.num("summary.hardware.memorySize").unwrap_or(0),
                    });
                }
                "Datastore" => {
                    let total = o.num("summary.capacity").unwrap_or(0);
                    let used = total.saturating_sub(o.num("summary.freeSpace").unwrap_or(0));
                    inv.storages.push(Storage { name: o.text("name").to_string(), used, total });
                }
                _ => {}
            }
        }
        inv.nodes.sort_by(|a, b| a.name.cmp(&b.name));
        inv.storages.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(inv)
    }

    fn details(&mut self, _vm: &Vm) -> Option<Result<Details>> {
        None
    }

    fn power(&mut self, vm: &Vm, op: PowerOp) -> Started {
        let me = this("VirtualMachine", &vm.id);
        match op {
            PowerOp::Start => self.task("PowerOnVM_Task", &me),
            PowerOp::Stop => self.task("PowerOffVM_Task", &me),
            // Demandes passées à VMware Tools : sans tâche à suivre.
            PowerOp::Shutdown => self.call("ShutdownGuest", &me, |_| Ok(None)),
            PowerOp::Reboot => self.call("RebootGuest", &me, |_| Ok(None)),
        }
    }

    fn finished(&mut self, task: &Task) -> Result<bool> {
        let t = self.object("Task", &task.id, &["info.state", "info.error"])?;
        match t.text("info.state") {
            "success" => Ok(true),
            "error" => {
                let why = t.text("info.error");
                Err(Error::Other(tr!("vSphere : {}", if why.is_empty() { tr!("l'opération a échoué") } else { why })))
            }
            _ => Ok(false),
        }
    }

    fn snapshots(&mut self, vm: &Vm) -> Result<Vec<Snapshot>> {
        let pc = self.service.collector.clone();
        let args = format!(
            r#"{}<specSet>{}<objectSet><obj type="VirtualMachine">{}</obj></objectSet></specSet><options/>"#,
            this("PropertyCollector", &pc),
            spec("VirtualMachine", &["snapshot"]),
            xml(&vm.id).as_str()
        );
        self.call("RetrievePropertiesEx", &args, |a| {
            let mut out = Vec::new();
            let Some(val) = a.descendants().find(|n| n.tag_name().name() == "val") else { return Ok(out) };
            let current = text(val, "currentSnapshot");
            fn walk(n: Xml, tag: &str, depth: usize, current: &str, out: &mut Vec<Snapshot>) {
                for s in n.children().filter(|c| c.tag_name().name() == tag) {
                    let id = text(s, "snapshot");
                    let at = text(s, "createTime");
                    out.push(Snapshot {
                        name: text(s, "name"),
                        description: text(s, "description"),
                        // « 2026-12-01T08:30:00.123Z » : l'heure est celle du serveur, en UTC.
                        created: at.get(..16).map(|d| format!("{} UTC", d.replace('T', " "))).unwrap_or_default(),
                        depth,
                        current: id == current,
                        id,
                    });
                    if depth < 32 {
                        walk(s, "childSnapshotList", depth + 1, current, out);
                    }
                }
            }
            walk(val, "rootSnapshotList", 0, &current, &mut out);
            Ok(out)
        })
    }

    fn snapshot_create(&mut self, vm: &Vm, name: &str, description: &str, memory: bool) -> Started {
        let args = format!(
            "{}<name>{}</name><description>{}</description><memory>{memory}</memory><quiesce>false</quiesce>",
            this("VirtualMachine", &vm.id),
            xml(name).as_str(),
            xml(description).as_str()
        );
        self.task("CreateSnapshot_Task", &args)
    }

    fn snapshot_restore(&mut self, _vm: &Vm, snap: &Snapshot) -> Started {
        self.task("RevertToSnapshot_Task", &this("VirtualMachineSnapshot", &snap.id))
    }

    fn snapshot_delete(&mut self, _vm: &Vm, snap: &Snapshot) -> Started {
        // Les snapshots enfants sont gardés.
        let args = format!("{}<removeChildren>false</removeChildren>", this("VirtualMachineSnapshot", &snap.id));
        self.task("RemoveSnapshot_Task", &args)
    }

    fn console(&mut self, vm: &Vm) -> Result<Page> {
        let s = self.service.clone();
        if !s.vcenter {
            return Ok(Page { path: format!("/ui/#/console/{}", encode(&vm.id)), cookie: None });
        }
        let args = format!("{}<name>VirtualCenter.FQDN</name>", this("OptionManager", &s.setting));
        let fqdn = self.call("QueryOptions", &args, |a| Ok(child(a, "returnval").map(|r| text(r, "value")).unwrap_or_default()))?;
        let thumb = self.http.thumbprint().ok_or_else(|| Error::Other(tr!("Certificat du serveur illisible").into()))?;
        // Billet à usage unique, consommé par la page dès son ouverture.
        let ticket = self.call("AcquireCloneTicket", &this("SessionManager", &s.sessions), |a| Ok(Zeroizing::new(text(a, "returnval"))))?;
        let path = format!(
            "/ui/webconsole.html?vmId={}&vmName={}&serverGuid={}&host={}&sessionTicket={}&thumbprint={}",
            encode(&vm.id),
            encode(&vm.name),
            encode(&s.guid),
            encode(&fqdn),
            encode(&ticket),
            encode(&thumb)
        );
        Ok(Page { path, cookie: None })
    }

    fn web(&mut self) -> Page {
        Page { path: "/ui/".into(), cookie: None }
    }

    fn logout(&mut self) {
        if !self.session.is_empty() {
            let me = this("SessionManager", &self.service.sessions.clone());
            let _ = self.call("Logout", &me, |_| Ok(()));
            self.session = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fail, ok, vm, wait, Fake};
    use super::*;

    fn soap(inner: &str) -> Result<Response> {
        let body = format!(
            r#"<?xml version="1.0"?><soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><soapenv:Body>{inner}</soapenv:Body></soapenv:Envelope>"#
        );
        Ok(Response {
            status: 200,
            cookies: vec![Zeroizing::new("vmware_soap_session=\"abc\"; Path=/; HttpOnly; Secure".into())],
            body: Zeroizing::new(body),
            ..Default::default()
        })
    }

    fn fault_of(kind: &str, message: &str, inner: &str) -> Result<Response> {
        let r = soap(&format!(
            r#"<soapenv:Fault><faultcode>ServerFaultCode</faultcode><faultstring>{message}</faultstring><detail><{kind}Fault xmlns="urn:vim25">{inner}</{kind}Fault></detail></soapenv:Fault>"#
        ))?;
        Ok(Response { status: 500, ..r })
    }

    const SERVICE: &str = r#"<RetrieveServiceContentResponse xmlns="urn:vim25"><returnval>
        <rootFolder type="Folder">group-d1</rootFolder><propertyCollector type="PropertyCollector">propertyCollector</propertyCollector>
        <viewManager type="ViewManager">ViewManager</viewManager>
        <about><name>VMware vCenter Server</name><fullName>x</fullName><version>8.0.2</version><apiType>VirtualCenter</apiType><instanceUuid>guid-1</instanceUuid></about>
        <setting type="OptionManager">VpxSettings</setting><sessionManager type="SessionManager">SessionManager</sessionManager></returnval></RetrieveServiceContentResponse>"#;

    fn prop(name: &str, val: &str) -> String {
        format!(r#"<propSet><name>{name}</name><val xsi:type="xsd:string">{val}</val></propSet>"#)
    }

    fn server(r: &Request) -> Result<Response> {
        let b = r.body.as_str();
        let has = |m: &str| b.contains(&format!("<{m} xmlns"));
        if has("RetrieveServiceContent") {
            soap(SERVICE)
        } else if has("CreateContainerView") {
            soap(
                r#"<CreateContainerViewResponse xmlns="urn:vim25"><returnval type="ContainerView">session[1]view</returnval></CreateContainerViewResponse>"#,
            )
        } else if has("RetrievePropertiesEx") && b.contains("TraversalSpec") {
            let v = [
                prop("name", "SRV%2fAD"),
                prop("runtime.powerState", "poweredOn"),
                prop("runtime.host", "host-9"),
                prop("config.guestId", "windows2019srv_64Guest"),
                prop("summary.config.numCpu", "4"),
                prop("summary.config.memorySizeMB", "8192"),
                prop("summary.runtime.maxCpuUsage", "10000"),
                prop("summary.quickStats.overallCpuUsage", "2500"),
                prop("summary.quickStats.guestMemoryUsage", "1024"),
                prop("guest.ipAddress", "10.0.0.5"),
                r#"<propSet><name>guest.net</name><val xsi:type="ArrayOfGuestNicInfo"><GuestNicInfo><ipAddress>10.0.0.5</ipAddress><ipAddress>fe80::1</ipAddress><ipAddress>10.1.0.5</ipAddress></GuestNicInfo></val></propSet>"#.into(),
            ]
            .concat();
            soap(&format!(
                r#"<RetrievePropertiesExResponse xmlns="urn:vim25"><returnval><token>1</token><objects><obj type="VirtualMachine">vm-42</obj>{v}</objects></returnval></RetrievePropertiesExResponse>"#
            ))
        } else if has("ContinueRetrievePropertiesEx") {
            let h = [
                prop("name", "esx1.lan"),
                prop("runtime.connectionState", "connected"),
                prop("summary.hardware.cpuMhz", "2000"),
                prop("summary.hardware.numCpuCores", "10"),
                prop("summary.quickStats.overallCpuUsage", "5000"),
            ]
            .concat();
            let d = [prop("name", "ds1"), prop("summary.capacity", "100"), prop("summary.freeSpace", "40")].concat();
            soap(&format!(
                r#"<ContinueRetrievePropertiesExResponse xmlns="urn:vim25"><returnval><objects><obj type="HostSystem">host-9</obj>{h}</objects><objects><obj type="Datastore">d-1</obj>{d}</objects></returnval></ContinueRetrievePropertiesExResponse>"#
            ))
        } else if has("QueryOptions") {
            soap(
                r#"<QueryOptionsResponse xmlns="urn:vim25"><returnval xsi:type="OptionValue"><key>VirtualCenter.FQDN</key><value xsi:type="xsd:string">vc.lan</value></returnval></QueryOptionsResponse>"#,
            )
        } else if has("AcquireCloneTicket") {
            soap(r#"<AcquireCloneTicketResponse xmlns="urn:vim25"><returnval>cst-VCT-52--tp-AA</returnval></AcquireCloneTicketResponse>"#)
        } else {
            soap(r#"<OkResponse xmlns="urn:vim25"/>"#)
        }
    }

    fn client(f: impl FnMut(&Request) -> Result<Response> + Send + 'static) -> (Vsphere, Fake) {
        let fake = Fake::new(f);
        let c = Vsphere::new("administrator@vsphere.local", Zeroizing::new("a<b&\"c".into()), Box::new(fake.clone()));
        (c, fake)
    }

    #[test]
    fn connexion_et_inventaire() {
        let (mut c, fake) = client(server);
        c.login(None).unwrap();
        let inv = c.inventory().unwrap();
        assert_eq!(inv.product, "VMware vCenter Server 8.0.2");
        let v = &inv.vms[0];
        assert_eq!((v.name.as_str(), v.node.as_str(), v.power, v.os), ("SRV/AD", "esx1.lan", Power::On, Os::Windows));
        assert_eq!((v.cpu, v.mem, v.mem_max), (Some(0.25), Some(1024 * MB), 8192 * MB));
        assert_eq!(v.ips, ["10.0.0.5", "10.1.0.5"]);
        assert_eq!((inv.nodes[0].online, inv.nodes[0].cpu), (true, Some(0.25)));
        assert_eq!(inv.storages[0], Storage { name: "ds1".into(), used: 60, total: 100 });
        let seen = fake.seen.lock().unwrap();
        assert!(seen[1].3.contains("<password>a&lt;b&amp;&quot;c</password>"));
        assert!(seen[1].2.contains("Cookie: vmware_soap_session=\"abc\""));
        assert!(seen.last().unwrap().3.contains("<DestroyView"), "la vue est libérée");
        assert!(seen.iter().all(|s| s.1 == "/sdk"));
        for s in seen.iter() {
            Document::parse(&s.3).expect("requête XML bien formée");
        }
    }

    #[test]
    fn erreurs_lisibles() {
        let (mut c, _) = client(|r: &Request| match r.body.contains("<Login") {
            true => fault_of("InvalidLogin", "Cannot complete login due to an incorrect user name or password.", ""),
            false => server(r),
        });
        assert_eq!(c.login(None), Err(Error::Login(String::new())));
        let (mut c, _) = client(|_| {
            fault_of(
                "NoPermission",
                "Permission denied",
                "<object type=\"x\">v</object><privilegeId>VirtualMachine.Interact.PowerOn</privilegeId>",
            )
        });
        assert_eq!(c.power(&vm("a", &[]), PowerOp::Shutdown), Err(Error::Forbidden("VirtualMachine.Interact.PowerOn".into())));
        let (mut c, _) = client(|_| fault_of("NotAuthenticated", "The session is not authenticated.", ""));
        assert_eq!(c.inventory(), Err(Error::Expired));
        let (mut c, _) = client(|_| fail(404, "Not Found", "<html><p>routeur</html>"));
        assert!(c.login(None).unwrap_err().to_string().contains("vCenter"));
    }

    /// Coupure, délai, page d'erreur ou réponse coupée : une erreur claire, jamais une liste vide.
    #[test]
    fn pannes_pendant_l_inventaire() {
        type Reply = fn() -> Result<Response>;
        let cases: [(Reply, &str); 6] = [
            (|| Err(Error::Timeout), "ne répond pas"),
            (|| Err(Error::Unreachable("connexion interrompue".into())), "injoignable"),
            (|| fail(503, "Service Unavailable", "503 Service Unavailable"), "503"),
            (|| fail(502, "", "<html><p></html>"), "erreur 502"),
            (|| ok("<soapenv:Envelope"), "bien un serveur vCenter"),
            (|| ok(""), "bien un serveur vCenter"),
        ];
        for (reply, want) in cases {
            let (mut c, _) = client(move |r: &Request| if r.body.contains("RetrievePropertiesEx") { reply() } else { server(r) });
            c.login(None).unwrap();
            let e = c.inventory().unwrap_err().to_string();
            assert!(e.contains(want), "{want} : {e}");
        }
    }

    /// Un mot de passe refusé n'est envoyé qu'une fois.
    #[test]
    fn refus_envoye_une_seule_fois() {
        let (mut c, fake) = client(|r: &Request| match r.body.contains("<Login") {
            true => fault_of("InvalidLogin", "Cannot complete login", ""),
            false => server(r),
        });
        assert!(matches!(c.login(None), Err(Error::Login(_))));
        assert_eq!(fake.seen.lock().unwrap().iter().filter(|s| s.3.contains("<Login")).count(), 1);
    }

    #[test]
    fn taches_suivies() {
        for (state, error, want) in [("success", "", None), ("error", "Disque plein", Some("vSphere : Disque plein"))] {
            let mut polls = 0;
            let (mut c, _) = client(move |r: &Request| {
                if r.body.contains("PowerOnVM_Task") {
                    return soap(
                        r#"<PowerOnVM_TaskResponse xmlns="urn:vim25"><returnval type="Task">task-7</returnval></PowerOnVM_TaskResponse>"#,
                    );
                }
                polls += 1;
                let state = if polls < 3 { "running" } else { state };
                soap(&format!(
                    r#"<RetrievePropertiesExResponse xmlns="urn:vim25"><returnval><objects><obj type="Task">task-7</obj>{}<propSet><name>info.error</name><val><fault/><localizedMessage>{error}</localizedMessage></val></propSet></objects></returnval></RetrievePropertiesExResponse>"#,
                    prop("info.state", state)
                ))
            });
            let s = c.power(&vm("a", &[]), PowerOp::Start);
            assert_eq!(wait(&mut c, s).err().map(|e| e.to_string()).as_deref(), want);
        }
    }

    #[test]
    fn snapshots_en_arbre() {
        let (mut c, _) = client(|_| {
            soap(
                r#"<RetrievePropertiesExResponse xmlns="urn:vim25"><returnval><objects><obj type="VirtualMachine">vm-1</obj><propSet><name>snapshot</name><val xsi:type="VirtualMachineSnapshotInfo">
                <currentSnapshot type="VirtualMachineSnapshot">s-2</currentSnapshot>
                <rootSnapshotList><snapshot type="VirtualMachineSnapshot">s-1</snapshot><name>Avant</name><description/><createTime>2026-12-01T08:30:00.1Z</createTime>
                  <childSnapshotList><snapshot type="VirtualMachineSnapshot">s-2</snapshot><name>Après</name><description>ok</description><createTime>2026-12-02T08:30:00Z</createTime></childSnapshotList>
                </rootSnapshotList></val></propSet></objects></returnval></RetrievePropertiesExResponse>"#,
            )
        });
        let s = c.snapshots(&vm("a", &[])).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].id.as_str(), s[0].created.as_str(), s[0].depth, s[0].current), ("s-1", "2026-12-01 08:30 UTC", 0, false));
        assert_eq!((s[1].name.as_str(), s[1].depth, s[1].current), ("Après", 1, true));
        let (mut c, _) = client(|_| soap(r#"<RetrievePropertiesExResponse xmlns="urn:vim25"/>"#));
        assert!(c.snapshots(&vm("a", &[])).unwrap().is_empty());
    }

    #[test]
    fn console_vcenter_et_esxi() {
        let (mut c, _) = client(server);
        c.login(None).unwrap();
        let v = Vm { id: "vm-42".into(), ..vm("srv ad", &[]) };
        assert_eq!(
            c.console(&v).unwrap().path,
            "/ui/webconsole.html?vmId=vm-42&vmName=srv%20ad&serverGuid=guid-1&host=vc.lan&sessionTicket=cst-VCT-52--tp-AA&thumbprint=AA%3ABB"
        );
        c.service.vcenter = false;
        assert_eq!(c.console(&v).unwrap().path, "/ui/#/console/vm-42");
    }
}
