//! Carnet fictif pour la démo et les captures (aucune donnée réelle).
use hublot_core::hyper::{Inventory, Node, Os, Power, Snapshot, Storage, Vm};
use hublot_core::netprofile::{Address, Card, Live, NetConfig, NetProfile};
use hublot_core::{Database, Entry, EntryIcon, FolderMeta, Protocol};

fn e(name: &str, folder: &str, p: Protocol, host: &str, user: &str, fav: bool) -> Entry {
    let mut x = Entry::new(name, p);
    x.folder = folder.into();
    x.host = host.into();
    x.username = user.into();
    x.favorite = fav;
    x
}

/// Coffre Bitwarden fictif du mode démo (aucun appel à `bw`).
pub fn bitwarden() -> hublot_core::bitwarden::Bitwarden {
    let items = hublot_core::bitwarden::parse_items(
        br#"[{"id":"demo-fw","name":"Pare-feu Armateur","type":1,"login":{"username":"admin","password":"Fictif-2026!","uris":[{"uri":"https://10.20.0.1:4444"}]}},
             {"id":"demo-nas","name":"NAS Chantier Naval","type":1,"login":{"username":"sauvegarde","password":"Fictif-2026!","uris":[{"uri":"https://nas.chantier.lan:5001"}]}},
             {"id":"demo-ad","name":"Domaine ARMATEUR","type":1,"login":{"username":"ARMATEUR\\admin","password":"Fictif-2026!","uris":[]}}]"#,
    )
    .unwrap_or_default();
    hublot_core::bitwarden::Bitwarden::demo(items)
}

/// Sauvegardes fictives d'un serveur Veeam.
pub fn backups() -> hublot_core::veeam::Overview {
    use hublot_core::veeam::{Job, Outcome, Overview, Repository, Session};
    let job = |id: &str, name: &str, kind: &str, status: &str, last, run: &str, repo: &str, objects, progress| Job {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        status: status.into(),
        last,
        last_run: run.into(),
        next_run: if status == "disabled" { String::new() } else { "25/12 22:00".into() },
        repository: repo.into(),
        objects,
        progress,
    };
    let session = |name: &str, kind: &str, outcome, start: &str, end: &str, message: &str| Session {
        name: name.into(),
        kind: kind.into(),
        outcome,
        running: end.is_empty(),
        start: start.into(),
        end: end.into(),
        message: message.into(),
    };
    let repo = |name: &str, host: &str, path: &str, capacity_gb, free_gb, online| Repository {
        name: name.into(),
        host: host.into(),
        path: path.into(),
        capacity_gb,
        free_gb,
        online: Some(online),
    };
    Overview {
        server: "srv-veeam.chantier.lan".into(),
        version: "12.1.0.2131".into(),
        jobs: vec![
            job(
                "1",
                "Postes de l'atelier",
                tr!("Agent Windows"),
                "running",
                Outcome::Success,
                "24/12 09:00",
                "NAS sauvegarde",
                12,
                Some(64),
            ),
            job("2", "Copie hors site", tr!("Copie de sauvegarde"), "inactive", Outcome::Failed, "24/12 03:00", "Dépôt distant", 6, None),
            job("3", "Serveurs critiques", tr!("Sauvegarde"), "inactive", Outcome::Warning, "24/12 01:00", "NAS sauvegarde", 4, None),
            job("4", "Serveurs quotidiens", tr!("Sauvegarde"), "inactive", Outcome::Success, "23/12 22:00", "NAS sauvegarde", 9, None),
            job("5", "Archive 2025", tr!("Sauvegarde"), "disabled", Outcome::None, "", "Dépôt distant", 3, None),
        ],
        sessions: vec![
            session("Postes de l'atelier", tr!("Agent Windows"), Outcome::None, "24/12 09:00", "", ""),
            session(
                "Copie hors site",
                tr!("Copie de sauvegarde"),
                Outcome::Failed,
                "24/12 03:00",
                "24/12 03:02",
                "Le dépôt distant ne répond pas",
            ),
            session(
                "Serveurs critiques",
                tr!("Sauvegarde"),
                Outcome::Warning,
                "24/12 01:00",
                "24/12 01:48",
                "Peu d'espace libre sur le dépôt",
            ),
            session("Serveurs quotidiens", tr!("Sauvegarde"), Outcome::Success, "23/12 22:00", "23/12 22:37", ""),
        ],
        repositories: vec![
            repo("NAS sauvegarde", "srv-veeam", "\\\\nas\\veeam", 8000.0, 640.0, true),
            repo("Dépôt distant", "srv-distant", "E:\\Sauvegardes", 4000.0, 2100.0, false),
        ],
        missing: Vec::new(),
    }
}

