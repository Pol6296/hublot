//! Onglets « Multi-ping » et « Scanner réseau ».
//! Tout le réseau tourne dans des fils ; l'interface ne fait que lire.
use std::cmp::Ordering;
use std::net::Ipv4Addr;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke};
use hublot_core::icmp::{fmt_mac, Echo};
use hublot_core::multiping::{self, now_unix, HostStats, Monitor};
use hublot_core::netscan::{self, Device, Notify, Scan};
use hublot_core::{tools, PingTemplate, ScanTemplate};

use crate::app::{HublotApp, Tab};
use crate::scandiff_ui::ScansState;
use crate::theme::{self, ic, Palette};

const PAUSE: &str = "\u{E769}";
const STOP: &str = "\u{E71A}";
const REFRESH: &str = "\u{E72C}";
const SAVE: &str = "\u{E74E}";

/// Dossier des fiches créées depuis le scanner.
const SCANNER_FOLDER: &str = "Scanner";

// ---------- Tableau triable ----------

/// En-tête cliquable : trie par cette colonne, ou inverse le sens.
fn header(ui: &mut egui::Ui, p: &Palette, label: &str, col: usize, sort: &mut (usize, bool)) {
    let arrow = if sort.0 == col {
        if sort.1 {
            "  ▲"
        } else {
            "  ▼"
        }
    } else {
        ""
    };
    let color = if sort.0 == col { p.text } else { p.muted };
    let r = ui
        .add(egui::Label::new(RichText::new(format!("{label}{arrow}")).size(12.5).strong().color(color)).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.clicked() {
        *sort = if sort.0 == col { (col, !sort.1) } else { (col, true) };
    }
}

/// Valeurs absentes toujours en fin de liste, quel que soit le sens.
fn cmp_opt<T: PartialOrd>(a: Option<T>, b: Option<T>, asc: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let o = a.partial_cmp(&b).unwrap_or(Ordering::Equal);
            if asc {
                o
            } else {
                o.reverse()
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn pill(ui: &mut egui::Ui, color: Color32, tip: &str) {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, color);
    r.on_hover_text(tip);
}

fn mono(ui: &mut egui::Ui, p: &Palette, v: Option<String>) {
    match v {
        Some(v) => ui.label(RichText::new(v).monospace().size(12.0)),
        None => ui.label(RichText::new("—").color(p.muted)),
    };
}

/// Mini-courbe des derniers temps ; les échecs sont des traits rouges.
fn sparkline(ui: &mut egui::Ui, p: &Palette, history: &std::collections::VecDeque<Option<u32>>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(84.0, 18.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), p.raised);
    let max = history.iter().flatten().copied().max().unwrap_or(1).max(1) as f32;
    let step = rect.width() / (multiping::HISTORY as f32 - 1.0);
    let x0 = rect.right() - step * (history.len() as f32 - 1.0).max(0.0);
    let mut line: Vec<egui::Pos2> = Vec::new();
    for (k, h) in history.iter().enumerate() {
        let x = x0 + k as f32 * step;
        match h {
            Some(v) => line.push(egui::pos2(x, rect.bottom() - 3.0 - (rect.height() - 6.0) * (*v as f32 / max))),
            None => {
                if line.len() > 1 {
                    painter.add(egui::Shape::line(std::mem::take(&mut line), Stroke::new(1.3, p.ok)));
                }
                line.clear();
                painter.line_segment([egui::pos2(x, rect.top() + 3.0), egui::pos2(x, rect.bottom() - 3.0)], Stroke::new(1.5, p.danger));
            }
        }
    }
    if line.len() > 1 {
        painter.add(egui::Shape::line(line, Stroke::new(1.3, p.ok)));
    } else if let Some(pt) = line.first() {
        painter.circle_filled(*pt, 1.5, p.ok);
    }
}

fn notifier(ctx: &egui::Context) -> Notify {
    let ctx = ctx.clone();
    // Des centaines de réponses par seconde : dix images suffisent.
    Arc::new(move || ctx.request_repaint_after(Duration::from_millis(100)))
}

pub fn save_csv(name: &str, content: anyhow::Result<String>) -> Option<Result<String, String>> {
    let content = match content {
        Ok(c) => c,
        Err(e) => return Some(Err(tr!("Export impossible : {e}", e = format_args!("{e:#}")))),
    };
    let path = rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file()?;
    // BOM UTF-8 : Excel lit alors correctement les accents.
    Some(match std::fs::write(&path, format!("\u{FEFF}{content}")) {
        Ok(()) => Ok(tr!("Exporté vers {}", path.display())),
        Err(e) => Err(tr!("Export impossible : {e}", e = e)),
    })
}

// ---------- Modèles ----------

/// Action choisie dans la barre des modèles.
#[derive(Debug, PartialEq)]
enum Tpl {
    Run(usize),
    Load(usize),
    Update(usize),
    Delete(usize),
    Save(String),
}

/// Barre des modèles : un clic relance, le chevron modifie, le dernier bouton enregistre les champs actuels.
fn template_bar(ui: &mut egui::Ui, p: &Palette, items: &[(String, String)], draft: &mut String, enabled: bool) -> Option<Tpl> {
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr!("Modèles")).strong());
        for (i, (name, tip)) in items.iter().enumerate() {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let run = ui.add_enabled_ui(enabled, |ui| theme::icon_button(ui, ic::PLAY, name)).inner;
                if run.on_hover_text(tr!("Lancer tout de suite\n{tip}", tip = tip)).clicked() {
                    act = Some(Tpl::Run(i));
                }
                let menu = ui.menu_button(theme::icon(ic::CHEVRON_DOWN, 10.0).color(p.muted), |ui| {
                    let mut item = |ui: &mut egui::Ui, on: bool, text: RichText, a: Tpl| {
                        if ui.add_enabled(on, egui::Button::new(text)).clicked() {
                            act = Some(a);
                            ui.close();
                        }
                    };
                    item(ui, enabled, tr!("Remplir les champs sans lancer").into(), Tpl::Load(i));
                    item(ui, true, tr!("Remplacer par les champs actuels").into(), Tpl::Update(i));
                    ui.separator();
                    item(ui, true, RichText::new(tr!("Supprimer le modèle")).color(p.danger), Tpl::Delete(i));
                });
                theme::named(menu.response, tr!("Actions sur ce modèle"));
            });
        }
        ui.menu_button(format!("+ {}", if items.is_empty() { tr!("Enregistrer ces champs comme modèle") } else { tr!("Nouveau") }), |ui| {
            ui.set_min_width(240.0);
            ui.label(tr!("Nom du modèle"));
            let r = ui.add(egui::TextEdit::singleline(draft).hint_text(tr!("Acme, tour du matin")).desired_width(f32::INFINITY));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !r.has_focus() && !enter {
                r.request_focus();
            }
            let known = items.iter().any(|(n, _)| n.eq_ignore_ascii_case(draft.trim()));
            let label = if known { tr!("Remplacer") } else { tr!("Enregistrer") };
            let clicked = ui.add_enabled_ui(!draft.trim().is_empty(), |ui| theme::primary_button(ui, SAVE, label)).inner.clicked();
            if (clicked || enter) && !draft.trim().is_empty() {
                act = Some(Tpl::Save(std::mem::take(draft).trim().to_string()));
                ui.close();
            }
        });
    });
    ui.add_space(theme::SPACE_L);
    act
}

