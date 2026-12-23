//! Tunnel SSH d'une session RDP ou web : suivi, questions du rebond, reprise.
use eframe::egui::{self, RichText};
use hublot_core::session_end::End;
use hublot_core::ssh::{Status, Target};
use hublot_core::tunnel::{Route, Tunnel};
use std::sync::Arc;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::ssh_ui::{centered, question_form};
use crate::theme::{self, ic};

pub struct TunnelHost {
    tunnel: Tunnel,
    /// Serveur visé, puis serveur de rebond, pour l'affichage.
    to: String,
    via: String,
    answer: Zeroizing<String>,
    /// La session doit être relancée dès que le tunnel est prêt.
    pub restart: bool,
}

/// Port local de la fiche, toujours le même s'il est libre : WebView2 refuse
/// qu'un profil encore ouvert change de proxy.
fn local_port(id: Uuid) -> u16 {
    20_000 + (id.as_u128() % 25_000) as u16
}

impl TunnelHost {
    pub fn start(ctx: &egui::Context, id: Uuid, via: Target, route: Route) -> anyhow::Result<Self> {
        let (to, name, ctx) = (route.host.clone(), via.host.clone(), ctx.clone());
        let tunnel = Tunnel::start(via, route, local_port(id), Arc::new(move || ctx.request_repaint()))?;
        Ok(Self { tunnel, to, via: name, answer: Default::default(), restart: false })
    }

    pub fn port(&self) -> u16 {
        self.tunnel.port()
    }

    pub fn ready(&self) -> bool {
        self.tunnel.status() == Status::Ready
    }

    /// Attend une réponse de l'utilisateur.
    pub fn asking(&self) -> bool {
        self.tunnel.question().is_some()
    }

    /// Pourquoi le tunnel est coupé ; `None` s'il vit ou s'ouvre.
    pub fn end(&self) -> Option<End> {
        match self.tunnel.status() {
            Status::Connecting | Status::Ready => None,
            Status::Lost(m) => Some(End::Network(m)),
            Status::Closed => Some(End::Other("Tunnel fermé".into())),
            Status::Ended(m) | Status::Failed(m) => Some(End::Other(m)),
        }
    }

    /// Rétablit le tunnel s'il est coupé, puis la session.
    pub fn reconnect(&mut self, ctx: &egui::Context) {
        self.restart = true;
        self.tunnel.reconnect();
        ctx.request_repaint();
    }

    /// Affiché à la place de la session tant que le tunnel n'est pas prêt.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let rect = ui.available_rect_before_wrap();
        let mut again = false;
        if let Some(q) = self.tunnel.question() {
            if let Some(ok) = question_form(ui, rect, &p, &q, &mut self.answer) {
                let answer = std::mem::take(&mut self.answer);
                if let (Some(ask), true) = (self.tunnel.take_ask(), ok) {
                    ask.answer(answer);
                }
            }
        } else if let Some(End::Network(why) | End::Other(why)) = self.end() {
            centered(ui, rect, |ui| {
                ui.label(RichText::new("Tunnel impossible").heading());
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(why).color(p.danger));
                ui.add_space(theme::SPACE_L);
                again = theme::primary_button(ui, ic::REFRESH, "Reconnecter").clicked();
            });
        } else {
            centered(ui, rect, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(format!("Tunnel vers {} par {}…", self.to, self.via)).color(p.muted));
                });
            });
        }
        ui.allocate_rect(rect, egui::Sense::hover());
        if again {
            let ctx = ui.ctx().clone();
            self.reconnect(&ctx);
        }
    }
}
