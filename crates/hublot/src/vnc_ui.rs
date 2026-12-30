//! Onglet VNC : bureau distant dessiné par egui, souris et clavier transmis.
use eframe::egui::{self, Key, RichText};
use hublot_core::vnc::{keysym, Status, VncClient};
use zeroize::Zeroizing;

use crate::ssh_ui::{centered, secret_form};
use crate::theme::{self, ic};

pub struct VncHost {
    host: String,
    port: u16,
    password: Option<Zeroizing<String>>,
    typed: Zeroizing<String>,
    client: VncClient,
    texture: Option<egui::TextureHandle>,
    seen: u64,
    size: egui::Vec2,
    pointer: (u16, u16, u8),
}

fn start(ctx: &egui::Context, host: &str, port: u16, pw: Option<Zeroizing<String>>) -> VncClient {
    let ctx = ctx.clone();
    VncClient::connect(host, port, pw, std::sync::Arc::new(move || ctx.request_repaint()))
}

impl VncHost {
    pub fn new(ctx: &egui::Context, host: &str, port: u16, password: Option<Zeroizing<String>>) -> Self {
        let host = host.trim().trim_start_matches('[').trim_end_matches(']').to_string();
        let client = start(ctx, &host, port, password.clone());
        Self { host, port, password, typed: Default::default(), client, texture: None, seen: 0, size: egui::Vec2::ZERO, pointer: (0, 0, 0) }
    }

    pub fn ended(&self) -> bool {
        matches!(self.client.status(), Status::Closed | Status::Failed(_))
    }

    pub fn failure(&self) -> Option<String> {
        match self.client.status() {
            Status::Failed(why) => Some(why),
            _ => None,
        }
    }

    pub fn connecting(&self) -> bool {
        self.client.status() == Status::Connecting
    }

    fn reconnect(&mut self, ctx: &egui::Context) {
        *self = Self::new(ctx, &self.host.clone(), self.port, self.password.clone());
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        match self.client.status() {
            Status::Ready => return self.screen(ui),
            Status::Connecting => centered(ui, rect, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(tr!("Connexion à {}…", self.host)).color(p.muted));
                });
            }),
            Status::NeedPassword { refused } => {
                let mut ok = false;
                centered(ui, rect, |ui| {
                    ui.label(RichText::new(tr!("Mot de passe VNC")).heading());
                    ui.label(RichText::new(&self.host).monospace().color(p.muted));
                    ui.add_space(theme::SPACE_M);
                    if refused {
                        ui.label(RichText::new(tr!("Refusé par le serveur. Réessaie.")).color(p.danger));
                        ui.add_space(theme::SPACE_S);
                    }
                    ok = secret_form(ui, &mut self.typed, false, tr!("Se connecter"));
                });
                if ok {
                    self.password = Some(std::mem::take(&mut self.typed));
                    self.reconnect(&ctx);
                }
            }
            s @ (Status::Closed | Status::Failed(_)) => {
                let mut again = false;
                centered(ui, rect, |ui| {
                    let (title, detail) = match &s {
                        Status::Failed(e) => (tr!("Connexion impossible"), e.as_str()),
                        _ => (tr!("Session terminée"), ""),
                    };
                    ui.label(RichText::new(title).heading());
                    ui.add_space(theme::SPACE_M);
                    theme::error_text(ui, detail);
                    ui.add_space(theme::SPACE_M);
                    again = theme::primary_button(ui, ic::REFRESH, tr!("Reconnecter")).clicked();
                });
                if again {
                    self.reconnect(&ctx);
                }
            }
        }
        ui.allocate_rect(rect, egui::Sense::hover());
    }

    fn screen(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(0x10, 0x12, 0x16));
        let image = self.client.frame(self.seen, |f| (f.version, egui::ColorImage::from_rgba_premultiplied([f.width, f.height], &f.rgba)));
        if let Some((version, img)) = image {
            self.seen = version;
            self.size = egui::vec2(img.width() as f32, img.height() as f32);
            match &mut self.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.texture = Some(ui.ctx().load_texture("vnc", img, egui::TextureOptions::LINEAR)),
            }
        }
        if let Some(t) = self.client.take_clipboard() {
            ui.ctx().copy_text(t);
        }
        let Some(tex) = &self.texture else { return };
        // Image entière visible, jamais agrandie au-delà de sa taille réelle.
        let ppp = ui.ctx().pixels_per_point();
        let zoom = (rect.width() / self.size.x).min(rect.height() / self.size.y).min(1.0 / ppp);
        let view = egui::Rect::from_center_size(rect.center(), self.size * zoom);
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(tex.id(), view, uv, egui::Color32::WHITE);

        if resp.is_pointer_button_down_on() || crate::session::keyboard_offered(ui.ctx()) {
            resp.request_focus();
        }
        if let Some(pos) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            let at = ((pos - view.min) / zoom).clamp(egui::Vec2::ZERO, self.size - egui::vec2(1.0, 1.0));
            let (x, y) = (at.x as u16, at.y as u16);
            let (buttons, wheel) = ui.input(|i| {
                let down = |b| i.pointer.button_down(b) as u8;
                use egui::PointerButton::{Middle, Primary, Secondary};
                let wheel: f32 = i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum();
                (down(Primary) | down(Middle) << 1 | down(Secondary) << 2, wheel)
            });
            if (x, y, buttons) != self.pointer {
                self.pointer = (x, y, buttons);
                self.client.pointer(x, y, buttons);
            }
            if wheel != 0.0 {
                let bit = if wheel > 0.0 { 8 } else { 16 };
                self.client.pointer(x, y, buttons | bit);
                self.client.pointer(x, y, buttons);
            }
        }
        if resp.has_focus() {
            crate::session::take_keyboard(ui.ctx(), resp.id);
            ui.memory_mut(|m| {
                let keep = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
                m.set_focus_lock_filter(resp.id, keep);
            });
            for ev in ui.input(|i| i.events.clone()) {
                self.event(ev);
            }
        }
    }

    /// Chaque frappe est envoyée complète (modificateurs relâchés compris) :
    /// aucune touche ne peut rester enfoncée sur le bureau distant.
    fn chord(&self, keys: &[u32]) {
        keys.iter().for_each(|k| self.client.key(*k, true));
        keys.iter().rev().for_each(|k| self.client.key(*k, false));
    }

    fn event(&self, ev: egui::Event) {
        const CTRL: u32 = 0xffe3;
        match ev {
            egui::Event::Text(t) => t.chars().for_each(|c| self.chord(&[keysym(c)])),
            egui::Event::Copy => self.chord(&[CTRL, keysym('c')]),
            egui::Event::Cut => self.chord(&[CTRL, keysym('x')]),
            egui::Event::Paste(t) => {
                self.client.set_clipboard(&t);
                self.chord(&[CTRL, keysym('v')]);
            }
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                if let Some(k) = key_chord(key, modifiers) {
                    self.chord(&k);
                }
            }
            _ => {}
        }
    }
}