/// Machines fictives d'un hyperviseur.
pub fn machines(kind: hublot_core::WebKind) -> Inventory {
    const GB: u64 = 1 << 30;
    let vm = |id: &str, name: &str, node: &str, on: bool, cpu: f64, mem: u64, max: u64, ip: &str, os| Vm {
        id: id.into(),
        name: name.into(),
        node: node.into(),
        container: id.starts_with("lxc"),
        template: false,
        power: if on { Power::On } else { Power::Off },
        cpus: 4.0,
        cpu: on.then_some(cpu),
        mem: on.then_some(mem * GB),
        mem_max: max * GB,
        uptime: 86_400,
        lock: String::new(),
        ips: if ip.is_empty() { vec![] } else { vec![ip.into()] },
        hostname: String::new(),
        os,
    };
    let node = |name: &str, cpu, mem| Node { name: name.into(), online: true, cpu: Some(cpu), mem: mem * GB, mem_max: 128 * GB };
    let store = |name: &str, used, total| Storage { name: name.into(), used: used * GB, total: total * GB };
    let mut inv = Inventory {
        product: "Proxmox VE 8.2.4".into(),
        vms: vec![
            vm("qemu/100", "SRV-AD01", "pve1", true, 0.06, 5, 8, "10.20.0.11", Os::Windows),
            vm("qemu/101", "SRV-TS02", "pve1", true, 0.41, 22, 32, "10.20.0.12", Os::Windows),
            vm("qemu/102", "SRV-COMPTA", "pve2", true, 0.13, 9, 16, "10.20.0.14", Os::Windows),
            vm("lxc/110", "dns", "pve2", true, 0.01, 1, 2, "10.20.0.53", Os::Linux),
            vm("qemu/103", "supervision", "pve2", true, 0.22, 3, 4, "10.20.0.30", Os::Linux),
            vm("qemu/120", "test-migration", "pve1", false, 0.0, 0, 8, "", Os::Windows),
        ],
        nodes: vec![node("pve1", 0.18, 61), node("pve2", 0.07, 40)],
        storages: vec![store("nas-vm", 3100, 8192), store("local-zfs (pve1)", 1730, 1800)],
    };
    if kind == hublot_core::WebKind::HyperV {
        // Ce que donne un hôte seul : des GUID, sans conteneur, ni stockage, ni charge de l'hôte.
        (inv.product, inv.storages) = ("Microsoft Hyper-V".into(), vec![]);
        inv.nodes = vec![Node { name: "HV-ATELIER".into(), online: true, cpu: None, mem: 0, mem_max: 0 }];
        for (i, vm) in inv.vms.iter_mut().enumerate() {
            (vm.id, vm.node, vm.container) = (format!("5F1C0E77-0000-4000-8000-{i:012}"), "HV-ATELIER".into(), false);
        }
    }
    inv
}

/// Snapshots fictifs.
pub fn snapshots() -> Vec<Snapshot> {
    let s = |name: &str, created: &str, depth, current| Snapshot {
        id: name.into(),
        name: name.into(),
        description: String::new(),
        created: created.into(),
        depth,
        current,
    };
    vec![s("installation", "2026-11-02 18:04", 0, false), s("avant-maj-decembre", "2026-12-09 21:30", 1, true)]
}

