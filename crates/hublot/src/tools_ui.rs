//! Onglet « Outils réseau » : les opérations réseau tournent dans un thread
//! pour ne jamais bloquer l'interface.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::lang::tr;
use hublot_core::tools::{self, PasswordSpec, Subnet};

use crate::netprofile_ui::{self, NetState};
use crate::settings_ui::{block, page_with_rail, rail_item, rail_width, PAGE_W, RAIL_MAX, RAIL_W};
use crate::theme::{self, ic, Palette};
use crate::trace_ui::TraceView;

#[derive(Default, PartialEq, Clone, Copy)]
enum Tab {
    #[default]
    Ping,
    Trace,
    Ports,
    Dns,
    Wol,
    Subnet,
    Net,
    Password,
}

impl Tab {
    /// Icône, nom et utilité de l'outil.
    const ALL: [(Tab, &'static str, &'static str, &'static str); 8] = [
        (Tab::Ping, ic::NETWORK, "Ping", msg!("Quatre pings vers un hôte, avec le temps de réponse.")),
        (Tab::Trace, ic::FORWARD, "Traceroute", msg!("Les routeurs traversés jusqu'à un hôte, saut par saut.")),
        (Tab::Ports, ic::CHECK, msg!("Ports"), msg!("Vérifie si des ports TCP répondent sur un hôte.")),
        (Tab::Dns, ic::GLOBE, "DNS", msg!("Adresses IP derrière un nom.")),
        (Tab::Wol, ic::PLAY, "Wake-on-LAN", msg!("Allume à distance une machine du réseau local.")),
        (Tab::Subnet, ic::BOARD, msg!("Sous-réseau"), msg!("Masque, plage et nombre d'hôtes d'une adresse.")),
        (
            Tab::Net,
            netprofile_ui::GLYPH,
            msg!("Profils réseau"),
            msg!("Change l'adresse, la passerelle et les DNS d'une carte en un clic."),
        ),
        (Tab::Password, ic::KEY, msg!("Mot de passe"), msg!("Génère un mot de passe aléatoire, sans l'enregistrer.")),
    ];
}

/// Résultat affiché sous l'outil.
#[derive(Clone)]
enum Out {
    Running,
    Error(String),
    Text(String),
    Ports(Vec<(u16, bool)>),
    Ips(Vec<String>),
}

/// Résultat d'une tâche de fond, partagé avec le thread qui la calcule.
type Job = Arc<Mutex<Option<Out>>>;

/// Lance une tâche. La précédente, si elle tourne encore, écrira dans le vide.
fn run(ctx: &egui::Context, slot: &mut Job, f: impl FnOnce() -> anyhow::Result<Out> + Send + 'static) {
    *slot = Arc::new(Mutex::new(Some(Out::Running)));
    let job = slot.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let out = f().unwrap_or_else(|e| Out::Error(format!("{e:#}")));
        *job.lock().unwrap() = Some(out);
        ctx.request_repaint();
    });
}

fn dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn show_job(ui: &mut egui::Ui, p: &Palette, job: &Job) {
    let Some(out) = job.lock().unwrap().clone() else { return };
    let title = match &out {
        Out::Ports(l) => trn!("{} port(s) ouvert(s) sur {}", l.iter().filter(|(_, open)| *open).count(), l.len()),
        _ => tr!("Résultat").into(),
    };
    block(ui, p, &title, "", |ui| match &out {
        Out::Running => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr!("En cours…")).color(p.muted));
            });
        }
        Out::Error(e) => {
            theme::error_text(ui, e);
        }
        Out::Text(t) => {
            // Une réponse par ligne, après le titre et jusqu'à la ligne vide : le texte change avec la langue.
            let answers = t.lines().position(str::is_empty).unwrap_or(0);
            for (i, line) in t.lines().enumerate() {
                let color = (1..answers).contains(&i).then(|| if line == tr!("Pas de réponse\n").trim() { p.danger } else { p.ok });
                ui.horizontal(|ui| {
                    if let Some(c) = color {
                        dot(ui, c);
                    }
                    ui.monospace(line);
                });
            }
        }
        Out::Ports(list) => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_M, theme::SPACE_M);
                for (port, open) in list {
                    let (color, text) = if *open { (p.ok, p.text) } else { (p.border, p.muted) };
                    egui::Frame::new()
                        .stroke(Stroke::new(1.0, color))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| ui.label(RichText::new(port.to_string()).monospace().color(text)))
                        .response
                        .on_hover_text(if *open { tr!("Ouvert") } else { tr!("Fermé ou filtré") });
                }
            });
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("Encadré vert : ouvert. Gris : fermé ou filtré.")).small().color(p.muted));
        }
        Out::Ips(list) => {
            for ip in list {
                ui.horizontal(|ui| {
                    ui.monospace(ip);
                    if theme::ghost_icon(ui, ic::COPY, tr!("Copier l'adresse")).clicked() {
                        ui.ctx().copy_text(ip.clone());
                    }
                });
            }
        }
    });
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
    /// Message sous l'outil ; `false` = erreur.
    note: Option<(bool, String)>,
    pub net: NetState,
    pub(crate) trace: TraceView,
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
            note: None,
            net: NetState::default(),
            trace: TraceView::default(),
        }
    }
}

