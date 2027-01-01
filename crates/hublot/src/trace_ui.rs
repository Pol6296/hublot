//! Outil « Traceroute » des Outils réseau : la route vers un hôte, saut par saut.
//! La mesure tourne dans ses fils (`hublot_core::trace`) ; l'écran ne fait que lire.

use std::net::IpAddr;
use std::sync::mpsc::TryRecvError;
use std::sync::Arc;

use eframe::egui::{self, RichText};
use hublot_core::icmp::HopState;
use hublot_core::multiping::ping_target;
use hublot_core::trace::{self, End, Event, Row, Trace};
use hublot_core::{Entry, Protocol};

use crate::settings_ui::block;
use crate::theme::{self, ic, Palette};

pub const STOP: &str = "\u{E71A}";

/// Hôte d'une fiche à tracer ; vide pour un profil VPN ou un port série.
pub fn target(e: &Entry) -> String {
    match e.protocol {
        Protocol::OpenVpn | Protocol::Serial => String::new(),
        _ => ping_target(&e.host),
    }
}

#[derive(Default)]
pub struct TraceView {
    /// Gardée après la fin tant que des noms peuvent arriver ; la lâcher l'arrête.
    pub(crate) trace: Option<Trace>,
    host: String,
    ip: Option<IpAddr>,
    rows: Vec<Row>,
    end: Option<Result<End, String>>,
    /// Demandée de l'extérieur : lancée au prochain dessin.
    pub pending: bool,
}

impl TraceView {
    pub fn is_empty(&self) -> bool {
        self.host.is_empty()
    }

    pub fn running(&self) -> bool {
        self.trace.is_some() && self.end.is_none()
    }

    pub fn start(&mut self, host: &str, demo: bool, ctx: &egui::Context) {
        if demo {
            // Aucun paquet en démonstration.
            return self.show_example(host);
        }
        let ctx = ctx.clone();
        *self = Self { host: host.into(), ..Default::default() };
        self.trace = Some(Trace::start(host.into(), Arc::new(move || ctx.request_repaint())));
    }

    /// Arrête la mesure ; les sauts déjà mesurés restent affichés.
    pub fn stop(&mut self) {
        if self.running() {
            self.end = Some(Ok(End::Stopped));
        }
        self.trace = None;
    }

    pub fn poll(&mut self) {
        while let Some(t) = &self.trace {
            match t.rx.try_recv() {
                Ok(Event::Target(ip)) => self.ip = Some(ip),
                Ok(Event::Row(row)) => {
                    let name = self.rows.iter().find(|r| r.addr == row.addr).and_then(|r| r.name.clone());
                    let row = Row { name, ..row };
                    match self.rows.iter_mut().find(|r| r.ttl == row.ttl) {
                        Some(r) => *r = row,
                        None => self.rows.push(row),
                    }
                }
                Ok(Event::Name(ip, name)) => {
                    self.rows.iter_mut().filter(|r| r.addr == Some(ip)).for_each(|r| r.name = Some(name.clone()));
                }
                Ok(Event::End(end)) => self.end = Some(end),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.stop(),
            }
        }
    }

    /// Route fictive, pour la démonstration et les captures.
    pub fn show_example(&mut self, host: &str) {
        let row = |ttl: u8, addr: &str, name: &str, times: [Option<u32>; 3], state| Row {
            ttl,
            addr: addr.parse().ok(),
            name: (!name.is_empty()).then(|| name.into()),
            times,
            sent: 3,
            state,
        };
        let transit = Some(HopState::Transit);
        let rows = vec![
            row(1, "192.168.10.1", "passerelle.armateur.lan", [Some(1), Some(1), Some(0)], transit),
            row(2, "10.255.0.1", "", [Some(8), Some(7), Some(9)], transit),
            row(3, "", "", [None; 3], None),
            row(4, "10.255.4.17", "coeur.operateur.example", [Some(14), None, Some(13)], transit),
            row(5, "10.20.0.10", "srv-ad01.armateur.lan", [Some(16), Some(15), Some(16)], Some(HopState::Reached)),
        ];
        *self = Self { host: host.into(), ip: "10.20.0.10".parse().ok(), rows, end: Some(Ok(End::Reached)), ..Default::default() };
    }