/// Touches à envoyer pour une touche spéciale ou un raccourci ; `None` si le
/// caractère arrive déjà par `Event::Text`.
fn key_chord(key: Key, m: egui::Modifiers) -> Option<Vec<u32>> {
    let special = Some(match key {
        Key::Enter => 0xff0d,
        Key::Backspace => 0xff08,
        Key::Tab => 0xff09,
        Key::Escape => 0xff1b,
        Key::Delete => 0xffff,
        Key::Insert => 0xff63,
        Key::Home => 0xff50,
        Key::ArrowLeft => 0xff51,
        Key::ArrowUp => 0xff52,
        Key::ArrowRight => 0xff53,
        Key::ArrowDown => 0xff54,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::End => 0xff57,
        k if (Key::F1..=Key::F12).contains(&k) => 0xffbe + (k as u32 - Key::F1 as u32),
        _ => 0,
    })
    .filter(|k| *k != 0);
    let main = match special {
        Some(k) => k,
        // Ctrl+Alt (AltGr) compose un caractère : il arrive en texte.
        None if m.ctrl != m.alt => {
            let mut c = key.name().chars();
            match (c.next(), c.next()) {
                (Some(ch), None) => keysym(ch.to_ascii_lowercase()),
                _ => return None,
            }
        }
        None => return None,
    };
    let mut keys = Vec::new();
    for (on, k) in [(m.ctrl, 0xffe3), (m.alt, 0xffe9), (m.shift, 0xffe1)] {
        if on {
            keys.push(k);
        }
    }
    keys.push(main);
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

    #[test]
    fn touches_vnc() {
        assert_eq!(key_chord(Key::Enter, Modifiers::NONE), Some(vec![0xff0d]));
        assert_eq!(key_chord(Key::F5, Modifiers::NONE), Some(vec![0xffc2]));
        assert_eq!(key_chord(Key::Tab, Modifiers::SHIFT), Some(vec![0xffe1, 0xff09]));
        assert_eq!(key_chord(Key::A, Modifiers::CTRL), Some(vec![0xffe3, 0x61]));
        // Le texte ordinaire et AltGr passent par `Event::Text`.
        assert_eq!(key_chord(Key::A, Modifiers::NONE), None);
        assert_eq!(key_chord(Key::Num0, Modifiers::CTRL | Modifiers::ALT), None);
    }
}
