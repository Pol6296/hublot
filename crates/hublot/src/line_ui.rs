//! Onglet d'une liaison Telnet ou série.
use eframe::egui;
use hublot_core::session_end::End;
use hublot_core::{Entry, SavedCommand};
use zeroize::Zeroizing;

use crate::ssh_ui::SshAction;

pub struct LineHost {
    _entry: Entry,
}

impl LineHost {
    pub fn new(_ctx: &egui::Context, entry: Entry, _password: Option<Zeroizing<String>>) -> Self {
        Self { _entry: entry }
    }

    pub fn connecting(&self) -> bool {
        false
    }

    pub fn ready(&self) -> bool {
        false
    }

    pub fn ended(&self) -> bool {
        true
    }

    /// Pourquoi la liaison est finie ; `None` si elle vit.
    pub fn end(&self) -> Option<End> {
        None
    }

    pub fn reconnect(&mut self, _ctx: &egui::Context) {}

    pub fn ui(&mut self, _ui: &mut egui::Ui, _commands: &[SavedCommand]) -> Option<SshAction> {
        None
    }
}

/// Éditeur : port et réglages d'une liaison série, une ligne de grille par réglage.
pub fn serial_fields(ui: &mut egui::Ui, e: &mut Entry) {
    ui.label(tr!("Port série"));
    ui.add(egui::TextEdit::singleline(&mut e.host).hint_text("COM3"));
    ui.end_row();
}