/// Enregistre `item` sous son nom ; un modèle du même nom est remplacé.
fn save_template<T>(list: &mut Vec<T>, item: T, name: impl Fn(&T) -> &str) {
    match list.iter().position(|t| name(t).eq_ignore_ascii_case(name(&item))) {
        Some(i) => list[i] = item,
        None => list.push(item),
    }
}

// ---------- Multi-ping ----------

pub struct MultiPingState {
    pub hosts_text: String,
    interval_s: u32,
    timeout_ms: u32,
    monitor: Monitor,
    sort: (usize, bool),
    template_name: String,
    watch: multiping::Watch,
}

impl MultiPingState {
    /// Hôtes tombés ou revenus depuis le dernier appel.
    pub fn changes(&mut self) -> multiping::Changes {
        self.monitor.changes(&mut self.watch)
    }

    pub fn is_running(&self) -> bool {
        self.monitor.is_running()
    }

    pub fn new(demo: bool) -> Self {
        let (hosts_text, monitor) = if demo { demo_multiping() } else { (String::new(), Monitor::idle(Vec::new())) };
        Self {
            hosts_text,
            interval_s: 5,
            timeout_ms: 1000,
            monitor,
            sort: (1, true),
            template_name: String::new(),
            watch: Default::default(),
        }
    }

    fn template(&self, name: String) -> PingTemplate {
        PingTemplate { name, hosts: self.hosts_text.trim().into(), interval_s: self.interval_s, timeout_ms: self.timeout_ms }
    }

    fn load(&mut self, t: &PingTemplate) {
        self.hosts_text = t.hosts.clone();
        self.interval_s = t.interval_s.clamp(1, 3600);
        self.timeout_ms = t.timeout_ms.clamp(100, 10_000);
    }

    /// Ajoute des hôtes à la liste (sans doublon) ; relance si la surveillance tourne.
    pub fn add_hosts(&mut self, hosts: &[String], notify: Notify) -> usize {
        let mut list = multiping::parse_hosts(&self.hosts_text);
        let before = list.len();
        for h in hosts {
            if !h.is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(h)) {
                list.push(h.clone());
            }
        }
        let added = list.len() - before;
        self.hosts_text = list.join("\n");
        if added > 0 && self.monitor.is_running() {
            self.start(notify);
        }
        added
    }

    fn start(&mut self, notify: Notify) {
        let hosts = multiping::parse_hosts(&self.hosts_text);
        let previous = self.monitor.snapshot();
        let paused = self.monitor.is_paused() && self.monitor.is_running();
        self.monitor = Monitor::start(
            &hosts,
            previous,
            Duration::from_secs(self.interval_s as u64),
            Duration::from_millis(self.timeout_ms as u64),
            notify,
        );
        self.monitor.set_paused(paused);
    }

    fn sorted(&self) -> Vec<HostStats> {
        let mut rows = self.monitor.snapshot();
        let (col, asc) = self.sort;
        rows.sort_by(|a, b| {
            let o = match col {
                0 => cmp_opt(Some(state_rank(a)), Some(state_rank(b)), asc),
                1 => cmp_opt(Some(a.host.to_lowercase()), Some(b.host.to_lowercase()), asc),
                2 => cmp_opt(a.ip, b.ip, asc),
                3 => cmp_opt(a.last_rtt, b.last_rtt, asc),
                4 => cmp_opt(a.ttl, b.ttl, asc),
                5 => cmp_opt(Some(a.sent), Some(b.sent), asc),
                6 => cmp_opt(Some(a.ok), Some(b.ok), asc),
                7 => cmp_opt(Some(a.failed), Some(b.failed), asc),
                8 => cmp_opt(Some(a.fail_pct()), Some(b.fail_pct()), asc),
                9 => cmp_opt(a.last_ok, b.last_ok, asc),
                10 => cmp_opt(a.last_fail, b.last_fail, asc),
                _ => cmp_opt(a.avg(), b.avg(), asc),
            };
            o.then_with(|| a.host.cmp(&b.host))
        });
        rows
    }
}

/// 0 = joignable, 1 = instable, 2 = injoignable, 3 = pas encore pingé.
fn state_rank(s: &HostStats) -> u8 {
    match s.last_success {
        Some(true) if s.recent_failure(10) => 1,
        Some(true) => 0,
        Some(false) => 2,
        None => 3,
    }
}

fn demo_multiping() -> (String, Monitor) {
    // Hôtes fictifs du carnet de démo, historiques générés de façon déterministe.
    let hosts: [(&str, &str, u32, u32); 10] = [
        ("srv-ad01.armateur.lan", "10.20.0.10", 2, 0),
        ("10.20.0.12", "10.20.0.12", 3, 0),
        ("10.20.0.1", "10.20.0.1", 1, 0),
        ("nas.chantier.lan", "10.30.0.20", 14, 7),
        ("srv-fic.chantier.lan", "10.30.0.21", 12, 0),
        ("192.168.10.5", "192.168.10.5", 1, 0),
        ("192.168.10.6", "192.168.10.6", 1, 0),
        ("exch01.interne.lan", "10.40.0.8", 38, 0),
        ("192.168.50.20", "192.168.50.20", 0, 1),
        ("192.168.50.1", "192.168.50.1", 1, 0),
    ];
    let now = now_unix();
    let mut seed: u32 = 7;
    let stats = hosts
        .iter()
        .map(|(host, ip, base, fail_every)| {
            let mut s = HostStats::new(*host);
            s.ip = ip.parse().ok();
            for k in 0..72u64 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let jitter = (seed >> 16) % (base / 2 + 2);
                let down = match fail_every {
                    0 => false,
                    1 => k >= 52, // tombé il y a peu
                    n => (seed >> 8).is_multiple_of(*n),
                };
                let reply = (!down).then_some(Echo { rtt_ms: base + jitter, ttl: Some(if ip.starts_with("192.168.") { 64 } else { 127 }) });
                s.record(reply, now - (72 - k) * 5);
            }
            s
        })
        .collect();
    (hosts.iter().map(|h| h.0).collect::<Vec<_>>().join("\n"), Monitor::idle(stats))
}

// ---------- Scanner ----------

pub struct ScannerState {
    ranges: String,
    ports: String,
    timeout_ms: u32,
    scan: Option<Scan>,
    pub devices: Vec<Device>,
    /// Plages et ports réellement couverts par `devices` ; `None` si le scan n'a pas abouti.
    pub coverage: Option<(String, String)>,
    /// Ce que couvrira le scan en cours s'il va au bout.
    covering: Option<(String, String)>,
    /// Fin du dernier scan, en secondes Unix.
    pub finished_at: u64,
    /// Scans enregistrés et leur comparaison.
    pub scans: ScansState,
    error: Option<String>,
    sort: (usize, bool),
    /// Bilan du dernier scan terminé.
    summary: Option<String>,
    demo: bool,
    /// Nombre d'adresses des plages, recalculé seulement quand le texte change.
    range_count: (String, String),
    /// Le scan en cours porte sur les ports d'un seul hôte.
    one_host: bool,
    /// Résolution du nom d'un hôte à scanner, en tâche de fond.
    resolving: Option<Receiver<Result<Ipv4Addr, String>>>,
    template_name: String,
}

