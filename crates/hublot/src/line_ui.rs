//! Onglet d'une liaison Telnet ou série.
use std::sync::Arc;

use eframe::egui::{self, RichText};
use hublot_core::serial::{Flow, Parity, StopBits, SPEEDS};
use hublot_core::session_end::End;
use hublot_core::telnet::{Login, Status, TelnetClient};
use hublot_core::{Entry, Protocol, SavedCommand};
use zeroize::Zeroizing;

use crate::serial::SerialLink;
use crate::ssh_ui::{centered, SshAction};
use crate::term_embed::{Link, Terminal, Writer};
use crate::theme::{self, ic, Palette};

impl Link for TelnetClient {
    fn write(&self, keys: Vec<u8>) {
        TelnetClient::write(self, keys);
    }

    fn writer(&self) -> Writer {
        Box::new(TelnetClient::writer(self))
    }

    fn resize(&self, cols: u16, rows: u16) {
        TelnetClient::resize(self, cols, rows);
    }

    fn login_in_doubt(&self) -> bool {
        TelnetClient::login_in_doubt(self)
    }

    fn status(&self) -> Status {
        TelnetClient::status(self)
    }
}

pub struct LineHost {
    entry: Entry,
    /// Gardé pour une reconnexion, seulement si la fiche demande de l'envoyer.
    password: Option<Zeroizing<String>>,
    term: Terminal,
    /// Le terminal a servi : on le garde à l'écran après la fin.
    opened: bool,
}

impl LineHost {
    pub fn new(ctx: &egui::Context, entry: Entry, password: Option<Zeroizing<String>>) -> Self {
        let password = password.filter(|_| entry.telnet_login);
        let c = ctx.clone();
        let notify = Arc::new(move || c.request_repaint());
        let term = Terminal::link(ctx, |size, output| -> Box<dyn Link> {
            if entry.protocol == Protocol::Serial {
                return Box::new(SerialLink::open(&entry.host, entry.serial, output, notify));
            }
            let login = entry.telnet_login.then(|| Login::new(&entry.username, password.clone()));
            Box::new(TelnetClient::connect(&entry.host, entry.port, login, size, output, notify))
        });
        Self { entry, password, term, opened: false }
    }

    fn link(&self) -> &dyn Link {
        self.term.line().expect("terminal d'une liaison")
    }

    pub fn connecting(&self) -> bool {
        self.link().status() == Status::Connecting
    }

    pub fn ready(&self) -> bool {
        self.link().status() == Status::Ready
    }

    pub fn ended(&self) -> bool {
        self.end().is_some()
    }

    /// Pourquoi la liaison est finie ; `None` si elle vit.
    pub fn end(&self) -> Option<End> {
        match self.link().status() {
            Status::Ended(end) => Some(end),
            _ => None,
        }
    }

    pub fn reconnect(&mut self, ctx: &egui::Context) {
        let mut entry = self.entry.clone();
        // Peut-être refusé : l'utilisateur le tape lui-même jusqu'à la réouverture de la fiche.
        entry.telnet_login &= !self.link().login_in_doubt();
        *self = Self::new(ctx, entry, self.password.clone());
    }

    /// Serveur et port, ou port série et réglages.
    pub fn who(&self) -> String {
        match self.entry.protocol {
            Protocol::Serial => format!("{}  {}", self.entry.host.trim().to_uppercase(), self.entry.serial.summary()),
            _ => self.entry.target_label(),
        }
    }

    pub fn write(&self, keys: Vec<u8>) {
        self.link().write(keys);
    }