pub fn database() -> Database {
    let board = |name: &str, folder: &str, kind, host: &str, user: &str| {
        let mut x = e(name, folder, Protocol::Web, host, user, false);
        x.web_kind = kind;
        x
    };
    let mut db = Database::default();
    let mut account = hublot_core::Credential::new();
    (account.name, account.username, account.domain) = ("Admin Armateur".into(), "admin".into(), "ARMATEUR".into());
    let command = |name: &str, command: &str| hublot_core::SavedCommand { name: name.into(), command: command.into() };
    db.settings.ssh_commands = vec![
        command("Espace disque", "df -h"),
        command("Journal système", "journalctl -n 50 --no-pager"),
        command("Mises à jour", "apt list --upgradable"),
    ];
    let mut ad = e("SRV-AD01", "Clients/Armateur du Nord", Protocol::Rdp, "srv-ad01.armateur.lan", "admin", true);
    ad.domain = "ARMATEUR".into();
    ad.tags = vec!["prod".into(), "AD".into()];
    ad.notes = "Contrôleur de domaine principal. Sauvegarde Veeam à 22 h.".into();
    for x in [
        ad,
        e("SRV-TS02", "Clients/Armateur du Nord", Protocol::Rdp, "10.20.0.12", "", false),
        e("pare-feu", "Clients/Armateur du Nord", Protocol::Web, "https://10.20.0.1:4444", "admin", true),
        board("iLO SRV-AD01", "Clients/Armateur du Nord", hublot_core::WebKind::Ilo, "10.20.0.110", "Administrator"),
        board("Proxmox Armateur", "Clients/Armateur du Nord", hublot_core::WebKind::Proxmox, "10.20.0.5", "root@pam"),
        board(
            "vCenter Chantier",
            "Clients/Chantier Naval",
            hublot_core::WebKind::VCenter,
            "vcenter.chantier.lan",
            "administrator@vsphere.local",
        ),
        board("iDRAC SRV-FICHIERS", "Clients/Chantier Naval", hublot_core::WebKind::Idrac, "10.30.0.110", "root"),
        board("NAS-SAUVEGARDE", "Clients/Chantier Naval", hublot_core::WebKind::Synology, "nas.chantier.lan", "admin"),
        board("Veeam Chantier", "Clients/Chantier Naval", hublot_core::WebKind::Veeam, "srv-veeam.chantier.lan", "CHANTIER\\sauvegarde"),
        e("VPN Chantier Naval", "Clients/Chantier Naval", Protocol::OpenVpn, "Chantier Naval", "", false),
        e("SRV-FICHIERS", "Clients/Chantier Naval", Protocol::Rdp, "srv-fic.chantier.lan", "support", false),
        e("proxmox-01", "Infra/Hyperviseurs", Protocol::Ssh, "192.168.10.5", "root", true),
        e("proxmox-02", "Infra/Hyperviseurs", Protocol::Ssh, "192.168.10.6", "root", false),
        e("SRV-EXCH", "Infra/Messagerie", Protocol::PowerShell, "exch01.interne.lan", "adm-exch", false),
        e("SW-ARUBA-01", "Infra/Réseau", Protocol::Ssh, "192.168.10.2", "admin", false),
        board("Hyper-V Atelier", "Infra", hublot_core::WebKind::HyperV, "hv-atelier.infra.lan", "HV-ATELIER\\admin"),
        e("Commutateur atelier", "Infra/Réseau", Protocol::Telnet, "192.168.10.9", "admin", false),
        e("Console SW-ARUBA-01", "Infra/Réseau", Protocol::Serial, "COM3", "", false),
        e("poste-labo", "Lab", Protocol::Vnc, "192.168.50.20", "", false),
        e("routeur-lab", "Lab", Protocol::Ssh, "192.168.50.1", "admin", false),
    ] {
        db.upsert(x);
    }
    // Fiche importée d'un .rdp de broker signé (fictif, signature factice).
    let signed = "full address:s:rds-broker.exemple.lan\r\ngatewayhostname:s:passerelle.exemple.fr\r\n\
loadbalanceinfo:s:tsv://MS Terminal Services Plugin.1.Bureau\r\nuse redirection server name:i:1\r\n\
signscope:s:Full Address,GatewayHostname,LoadBalanceInfo,Use Redirection Server Name\r\nsignature:s:AQABAAEAAAD=\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(signed.encode_utf16().flat_map(u16::to_le_bytes));
    if let Ok(mut rds) = hublot_core::rdpfile::import("Bureau RDS", &bytes) {
        rds.folder = "Clients/Chantier Naval".into();
        db.upsert(rds);
    }
    // Sauvegardes fictives : une réussie, une en échec (disque débranché).
    use hublot_core::backup::{BackupStatus, Destination, Schedule};
    let now = crate::backup_ui::now_unix();
    db.settings.backups = vec![
        Destination {
            path: "D:\\Sauvegardes\\Hublot".into(),
            schedule: Schedule::Daily { hour: 12, minute: 30 },
            keep: 14,
            ..Default::default()
        },
        Destination { path: "E:\\Hublot".into(), schedule: Schedule::Interval { minutes: 240 }, keep: 5, ..Default::default() },
    ];
    for (i, day) in [(0, 2), (1, 2), (0, 1), (1, 1), (0, 0), (1, 0)] {
        let at = now - day * 86_400 - if i == 0 { 3 * 3600 } else { 600 };
        let ok = i == 0 || day > 0;
        let message = if ok { hublot_core::backup::folder_name(at) } else { tr!("dossier de destination inaccessible : {}", "E:\\Hublot") };
        db.settings.backups[i].record(BackupStatus { at, ok, message });
    }
    // Icônes et couleurs, pour montrer l'apparence personnalisée.
    let look = |icon: &str, color: &str| (Some(EntryIcon::Builtin(icon.into())), Some(color.to_string()));
    for e in &mut db.entries {
        let (icon, color) = match e.name.as_str() {
            "SW-ARUBA-01" => (Some(EntryIcon::Builtin("logo-aruba".into())), None),
            "routeur-lab" => look("network", "#8E5CC4"),
            "pare-feu" => look("shield", "#D9534F"),
            _ => continue,
        };
        e.icon = icon;
        e.color = color;
    }
    // Éléments du coffre Bitwarden fictif liés aux fiches.
    for e in &mut db.entries {
        e.bitwarden_item = match e.name.as_str() {
            "pare-feu" => Some("demo-fw".into()),
            "NAS-SAUVEGARDE" => Some("demo-nas".into()),
            _ => None,
        };
    }
    for (folder, icon, color) in [("Clients/Armateur du Nord", "home", "#3B82C4"), ("Infra/Hyperviseurs", "cpu", "#2E8B78")] {
        db.set_folder_meta(
            folder,
            FolderMeta { icon: Some(EntryIcon::Builtin(icon.into())), color: Some(color.into()), ..Default::default() },
        );
    }
    let folder = "Clients/Armateur du Nord";
    let mut meta = db.folder_meta(folder);
    let mut rdp = hublot_core::shared::base_rdp();
    rdp.gateway_usage = hublot_core::rdp_options::GatewayUsage::Use;
    rdp.gateway_host = "passerelle.armateur.lan".into();
    meta.defaults = hublot_core::FolderDefaults {
        credential: Some(account.id),
        domain: "ARMATEUR".into(),
        rdp: Some(rdp),
        vpn: Some(hublot_core::vpn::Vpn::Windows { name: "VPN Armateur".into() }),
        live: true,
    };
    let contact = |name: &str, role: &str, phone: &str, email: &str| hublot_core::client::Contact {
        name: name.into(),
        role: role.into(),
        phone: phone.into(),
        email: email.into(),
    };
    meta.client = hublot_core::client::ClientInfo {
        contacts: vec![
            contact("Camille Marin", tr!("Responsable informatique"), "01 99 00 12 34", "camille@armateur.example"),
            contact("Dominique Roy", tr!("Standard"), "01 99 00 12 00", ""),
        ],
        contract: "CT-2026-018".into(),
        notes: tr!("Appeler Camille avant tout redémarrage.\nPas d'intervention le vendredi après 16 h.").into(),
    };
    db.set_folder_meta(folder, meta);
    db.upsert_credential(account);
    let entries = db.entries.iter().filter(|e| e.folder == folder).map(|e| e.id).collect();
    let ping = |name: &str, hosts: &str, interval_s| hublot_core::PingTemplate {
        name: name.into(),
        hosts: hosts.into(),
        interval_s,
        timeout_ms: 1000,
    };
    db.settings.ping_templates =
        vec![ping("Tour du matin", "192.168.10.1\n192.168.10.20", 5), ping("Passerelles clients", "10.0.0.1\n10.1.0.1", 30)];
    let scan = |name: &str, ranges: &str, ports: &str| hublot_core::ScanTemplate {
        name: name.into(),
        ranges: ranges.into(),
        ports: ports.into(),
        timeout_ms: 300,
    };
    db.settings.scan_templates =
        vec![scan("Armateur du Nord", "192.168.10.0/24", "22,80,443,3389"), scan("Imprimantes", "192.168.20.0/24", "80,443,9100")];
    let fixed = |name: &str, ip: [u8; 4], gateway: Option<[u8; 4]>, dns: &[[u8; 4]]| NetProfile {
        id: uuid::Uuid::new_v4(),
        name: name.into(),
        config: NetConfig {
            addresses: vec![Address { ip: ip.into(), prefix: 24 }],
            gateway: gateway.map(Into::into),
            dns: dns.iter().map(|d| (*d).into()).collect(),
        },
    };
    db.settings.net_profiles = vec![
        fixed("Baie Armateur du Nord", [10, 20, 0, 50], Some([10, 20, 0, 1]), &[[10, 20, 0, 10], [1, 1, 1, 1]]),
        fixed("Switch neuf (192.168.1.x)", [192, 168, 1, 50], None, &[]),
    ];
    db.settings.net_previous.insert(cards()[0].id.to_string(), db.settings.net_profiles[1].config.clone());
    db.upsert_group(hublot_core::LaunchGroup {
        id: uuid::Uuid::new_v4(),
        name: "Régie du lundi".into(),
        folder: folder.into(),
        entries,
        position: None,
    });
    db
}