/// Champ de saisie étiqueté ; `true` quand on valide avec Entrée.
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) -> bool {
    ui.label(label);
    let width = ui.available_width().clamp(140.0, 380.0);
    let r = ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(width));
    ui.end_row();
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn fields(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    let enter = egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]).show(ui, add).inner;
    ui.add_space(theme::SPACE_M);
    enter
}

/// Largeur du menu de la page.
fn menu_width(ui: &egui::Ui) -> f32 {
    rail_width(ui, Tab::ALL.iter().map(|t| tr(t.2))).clamp(RAIL_W, RAIL_MAX)
}

/// Largeur utile de la page : un bloc et ses marges, plus le menu quand elle le montre.
pub fn page_width(ui: &egui::Ui, menu: bool) -> f32 {
    if menu {
        page_with_rail(ui, menu_width(ui))
    } else {
        PAGE_W + 34.0
    }
}

const HOST_HINT: &str = msg!("192.168.1.1 ou srv-fichiers.lan");

impl ToolsState {
    /// Préremplit l'hôte (depuis une fiche) et ouvre l'outil voulu.
    pub fn prefill_host(&mut self, host: &str) {
        self.host = host.to_string();
        self.select(Tab::Ping);
    }

    /// Ouvre le traceroute vers `host` ; la mesure part au prochain dessin.
    pub fn trace_to(&mut self, host: &str) {
        self.host = host.to_string();
        self.select(Tab::Trace);
        self.trace.pending = true;
    }

    /// Arrête la mesure en cours (outil quitté, onglet fermé) : ses fils se terminent.
    pub fn stop_trace(&mut self) {
        self.trace.stop();
    }

