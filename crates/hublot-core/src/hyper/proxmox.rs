//! Client Proxmox VE (`/api2/json`). Avec un utilisateur `nom@royaume!jeton`,
//! le mot de passe est le secret du jeton ; Proxmox refuse alors la console.
use std::time::{Duration, Instant};

use serde_json::Value;
use zeroize::Zeroizing;

use super::*;

const COOKIE: &str = "PVEAuthCookie";
/// Un ticket vit 2 h : il est renouvelé avant.
const RENEW: Duration = Duration::from_secs(3600);

pub struct Proxmox {
    /// `root@pam` ou `root@pam!hublot`.
    user: String,
    password: Zeroizing<String>,
    http: Box<dyn Transport>,
    ticket: Zeroizing<String>,
    csrf: Zeroizing<String>,
    challenge: Option<Zeroizing<String>>,
    version: String,
    since: Instant,
}

impl Proxmox {
    pub fn new(username: &str, realm: &str, password: Zeroizing<String>, http: Box<dyn Transport>) -> Self {
        let (user, realm) = (username.trim(), realm.trim());
        let user = match user.contains('@') {
            true => user.to_string(),
            false => format!("{user}@{}", if realm.is_empty() { "pam" } else { realm }),
        };
        Self {
            user,
            password,
            http,
            ticket: Default::default(),
            csrf: Default::default(),
            challenge: None,
            version: String::new(),
            since: Instant::now(),
        }
    }

    fn is_token(&self) -> bool {
        self.user.contains('!')
    }

    fn call(&self, method: &'static str, path: &str, form: &[(&str, &str)]) -> Result<Value> {
        let mut headers = Vec::new();
        if self.is_token() {
            headers.push(("Authorization", Zeroizing::new(format!("PVEAPIToken={}={}", self.user, self.password.as_str()))));
        } else if !self.ticket.is_empty() {
            headers.push(("Cookie", Zeroizing::new(format!("{COOKIE}={}", encode(&self.ticket)))));
            if method != "GET" {
                headers.push(("CSRFPreventionToken", self.csrf.clone()));
            }
        }
        let mut body = Zeroizing::new(String::new());
        for (k, v) in form {
            if !body.is_empty() {
                body.push('&');
            }
            body.push_str(k);
            body.push('=');
            body.push_str(&Zeroizing::new(encode(v)));
        }
        if !form.is_empty() {
            headers.push(("Content-Type", Zeroizing::new("application/x-www-form-urlencoded".into())));
        }
        let r = self.http.send(&Request { method, path: format!("/api2/json{path}"), headers, body })?;
        let json: Option<Value> = serde_json::from_str(&r.body).ok();
        if (200..300).contains(&r.status) {
            return json
                .map(|mut v| v["data"].take())
                .ok_or_else(|| Error::Other(tr!("Réponse inattendue : est-ce bien un serveur Proxmox ?").into()));
        }
        let mut why = json.as_ref().and_then(|v| v["message"].as_str()).unwrap_or(&r.reason).trim().to_string();
        for (k, v) in json.as_ref().and_then(|v| v["errors"].as_object()).into_iter().flatten() {
            why.push_str(&format!(" ; {k} : {}", v.as_str().unwrap_or_default().trim()));
        }
        Err(match r.status {
            401 if self.is_token() => Error::Login(tr!("jeton refusé").into()),
            401 => Error::Expired,
            403 => Error::Forbidden(why),
            s if why.is_empty() => Error::Other(tr!("Proxmox a répondu par une erreur {s}", s = s)),
            _ => Error::Other(format!("Proxmox : {why}")),
        })
    }

    /// `/nodes/pve1/qemu/100`
    fn base(vm: &Vm) -> String {
        format!("/nodes/{}/{}", encode(&vm.node), vm.id)
    }

    fn task(&self, vm: &Vm, method: &'static str, path: &str, form: &[(&str, &str)]) -> Started {
        let v = self.call(method, &format!("{}{path}", Self::base(vm)), form)?;
        Ok(v.as_str().filter(|u| u.starts_with("UPID:")).map(|id| Task { node: vm.node.clone(), id: id.into() }))
    }