impl ScannerState {
    pub fn new(demo: bool) -> Self {
        let ranges = if demo { "192.168.10.0/24".to_string() } else { local_subnet().unwrap_or_else(|| "192.168.1.0/24".into()) };
        let mut s = Self {
            ranges,
            ports: netscan::default_ports().into(),
            timeout_ms: 300,
            scan: None,
            devices: Vec::new(),
            coverage: None,
            covering: None,
            finished_at: 0,
            scans: ScansState::default(),
            error: None,
            sort: (0, true),
            summary: None,
            demo,
            range_count: (String::new(), String::new()),
            one_host: false,
            resolving: None,
            template_name: String::new(),
        };
        if demo {
            s.devices = demo_devices();
            s.scans = ScansState::demo(&s.devices);
            s.coverage = Some((s.ranges.clone(), s.ports.clone()));
            s.finished_at = now_unix();
            s.summary = Some(tr!("254 adresses sondées en 18 s · {} équipements trouvés", s.devices.len()));
        }
        s
    }

    fn template(&self, name: String) -> ScanTemplate {
        ScanTemplate { name, ranges: self.ranges.trim().into(), ports: self.ports.trim().into(), timeout_ms: self.timeout_ms }
    }

    fn load(&mut self, t: &ScanTemplate) {
        self.ranges = t.ranges.clone();
        self.ports = t.ports.clone();
        self.timeout_ms = t.timeout_ms.clamp(50, 5000);
    }

    fn poll(&mut self, notify: &Notify) {
        if let Some(r) = self.resolving.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.resolving = None;
            match r {
                Ok(ip) => self.scan_all_ports(ip, notify.clone()),
                Err(e) => self.error = Some(e),
            }
        }
        let Some(scan) = &self.scan else { return };
        for d in scan.rx.try_iter() {
            // Un scan de ports complète l'équipement déjà listé.
            match self.devices.iter_mut().find(|x| x.ip == d.ip) {
                Some(x) => *x = d,
                None => self.devices.push(d),
            }
        }
        if scan.is_finished() {
            let secs = scan.started.elapsed().as_secs();
            let (done, found) = (scan.done(), self.devices.len());
            self.summary = Some(match (scan.is_cancelled(), self.one_host) {
                (true, true) => trn!("Scan annulé : {} port(s) testé(s) en {} s · {} équipement(s) trouvé(s)", done, secs, found),
                (true, false) => trn!("Scan annulé : {} adresse(s) sondée(s) en {} s · {} équipement(s) trouvé(s)", done, secs, found),
                (false, true) => trn!("Scan terminé : {} port(s) testé(s) en {} s · {} équipement(s) trouvé(s)", done, secs, found),
                (false, false) => trn!("Scan terminé : {} adresse(s) sondée(s) en {} s · {} équipement(s) trouvé(s)", done, secs, found),
            });
            self.coverage = self.covering.take().filter(|_| !scan.is_cancelled());
            self.finished_at = now_unix();
            self.scan = None;
        }
    }

    fn launch(&mut self, notify: Notify) {
        self.error = None;
        let targets = match netscan::parse_ranges(&self.ranges) {
            Ok(t) => t,
            Err(e) => return self.error = Some(format!("{e:#}")),
        };
        let ports = match tools::parse_ports(&self.ports) {
            Ok(p) => p,
            Err(e) => return self.error = Some(tr!("Ports : {e}", e = format_args!("{e:#}"))),
        };
        self.devices.clear();
        self.coverage = None;
        self.covering = Some((self.ranges.trim().into(), self.ports.trim().into()));
        self.summary = None;
        self.one_host = ports.len() > netscan::LONG_LIST && targets.len() == 1;
        if self.demo {
            self.devices = demo_devices();
            self.coverage = self.covering.take();
            self.finished_at = now_unix();
            self.summary = Some(tr!("Démo : résultats fictifs, aucun paquet envoyé · {} équipements", self.devices.len()));
            return;
        }
        let timeout = Duration::from_millis(self.timeout_ms as u64);
        self.scan = Some(match targets[..] {
            [ip] if self.one_host => Scan::start_host(ip, ports, timeout, notify),
            _ if ports.len() > netscan::LONG_LIST => Scan::start_deep(targets, ports, timeout, notify),
            _ => Scan::start(targets, ports, timeout, notify),
        });
    }

    /// Teste les 65 535 ports d'un hôte, sans effacer les autres résultats.
    fn scan_all_ports(&mut self, ip: Ipv4Addr, notify: Notify) {
        if self.demo || self.scan.is_some() {
            return;
        }
        self.error = None;
        self.one_host = true;
        self.covering = covered_with(self.coverage.take(), self.devices.is_empty(), ip);
        self.scan = Some(Scan::start_host(ip, (1..=u16::MAX).collect(), Duration::from_millis(self.timeout_ms as u64), notify));
    }

    fn sorted(&self) -> Vec<Device> {
        let mut rows = self.devices.clone();
        let (col, asc) = self.sort;
        rows.sort_by(|a, b| {
            match col {
                1 => cmp_opt(a.name.as_ref().map(|n| n.to_lowercase()), b.name.as_ref().map(|n| n.to_lowercase()), asc),
                2 => cmp_opt(a.mac, b.mac, asc),
                3 => cmp_opt(a.vendor, b.vendor, asc),
                4 => cmp_opt(a.rtt, b.rtt, asc),
                5 => cmp_opt(Some(a.open_ports.len()), Some(b.open_ports.len()), asc),
                _ => Ordering::Equal,
            }
            .then_with(|| {
                let o = u32::from(a.ip).cmp(&u32::from(b.ip));
                if col == 0 && !asc {
                    o.reverse()
                } else {
                    o
                }
            })
        });
        rows
    }
}

/// Couverture après le test de tous les ports d'un hôte : seule, ou ajoutée à celle du scan déjà affiché.
fn covered_with(coverage: Option<(String, String)>, empty: bool, ip: Ipv4Addr) -> Option<(String, String)> {
    match coverage {
        Some((ranges, ports)) if netscan::parse_ranges(&ranges).is_ok_and(|v| v.contains(&ip)) => Some((ranges, ports)),
        Some((ranges, ports)) => Some((format!("{ranges}\n{ip}"), ports)),
        None => empty.then(|| (ip.to_string(), "1-65535".into())),
    }
}

/// `a.b.c.0/24` de l'interface qui porte la route par défaut (aucun paquet envoyé).
fn local_subnet() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => {
            let o = ip.octets();
            Some(format!("{}.{}.{}.0/24", o[0], o[1], o[2]))
        }
        _ => None,
    }
}