/// Cartes réseau fictives.
pub fn cards() -> Vec<Card> {
    let card = |id, name: &str, description: &str, live: Option<Live>| Card {
        id: uuid::Uuid::from_u128(id),
        index: id as u32,
        name: name.into(),
        description: description.into(),
        connected: live.is_some(),
        config: NetConfig::default(),
        exact: true,
        metric: false,
        live: live.unwrap_or_default(),
    };
    let live = Live {
        addresses: vec![Address { ip: [192, 168, 10, 57].into(), prefix: 24 }],
        gateways: vec![[192, 168, 10, 254].into()],
        dns: vec![[192, 168, 10, 10].into(), [192, 168, 10, 11].into()],
        ..Default::default()
    };
    vec![card(1, "Ethernet", "Carte Ethernet fictive 2,5 Gbit/s", Some(live)), card(2, "Wi-Fi", "Carte Wi-Fi fictive", None)]
}

/// Relevés fictifs du tableau de bord.
pub fn readings(db: &Database) -> hublot_core::overview::Readings {
    use hublot_core::overview::Reading;
    let now = crate::backup_ui::now_unix();
    let of = |keep: fn(&Entry) -> bool| db.entries.iter().filter(move |e| keep(e)).map(|e| e.id);
    let vms = of(Entry::is_hypervisor).enumerate().map(|(i, id)| {
        let failed = (i == 1).then(|| (now - 1800, tr!("Le serveur ne répond pas").to_string()));
        (id, Reading { ok: Some((now - 2400 - i as u64 * 200_000, (&machines(hublot_core::WebKind::Proxmox)).into())), failed, cert: None })
    });
    let jobs = of(Entry::is_veeam).map(|id| (id, Reading { ok: Some((now - 5400, (&backups()).into())), ..Default::default() }));
    let mut out: hublot_core::overview::Readings = vms.chain(jobs).collect();
    // Un certificat expiré et un autre qui va l'être.
    for (name, days) in [("pare-feu", -3), ("NAS-SAUVEGARDE", 12)] {
        if let Some(e) = db.entries.iter().find(|e| e.name == name) {
            let expires = now.saturating_add_signed(days * 86_400 + 3600);
            let url = hublot_core::launch::web_url(e);
            out.entry(e.id).or_default().cert = Some(hublot_core::overview::CertReading { at: now - 3600, expires, url });
        }
    }
    out
}