    fn keep(&mut self, v: &Value) {
        self.ticket = Zeroizing::new(v["ticket"].as_str().unwrap_or_default().to_string());
        self.csrf = Zeroizing::new(v["CSRFPreventionToken"].as_str().unwrap_or_default().to_string());
        self.since = Instant::now();
    }
}

fn number(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0)
}

/// Adresses utiles : ni boucle locale, ni lien local.
fn keep_ip(ip: &str) -> bool {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(a)) => !a.is_loopback() && !a.is_link_local(),
        Ok(std::net::IpAddr::V6(a)) => !a.is_loopback() && (a.segments()[0] & 0xffc0) != 0xfe80,
        Err(_) => false,
    }
}

impl Hypervisor for Proxmox {
    fn login(&mut self, code: Option<&str>) -> Result<()> {
        if !self.is_token() {
            let answer = code.map(|c| Zeroizing::new(format!("totp:{}", c.trim())));
            let sent = match (&self.challenge, &answer) {
                (Some(ch), Some(a)) => {
                    let ch = ch.clone();
                    self.ticket = Default::default();
                    self.call("POST", "/access/ticket", &[("username", &self.user), ("password", a), ("tfa-challenge", &ch)])
                }
                _ => {
                    self.ticket = Default::default();
                    self.call("POST", "/access/ticket", &[("username", &self.user), ("password", &self.password)])
                }
            };
            let v = sent.map_err(|e| match e {
                Error::Expired if answer.is_some() => Error::Login(tr!("code refusé").into()),
                Error::Expired => Error::Login(String::new()),
                e => e,
            })?;
            let ticket = Zeroizing::new(v["ticket"].as_str().unwrap_or_default().to_string());
            if ticket.is_empty() {
                return Err(Error::Login(String::new()));
            }
            if ticket.contains(":!tfa!") {
                self.challenge = Some(ticket);
                return Err(Error::Code);
            }
            self.challenge = None;
            self.keep(&v);
        }
        self.version = self.call("GET", "/version", &[])?["version"].as_str().unwrap_or_default().to_string();
        Ok(())
    }

    fn inventory(&mut self) -> Result<Inventory> {
        if !self.is_token() && self.since.elapsed() > RENEW {
            // Un ticket encore valable sert de mot de passe : pas de nouveau code à saisir.
            let v = self.call("POST", "/access/ticket", &[("username", &self.user), ("password", &self.ticket)])?;
            self.keep(&v);
        }
        let all = self.call("GET", "/cluster/resources", &[])?;
        // Sans liste, ne pas annoncer « aucune machine ».
        if !all.is_array() {
            return Err(Error::Other(tr!("Réponse inattendue de Proxmox : la liste des machines manque").into()));
        }
        let mut inv = Inventory { product: format!("Proxmox VE {}", self.version), ..Default::default() };
        for r in all.as_array().into_iter().flatten() {
            let text = |k: &str| r[k].as_str().unwrap_or_default().to_string();
            let kind = text("type");
            match kind.as_str() {
                "qemu" | "lxc" => {
                    let power = match r["status"].as_str() {
                        Some("running") => Power::On,
                        Some("stopped") => Power::Off,
                        Some("paused" | "suspended") => Power::Suspended,
                        _ => Power::Unknown,
                    };
                    let on = power == Power::On;
                    let id = number(&r["vmid"]);
                    let name = text("name");
                    inv.vms.push(Vm {
                        id: format!("{kind}/{id}"),
                        name: if name.is_empty() { format!("VM {id}") } else { name },
                        node: text("node"),
                        container: kind == "lxc",
                        template: number(&r["template"]) == 1 || r["template"] == true,
                        power,
                        cpus: r["maxcpu"].as_f64().unwrap_or(0.0),
                        cpu: r["cpu"].as_f64().filter(|_| on),
                        mem: on.then(|| number(&r["mem"])),
                        mem_max: number(&r["maxmem"]),
                        uptime: number(&r["uptime"]),
                        lock: text("lock"),
                        ips: Vec::new(),
                        hostname: String::new(),
                        os: if kind == "lxc" { Os::Linux } else { Os::Other },
                    });
                }
                "node" => inv.nodes.push(Node {
                    name: text("node"),
                    online: r["status"] == "online",
                    cpu: r["cpu"].as_f64(),
                    mem: number(&r["mem"]),
                    mem_max: number(&r["maxmem"]),
                }),
                // Un stockage partagé revient une fois par nœud.
                "storage" => {
                    let (name, shared) = (text("storage"), number(&r["shared"]) == 1);
                    let name = if shared { name } else { format!("{name} ({})", text("node")) };
                    if number(&r["maxdisk"]) > 0 && inv.storages.iter().all(|s| s.name != name) {
                        inv.storages.push(Storage { name, used: number(&r["disk"]), total: number(&r["maxdisk"]) });
                    }
                }
                _ => {}
            }
        }
        inv.nodes.sort_by(|a, b| a.name.cmp(&b.name));
        inv.storages.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(inv)
    }