fn demo_devices() -> Vec<Device> {
    let d = |last: u8, name: Option<&str>, mac: Option<[u8; 6]>, rtt: u32, ports: &[u16]| Device {
        ip: Ipv4Addr::new(192, 168, 10, last),
        name: name.map(String::from),
        vendor: mac.as_ref().and_then(netscan::vendor),
        mac,
        rtt: Some(rtt),
        open_ports: ports.to_vec(),
        banners: ports
            .iter()
            .filter_map(|p| match (last, p) {
                (_, 22) => Some((22, "SSH-2.0-OpenSSH_9.6".to_string())),
                (1, 80) => Some((80, tr!("Passerelle du labo (nginx)").to_string())),
                (12, 80) => Some((80, "Intranet (Microsoft-IIS/10.0)".to_string())),
                (20, 80) => Some((80, tr!("NAS du labo (nginx)").to_string())),
                (31, 80) => Some((80, tr!("Imprimante 2e étage").to_string())),
                _ => None,
            })
            .collect(),
    };
    vec![
        d(1, Some("passerelle.lab.lan"), Some([0x4C, 0x5E, 0x0C, 0x12, 0x34, 0x01]), 1, &[22, 53, 80, 443]),
        d(5, Some("proxmox-01.lab.lan"), Some([0xAC, 0x1F, 0x6B, 0x20, 0x00, 0x05]), 1, &[22, 8006]),
        d(6, Some("proxmox-02.lab.lan"), Some([0xAC, 0x1F, 0x6B, 0x20, 0x00, 0x06]), 1, &[22, 8006]),
        d(10, Some("srv-ad-lab.lab.lan"), Some([0x00, 0x15, 0x5D, 0x0A, 0x10, 0x0A]), 1, &[53, 135, 139, 445, 3389]),
        d(12, Some("srv-web.lab.lan"), Some([0x00, 0x50, 0x56, 0x9A, 0x01, 0x0C]), 2, &[22, 80, 443]),
        d(20, Some("nas-lab.lab.lan"), Some([0x00, 0x11, 0x32, 0xAB, 0xCD, 0x14]), 2, &[80, 139, 443, 445, 5000]),
        d(31, None, Some([0x00, 0x80, 0x77, 0x55, 0x10, 0x1F]), 4, &[80, 443, 9100]),
        d(42, Some("poste-labo.lab.lan"), Some([0x00, 0x14, 0x22, 0x77, 0x01, 0x2A]), 1, &[135, 139, 445, 5900]),
        d(50, None, Some([0xB8, 0x27, 0xEB, 0x3E, 0x21, 0x32]), 3, &[22]),
        d(77, None, Some([0x12, 0x9F, 0x00, 0x40, 0x41, 0x4D]), 6, &[]),
    ]
}

// ---------- Onglets ----------

enum Act {
    Entry(Device),
    MultiPing(Vec<String>),
    AllPorts(Ipv4Addr),
    Wake(String),
}