/// Diagnostic fictif : une machine en ligne dont le port ne répond pas.
pub fn diagnosis() -> Vec<hublot_core::diag::Step> {
    use hublot_core::diag::{Step, Verdict};
    let step = |name, verdict, text: &str, advice: &[&str]| Step {
        name,
        verdict,
        text: text.into(),
        advice: advice.iter().map(|a| a.to_string()).collect(),
    };
    vec![
        step(tr!("Nom (DNS)"), Verdict::Ok, &tr!("{ip} est une adresse : aucun nom à chercher.", ip = "10.20.0.1"), &[]),
        step(tr!("Réseau"), Verdict::Ok, tr!("Le serveur répond au ping."), &[]),
        step(
            tr!("Port"),
            Verdict::Failed,
            &tr!(
                "La machine est en ligne, mais le port {port} ne répond pas : probablement un pare-feu, ou un service arrêté.",
                port = 4444
            ),
            &[tr!("Vérifie que le pare-feu autorise ce PC sur ce port."), tr!("Vérifie le numéro de port de la fiche.")],
        ),
    ]
}

/// Performances fictives : un Windows dont un disque se remplit, ou un Linux tranquille.
pub fn vitals(e: &Entry) -> hublot_core::vitals::Vitals {
    use hublot_core::vitals::{Flow, Machine, Process, Vitals, Volume};
    const GB: u64 = 1 << 30;
    let volume =
        |name: &str, label: &str, used, total| Volume { name: name.into(), label: label.into(), used: used * GB, total: total * GB };
    let process = |name: &str, cpu, mb: u64| Process { name: name.into(), cpu, memory: mb << 20 };
    let flow = |name: &str, received, sent| Flow { name: name.into(), received, sent, link: 1_000_000_000 };
    if e.protocol == Protocol::Ssh {
        return Vitals {
            machine: Machine {
                system: "Debian GNU/Linux 12 (bookworm)".into(),
                build: "6.1.0-28-amd64".into(),
                processor: "AMD EPYC 7313P".into(),
                cores: 4,
                uptime: 63 * 86_400,
            },
            cpu: 0.07,
            memory: (2 * GB + GB / 2, 8 * GB),
            swap: (0, 2 * GB),
            volumes: vec![volume("/var", "/dev/sdb1", 120, 200), volume("/", "/dev/sda1", 9, 40)],
            disk: Some((40_960.0, 212_992.0)),
            flows: vec![flow("ens18", 84_200.0, 412_000.0)],
            processes: vec![process("nginx", 0.021, 96), process("postgres", 0.016, 640), process("sshd", 0.001, 11)],
        };
    }
    Vitals {
        machine: Machine {
            system: "Windows Server 2022 Standard".into(),
            build: "10.0.20348".into(),
            processor: "Intel Xeon Silver 4314 CPU @ 2.40GHz".into(),
            cores: 8,
            uptime: 26 * 86_400,
        },
        cpu: 0.34,
        memory: (21 * GB + GB / 2, 32 * GB),
        swap: (GB / 2, 5 * GB),
        volumes: vec![volume("D:", "Données", 892, 1000), volume("C:", "Système", 71, 120)],
        disk: Some((3_400_000.0, 1_250_000.0)),
        flows: vec![flow("Broadcom NetXtreme Gigabit Ethernet", 2_450_000.0, 918_000.0)],
        processes: vec![
            process("sqlservr", 0.182, 9_830),
            process("w3wp", 0.061, 1_204),
            process("MsMpEng", 0.024, 388),
            process("svchost", 0.011, 142),
        ],
    }
}
