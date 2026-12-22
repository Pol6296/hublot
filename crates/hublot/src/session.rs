//! Sessions affichées dans Hublot : terminal SSH (ConPTY) et bureau RDP (contrôle ActiveX).
use eframe::egui;
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::ic;

pub enum SessionKind {
    Ssh(Box<crate::term_embed::Terminal>),
    Rdp(Box<crate::rdp_embed::RdpHost>),
}

pub struct Session {
    pub entry_id: Uuid,
    pub kind: SessionKind,
}

impl Session {
    pub fn glyph(&self) -> &'static str {
        match self.kind {
            SessionKind::Ssh(_) => ic::TERMINAL,
            SessionKind::Rdp(_) => ic::DESKTOP,
        }
    }
}

impl HublotApp {
    /// Contenu d'un onglet de session, sans marge.
    pub fn session_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let blocked = self.overlay_open();
        let parent = self.hwnd;
        let Some(Tab::Session(s)) = self.tabs.get_mut(i) else { return };
        match &mut s.kind {
            SessionKind::Ssh(t) => t.ui(ui),
            SessionKind::Rdp(r) => r.ui(ui, parent, blocked),
        }
    }
}