impl HublotApp {
    /// Annonce les hôtes tombés ou revenus, même fenêtre réduite. Un clic sur la notification ramène le multi-ping devant.
    pub fn poll_pings(&mut self, ctx: &egui::Context) {
        if crate::tray::clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if let Some(i) = self.tabs.iter().position(|t| matches!(t, Tab::MultiPing(_))) {
                self.active = i;
            }
        }
        if self.demo {
            return;
        }
        let mut changes = multiping::Changes::default();
        let mut running = false;
        for t in &mut self.tabs {
            if let Tab::MultiPing(st) = t {
                if st.is_running() {
                    running = true;
                    let c = st.changes();
                    changes.down.extend(c.down);
                    changes.up.extend(c.up);
                }
            }
        }
        if !running {
            crate::tray::remove();
        } else if self.db.settings.ping_alerts {
            self.tell_pings(ctx, &changes);
        }
    }

    pub fn tell_pings(&mut self, ctx: &egui::Context, changes: &multiping::Changes) {
        let Some((title, text)) = multiping::announce(changes, multiping::now_unix()) else { return };
        let fall = !changes.down.is_empty();
        if fall {
            self.toasts.warn(title.clone());
        } else {
            self.toasts.ok(title.clone());
        }
        // Une notification de Windows échappe aux bandeaux du mode discret.
        let (title, text) = (self.discreet.mask(&title), self.discreet.mask(&text));
        if !crate::tray::show(ctx, &title, &text, fall) {
            hublot_core::applog::warn("Notification refusée par Windows");
        }
    }

    pub fn open_multiping(&mut self) {
        let demo = self.demo;
        self.open_tab(Tab::MultiPing(Box::new(MultiPingState::new(demo))));
    }

    pub fn open_scanner(&mut self) {
        let demo = self.demo;
        self.open_tab(Tab::Scanner(Box::new(ScannerState::new(demo))));
    }

    /// Ouvre le scanner et cherche tous les ports ouverts d'un hôte (IP, nom ou URL).
    pub fn scan_host_ports(&mut self, host: &str) {
        if self.demo {
            self.toasts.info(tr!("Démo : aucun scan réel n'est lancé"));
            return;
        }
        self.open_scanner();
        let notify = notifier(&self.ctx);
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(self.active) else { return };
        if st.scan.is_some() || st.resolving.is_some() {
            self.toasts.info(tr!("Un scan est déjà en cours"));
            return;
        }
        let target = multiping::ping_target(host);
        let (tx, rx) = std::sync::mpsc::channel();
        st.resolving = Some(rx);
        std::thread::spawn(move || {
            let r = match hublot_core::icmp::resolve(&target) {
                Ok(std::net::IpAddr::V4(ip)) => Ok(ip),
                Ok(_) => Err(tr!("{target} : seules les adresses IPv4 sont prises en charge", target = target)),
                Err(e) => Err(tr!("{target} : {e}", target = target, e = format_args!("{e:#}"))),
            };
            let _ = tx.send(r);
            notify();
        });
    }

    /// Ajoute des hôtes au multi-ping (onglet créé au besoin, sans le montrer).
    pub fn add_to_multiping(&mut self, hosts: Vec<String>, show: bool) {
        let notify = notifier(&self.ctx);
        let i = match self.tabs.iter().position(|t| matches!(t, Tab::MultiPing(_))) {
            Some(i) => i,
            None => {
                self.tabs.push(Tab::MultiPing(Box::new(MultiPingState::new(false))));
                self.tabs.len() - 1
            }
        };
        if show {
            self.active = i;
        }
        let Some(Tab::MultiPing(st)) = self.tabs.get_mut(i) else { return };
        match st.add_hosts(&hosts, notify) {
            0 => self.toasts.info(tr!("Déjà dans le multi-ping")),
            1 => self.toasts.ok(tr!("{} ajouté au multi-ping", hosts.first().map(String::as_str).unwrap_or(""))),
            n => self.toasts.ok(tr!("{n} hôtes ajoutés au multi-ping", n = n)),
        }
    }

    fn entry_from_device(&mut self, d: &Device) {
        let e = d.to_entry(SCANNER_FOLDER);
        if self.db.entries.iter().any(|x| x.folder == SCANNER_FOLDER && x.host == e.host) {
            self.toasts.info(tr!("Une fiche existe déjà pour {} dans « {SCANNER_FOLDER} »", d.ip, SCANNER_FOLDER = SCANNER_FOLDER));
            return;
        }
        let msg = tr!("Fiche {} {} créée dans « {SCANNER_FOLDER} »", e.protocol.label(), e.name, SCANNER_FOLDER = SCANNER_FOLDER);
        self.db.upsert(e);
        self.save();
        self.toasts.ok(msg);
    }

    fn apply(&mut self, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::Entry(d) => self.entry_from_device(&d),
                Act::MultiPing(h) => self.add_to_multiping(h, false),
                Act::AllPorts(ip) => self.scan_host_ports(&ip.to_string()),
                Act::Wake(mac) => {
                    self.tools.prefill_wol(mac);
                    self.open_tab(Tab::Tools);
                }
            }
        }
    }

    /// Accès aux deux outils de surveillance, en tête des « Outils réseau ».
    pub fn net_tool_cards(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let full = ui.available_width();
        let width = if full >= 560.0 { (full - theme::SPACE_ML) / 2.0 } else { full };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_ML, theme::SPACE_ML);
            if tool_card(ui, p, width, ic::NETWORK, tr!("Multi-ping"), tr!("Surveiller plusieurs hôtes en continu")) {
                self.open_multiping();
            }
            if tool_card(ui, p, width, ic::SEARCH, tr!("Scanner réseau"), tr!("Trouver les équipements et leurs ports ouverts")) {
                self.open_scanner();
            }
        });
        ui.add_space(theme::SPACE_XL);
    }

    fn ping_templates(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize, notify: &Notify) {
        let Some(Tab::MultiPing(st)) = self.tabs.get_mut(i) else { return };
        let list = &mut self.db.settings.ping_templates;
        let tip = |t: &PingTemplate| trn!("{} hôte(s), toutes les {} s", multiping::parse_hosts(&t.hosts).len(), t.interval_s);
        let items: Vec<_> = list.iter().map(|t| (t.name.clone(), tip(t))).collect();
        let msg = match template_bar(ui, p, &items, &mut st.template_name, true) {
            None => return,
            Some(Tpl::Load(k)) => return st.load(&list[k]),
            Some(Tpl::Run(k)) => {
                st.load(&list[k]);
                if self.demo {
                    self.toasts.info(tr!("Démo : aucun ping réel n'est envoyé"));
                } else {
                    st.start(notify.clone());
                    // Un modèle relancé pendant une pause repart vraiment.
                    st.monitor.set_paused(false);
                }
                return;
            }
            Some(Tpl::Delete(k)) => tr!("Modèle « {} » supprimé", list.remove(k).name),
            Some(Tpl::Update(_) | Tpl::Save(_)) if multiping::parse_hosts(&st.hosts_text).is_empty() => {
                return self.toasts.error(tr!("Ajoute au moins un hôte avant d'enregistrer"));
            }
            Some(Tpl::Update(k)) => {
                list[k] = st.template(list[k].name.clone());
                tr!("Modèle « {} » mis à jour", list[k].name)
            }
            Some(Tpl::Save(name)) => {
                let msg = tr!("Modèle « {name} » enregistré", name = name);
                save_template(list, st.template(name), |t| &t.name);
                msg
            }
        };
        self.save();
        self.toasts.ok(msg);
    }

    fn scan_templates(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize, notify: &Notify) {
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(i) else { return };
        let list = &mut self.db.settings.scan_templates;
        let items: Vec<_> = list.iter().map(|t| (t.name.clone(), tr!("{}\nPorts : {}", t.ranges, t.ports))).collect();
        let idle = st.scan.is_none() && st.resolving.is_none();
        let msg = match template_bar(ui, p, &items, &mut st.template_name, idle) {
            None => return,
            Some(Tpl::Load(k)) => return st.load(&list[k]),
            Some(Tpl::Run(k)) => {
                st.load(&list[k]);
                return st.launch(notify.clone());
            }
            Some(Tpl::Delete(k)) => tr!("Modèle « {} » supprimé", list.remove(k).name),
            Some(Tpl::Update(_) | Tpl::Save(_)) if netscan::parse_ranges(&st.ranges).is_err() || tools::parse_ports(&st.ports).is_err() => {
                return self.toasts.error(tr!("Corrige les plages ou les ports avant d'enregistrer"));
            }
            Some(Tpl::Update(k)) => {
                list[k] = st.template(list[k].name.clone());
                tr!("Modèle « {} » mis à jour", list[k].name)
            }
            Some(Tpl::Save(name)) => {
                let msg = tr!("Modèle « {name} » enregistré", name = name);
                save_template(list, st.template(name), |t| &t.name);
                msg
            }
        };
        self.save();
        self.toasts.ok(msg);
    }

    pub fn multiping_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let notify = notifier(ui.ctx());
        let selected = self.selected.and_then(|id| self.db.get(id)).cloned();
        let folder_hosts: Vec<String> = selected
            .as_ref()
            .map(|s| {
                let sub = format!("{}/", s.folder);
                self.db
                    .entries
                    .iter()
                    .filter(|e| e.folder == s.folder || (!s.folder.is_empty() && e.folder.starts_with(&sub)))
                    .map(|e| multiping::ping_target(&e.host))
                    .filter(|h| !h.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let demo = self.demo;

        ui.label(RichText::new(tr!("Multi-ping")).heading());
        ui.label(RichText::new(tr!("Ping ICMP de chaque hôte dans son propre fil, à intervalle régulier.")).color(p.muted));
        ui.add_space(theme::SPACE_L);
        self.ping_templates(ui, p, i, &notify);
        let Some(Tab::MultiPing(st)) = self.tabs.get_mut(i) else { return };
        let toasts = &mut self.toasts;

        let mut add: Vec<String> = Vec::new();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Hôtes (un par ligne : IP ou nom)")).strong());
                ui.add(
                    egui::TextEdit::multiline(&mut st.hosts_text)
                        .desired_rows(5)
                        .desired_width(330.0)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("192.168.1.1\nsrv-fichiers.lan"),
                );
            });
            ui.add_space(theme::SPACE_L);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Réglages")).strong());
                egui::Grid::new("mp-settings").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label(tr!("Intervalle"));
                    if ui.add(egui::DragValue::new(&mut st.interval_s).range(1..=3600).suffix(" s")).changed() {
                        st.monitor.set_interval(Duration::from_secs(st.interval_s as u64));
                    }
                    ui.end_row();
                    ui.label(tr!("Délai d'attente"));
                    if ui.add(egui::DragValue::new(&mut st.timeout_ms).range(100..=10_000).speed(10).suffix(" ms")).changed() {
                        st.monitor.set_timeout(Duration::from_millis(st.timeout_ms as u64));
                    }
                    ui.end_row();
                });
                ui.checkbox(&mut self.db.settings.ping_alerts, tr!("Me prévenir quand un hôte tombe ou revient")).on_hover_text(tr!(
                    "Notification de Windows, même quand Hublot est réduit. Trois pings perdus de suite comptent comme une panne."
                ));
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(tr!("Depuis le carnet")).strong());
                ui.horizontal_wrapped(|ui| {
                    let host = selected.as_ref().map(|e| multiping::ping_target(&e.host)).unwrap_or_default();
                    let name = selected.as_ref().map(|e| e.name.clone()).unwrap_or_default();
                    if ui
                        .add_enabled(
                            !host.is_empty(),
                            egui::Button::new(format!("+ {}", if name.is_empty() { tr!("Fiche sélectionnée").into() } else { name })),
                        )
                        .on_hover_text(tr!("Ajouter l'hôte de la fiche sélectionnée"))
                        .clicked()
                    {
                        add.push(host);
                    }
                    let folder = selected
                        .as_ref()
                        .map(|e| if e.folder.is_empty() { tr!("racine").to_string() } else { e.folder.replace('/', " › ") })
                        .unwrap_or_default();
                    if ui
                        .add_enabled(
                            !folder_hosts.is_empty(),
                            egui::Button::new(tr!("+ Dossier {folder} ({})", folder_hosts.len(), folder = folder)),
                        )
                        .on_hover_text(tr!("Ajouter toutes les fiches du dossier de la sélection (sous-dossiers compris)"))
                        .clicked()
                    {
                        add.extend(folder_hosts.iter().cloned());
                    }
                });
            });
        });
        if !add.is_empty() {
            match st.add_hosts(&add, notify.clone()) {
                0 => toasts.info(tr!("Déjà dans la liste")),
                n => toasts.ok(trn!("{n} hôte(s) ajouté(s)", n = n)),
            }
        }

        ui.add_space(theme::SPACE_M);
        let running = st.monitor.is_running();
        let paused = st.monitor.is_paused();
        ui.horizontal_wrapped(|ui| {
            let label = if running { tr!("Appliquer la liste") } else { tr!("Démarrer") };
            if theme::primary_button(ui, ic::PLAY, label).clicked() {
                if demo {
                    toasts.info(tr!("Démo : aucun ping réel n'est envoyé"));
                } else if multiping::parse_hosts(&st.hosts_text).is_empty() {
                    toasts.error(tr!("Ajoute au moins un hôte"));
                } else {
                    st.start(notify.clone());
                }
            }
            if running {
                let (g, l) = if paused { (ic::PLAY, tr!("Reprendre")) } else { (PAUSE, tr!("Pause")) };
                if theme::icon_button(ui, g, l).clicked() {
                    st.monitor.set_paused(!paused);
                }
                if theme::icon_button(ui, STOP, tr!("Arrêter")).clicked() {
                    st.monitor.stop();
                }
            }
            if theme::icon_button(ui, REFRESH, tr!("Réinitialiser les compteurs")).clicked() {
                st.monitor.reset();
            }
            if theme::icon_button(ui, SAVE, tr!("Exporter (CSV)")).clicked() {
                match save_csv("multi-ping.csv", multiping::stats_csv(&st.sorted())) {
                    Some(Ok(m)) => toasts.ok(m),
                    Some(Err(m)) => toasts.error(m),
                    None => {}
                }
            }
        });

        let rows = st.sorted();
        ui.add_space(theme::SPACE_M);
        let up = rows.iter().filter(|r| r.last_success == Some(true)).count();
        let down = rows.iter().filter(|r| r.last_success == Some(false)).count();
        let state = if running && paused {
            tr!("en pause")
        } else if running {
            tr!("en cours")
        } else {
            tr!("arrêtée")
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("{} hôtes", rows.len())).color(p.muted));
            ui.label(RichText::new(trn!("· {up} joignable(s)", up = up)).color(p.ok));
            ui.label(RichText::new(trn!("· {down} injoignable(s)", down = down)).color(if down > 0 { p.danger } else { p.muted }));
            ui.label(RichText::new(tr!("· surveillance {state}", state = state)).color(p.muted));
        });
        ui.add_space(theme::SPACE_S);
        if rows.is_empty() {
            ui.label(RichText::new(tr!("Saisis des hôtes ci-dessus puis « Démarrer ».")).color(p.muted));
            return;
        }
        if running && !paused {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }

        egui::ScrollArea::horizontal().id_salt("mp-table").show(ui, |ui| {
            egui::Grid::new("mp-grid").striped(true).spacing([12.0, 4.0]).min_row_height(24.0).show(ui, |ui| {
                for (col, label) in [
                    "",
                    tr!("Hôte"),
                    "IP",
                    tr!("Temps"),
                    "TTL",
                    tr!("Env."),
                    "OK",
                    tr!("Éch."),
                    tr!("% éch."),
                    tr!("Dern. succès"),
                    tr!("Dern. échec"),
                    tr!("Moy."),
                ]
                .iter()
                .enumerate()
                {
                    header(ui, p, if col == 0 { tr!("État") } else { label }, col, &mut st.sort);
                }
                ui.label(RichText::new(tr!("Courbe")).size(12.5).strong().color(p.muted));
                ui.end_row();
                for r in &rows {
                    let (color, tip) = match state_rank(r) {
                        0 => (p.ok, tr!("Joignable")),
                        1 => (p.warn, tr!("Instable : échecs récents")),
                        2 => (p.danger, tr!("Injoignable")),
                        _ => (p.muted, tr!("Pas encore pingé")),
                    };
                    pill(ui, color, r.error.as_deref().unwrap_or(tip));
                    ui.label(RichText::new(&r.host).strong());
                    mono(ui, p, r.ip.map(|i| i.to_string()));
                    mono(ui, p, r.last_rtt.map(|v| format!("{v} ms")));
                    mono(ui, p, r.ttl.map(|v| v.to_string()));
                    mono(ui, p, Some(r.sent.to_string()));
                    mono(ui, p, Some(r.ok.to_string()));
                    if r.failed > 0 {
                        ui.label(RichText::new(r.failed.to_string()).monospace().size(12.0).color(p.danger));
                    } else {
                        mono(ui, p, Some("0".into()));
                    }
                    let pct = r.fail_pct();
                    let pct_color = if pct >= 50.0 {
                        p.danger
                    } else if pct > 0.0 {
                        p.warn
                    } else {
                        p.text
                    };
                    ui.label(
                        RichText::new(tr!("{} %", hublot_core::lang::decimal(format!("{pct:.1}")))).monospace().size(12.0).color(pct_color),
                    );
                    mono(ui, p, r.last_ok.map(multiping::fmt_local_time));
                    mono(ui, p, r.last_fail.map(multiping::fmt_local_time));
                    mono(ui, p, r.avg().map(|a| format!("{a:.0} ms")));
                    sparkline(ui, p, &r.history);
                    ui.end_row();
                }
            });
        });
    }

    pub fn scanner_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let notify = notifier(ui.ctx());
        let mut acts: Vec<Act> = Vec::new();
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(i) else { return };
        st.poll(&notify);
        if st.scans.open {
            return self.scans_ui(ui, p, i);
        }
        let mut compare = false;

        ui.label(RichText::new(tr!("Scanner réseau")).heading());
        ui.label(
            RichText::new(tr!("Ping ICMP puis connexion TCP sur chaque port ; un équipement est trouvé s'il répond à l'un ou l'autre."))
                .color(p.muted),
        );
        ui.add_space(theme::SPACE_L);
        self.scan_templates(ui, p, i, &notify);
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(i) else { return };
        let toasts = &mut self.toasts;

        let scanning = st.scan.is_some();
        // Fenêtre étroite : les ports passent sous les plages au lieu d'être coupés.
        let side_by_side = ui.available_width() >= 280.0 + 16.0 + 420.0;
        let ports_w = if side_by_side { (ui.available_width() - 296.0).min(520.0) } else { ui.available_width().min(520.0) };
        let layout = if side_by_side { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::top_down(egui::Align::Min) };
        ui.with_layout(layout, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Plages d'adresses (une par ligne)")).strong());
                ui.add_enabled(
                    !scanning,
                    egui::TextEdit::multiline(&mut st.ranges)
                        .desired_rows(4)
                        .desired_width(280.0)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("192.168.1.0/24\n10.0.0.1-10.0.0.50\n10.0.0.1-50"),
                );
                if st.range_count.0 != st.ranges {
                    let plages = st.ranges.split(['\n', ',', ';']).filter(|p| !p.trim().is_empty()).count();
                    let n = netscan::parse_ranges(&st.ranges)
                        .map(|v| {
                            if plages > 1 {
                                tr!("{plages} plages, {} adresses", v.len(), plages = plages)
                            } else {
                                tr!("{} adresses", v.len())
                            }
                        })
                        .unwrap_or_default();
                    st.range_count = (st.ranges.clone(), n);
                }
                let count = st.range_count.1.clone();
                ui.label(RichText::new(tr!("{count}  ·  65 536 adresses au plus", count = count)).small().color(p.muted));
            });
            ui.add_space(theme::SPACE_L);
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Ports TCP")).strong());
                ui.add_enabled(
                    !scanning,
                    egui::TextEdit::singleline(&mut st.ports).desired_width(ports_w).font(egui::TextStyle::Monospace),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tr!("Préréglages")).color(p.muted));
                    for (name, list) in netscan::PRESETS {
                        let on = st.ports.trim() == list;
                        if ui
                            .add_enabled(!scanning, egui::Button::new(hublot_core::lang::tr(name)).small().selected(on))
                            .on_hover_text(list)
                            .clicked()
                        {
                            st.ports = list.to_string();
                        }
                    }
                });
                if tools::parse_ports(&st.ports).is_ok_and(|l| l.len() > netscan::LONG_LIST) {
                    let note =
                        tr!("Longue liste : Hublot cherche d'abord les équipements présents, puis teste tous ces ports sur chacun. \
                                Compte jusqu'à quelques minutes par équipement.");
                    ui.label(RichText::new(note).small().color(p.muted));
                }
                ui.add_space(theme::SPACE_S);
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr!("Délai par port"));
                    ui.add_enabled(!scanning, egui::DragValue::new(&mut st.timeout_ms).range(50..=5000).speed(10).suffix(" ms"));
                    ui.label(RichText::new(tr!("· {} fils en parallèle", netscan::THREADS)).color(p.muted));
                });
            });
        });

        ui.add_space(theme::SPACE_M);
        ui.horizontal_wrapped(|ui| {
            if scanning {
                if theme::icon_button(ui, STOP, tr!("Annuler")).clicked() {
                    if let Some(s) = &st.scan {
                        s.cancel();
                    }
                }
            } else if theme::primary_button(ui, ic::SEARCH, tr!("Lancer le scan")).clicked() {
                st.launch(notify.clone());
            }
            let export = egui::Button::new(theme::icon(SAVE, 13.0)).min_size(egui::vec2(32.0, 32.0));
            if theme::named(ui.add_enabled(!st.devices.is_empty(), export), tr!("Exporter (CSV)")).clicked() {
                match save_csv("scan-reseau.csv", netscan::devices_csv(&st.sorted())) {
                    Some(Ok(m)) => toasts.ok(m),
                    Some(Err(m)) => toasts.error(m),
                    None => {}
                }
            }
            if ui
                .add_enabled(!st.devices.is_empty(), egui::Button::new(tr!("Tout ajouter au multi-ping")).min_size(egui::vec2(0.0, 32.0)))
                .clicked()
            {
                acts.push(Act::MultiPing(st.sorted().iter().map(|d| d.ip.to_string()).collect()));
            }
            let save = egui::Button::new(tr!("Enregistrer ce scan")).min_size(egui::vec2(0.0, 32.0));
            if ui.add_enabled(st.coverage.is_some(), save).on_disabled_hover_text(tr!("Quand un scan sera allé au bout")).clicked() {
                st.scans.start_draft(st.finished_at);
            }
            let tip = tr!("Deux scans enregistrés : ce qui est apparu, a disparu ou a changé");
            compare = ui.add(egui::Button::new(tr!("Comparer…")).min_size(egui::vec2(0.0, 32.0))).on_hover_text(tip).clicked();
        });
        if let Some(e) = &st.error {
            ui.add_space(theme::SPACE_S);
            theme::error_text(ui, e);
        }

        ui.add_space(theme::SPACE_M);
        if let Some(scan) = &st.scan {
            let secs = scan.started.elapsed().as_secs();
            let (done, total, what) = match scan.deep_progress() {
                Some((n, tested, ports)) => (tested, ports, trn!("ports, sur {n} équipement(s)", n = n)),
                None => (scan.done(), scan.total, if st.one_host { tr!("ports") } else { tr!("adresses") }.to_string()),
            };
            let frac = if total == 0 { 1.0 } else { done as f32 / total as f32 };
            let text = trn!(
                "{done} / {total} {what} · {} trouvé(s) · {secs} s",
                st.devices.len(),
                done = done,
                total = total,
                what = what,
                secs = secs
            );
            ui.add(egui::ProgressBar::new(frac).desired_width(ui.available_width().min(720.0)).text(text));
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        } else if st.resolving.is_some() {
            ui.label(RichText::new(tr!("Recherche de l'adresse…")).color(p.muted));
        } else if let Some(s) = &st.summary {
            ui.label(RichText::new(s).color(p.muted));
        }
        ui.add_space(theme::SPACE_S);
        if st.devices.is_empty() {
            if !scanning {
                ui.label(RichText::new(tr!("Indique une plage et lance le scan.")).color(p.muted));
            }
        } else {
            device_table(ui, p, st, &mut acts);
        }
        self.apply(acts);
        self.scan_save_modal(ui.ctx(), p, i);
        if compare {
            self.open_scans();
        }
    }
}