    fn details(&mut self, vm: &Vm) -> Option<Result<Details>> {
        let base = Self::base(vm);
        let config = match self.call("GET", &format!("{base}/config"), &[]) {
            Ok(c) => c,
            Err(e) => return Some(Err(e)),
        };
        let mut d = Details { ips: Vec::new(), hostname: config["hostname"].as_str().unwrap_or_default().into(), os: Os::Linux };
        if !vm.container {
            let ostype = config["ostype"].as_str().unwrap_or_default();
            d.os = match ostype {
                "l24" | "l26" => Os::Linux,
                t if t.starts_with('w') => Os::Windows,
                _ => Os::Other,
            };
        }
        if vm.power == Power::On {
            // Sans agent dans la machine, Proxmox répond par une erreur : pas d'adresse, rien de grave.
            let path = if vm.container { "/interfaces" } else { "/agent/network-get-interfaces" };
            match self.call("GET", &format!("{base}{path}"), &[]) {
                Ok(v) => {
                    let list = if vm.container { &v } else { &v["result"] };
                    for i in list.as_array().into_iter().flatten() {
                        for a in i["ip-addresses"].as_array().into_iter().flatten() {
                            d.ips.extend(a["ip-address"].as_str().map(String::from));
                        }
                        // Proxmox 7 : « 10.0.0.5/24 » directement sur l'interface.
                        for k in ["inet", "inet6"] {
                            d.ips.extend(i[k].as_str().and_then(|s| s.split('/').next()).map(String::from));
                        }
                    }
                    d.ips.retain(|i| keep_ip(i));
                    let mut seen = std::collections::HashSet::new();
                    d.ips.retain(|i| seen.insert(i.clone()));
                }
                Err(e @ (Error::Expired | Error::Timeout | Error::Unreachable(_))) => return Some(Err(e)),
                Err(_) => {}
            }
        }
        Some(Ok(d))
    }

    fn power(&mut self, vm: &Vm, op: PowerOp) -> Started {
        let op = match op {
            PowerOp::Start if vm.power == Power::Suspended => "resume",
            PowerOp::Start => "start",
            PowerOp::Shutdown => "shutdown",
            PowerOp::Reboot => "reboot",
            PowerOp::Stop => "stop",
        };
        self.task(vm, "POST", &format!("/status/{op}"), &[])
    }

    fn finished(&mut self, task: &Task) -> Result<bool> {
        let t = self.call("GET", &format!("/nodes/{}/tasks/{}/status", encode(&task.node), encode(&task.id)), &[])?;
        if t["status"] != "stopped" {
            return Ok(false);
        }
        let exit = t["exitstatus"].as_str().unwrap_or_default();
        match exit == "OK" || exit.starts_with("WARNINGS") {
            true => Ok(true),
            false => Err(Error::Other(format!("Proxmox : {exit}"))),
        }
    }