    /// Icône, nom et utilité de chaque outil, pour le volet de gauche.
    pub fn list() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
        Tab::ALL.into_iter().map(|(_, glyph, name, tip)| (glyph, tr(name), tr(tip)))
    }

    /// Rang de l'outil affiché dans [`ToolsState::list`].
    pub fn current(&self) -> usize {
        Tab::ALL.iter().position(|t| t.0 == self.tab).unwrap_or(0)
    }

    pub fn open(&mut self, i: usize) {
        if let Some(t) = Tab::ALL.get(i).filter(|t| t.0 != self.tab) {
            self.select(t.0);
        }
    }

    /// Prépare un Wake-on-LAN pour une machine vue par le scanner.
    pub fn prefill_wol(&mut self, mac: String) {
        self.mac = mac;
        self.select(Tab::Wol);
    }

    /// Résultat fictif, pour les captures.
    pub fn show_example(&mut self) {
        self.host = "srv-ad01.armateur.lan".into();
        self.tab = Tab::Ports;
        let list = [(22, false), (80, false), (443, true), (445, true), (3389, true), (5985, true)];
        self.job = Arc::new(Mutex::new(Some(Out::Ports(list.to_vec()))));
    }

    /// Profils réseau avec des cartes fictives, pour les captures.
    pub fn show_net(&mut self, which: &str, settings: &hublot_core::Settings) {
        self.select(Tab::Net);
        self.net.show_example(which, settings);
    }

    fn select(&mut self, tab: Tab) {
        self.stop_trace();
        self.trace = TraceView::default();
        self.tab = tab;
        self.job = Job::default();
        self.note = None;
    }

    /// Contenu de l'onglet « Outils réseau » ; `true` si le carnet est à enregistrer.
    /// Sans `menu`, le volet « Outils » à gauche sert à choisir l'outil.
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &mut hublot_core::Settings, demo: bool, menu: bool) -> bool {
        if !menu {
            return self.tool(ui, p, settings, demo);
        }
        if ui.available_width() >= 620.0 {
            ui.horizontal_top(|ui| {
                let width = menu_width(ui);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    self.rail(ui, p, width);
                });
                ui.add_space(theme::SPACE_L);
                ui.vertical(|ui| self.tool(ui, p, settings, demo)).inner
            })
            .inner
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_S, theme::SPACE_S);
                self.rail(ui, p, 142.0);
            });
            ui.add_space(theme::SPACE_L);
            self.tool(ui, p, settings, demo)
        }
    }

    fn rail(&mut self, ui: &mut egui::Ui, p: &Palette, width: f32) {
        for (t, glyph, label, _) in Tab::ALL {
            if rail_item(ui, p, glyph, tr(label), self.tab == t, width) {
                self.select(t);
            }
        }
    }

    fn tool(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &mut hublot_core::Settings, demo: bool) -> bool {
        if self.tab == Tab::Net {
            return self.net.ui(ui, p, settings, demo);
        }
        let Some((tab, _, title, hint)) = Tab::ALL.into_iter().find(|t| t.0 == self.tab) else { return false };
        block(ui, p, tr(title), tr(hint), |ui| {
            match tab {
                Tab::Ping => self.ping(ui),
                Tab::Trace => self.traceroute(ui, demo),
                Tab::Ports => self.ports(ui),
                Tab::Dns => self.dns(ui),
                Tab::Wol => self.wol(ui),
                Tab::Subnet => self.subnet(ui, p),
                Tab::Password => self.password(ui, p),
                Tab::Net => {}
            }
            if let Some((ok, text)) = &self.note {
                ui.add_space(theme::SPACE_S);
                ui.label(RichText::new(text).color(if *ok { p.ok } else { p.danger }));
            }
        });
        if tab == Tab::Trace {
            self.trace.results(ui, p, &mut self.note);
        }
        show_job(ui, p, &self.job);
        false
    }

    /// Bouton principal de l'outil, actif quand un hôte est indiqué.
    fn go(&self, ui: &mut egui::Ui, glyph: &str, label: &str, enter: bool) -> bool {
        let ready = !self.host.trim().is_empty();
        let clicked = ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, glyph, label)).inner.clicked();
        ready && (clicked || enter)
    }

    fn ping(&mut self, ui: &mut egui::Ui) {
        let enter = fields(ui, "ping", |ui| field(ui, tr!("Hôte"), &mut self.host, tr(HOST_HINT)));
        if self.go(ui, ic::PLAY, tr!("Envoyer 4 pings"), enter) {
            let host = self.host.trim().to_string();
            run(ui.ctx(), &mut self.job, move || tools::ping(&host, 4).map(Out::Text));
        }
    }

    fn traceroute(&mut self, ui: &mut egui::Ui, demo: bool) {
        if demo && self.trace.is_empty() {
            if self.host.trim().is_empty() {
                self.host = "srv-ad01.armateur.lan".into();
            }
            self.trace.show_example(self.host.trim());
        }
        let enter = fields(ui, "trace", |ui| field(ui, tr!("Hôte"), &mut self.host, tr(HOST_HINT)));
        let asked = ui
            .horizontal_wrapped(|ui| {
                let asked = self.go(ui, ic::PLAY, tr!("Tracer la route"), enter);
                if self.trace.running() && theme::icon_button(ui, crate::trace_ui::STOP, tr!("Arrêter")).clicked() {
                    self.stop_trace();
                }
                asked
            })
            .inner;
        if std::mem::take(&mut self.trace.pending) && !self.host.trim().is_empty() || asked {
            self.note = None;
            self.trace.start(self.host.trim(), demo, ui.ctx());
        }
        self.trace.poll();
    }

    fn ports(&mut self, ui: &mut egui::Ui) {
        let enter = fields(ui, "ports", |ui| {
            let a = field(ui, tr!("Hôte"), &mut self.host, tr(HOST_HINT));
            field(ui, tr!("Ports"), &mut self.ports, "22, 80, 8000-8010") || a
        });
        if self.go(ui, ic::PLAY, tr!("Tester les ports"), enter) {
            let host = self.host.trim().to_string();
            let spec = self.ports.clone();
            run(ui.ctx(), &mut self.job, move || {
                let list = tools::parse_ports(&spec)?;
                tools::check_ports(&host, &list, Duration::from_millis(800)).map(Out::Ports)
            });
        }
    }

    fn dns(&mut self, ui: &mut egui::Ui) {
        let enter = fields(ui, "dns", |ui| field(ui, tr!("Nom"), &mut self.host, "srv-fichiers.lan"));
        if self.go(ui, ic::SEARCH, tr!("Chercher l'adresse"), enter) {
            let host = self.host.trim().to_string();
            run(ui.ctx(), &mut self.job, move || Ok(Out::Ips(tools::resolve(&host)?.iter().map(|ip| ip.to_string()).collect())));
        }
    }

    fn wol(&mut self, ui: &mut egui::Ui) {
        let enter = fields(ui, "wol", |ui| {
            let a = field(ui, tr!("Adresse MAC"), &mut self.mac, "00-15-5D-0A-10-0A");
            field(ui, tr!("Diffusion"), &mut self.broadcast, "255.255.255.255") || a
        });
        let ready = !self.mac.trim().is_empty();
        let clicked = ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, ic::PLAY, tr!("Réveiller"))).inner.clicked();
        if ready && (clicked || enter) {
            self.note = Some(match self.broadcast.trim().parse::<Ipv4Addr>() {
                Ok(b) => match tools::wake_on_lan(&self.mac, b) {
                    Ok(()) => (true, tr!("Signal de réveil envoyé à {}", self.mac.trim())),
                    Err(e) => (false, format!("{e:#}")),
                },
                Err(_) => (false, tr!("Adresse de diffusion invalide").into()),
            });
        }
    }

    fn subnet(&mut self, ui: &mut egui::Ui, p: &Palette) {
        fields(ui, "subnet-in", |ui| field(ui, tr!("Adresse et masque"), &mut self.cidr, "192.168.1.0/24"));
        match Subnet::parse(&self.cidr) {
            Ok(s) => {
                egui::Grid::new("subnet").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    for (k, v) in [
                        (tr!("Réseau"), format!("{}/{}", s.network, s.prefix)),
                        (tr!("Masque"), s.mask.to_string()),
                        (tr!("Première adresse"), s.first.to_string()),
                        (tr!("Dernière adresse"), s.last.to_string()),
                        (tr!("Diffusion"), s.broadcast.to_string()),
                        (tr!("Hôtes utilisables"), s.hosts.to_string()),
                    ] {
                        ui.label(RichText::new(k).color(p.muted));
                        ui.monospace(v);
                        ui.end_row();
                    }
                });
            }
            Err(e) => {
                theme::error_text(ui, format!("{e:#}"));
            }
        }
    }

    fn password(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let s = &mut self.pw_spec;
        ui.add(egui::Slider::new(&mut s.length, 8..=64).text(tr!("caractères")));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.upper, "A-Z");
            ui.checkbox(&mut s.lower, "a-z");
            ui.checkbox(&mut s.digits, "0-9");
            let symbols = ui.checkbox(&mut s.symbols, "!@#");
            symbols.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, s.symbols, tr!("Symboles !@#")));
            ui.checkbox(&mut s.no_ambiguous, tr!("sans 0/O ni 1/l"));
        });
        ui.add_space(theme::SPACE_M);
        if !self.password.is_empty() {
            egui::Frame::new()
                .fill(p.raised)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| ui.add(egui::Label::new(RichText::new(&self.password).monospace().size(15.0)).wrap()));
            ui.add_space(theme::SPACE_M);
        }
        ui.horizontal(|ui| {
            if theme::primary_button(ui, ic::REFRESH, tr!("Générer")).clicked() {
                self.note = None;
                match tools::generate_password(s) {
                    Ok(p) => self.password = p,
                    Err(e) => self.note = Some((false, format!("{e:#}"))),
                }
            }
            if !self.password.is_empty() && theme::icon_button(ui, ic::COPY, tr!("Copier")).clicked() {
                ui.ctx().copy_text(self.password.clone());
                self.note = Some((true, tr!("Copié").into()));
            }
        });
    }
}