/// Équipements trouvés et leurs actions.
fn device_table(ui: &mut egui::Ui, p: &Palette, st: &mut ScannerState, acts: &mut Vec<Act>) {
    let rows = st.sorted();
    egui::ScrollArea::horizontal().id_salt("scan-table").show(ui, |ui| {
        egui::Grid::new("scan-grid").striped(true).spacing([12.0, 4.0]).min_row_height(28.0).show(ui, |ui| {
            for (col, label) in ["IP", tr!("Nom"), "MAC", tr!("Fabricant"), tr!("Temps"), tr!("Ports ouverts")].iter().enumerate() {
                header(ui, p, label, col, &mut st.sort);
            }
            ui.label(RichText::new(tr!("Actions")).size(12.5).strong().color(p.muted));
            ui.label(RichText::new(tr!("Services")).size(12.5).strong().color(p.muted));
            ui.end_row();
            for d in &rows {
                ui.label(RichText::new(d.ip.to_string()).monospace().strong());
                match &d.name {
                    Some(n) => ui.label(n),
                    None => ui.label(RichText::new("—").color(p.muted)),
                };
                mono(ui, p, d.mac.as_ref().map(fmt_mac));
                match d.vendor {
                    Some(v) => ui.label(v),
                    None => ui.label(RichText::new("—").color(p.muted)),
                };
                mono(ui, p, d.rtt.map(|r| if r == 0 { "< 1 ms".into() } else { format!("{r} ms") }));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if d.open_ports.is_empty() {
                        ui.label(RichText::new(tr!("aucun")).color(p.muted));
                    }
                    for &port in &d.open_ports {
                        port_pill(ui, p, port, d.banner(port));
                    }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_S;
                    let proto = netscan::suggest_protocol(&d.open_ports).unwrap_or(hublot_core::Protocol::Rdp);
                    if theme::ghost_icon(
                        ui,
                        ic::ADD,
                        &tr!("Créer une fiche {} dans « {SCANNER_FOLDER} »", proto.label(), SCANNER_FOLDER = SCANNER_FOLDER),
                    )
                    .clicked()
                    {
                        acts.push(Act::Entry(d.clone()));
                    }
                    if theme::ghost_icon(ui, ic::NETWORK, tr!("Ajouter au multi-ping")).clicked() {
                        acts.push(Act::MultiPing(vec![d.ip.to_string()]));
                    }
                    if theme::ghost_icon(ui, ic::SEARCH, tr!("Tester les 65 535 ports de cet équipement")).clicked() {
                        acts.push(Act::AllPorts(d.ip));
                    }
                    if let Some(mac) = &d.mac {
                        if theme::ghost_icon(ui, "\u{E7E8}", tr!("Préparer un réveil à distance (Wake-on-LAN)")).clicked() {
                            acts.push(Act::Wake(fmt_mac(mac)));
                        }
                    }
                });
                let banners = d.banners.iter().map(|(port, b)| tr!("{port} : {b}", port = port, b = b)).collect::<Vec<_>>();
                match banners.first() {
                    None => ui.label(RichText::new("—").color(p.muted)),
                    Some(first) => {
                        let more = if banners.len() > 1 { format!("  +{}", banners.len() - 1) } else { String::new() };
                        let short: String = first.chars().take(40).collect();
                        ui.label(RichText::new(format!("{short}{more}")).size(12.5)).on_hover_text(banners.join("\n"))
                    }
                };
                ui.end_row();
            }
        });
    });
}