    fn snapshots(&mut self, vm: &Vm) -> Result<Vec<Snapshot>> {
        let v = self.call("GET", &format!("{}/snapshot", Self::base(vm)), &[])?;
        let list: Vec<&Value> = v.as_array().into_iter().flatten().collect();
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let parent = |name: &str| list.iter().find(|s| s["name"] == name).map(|s| text(s, "parent")).unwrap_or_default();
        let current = parent("current");
        let mut out: Vec<(u64, Snapshot)> = Vec::new();
        for s in list.iter().filter(|s| s["name"] != "current") {
            let name = text(s, "name");
            let (mut depth, mut up) = (0, text(s, "parent"));
            while !up.is_empty() && depth < 32 {
                depth += 1;
                up = parent(&up);
            }
            let at = number(&s["snaptime"]);
            out.push((
                at,
                Snapshot {
                    id: name.clone(),
                    description: text(s, "description").trim().to_string(),
                    created: if at == 0 { String::new() } else { crate::multiping::fmt_local_date(at) },
                    depth,
                    current: name == current,
                    name,
                },
            ));
        }
        out.sort_by_key(|(at, _)| *at);
        Ok(out.into_iter().map(|(_, s)| s).collect())
    }

    fn snapshot_create(&mut self, vm: &Vm, name: &str, description: &str, memory: bool) -> Started {
        let mut form = vec![("snapname", name), ("description", description)];
        if !vm.container && memory {
            form.push(("vmstate", "1"));
        }
        self.task(vm, "POST", "/snapshot", &form)
    }

    fn snapshot_restore(&mut self, vm: &Vm, snap: &Snapshot) -> Started {
        self.task(vm, "POST", &format!("/snapshot/{}/rollback", encode(&snap.id)), &[])
    }

    fn snapshot_delete(&mut self, vm: &Vm, snap: &Snapshot) -> Started {
        self.task(vm, "DELETE", &format!("/snapshot/{}", encode(&snap.id)), &[])
    }

    fn console(&mut self, vm: &Vm) -> Result<Page> {
        if self.is_token() {
            return Err(Error::Other(
                tr!("Proxmox refuse la console avec un jeton : mets un utilisateur et son mot de passe dans la fiche").into(),
            ));
        }
        let (kind, viewer) = if vm.container { ("lxc", "xtermjs") } else { ("kvm", "novnc") };
        let (id, name, node) = (vm.number(), encode(&vm.name), encode(&vm.node));
        let path = format!("/?console={kind}&{viewer}=1&vmid={id}&vmname={name}&node={node}&resize=scale");
        Ok(Page { path, cookie: self.web().cookie })
    }

    fn web(&mut self) -> Page {
        let cookie = (!self.ticket.is_empty()).then(|| (COOKIE, Zeroizing::new(encode(&self.ticket))));
        Page { path: "/".into(), cookie }
    }

    /// Un ticket ne se révoque pas : il est oublié ici et expire en 2 h.
    fn logout(&mut self) {
        self.ticket = Default::default();
        self.csrf = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fail, ok, vm, wait, Fake};
    use super::*;

    const TICKET: &str = r#"{"data":{"ticket":"PVE:root@pam:66==/x+","CSRFPreventionToken":"66:csrf","username":"root@pam"}}"#;

    fn client(user: &str, f: impl FnMut(&Request) -> Result<Response> + Send + 'static) -> (Proxmox, Fake) {
        let fake = Fake::new(f);
        let c = Proxmox::new(user, "", Zeroizing::new("s3cret&=é".into()), Box::new(fake.clone()));
        (c, fake)
    }

    fn server(r: &Request) -> Result<Response> {
        match r.path.trim_start_matches("/api2/json") {
            "/access/ticket" => ok(TICKET),
            "/version" => ok(r#"{"data":{"version":"8.2.4"}}"#),
            "/cluster/resources" => ok(r#"{"data":[
                {"type":"node","node":"pve1","status":"online","cpu":0.12,"maxcpu":16,"mem":8000,"maxmem":64000},
                {"type":"qemu","vmid":100,"name":"srv-ad","node":"pve1","status":"running","cpu":0.25,"maxcpu":4,"mem":2048,"maxmem":8192,"uptime":3600,"template":0},
                {"type":"lxc","vmid":101,"name":"dns","node":"pve1","status":"stopped","cpu":0,"maxcpu":1,"mem":0,"maxmem":512,"lock":"backup"},
                {"type":"qemu","vmid":900,"node":"pve1","status":"stopped","maxcpu":1,"template":1},
                {"type":"storage","storage":"nas","node":"pve1","shared":1,"disk":10,"maxdisk":100},
                {"type":"storage","storage":"nas","node":"pve2","shared":1,"disk":10,"maxdisk":100},
                {"type":"sdn","sdn":"localnetwork"}]}"#),
            _ => fail(501, "Not Implemented", ""),
        }
    }

