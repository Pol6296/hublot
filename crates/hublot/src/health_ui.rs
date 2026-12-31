//! Onglet « Santé » d'une iLO ou d'une iDRAC.
use eframe::egui;
use hublot_core::Entry;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::hyper_ui::HyperAction;
use crate::theme::Palette;

pub struct HealthHost {
    entry: Entry,
}

impl HealthHost {
    pub fn new(_ctx: &egui::Context, entry: Entry, _password: Option<Zeroizing<String>>) -> Self {
        Self { entry }
    }

    pub fn demo(entry: Entry) -> Self {
        Self { entry }
    }

    pub fn entry_id(&self) -> Uuid {
        self.entry.id
    }

    pub fn connecting(&self) -> bool {
        false
    }

    /// Certificat accepté : nouvelle tentative.
    pub fn trust(&mut self, _ctx: &egui::Context, sha: &str) {
        self.entry.cert_sha256 = Some(sha.to_string());
    }

    pub fn ui(&mut self, _ui: &mut egui::Ui, _p: &Palette) -> Vec<HyperAction> {
        Vec::new()
    }
}