/// Grande carte cliquable vers un outil.
fn tool_card(ui: &mut egui::Ui, p: &Palette, width: f32, glyph: &str, title: &str, sub: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 68.0), Sense::click());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let (fill, line) = if resp.hovered() { (p.raised, p.accent) } else { (p.surface, p.border) };
    painter.rect(rect, CornerRadius::same(8), fill, Stroke::new(1.0, line), egui::StrokeKind::Inside);
    let badge = egui::Rect::from_center_size(egui::pos2(rect.left() + 36.0, rect.center().y), egui::vec2(40.0, 40.0));
    painter.rect_filled(badge, CornerRadius::same(8), p.accent_soft);
    let icons = egui::FontId::new(18.0, egui::FontFamily::Name("icons".into()));
    painter.text(badge.center(), egui::Align2::CENTER_CENTER, glyph, icons, p.accent);
    let x = badge.right() + 14.0;
    let bold = egui::FontId::new(15.0, theme::semibold());
    let room = rect.right() - theme::SPACE_M - x;
    let line = |y: f32, text: &str, font, color| {
        theme::text_elided(&painter, egui::pos2(x, rect.center().y + y), egui::Align2::LEFT_CENTER, text, font, color, room);
    };
    line(-10.0, title, bold, p.text);
    line(11.0, sub, egui::FontId::proportional(13.0), p.muted);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    resp.on_hover_text(sub).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Pastille d'un port ouvert, colorée selon le protocole de connexion.
