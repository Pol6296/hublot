//! Onglet « Outils réseau » : les opérations réseau tournent dans un thread
//! pour ne jamais bloquer l'interface.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use hublot_core::tools::{self, PasswordSpec, Subnet};

#[derive(Default, PartialEq, Clone, Copy)]
enum Tab {
    #[default]
    Ping,
    Ports,
    Dns,
    Wol,
    Subnet,
    Password,
}

/// Résultat d'une tâche de fond, partagé avec le thread qui la calcule.
type Job = Arc<Mutex<Option<String>>>;

/// Lance une tâche. La précédente, si elle tourne encore, écrira dans le vide.
fn run(ctx: &egui::Context, slot: &mut Job, f: impl FnOnce() -> String + Send + 'static) {
    *slot = Arc::new(Mutex::new(Some("…".into())));
    let job = slot.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let out = f();
        *job.lock().unwrap() = Some(out);
        ctx.request_repaint();
    });
}

fn show_job(ui: &mut egui::Ui, job: &Job) {
    if let Some(out) = job.lock().unwrap().as_ref() {
        ui.separator();
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            ui.monospace(out);
        });
    }
}

pub struct ToolsState {
    tab: Tab,
    host: String,
    ports: String,
    mac: String,
    broadcast: String,
    cidr: String,
    pw_spec: PasswordSpec,
    password: String,
    job: Job,
    note: String,
}

impl Default for ToolsState {
    fn default() -> Self {
        Self {
            tab: Tab::default(),
            host: String::new(),
            ports: "22, 80, 443, 445, 3389, 5985".into(),
            mac: String::new(),
            broadcast: "255.255.255.255".into(),
            cidr: "192.168.1.0/24".into(),
            pw_spec: PasswordSpec::default(),
            password: String::new(),
            job: Job::default(),
            note: String::new(),
        }
    }
}

impl ToolsState {
    /// Préremplit l'hôte (depuis une fiche) et ouvre l'outil voulu.
    pub fn prefill_host(&mut self, host: &str) {
        self.host = host.to_string();
        self.tab = Tab::Ping;
        self.job = Job::default();
    }

    /// Prépare un Wake-on-LAN pour une machine vue par le scanner.
    pub fn prefill_wol(&mut self, mac: String) {
        self.mac = mac;
        self.tab = Tab::Wol;
        self.note.clear();
        self.job = Job::default();
    }

    /// Contenu de l'onglet « Outils réseau ».
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (t, label) in [
                (Tab::Ping, "Ping"),
                (Tab::Ports, "Ports"),
                (Tab::Dns, "DNS"),
                (Tab::Wol, "Wake-on-LAN"),
                (Tab::Subnet, "Sous-réseau"),
                (Tab::Password, "Mot de passe"),
            ] {
                if ui.selectable_value(&mut self.tab, t, label).clicked() {
                    self.job = Job::default();
                    self.note.clear();
                }
            }
        });
        ui.separator();
        match self.tab {
            Tab::Ping => self.ping(ui),
            Tab::Ports => self.ports(ui),
            Tab::Dns => self.dns(ui),
            Tab::Wol => self.wol(ui),
            Tab::Subnet => self.subnet(ui),
            Tab::Password => self.password(ui),
        }
        if !self.note.is_empty() {
            ui.label(&self.note);
        }
    }

    fn host_field(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label("Hôte :");
        let r = ui.text_edit_singleline(&mut self.host);
        r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
    }

    fn ping(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let enter = self.host_field(ui);
            if (ui.button("Ping").clicked() || enter) && !self.host.is_empty() {
                let host = self.host.clone();
                run(ui.ctx(), &mut self.job, move || tools::ping(&host, 4).unwrap_or_else(|e| format!("{e:#}")));
            }
        });
        show_job(ui, &self.job);
    }

    fn ports(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.host_field(ui);
        });
        ui.horizontal(|ui| {
            ui.label("Ports :");
            ui.text_edit_singleline(&mut self.ports);
            if ui.button("Tester").clicked() && !self.host.is_empty() {
                let host = self.host.clone();
                let spec = self.ports.clone();
                run(ui.ctx(), &mut self.job, move || {
                    let res = tools::parse_ports(&spec).and_then(|p| tools::check_ports(&host, &p, Duration::from_millis(800)));
                    match res {
                        Ok(list) => list
                            .iter()
                            .map(|(p, ok)| format!("{p:>5}  {}", if *ok { "ouvert" } else { "fermé / filtré" }))
                            .collect::<Vec<_>>()
                            .join("\n"),
                        Err(e) => format!("{e:#}"),
                    }
                });
            }
        });
        show_job(ui, &self.job);
    }

    fn dns(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let enter = self.host_field(ui);
            if (ui.button("Résoudre").clicked() || enter) && !self.host.is_empty() {
                let host = self.host.clone();
                run(ui.ctx(), &mut self.job, move || match tools::resolve(&host) {
                    Ok(ips) => ips.iter().map(|ip| ip.to_string()).collect::<Vec<_>>().join("\n"),
                    Err(e) => format!("{e:#}"),
                });
            }
        });
        show_job(ui, &self.job);
    }

    fn wol(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("wol").num_columns(2).show(ui, |ui| {
            ui.label("Adresse MAC :");
            ui.text_edit_singleline(&mut self.mac);
            ui.end_row();
            ui.label("Broadcast :");
            ui.text_edit_singleline(&mut self.broadcast);
            ui.end_row();
        });
        if ui.button("Réveiller").clicked() {
            self.note = match self.broadcast.trim().parse::<Ipv4Addr>() {
                Ok(b) => match tools::wake_on_lan(&self.mac, b) {
                    Ok(()) => format!("Paquet magique envoyé à {}", self.mac),
                    Err(e) => format!("{e:#}"),
                },
                Err(_) => "Adresse de broadcast invalide".into(),
            };
        }
    }

    fn subnet(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Adresse/masque :");
            ui.text_edit_singleline(&mut self.cidr);
        });
        match Subnet::parse(&self.cidr) {
            Ok(s) => {
                egui::Grid::new("subnet").num_columns(2).striped(true).show(ui, |ui| {
                    for (k, v) in [
                        ("Réseau", format!("{}/{}", s.network, s.prefix)),
                        ("Masque", s.mask.to_string()),
                        ("Première adresse", s.first.to_string()),
                        ("Dernière adresse", s.last.to_string()),
                        ("Broadcast", s.broadcast.to_string()),
                        ("Hôtes utilisables", s.hosts.to_string()),
                    ] {
                        ui.label(k);
                        ui.monospace(v);
                        ui.end_row();
                    }
                });
            }
            Err(e) => {
                ui.label(format!("{e:#}"));
            }
        }
    }

    fn password(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.pw_spec;
        ui.add(egui::Slider::new(&mut s.length, 8..=64).text("longueur"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.upper, "A-Z");
            ui.checkbox(&mut s.lower, "a-z");
            ui.checkbox(&mut s.digits, "0-9");
            ui.checkbox(&mut s.symbols, "!@#");
            ui.checkbox(&mut s.no_ambiguous, "sans ambigus");
        });
        ui.horizontal(|ui| {
            if ui.button("Générer").clicked() {
                match tools::generate_password(s) {
                    Ok(p) => self.password = p,
                    Err(e) => self.note = format!("{e:#}"),
                }
            }
            if ui.button("Copier").clicked() && !self.password.is_empty() {
                ui.ctx().copy_text(self.password.clone());
                self.note = "Copié".into();
            }
        });
        ui.monospace(&self.password);
    }
}