    /// `commands` : commandes enregistrées, un clic les exécute.
    pub fn ui(&mut self, ui: &mut egui::Ui, commands: &[SavedCommand]) -> Option<SshAction> {
        let p = theme::palette(ui.ctx());
        let status = self.link().status();
        self.opened |= status == Status::Ready;
        if self.entry.protocol == Protocol::Telnet {
            clear_text_banner(ui, &p);
        }
        let mut reconnect = false;
        let action = self.bar(ui, &p, &status, commands, &mut reconnect);
        let rect = ui.available_rect_before_wrap();
        match &status {
            Status::Connecting => centered(ui, rect, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr!("Connexion à {}…", self.entry.host)).color(p.muted));
                });
            }),
            Status::Ended(End::Network(e) | End::Other(e)) if !self.opened => centered(ui, rect, |ui| {
                ui.label(RichText::new(tr!("Connexion impossible")).heading());
                ui.add_space(theme::SPACE_M);
                theme::error_text(ui, e);
                ui.add_space(theme::SPACE_L);
                reconnect |= theme::primary_button(ui, ic::REFRESH, tr!("Reconnecter")).clicked();
            }),
            _ => {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                self.term.ui(&mut child);
            }
        }
        ui.allocate_rect(rect, egui::Sense::hover());
        if reconnect {
            let ctx = ui.ctx().clone();
            self.reconnect(&ctx);
        }
        action
    }

    fn bar(&self, ui: &mut egui::Ui, p: &Palette, status: &Status, commands: &[SavedCommand], reconnect: &mut bool) -> Option<SshAction> {
        let mut action = None;
        let ready = *status == Status::Ready;
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.who()).monospace().size(12.0).color(p.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.entry.protocol == Protocol::Serial {
                        let b = ui.add_enabled(ready, egui::Button::new(tr!("Break")));
                        let tip = tr!("Envoyer le signal « break » : interrompt le démarrage de nombreux équipements réseau");
                        if b.on_hover_text(tip).clicked() {
                            crate::session::want_keyboard(ui.ctx());
                            self.link().send_break();
                        }
                    }
                    if let (true, Status::Ended(end)) = (self.opened, status) {
                        *reconnect = ui.button(tr!("Reconnecter")).clicked();
                        let (why, color) = match end {
                            End::ByUser => (tr!("Session terminée"), p.muted),
                            End::Network(m) | End::Other(m) => (m.as_str(), p.warn),
                        };
                        ui.add(egui::Label::new(RichText::new(why).color(color)).truncate()).on_hover_text(why);
                    }
                    let group =
                        ui.add_enabled_ui(ready, |ui| theme::ghost_icon(ui, ic::LAYERS, tr!("Envoyer une commande à plusieurs serveurs")));
                    if group.inner.clicked() {
                        action = Some(SshAction::Broadcast);
                    }
                    if theme::ghost_icon(ui, ic::ADD, tr!("Ajouter ou modifier les commandes enregistrées")).clicked() {
                        action = Some(SshAction::Commands);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add_space(theme::SPACE_M);
                        egui::ScrollArea::horizontal().id_salt("line-commands").show(ui, |ui| self.commands(ui, ready, commands));
                    });
                });
            });
        });
        action
    }

    fn commands(&self, ui: &mut egui::Ui, ready: bool, commands: &[SavedCommand]) {
        for (i, c) in commands.iter().enumerate().filter(|(_, c)| !c.keys().is_empty()) {
            let label = if c.name.trim().is_empty() { &c.command } else { &c.name };
            let label: String = label.trim().chars().take(24).collect();
            let b = ui.push_id(i, |ui| ui.add_enabled(ready, egui::Button::new(label))).inner;
            if b.on_hover_text(&c.command).clicked() {
                ui.output_mut(|o| o.events.clear());
                crate::session::want_keyboard(ui.ctx());
                // Sans nom, le bouton montre la commande : elle n'entre pas au journal technique.
                let name = if c.name.trim().is_empty() { tr!("sans nom") } else { c.name.trim() };
                hublot_core::applog::action(&format!("Commande enregistrée : {name}"));
                self.write(c.keys());
            }
        }
    }
}

fn clear_text_banner(ui: &mut egui::Ui, p: &Palette) {
    egui::Frame::new().fill(p.raised).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::icon(ic::WARNING, 13.0).color(p.warn));
            let text = tr!("Telnet n'est pas chiffré : mot de passe et commandes circulent en clair.");
            ui.add(egui::Label::new(RichText::new(text).color(p.warn)).wrap());
        });
    });
}