    fn summary(&self) -> Option<(bool, String)> {
        Some(match self.end.as_ref()? {
            Err(e) => (false, e.clone()),
            Ok(End::Reached) => (true, trn!("Destination atteinte en {n} saut(s).", n = self.rows.len())),
            Ok(End::Unreachable(why)) => (
                false,
                tr!("Destination injoignable : {why}. Vérifie qu'elle est allumée et que la route existe.", why = trace::reason(*why)),
            ),
            Ok(End::Loop { addr, first, again }) => (
                false,
                tr!(
                    "Boucle de routage : {addr}, vu au saut {first}, revient au saut {again}. Préviens qui gère ce routeur.",
                    addr = addr,
                    first = first,
                    again = again
                ),
            ),
            Ok(End::MaxHops) => (
                false,
                tr!("Destination non atteinte en {max} sauts. Elle ignore peut-être le ping : teste ses ports.", max = trace::MAX_HOPS),
            ),
            Ok(End::Stopped) => (false, tr!("Mesure arrêtée avant la fin.").into()),
        })
    }

    pub fn results(&mut self, ui: &mut egui::Ui, p: &Palette, note: &mut Option<(bool, String)>) {
        if self.is_empty() {
            return;
        }
        let ip = self.ip.map(|i| i.to_string()).unwrap_or_default();
        block(ui, p, &tr!("Route vers {host}", host = self.host), &ip, |ui| {
            match self.summary() {
                Some((true, text)) => {
                    ui.add(egui::Label::new(RichText::new(text).color(p.ok)).wrap());
                }
                Some((false, text)) => theme::error_text(ui, text),
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr!("Mesure en cours…")).color(p.muted));
                    });
                }
            }
            if self.rows.is_empty() {
                return;
            }
            ui.add_space(theme::SPACE_M);
            egui::ScrollArea::horizontal().id_salt("trace-table").show(ui, |ui| self.table(ui, p));
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                if theme::icon_button(ui, ic::COPY, tr!("Copier")).clicked() {
                    match trace::table(&self.rows, b'\t') {
                        Ok(text) => {
                            ui.ctx().copy_text(text);
                            *note = Some((true, tr!("Copié").into()));
                        }
                        Err(e) => *note = Some((false, format!("{e:#}"))),
                    }
                }
                if theme::icon_button(ui, "\u{E74E}", tr!("Exporter (CSV)")).clicked() {
                    if let Some(done) = crate::netui::save_csv("traceroute.csv", trace::table(&self.rows, b';')) {
                        *note = Some(match done {
                            Ok(m) => (true, m),
                            Err(m) => (false, m),
                        });
                    }
                }
            });
            if let Some((ok, text)) = note {
                ui.add_space(theme::SPACE_S);
                ui.label(RichText::new(text.as_str()).color(if *ok { p.ok } else { p.danger }));
            }
        });
    }

    fn table(&self, ui: &mut egui::Ui, p: &Palette) {
        // Le nom va sous l'adresse : le tableau tient dans la plus petite fenêtre.
        egui::Grid::new("trace-grid").striped(true).spacing([theme::SPACE_M, theme::SPACE_S]).show(ui, |ui| {
            for title in [tr!("Saut"), tr!("Adresse et nom"), tr!("Temps 1"), tr!("Temps 2"), tr!("Temps 3"), tr!("Pertes"), tr!("État")] {
                ui.label(RichText::new(title).size(12.5).strong().color(p.muted));
            }
            ui.end_row();
            let cell = |ui: &mut egui::Ui, text: String| ui.label(RichText::new(text).monospace().size(12.0));
            for r in &self.rows {
                cell(ui, r.ttl.to_string());
                let addr = r.addr.map_or("—".into(), |a| a.to_string());
                match &r.name {
                    None => _ = cell(ui, addr),
                    Some(name) => {
                        ui.vertical(|ui| {
                            cell(ui, addr);
                            ui.set_max_width(160.0);
                            ui.add(egui::Label::new(RichText::new(name).small().color(p.muted)).truncate());
                        });
                    }
                }
                for (i, time) in r.times.iter().enumerate() {
                    match time {
                        Some(0) => cell(ui, "<1 ms".into()),
                        Some(ms) => cell(ui, format!("{ms} ms")),
                        // Pas de chasse fixe : en chinois et en japonais, elle remonterait le mot.
                        None if i < r.sent as usize => ui.label(RichText::new(tr!("perdu")).size(12.0)),
                        None => cell(ui, "…".into()),
                    };
                }
                cell(ui, tr!("{} %", r.loss()));
                let color = match r.state {
                    Some(HopState::Unreachable(_)) => p.danger,
                    None => p.muted,
                    _ => p.text,
                };
                ui.label(RichText::new(r.state_text()).color(color));
                ui.end_row();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::app::tests::{drawn_app, step, texts};
    use crate::app::{HublotApp, Tab};
    use eframe::egui;
    use std::time::{Duration, Instant};

    fn shown(app: &mut HublotApp) -> String {
        step(app, vec![]);
        texts(&step(app, vec![]))
    }

    fn click(app: &mut HublotApp, label: &str) {
        let out = step(app, vec![]);
        // Le dernier dessiné : une fenêtre passe devant la fiche, qui a le même bouton.
        let pos = out.shapes.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text().ends_with(label) => Some(t.visual_bounding_rect().center()),
            _ => None,
        });
        let pos = pos.unwrap_or_else(|| panic!("« {label} » absent de :\n{}", texts(&out)));
        let button =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        step(app, vec![egui::Event::PointerMoved(pos)]);
        step(app, vec![button(true)]);
        step(app, vec![button(false)]);
    }

    /// Du clic dans le diagnostic à la route affichée ; en démonstration, rien ne part.
    #[test]
    fn tracer_la_route_depuis_le_diagnostic() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.db.entries[0].host = "hv01.exemple.lan".into();
        let id = app.db.entries[0].id;
        app.open_tab(Tab::Entry(id));
        assert!(shown(&mut app).contains("Tracer la route"), "bouton de la fiche");
        app.diagnose(id);
        step(&mut app, vec![]);
        click(&mut app, "Tracer la route");
        assert!(app.diagnosis.is_none() && matches!(app.tabs.get(app.active), Some(Tab::Tools)));
        let text = shown(&mut app);
        for want in ["Route vers hv01.exemple.lan", "Destination atteinte en 5 sauts.", "ne répond pas", "perdu", "Exporter (CSV)"] {
            assert!(text.contains(want), "{want} :\n{text}");
        }
        assert!(app.tools.trace.trace.is_none(), "aucune mesure réelle en démonstration");
    }

    /// Vraie mesure sur la boucle locale, puis changement d'outil : la mesure est lâchée.
    #[test]
    fn mesure_reelle_puis_fermeture_de_l_outil() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.tools.trace_to("127.77.40.2");
        app.open_tab(Tab::Tools);
        let start = Instant::now();
        let mut text = String::new();
        while !text.contains("Destination atteinte en 1 saut.") && start.elapsed() < Duration::from_secs(30) {
            text = shown(&mut app);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(text.contains("Destination atteinte en 1 saut.") && text.contains("arrivé"), "{text}");
        click(&mut app, "Ping");
        assert!(app.tools.trace.trace.is_none() && app.tools.trace.is_empty());
        // Onglet fermé pendant une mesure.
        app.tools.trace_to("127.77.40.4");
        step(&mut app, vec![]);
        assert!(app.tools.trace.trace.is_some());
        app.close_tab(app.active);
        assert!(app.tools.trace.trace.is_none());
    }

    #[test]
    fn arreter_garde_les_sauts_mesures() {
        let ctx = egui::Context::default();
        let mut view = super::TraceView::default();
        view.start("127.77.40.3", false, &ctx);
        view.stop();
        assert!(!view.running() && view.trace.is_none());
        assert!(view.summary().is_some_and(|(ok, t)| !ok && t.contains("arrêtée")));
    }
}
