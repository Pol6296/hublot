//! État en direct : pastille « répond / ne répond pas » des fiches, par dossier.
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Stroke};
pub use hublot_core::live::Health;
use hublot_core::live::Monitor;
use hublot_core::Protocol;
use uuid::Uuid;

use crate::app::HublotApp;
use crate::theme::Palette;

/// Relecture des fiches concernées : un réglage ou une fiche a pu changer.
const REFRESH: Duration = Duration::from_secs(2);

pub struct HealthState {
    monitor: Monitor,
    /// Serveur de chaque fiche suivie ; port 0 si rien n'est joignable directement.
    targets: HashMap<Uuid, (String, u16)>,
    read: Option<Instant>,
    /// États fictifs de la démo.
    fake: HashMap<Uuid, Health>,
}

impl HealthState {
    pub fn new(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        Self { monitor: Monitor::new(Arc::new(move || ctx.request_repaint())), targets: HashMap::new(), read: None, fake: HashMap::new() }
    }

    /// État de la fiche ; `None` si son dossier n'est pas suivi.
    pub fn of(&self, id: Uuid) -> Option<Health> {
        if let Some(h) = self.fake.get(&id) {
            return Some(*h);
        }
        self.targets.get(&id).map(|(host, port)| self.monitor.health(host, *port))
    }
}

/// Forme et couleur : plein = répond, croix = ne répond pas, anneau = inconnu.
pub fn mark(painter: &egui::Painter, p: &Palette, at: egui::Pos2, h: Health) {
    match h {
        Health::Up => drop(painter.circle_filled(at, 4.0, p.ok)),
        Health::Unknown => drop(painter.circle_stroke(at, 3.5, Stroke::new(1.2, p.muted))),
        Health::Down => {
            let (d, line) = (egui::vec2(3.2, 3.2), Stroke::new(1.8, p.danger));
            painter.line_segment([at - d, at + d], line);
            painter.line_segment([at + egui::vec2(-d.x, d.y), at + egui::vec2(d.x, -d.y)], line);
        }
    }
}

/// Ligne ajoutée à l'infobulle de la fiche.
pub fn label(h: Health) -> &'static str {
    match h {
        Health::Up => tr!("Répond"),
        Health::Down => tr!("Ne répond pas"),
        Health::Unknown => tr!("État inconnu"),
    }
}

impl HublotApp {
    /// Lance les tests dus ; rien ne part quand la fenêtre est réduite.
    pub fn poll_health(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);
        self.poll_health_as(ctx, minimized);
    }

    pub fn poll_health_as(&mut self, ctx: &egui::Context, minimized: bool) {
        if self.health.read.is_none_or(|t| t.elapsed() >= REFRESH) {
            self.health.read = Some(Instant::now());
            let mut live: HashMap<&str, bool> = HashMap::new();
            // Sans dossier suivi, aucune fiche n'est parcourue.
            let any = self.db.folders.values().any(|m| m.defaults.live);
            let followed = self.db.entries.iter().filter(|e| any && *live.entry(&e.folder).or_insert_with(|| self.db.is_live(&e.folder)));
            // Seule une fiche RDP change de serveur selon son dossier : la passerelle.
            let probe = |e: &hublot_core::Entry| if e.protocol == Protocol::Rdp { self.effective(e).entry.probe() } else { e.probe() };
            let targets: HashMap<_, _> = followed.map(|e| (e.id, probe(e).unwrap_or_default())).collect();
            if self.demo {
                let states = [Health::Up, Health::Up, Health::Down, Health::Up, Health::Unknown];
                let ids = self.db.entries.iter().map(|e| e.id).filter(|id| targets.contains_key(id));
                self.health.fake = ids.zip(states.into_iter().cycle()).collect();
                return;
            }
            let mut list: Vec<_> = targets.values().cloned().collect();
            list.sort();
            list.dedup();
            self.health.monitor.set_targets(list);
            self.health.targets = targets;
        }
        if self.demo {
            return;
        }
        self.health.monitor.tick(!minimized);
        if let Some(wait) = self.health.monitor.next_wake() {
            ctx.request_repaint_after(wait);
        }
    }
}