/// Éditeur : port et réglages d'une liaison série, une ligne de grille par réglage.
pub fn serial_fields(ui: &mut egui::Ui, e: &mut Entry) {
    let choose = |ui: &mut egui::Ui, id: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
        egui::ComboBox::from_id_salt(id).selected_text(tr!("Choisir")).width(90.0).show_ui(ui, |ui| add(ui));
    };
    let o = &mut e.serial;

    ui.label(tr!("Port série"));
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut e.host).font(egui::TextStyle::Monospace).desired_width(120.0).hint_text("COM3"));
        choose(ui, "serial-port", &mut |ui| {
            let ports = crate::serial::ports();
            if ports.is_empty() {
                ui.label(tr!("Aucun port série sur ce PC"));
            }
            for port in ports {
                if ui.selectable_label(e.host == port, &port).clicked() {
                    e.host = port;
                }
            }
        });
    });
    ui.end_row();

    ui.label(tr!("Vitesse"));
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut o.baud).range(50..=4_000_000).suffix(tr!(" bauds")));
        choose(ui, "serial-speed", &mut |ui| {
            for s in SPEEDS {
                ui.selectable_value(&mut o.baud, s, s.to_string());
            }
        });
    });
    ui.end_row();

    ui.label(tr!("Bits de données"));
    egui::ComboBox::from_id_salt("serial-bits").selected_text(o.data_bits.to_string()).show_ui(ui, |ui| {
        for n in 5..=8 {
            ui.selectable_value(&mut o.data_bits, n, n.to_string());
        }
    });
    ui.end_row();

    ui.label(tr!("Parité"));
    egui::ComboBox::from_id_salt("serial-parity").selected_text(o.parity.label()).show_ui(ui, |ui| {
        for v in Parity::ALL {
            ui.selectable_value(&mut o.parity, v, v.label());
        }
    });
    ui.end_row();

    ui.label(tr!("Bits d'arrêt"));
    egui::ComboBox::from_id_salt("serial-stop").selected_text(o.stop_bits.label()).show_ui(ui, |ui| {
        for v in StopBits::ALL {
            ui.selectable_value(&mut o.stop_bits, v, v.label());
        }
    });
    ui.end_row();

    ui.label(tr!("Contrôle de flux"));
    egui::ComboBox::from_id_salt("serial-flow").selected_text(o.flow.label()).show_ui(ui, |ui| {
        for v in Flow::ALL {
            ui.selectable_value(&mut o.flow, v, v.label());
        }
    });
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    const BANNER: &str = "Telnet n'est pas chiffré : mot de passe et commandes circulent en clair.";

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        ctx
    }

    fn texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, bool)>) {
        match shape {
            egui::Shape::Text(t) => {
                out.push((t.galley.text().to_string(), clip.contains_rect(t.galley.mesh_bounds.translate(t.pos.to_vec2()))))
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, clip, out)),
            _ => {}
        }
    }

    /// Dessine l'onglet ; rend ses textes et s'ils tiennent en entier dans la zone.
    fn draw(ctx: &egui::Context, width: f32, events: Vec<egui::Event>, mut add: impl FnMut(&mut egui::Ui)) -> Vec<(String, bool)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 440.0));
        let mut full = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, focused: true, ..Default::default() }, |ui| add(ui));
        full.textures_delta.clear();
        let mut out = Vec::new();
        full.shapes.iter().for_each(|s| texts(&s.shape, s.clip_rect.intersect(screen), &mut out));
        out
    }

    fn until(what: &str, mut ok: impl FnMut() -> bool) {
        let start = Instant::now();
        while !ok() {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn telnet(host: &str, port: u16, login: bool) -> Entry {
        let mut e = Entry::new("commutateur", Protocol::Telnet);
        (e.host, e.port, e.username, e.telnet_login) = (host.into(), port, "admin".into(), login);
        e
    }

    fn read(s: &mut TcpStream, n: usize) -> Vec<u8> {
        let mut got = vec![0; n];
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        s.read_exact(&mut got).unwrap();
        got
    }

    #[test]
    fn telnet_du_bandeau_a_la_fermeture() {
        let ctx = context();
        let l = TcpListener::bind("127.77.23.10:0").unwrap();
        let entry = telnet("127.77.23.10", l.local_addr().unwrap().port(), false);
        let mut h = LineHost::new(&ctx, entry, Some(Zeroizing::new("Exemple-1".into())));
        assert!(h.password.is_none(), "la fiche ne demande pas de l'envoyer");
        let (mut s, _) = l.accept().unwrap();
        until("connectée", || h.ready());
        let commands = [SavedCommand { name: "Version".into(), command: "show version".into() }];
        // Demande de taille, puis une invite à laquelle rien ne doit répondre.
        s.write_all(b"\xff\xfd\x1fUsername: ").unwrap();
        assert_eq!(read(&mut s, 12), b"\xff\xfb\x1f\xff\xfa\x1f\x00\x64\x00\x1e\xff\xf0");
        until("invite affichée", || h.term.text().contains("Username:"));
        for width in [320.0, 760.0, 1900.0] {
            let shown = draw(&ctx, width, vec![], |ui| _ = h.ui(ui, &commands));
            assert!(shown.iter().any(|(t, whole)| t == BANNER && *whole), "bandeau à {width} px : {shown:?}");
            assert!(!shown.iter().any(|(t, _)| t == "Break"));
        }
        // La taille dessinée part au serveur ; la frappe la suit sans rien avant elle.
        let size = read(&mut s, 9);
        assert_eq!(size[..3], [255, 250, 31]);
        h.write(b"admin\r".to_vec());
        until("frappe reçue", || read(&mut s, 1) == b"a");
        assert_eq!(read(&mut s, 6), b"dmin\r\0");
        drop(s);
        until("fermée", || h.ended());
        assert_eq!(h.end(), Some(End::Other("Session fermée par le serveur".into())));
        let shown = draw(&ctx, 1900.0, vec![], |ui| _ = h.ui(ui, &commands));
        for text in [BANNER, "Session fermée par le serveur", "Reconnecter"] {
            assert!(shown.iter().any(|(t, _)| t == text), "{text} : {shown:?}");
        }
        h.reconnect(&ctx);
        let _ = l.accept().unwrap();
    }

    #[test]
    fn identifiant_envoye_si_la_fiche_le_demande() {
        let ctx = context();
        let l = TcpListener::bind("127.77.23.11:0").unwrap();
        let entry = telnet("127.77.23.11", l.local_addr().unwrap().port(), true);
        let h = LineHost::new(&ctx, entry, Some(Zeroizing::new("Exemple-1".into())));
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"login: ").unwrap();
        assert_eq!(read(&mut s, 7), b"admin\r\0");
        s.write_all(b"\r\nPassword: ").unwrap();
        assert_eq!(read(&mut s, 11), b"Exemple-1\r\0");
        until("invite affichée", || h.term.text().contains("Password:"));
        assert!(!h.term.text().contains("Exemple-1"), "jamais à l'écran");
    }

    /// Une reconnexion automatique ne verrouille pas le compte avec un mot de passe refusé.
    #[test]
    fn identifiant_refuse_jamais_renvoye() {
        let ctx = context();
        let l = TcpListener::bind("127.77.23.13:0").unwrap();
        let entry = telnet("127.77.23.13", l.local_addr().unwrap().port(), true);
        let mut h = LineHost::new(&ctx, entry, Some(Zeroizing::new("Exemple-1".into())));
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"login: ").unwrap();
        assert_eq!(read(&mut s, 7), b"admin\r\0");
        s.write_all(b"\r\nPassword: ").unwrap();
        assert_eq!(read(&mut s, 11), b"Exemple-1\r\0");
        s.write_all(b"\r\nLogin incorrect\r\nlogin: ").unwrap();
        drop(s);
        until("fin", || h.ended());
        h.reconnect(&ctx);
        assert!(h.password.is_none());
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"login: ").unwrap();
        until("invite affichée", || h.term.text().contains("login:"));
        h.write(b"x".to_vec());
        assert_eq!(read(&mut s, 1), b"x", "rien n'est parti avant la frappe");
    }

    /// Le clavier, le collage et Ctrl+C passent par la liaison comme dans un onglet SSH.
    #[test]
    fn clavier_et_collage_arrivent_au_serveur() {
        let ctx = context();
        let l = TcpListener::bind("127.77.23.12:0").unwrap();
        let mut h = LineHost::new(&ctx, telnet("127.77.23.12", l.local_addr().unwrap().port(), false), None);
        let (mut s, _) = l.accept().unwrap();
        until("connectée", || h.ready());
        let pos = egui::pos2(400.0, 300.0);
        let press =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [vec![egui::Event::PointerMoved(pos)], vec![press(true)], vec![press(false)], vec![]] {
            draw(&ctx, 760.0, events, |ui| _ = h.ui(ui, &[]));
        }
        let keys = vec![egui::Event::Text("a".into()), egui::Event::Paste("b\nc".into()), egui::Event::Copy];
        draw(&ctx, 760.0, keys, |ui| _ = h.ui(ui, &[]));
        assert_eq!(read(&mut s, 6), b"ab\r\0c\x03".as_slice()[..6].to_vec());
    }

    #[test]
    fn port_serie_absent_dit_quoi_faire() {
        let ctx = context();
        let mut e = Entry::new("console", Protocol::Serial);
        e.host = "com256".into();
        let mut h = LineHost::new(&ctx, e, None);
        assert_eq!(h.who(), "COM256  9600 8N1");
        until("fin", || h.ended());
        assert!(matches!(h.end(), Some(End::Network(_))));
        let shown = draw(&ctx, 760.0, vec![], |ui| _ = h.ui(ui, &[]));
        let has = |start: &str| shown.iter().any(|(t, whole)| t.starts_with(start) && *whole);
        assert!(has("COM256 est absent de ce PC") && has("Break"), "{shown:?}");
        assert!(!shown.iter().any(|(t, _)| t == BANNER));
    }

    #[test]
    fn editeur_montre_chaque_reglage() {
        let ctx = context();
        let mut e = Entry::new("console", Protocol::Serial);
        let shown = draw(&ctx, 760.0, vec![], |ui| {
            egui::Grid::new("essai").num_columns(2).show(ui, |ui| serial_fields(ui, &mut e));
        });
        for text in ["Port série", "Vitesse", "9600", "Bits de données", "8", "Parité", "Bits d'arrêt", "Contrôle de flux", "Aucun"] {
            assert!(shown.iter().any(|(t, whole)| t == text && *whole), "{text} : {shown:?}");
        }
        assert!(e.serial.is_default(), "dessiner ne change rien");
    }
}