    #[test]
    fn connexion_et_inventaire() {
        let (mut c, fake) = client("root", server);
        c.login(None).unwrap();
        let inv = c.inventory().unwrap();
        assert_eq!(inv.product, "Proxmox VE 8.2.4");
        assert_eq!(inv.vms.len(), 3);
        let v = &inv.vms[0];
        assert_eq!((v.id.as_str(), v.power, v.cpu, v.mem, v.number()), ("qemu/100", Power::On, Some(0.25), Some(2048), "100"));
        assert_eq!((inv.vms[1].container, inv.vms[1].cpu, inv.vms[1].lock.as_str()), (true, None, "backup"));
        assert!(inv.vms[2].template && inv.vms[2].name == "VM 900");
        assert_eq!(inv.storages.len(), 1, "un stockage partagé ne compte qu'une fois");
        let seen = fake.seen.lock().unwrap();
        assert_eq!(seen[0].3, "username=root%40pam&password=s3cret%26%3D%C3%A9");
        assert!(seen[2].2.contains("Cookie: PVEAuthCookie=PVE%3Aroot%40pam%3A66%3D%3D%2Fx%2B"));
        assert!(!seen[2].2.contains("CSRF"), "pas de jeton CSRF en lecture");
        assert!(seen.iter().all(|s| !s.1.contains("s3cret")), "jamais de mot de passe dans une adresse");
    }

    #[test]
    fn jeton_sans_session_ni_console() {
        let (mut c, fake) = client("sup@pve!hublot", server);
        c.login(None).unwrap();
        c.inventory().unwrap();
        assert_eq!(fake.calls(), ["GET /api2/json/version", "GET /api2/json/cluster/resources"]);
        assert!(fake.seen.lock().unwrap()[0].2.starts_with("Authorization: PVEAPIToken=sup@pve!hublot=s3cret"));
        assert!(c.console(&vm("x", &[])).is_err());
        assert!(c.web().cookie.is_none());
    }