fn port_pill(ui: &mut egui::Ui, p: &Palette, port: u16, banner: Option<&str>) {
    use hublot_core::Protocol as P;
    let color = match port {
        3389 => theme::protocol_color(p, P::Rdp),
        22 => theme::protocol_color(p, P::Ssh),
        80 | 443 | 8080 | 8443 => theme::protocol_color(p, P::Web),
        5900 => theme::protocol_color(p, P::Vnc),
        5985 | 5986 => theme::protocol_color(p, P::PowerShell),
        _ => p.muted,
    };
    let r = egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(port.to_string()).monospace().size(12.0).color(if color == p.muted { p.text } else { color }));
        })
        .response;
    let tip: Vec<&str> = netscan::service(port).into_iter().chain(banner).collect();
    if !tip.is_empty() {
        r.on_hover_text(tip.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn couverture_apres_tous_les_ports_d_un_hote() {
        let some = |r: &str, p: &str| Some((r.to_string(), p.to_string()));
        let ip = Ipv4Addr::new(10, 0, 0, 9);
        assert_eq!(covered_with(None, true, ip), some("10.0.0.9", "1-65535"));
        // Équipements d'un scan annulé : on ne sait pas ce qui a été couvert.
        assert_eq!(covered_with(None, false, ip), None);
        assert_eq!(covered_with(some("10.0.0.0/24", "22"), false, ip), some("10.0.0.0/24", "22"));
        assert_eq!(covered_with(some("10.0.1.0/24", "22"), false, ip), some("10.0.1.0/24\n10.0.0.9", "22"));
    }

    /// Seul un scan allé au bout peut être enregistré.
    #[test]
    fn scan_annule_non_enregistrable() {
        let mut st = ScannerState { ranges: "127.0.0.1".into(), timeout_ms: 50, ..ScannerState::new(false) };
        let quiet: Notify = Arc::new(|| {});
        for cancel in [true, false] {
            st.ports = "9".into();
            st.launch(quiet.clone());
            assert_eq!(st.coverage, None);
            if cancel {
                st.scan.as_ref().unwrap().cancel();
            }
            // Le champ modifié pendant le scan ne change pas ce qui a été couvert.
            st.ports = "10".into();
            while st.scan.is_some() {
                std::thread::sleep(Duration::from_millis(5));
                st.poll(&quiet);
            }
            assert_eq!(st.coverage.is_some(), !cancel);
            assert!(cancel || st.finished_at > 0);
        }
        assert_eq!(st.coverage.unwrap().1, "9");
    }
}