    #[test]
    fn mauvais_mot_de_passe_et_double_authentification() {
        let (mut c, _) = client("root", |_| fail(401, "authentication failure", ""));
        let e = c.login(None).unwrap_err();
        assert_eq!(e, Error::Login(String::new()));
        assert!(!e.to_string().contains("s3cret"));

        let (mut c, fake) = client("root", |r: &Request| {
            if r.path.ends_with("/version") {
                ok(r#"{"data":{"version":"9.0"}}"#)
            } else if r.body.contains("tfa-challenge") {
                ok(TICKET)
            } else {
                ok(r#"{"data":{"ticket":"PVE:!tfa!abc:66::sig","NeedTFA":1}}"#)
            }
        });
        assert_eq!(c.login(None), Err(Error::Code));
        assert!(c.web().cookie.is_none(), "un défi n'est pas une session");
        c.login(Some(" 123456 ")).unwrap();
        let seen = fake.seen.lock().unwrap();
        assert_eq!(seen[1].3, "username=root%40pam&password=totp%3A123456&tfa-challenge=PVE%3A%21tfa%21abc%3A66%3A%3Asig");
    }

    #[test]
    fn action_suivie_jusqu_a_sa_fin() {
        let mut polls = 0;
        let (mut c, fake) = client("root", move |r: &Request| match r.path.as_str() {
            p if p.contains("/tasks/") => {
                polls += 1;
                ok(if polls < 3 { r#"{"data":{"status":"running"}}"# } else { r#"{"data":{"status":"stopped","exitstatus":"OK"}}"# })
            }
            p if p.ends_with("/status/shutdown") => ok(r#"{"data":"UPID:pve1:0001:root@pam:"}"#),
            _ => server(r),
        });
        c.login(None).unwrap();
        let s = c.power(&vm("a", &[]), PowerOp::Shutdown);
        wait(&mut c, s).unwrap();
        let seen = fake.seen.lock().unwrap();
        let post = seen.iter().find(|s| s.1.ends_with("/shutdown")).unwrap();
        assert_eq!((post.0.as_str(), post.1.as_str()), ("POST", "/api2/json/nodes/pve1/qemu/100/status/shutdown"));
        assert!(post.2.contains("CSRFPreventionToken: 66:csrf"));
        assert_eq!(seen.iter().filter(|s| s.1.contains("/tasks/UPID%3Apve1%3A0001%3Aroot%40pam%3A/status")).count(), 3);
    }

    #[test]
    fn echec_d_une_tache_et_droit_manquant() {
        let (mut c, _) = client("root", |r: &Request| match r.path.as_str() {
            p if p.contains("/tasks/") => ok(r#"{"data":{"status":"stopped","exitstatus":"VM is locked (backup)"}}"#),
            p if p.ends_with("/start") => ok(r#"{"data":"UPID:x"}"#),
            p if p.ends_with("/stop") => fail(403, "Permission check failed (/vms/100, VM.PowerMgmt)", ""),
            _ => server(r),
        });
        c.login(None).unwrap();
        let s = c.power(&vm("a", &[]), PowerOp::Start);
        assert_eq!(wait(&mut c, s).unwrap_err().to_string(), "Proxmox : VM is locked (backup)");
        assert!(matches!(c.power(&vm("a", &[]), PowerOp::Stop), Err(Error::Forbidden(m)) if m.contains("VM.PowerMgmt")));
    }

    #[test]
    fn adresses_et_systeme() {
        let (mut c, _) = client("root", |r: &Request| match r.path.as_str() {
            p if p.ends_with("/qemu/100/config") => ok(r#"{"data":{"ostype":"win11"}}"#),
            p if p.ends_with("/lxc/101/config") => ok(r#"{"data":{"ostype":"debian","hostname":"dns"}}"#),
            p if p.ends_with("network-get-interfaces") => ok(r#"{"data":{"result":[
                {"name":"lo","ip-addresses":[{"ip-address":"127.0.0.1","ip-address-type":"ipv4"}]},
                {"name":"Ethernet","ip-addresses":[{"ip-address":"fe80::1"},{"ip-address":"10.0.0.5"}]}]}}"#),
            p if p.ends_with("/interfaces") => ok(r#"{"data":[{"name":"eth0","inet":"10.0.0.6/24","hwaddr":"x"}]}"#),
            _ => server(r),
        });
        let d = c.details(&vm("a", &[])).unwrap().unwrap();
        assert_eq!((d.ips, d.os), (vec!["10.0.0.5".to_string()], Os::Windows));
        let ct = Vm { id: "lxc/101".into(), container: true, ..vm("b", &[]) };
        let d = c.details(&ct).unwrap().unwrap();
        assert_eq!((d.ips, d.os, d.hostname.as_str()), (vec!["10.0.0.6".to_string()], Os::Linux, "dns"));
        // Agent absent : la machine reste affichée, sans adresse.
        let (mut c, _) = client("root", |r: &Request| match r.path.ends_with("/config") {
            true => ok(r#"{"data":{"ostype":"l26"}}"#),
            false => fail(500, "QEMU guest agent is not running", ""),
        });
        assert!(c.details(&vm("a", &[])).unwrap().unwrap().ips.is_empty());
    }

    #[test]
    fn snapshots_en_arbre() {
        let (mut c, fake) = client("root", |r: &Request| match (r.method, r.path.as_str()) {
            ("GET", p) if p.ends_with("/snapshot") => ok(r#"{"data":[
                {"name":"current","description":"You are here!","parent":"b"},
                {"name":"b","snaptime":200,"parent":"a","description":"après\n"},
                {"name":"a","snaptime":100,"description":""}]}"#),
            (_, p) if p.contains("/snapshot") => ok(r#"{"data":null}"#),
            _ => server(r),
        });
        c.login(None).unwrap();
        let v = vm("a", &[]);
        let s = c.snapshots(&v).unwrap();
        assert_eq!(s.iter().map(|s| (s.name.as_str(), s.depth, s.current)).collect::<Vec<_>>(), [("a", 0, false), ("b", 1, true)]);
        c.snapshot_create(&v, "avant", "Mise à jour", true).unwrap();
        c.snapshot_restore(&v, &s[0]).unwrap();
        c.snapshot_delete(&v, &s[0]).unwrap();
        let calls = fake.calls();
        assert!(calls.contains(&"POST /api2/json/nodes/pve1/qemu/100/snapshot/a/rollback".to_string()));
        assert!(calls.contains(&"DELETE /api2/json/nodes/pve1/qemu/100/snapshot/a".to_string()));
        assert!(fake.seen.lock().unwrap().iter().any(|s| s.3 == "snapname=avant&description=Mise%20%C3%A0%20jour&vmstate=1"));
    }

    #[test]
    fn ticket_renouvele_sans_mot_de_passe() {
        let (mut c, fake) = client("root", server);
        c.login(None).unwrap();
        let Some(old) = Instant::now().checked_sub(RENEW + Duration::from_secs(1)) else { return };
        c.since = old;
        c.inventory().unwrap();
        c.inventory().unwrap();
        let seen = fake.seen.lock().unwrap();
        let logins: Vec<_> = seen.iter().filter(|s| s.1.ends_with("/access/ticket")).collect();
        assert_eq!(logins.len(), 2);
        assert_eq!(logins[1].3, "username=root%40pam&password=PVE%3Aroot%40pam%3A66%3D%3D%2Fx%2B");
    }

    #[test]
    fn console_deja_connectee() {
        let (mut c, _) = client("root", server);
        c.login(None).unwrap();
        let page = c.console(&vm("srv ad&x", &[])).unwrap();
        assert_eq!(page.path, "/?console=kvm&novnc=1&vmid=100&vmname=srv%20ad%26x&node=pve1&resize=scale");
        assert_eq!(page.cookie.unwrap().1.as_str(), "PVE%3Aroot%40pam%3A66%3D%3D%2Fx%2B");
        let ct = Vm { id: "lxc/101".into(), container: true, ..vm("b", &[]) };
        assert!(c.console(&ct).unwrap().path.starts_with("/?console=lxc&xtermjs=1&vmid=101"));
    }

    #[test]
    fn reponse_qui_n_est_pas_proxmox() {
        let (mut c, _) = client("root", |_| ok("<html>routeur</html>"));
        assert!(c.login(None).unwrap_err().to_string().contains("Proxmox"));
    }

    /// Coupure, délai, page d'erreur ou réponse coupée : une erreur claire, jamais une liste vide.
    #[test]
    fn pannes_pendant_l_inventaire() {
        type Reply = fn() -> Result<Response>;
        let cases: [(Reply, &str); 7] = [
            (|| Err(Error::Timeout), "ne répond pas"),
            (|| Err(Error::Unreachable("connexion interrompue".into())), "injoignable"),
            (|| fail(500, "Internal Server Error", ""), "Internal Server Error"),
            (|| fail(502, "", "<html>Bad Gateway</html>"), "erreur 502"),
            (|| ok(r#"{"data":[{"type":"qemu","vmid":1"#), "bien un serveur Proxmox"),
            (|| ok(r#"{"data":null}"#), "la liste des machines manque"),
            (|| ok(""), "bien un serveur Proxmox"),
        ];
        for (reply, want) in cases {
            let (mut c, _) = client("root", move |r: &Request| if r.path.ends_with("/resources") { reply() } else { server(r) });
            c.login(None).unwrap();
            let e = c.inventory().unwrap_err().to_string();
            assert!(e.contains(want) && !e.contains("s3cret"), "{want} : {e}");
        }
        // Champs absents ou d'un autre type : la machine reste, son état est inconnu.
        let (mut c, _) = client("root", |r: &Request| match r.path.ends_with("/resources") {
            true => ok(r#"{"data":[{"type":"qemu","vmid":"douze","status":7,"maxmem":"x"},{},null]}"#),
            false => server(r),
        });
        c.login(None).unwrap();
        let inv = c.inventory().unwrap();
        assert_eq!((inv.vms.len(), inv.vms[0].power, inv.vms[0].mem), (1, Power::Unknown, None));
    }

    /// Un mot de passe refusé n'est envoyé qu'une fois.
    #[test]
    fn refus_envoye_une_seule_fois() {
        let (mut c, fake) = client("root", |_| fail(401, "authentication failure", ""));
        assert!(matches!(c.login(None), Err(Error::Login(_))));
        assert_eq!(fake.calls().len(), 1);
    }
}
