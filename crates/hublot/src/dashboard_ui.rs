//! Tableau de bord : une carte par client, avec ce que Hublot sait déjà et depuis quand.
//! Rien n'est demandé au réseau en l'affichant.
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::overview::{self, age, Content, Reading, Readings};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::backup_ui::now_unix;
use crate::live_ui::Health;
use crate::theme::{self, Palette};

/// Au-delà, un relevé est signalé comme ancien.
const OLD: u64 = 24 * 3600;
/// Noms cités avant « et N autres ».
const NAMES: usize = 4;

#[derive(Default)]
pub struct Dashboard {
    pub readings: Readings,
    dirty: Option<Instant>,
    only_alerts: bool,
}

/// Ce que montre la carte d'un client.
#[derive(Default)]
struct Card {
    name: String,
    entries: usize,
    up: usize,
    down: Vec<(Uuid, String)>,
    unknown: usize,
    /// Hyperviseurs et serveurs Veeam, avec leur dernier relevé.
    servers: Vec<(Uuid, String, Option<Reading>)>,
    recent: Vec<(Uuid, String, u64)>,
}

impl Card {
    fn followed(&self) -> usize {
        self.up + self.down.len() + self.unknown
    }

    /// Une erreur constatée ; une donnée absente ou une machine éteinte n'en est pas une.
    fn alert(&self) -> bool {
        !self.down.is_empty() || self.servers.iter().any(|(_, _, r)| r.as_ref().and_then(|r| r.ok.as_ref()).is_some_and(|(_, c)| broken(c)))
    }
}

fn broken(c: &Content) -> bool {
    match c {
        Content::Machines { nodes_down, .. } => !nodes_down.is_empty(),
        Content::Backups { failed, repositories_down, .. } => !failed.is_empty() || !repositories_down.is_empty(),
    }
}

/// « 1 machine éteinte », « 3 machines éteintes ».
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

fn names(list: &[String]) -> String {
    let mut out = list.iter().take(NAMES).cloned().collect::<Vec<_>>().join(", ");
    if list.len() > NAMES {
        out.push_str(&format!(" et {}", count(list.len() - NAMES, "autre", "autres")));
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone {
    Ok,
    Info,
    Warning,
    Error,
}

/// Phrases d'un relevé, de la plus grave à la moins grave.
fn describe(c: &Content) -> Vec<(Tone, String)> {
    let mut out = Vec::new();
    let mut say = |list: &[String], tone, one: &str, many: &str| {
        if !list.is_empty() {
            out.push((tone, format!("{} : {}", count(list.len(), one, many), names(list))));
        }
    };
    match c {
        Content::Machines { on, stopped, other, nodes_down } => {
            say(nodes_down, Tone::Error, "nœud hors ligne", "nœuds hors ligne");
            say(other, Tone::Warning, "machine suspendue ou d'état inconnu", "machines suspendues ou d'état inconnu");
            say(stopped, Tone::Info, "machine éteinte", "machines éteintes");
            out.push((Tone::Ok, count(*on, "machine allumée", "machines allumées")));
        }
        Content::Backups { jobs, failed, warnings, unknown, repositories_down } => {
            say(failed, Tone::Error, "sauvegarde en échec", "sauvegardes en échec");
            say(repositories_down, Tone::Error, "dépôt hors ligne", "dépôts hors ligne");
            say(warnings, Tone::Warning, "sauvegarde avec avertissement", "sauvegardes avec avertissement");
            if *unknown > 0 {
                out.push((Tone::Info, count(*unknown, "travail sans résultat connu", "travaux sans résultat connu")));
            }
            let good = jobs.saturating_sub(failed.len() + warnings.len() + unknown);
            out.push((Tone::Ok, format!("{} sur {jobs}", count(good, "travail réussi", "travaux réussis"))));
        }
    }
    out
}

impl HublotApp {
    pub fn load_readings(&mut self) {
        if self.demo {
            return;
        }
        match overview::load(&overview::path_for(&self.db_path)) {
            Ok(r) => self.dashboard.readings = r,
            Err(e) => hublot_core::applog::warn(&format!("Relevés du tableau de bord illisibles : {e:#}")),
        }
    }

    /// Retient ce qu'un onglet d'hyperviseur ou de Veeam vient de lire.
    pub fn record_reading(&mut self, id: Uuid, read: Result<Content, String>) {
        if self.demo {
            return;
        }
        let r = self.dashboard.readings.entry(id).or_default();
        match read {
            Ok(c) => *r = Reading { ok: Some((now_unix(), c)), failed: None },
            Err(why) => r.failed = Some((now_unix(), why)),
        }
        self.dashboard.dirty.get_or_insert_with(Instant::now);
    }

    /// Écrit les relevés, une fois par minute au plus.
    pub fn save_readings(&mut self, now: bool) {
        if self.demo || self.read_only || !self.dashboard.dirty.is_some_and(|t| now || t.elapsed() > Duration::from_secs(60)) {
            return;
        }
        self.dashboard.dirty = None;
        let db = &self.db;
        self.dashboard.readings.retain(|id, _| db.get(*id).is_some());
        if let Err(e) = overview::save(&overview::path_for(&self.db_path), &self.dashboard.readings) {
            hublot_core::applog::warn(&format!("Relevés du tableau de bord non enregistrés : {e:#}"));
        }
    }

    fn cards(&self) -> Vec<Card> {
        let clients = overview::clients(&self.db, self.db.settings.client_level);
        clients
            .into_iter()
            .map(|(name, ids)| {
                let mut c = Card { name, entries: ids.len(), ..Default::default() };
                for e in ids.iter().filter_map(|id| self.db.get(*id)) {
                    match self.health.of(e.id) {
                        Some(Health::Up) => c.up += 1,
                        Some(Health::Down) => c.down.push((e.id, e.name.clone())),
                        Some(Health::Unknown) => c.unknown += 1,
                        None => {}
                    }
                    if e.is_hypervisor() || e.is_veeam() {
                        c.servers.push((e.id, e.name.clone(), self.dashboard.readings.get(&e.id).cloned()));
                    }
                    if let Some(at) = e.last_used {
                        c.recent.push((e.id, e.name.clone(), at));
                    }
                }
                c.recent.sort_by_key(|r| std::cmp::Reverse(r.2));
                c.recent.truncate(3);
                c
            })
            .collect()
    }

    pub fn dashboard_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(RichText::new("Tableau de bord").heading());
        ui.add_space(theme::SPACE_S);
        let intro = "Ce que Hublot sait déjà, client par client. Rien n'est demandé aux serveurs ici : ouvre la fiche d'un hyperviseur ou de Veeam pour rafraîchir son état.";
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(crate::settings_ui::PAGE_W));
            ui.label(RichText::new(intro).color(p.muted));
        });
        ui.add_space(theme::SPACE_ML);
        let cards = self.cards();
        let alerts = cards.iter().filter(|c| c.alert()).count();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            let (text, color) = match alerts {
                0 => ("Aucune erreur connue".to_string(), p.muted),
                n => (format!("{} avec une erreur", count(n, "client", "clients")), p.danger),
            };
            ui.label(RichText::new(text).strong().color(color));
            ui.add_space(theme::SPACE_L);
            ui.checkbox(&mut self.dashboard.only_alerts, "Seulement les erreurs");
            ui.add_space(theme::SPACE_L);
            ui.label("Un client =");
            let label = |l: u8| match l {
                0 => "automatique",
                1 => "dossier principal",
                _ => "sous-dossier",
            };
            let level = &mut self.db.settings.client_level;
            egui::ComboBox::from_id_salt("client-level").selected_text(label(*level)).show_ui(ui, |ui| {
                for l in 0..=2 {
                    changed |= ui.selectable_value(level, l, label(l)).changed();
                }
            });
        });
        if changed {
            self.save();
        }
        ui.add_space(theme::SPACE_ML);
        if cards.is_empty() {
            ui.label(RichText::new("Le carnet est vide : ajoute des connexions, rangées dans un dossier par client.").color(p.muted));
        } else if self.dashboard.only_alerts && alerts == 0 {
            ui.label(RichText::new("Aucun client n'a d'erreur connue.").color(p.muted));
        }
        let now = now_unix();
        let mut open = None;
        for c in cards.iter().filter(|c| !self.dashboard.only_alerts || c.alert()) {
            card_ui(ui, p, c, now, &mut open);
        }
        if let Some(id) = open {
            self.show_entry(id);
        }
    }

    pub fn open_dashboard(&mut self) {
        self.open_tab(Tab::Dashboard);
    }
}

fn card_ui(ui: &mut egui::Ui, p: &Palette, c: &Card, now: u64, open: &mut Option<Uuid>) {
    let border = if c.alert() { p.danger } else { p.border };
    egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(crate::settings_ui::PAGE_W));
            ui.horizontal_wrapped(|ui| {
                let name = if c.name.is_empty() { "Sans dossier".to_string() } else { c.name.replace('/', " › ") };
                ui.label(RichText::new(name).size(15.0).family(theme::semibold()));
                ui.label(RichText::new(count(c.entries, "connexion", "connexions")).color(p.muted));
            });
            ui.add_space(theme::SPACE_S);
            // Hauteur d'une ligne de texte : l'intitulé et son contenu restent alignés.
            ui.spacing_mut().interact_size.y = 20.0;
            egui::Grid::new(("carte", &c.name)).num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                let head = |ui: &mut egui::Ui, t: &str| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(130.0);
                        ui.add(egui::Label::new(RichText::new(t).color(p.muted)).truncate());
                    });
                };
                head(ui, "Serveurs");
                ui.horizontal_wrapped(|ui| {
                    if c.followed() == 0 {
                        ui.label(RichText::new("État en direct non activé pour ce dossier").color(p.muted));
                        return;
                    }
                    for (id, name) in &c.down {
                        link(ui, *id, &format!("{name} ne répond pas"), p.danger, open);
                    }
                    if c.up > 0 {
                        line(ui, p, Tone::Ok, &count(c.up, "répond", "répondent"));
                    }
                    if c.unknown > 0 {
                        line(ui, p, Tone::Info, &format!("{} sans réponse connue", c.unknown));
                    }
                    ui.label(RichText::new("en direct").small().color(p.muted));
                });
                ui.end_row();
                for (id, name, reading) in &c.servers {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(130.0);
                        if ui.add(egui::Link::new(RichText::new(short(name)))).on_hover_text(name).clicked() {
                            *open = Some(*id);
                        }
                    });
                    ui.vertical(|ui| server_ui(ui, p, reading.as_ref(), now));
                    ui.end_row();
                }
                if !c.recent.is_empty() {
                    head(ui, "Dernières visites");
                    ui.horizontal_wrapped(|ui| {
                        for (id, name, at) in &c.recent {
                            link(ui, *id, name, p.text, open);
                            ui.label(RichText::new(age(now, *at)).small().color(p.muted));
                        }
                    });
                    ui.end_row();
                }
            });
        });
    ui.add_space(theme::SPACE_M);
}

/// Nom coupé à la largeur de la première colonne ; entier dans l'infobulle.
fn short(name: &str) -> String {
    if name.chars().count() <= 18 {
        return name.into();
    }
    name.chars().take(17).chain(['…']).collect()
}

fn server_ui(ui: &mut egui::Ui, p: &Palette, reading: Option<&Reading>, now: u64) {
    let empty = Reading::default();
    let r = reading.unwrap_or(&empty);
    if let Some((at, why)) = &r.failed {
        ui.add(egui::Label::new(RichText::new(format!("Dernière lecture impossible {} : {why}", age(now, *at))).color(p.warn)).wrap());
    }
    let Some((at, content)) = &r.ok else {
        if r.failed.is_none() {
            ui.label(RichText::new("Jamais lu : ouvre cette fiche une fois").color(p.muted));
        }
        return;
    };
    let old = now.saturating_sub(*at) > OLD;
    for (tone, text) in describe(content) {
        line(ui, p, tone, &text);
    }
    let when = format!("Relevé {}{}", age(now, *at), if old { ", à rafraîchir" } else { "" });
    ui.label(RichText::new(when).small().color(if old { p.warn } else { p.muted }));
}

fn line(ui: &mut egui::Ui, p: &Palette, tone: Tone, text: &str) {
    let color = match tone {
        Tone::Ok => p.ok,
        Tone::Info => p.text,
        Tone::Warning => p.warn,
        Tone::Error => p.danger,
    };
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

fn link(ui: &mut egui::Ui, id: Uuid, text: &str, color: egui::Color32, open: &mut Option<Uuid>) {
    if ui.add(egui::Link::new(RichText::new(text).color(color))).clicked() {
        *open = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(content: Option<Content>) -> Card {
        let r = content.map(|c| Reading { ok: Some((1, c)), failed: None });
        Card { servers: vec![(Uuid::nil(), "s".into(), r)], ..Default::default() }
    }

    /// Une donnée absente, une lecture ratée ou une VM éteinte ne sont pas des erreurs du client.
    #[test]
    fn only_known_errors_raise_an_alert() {
        let vms = |stopped: Vec<String>, nodes_down| Content::Machines { on: 1, stopped, other: vec![], nodes_down };
        assert!(!card(None).alert());
        assert!(!card(Some(vms(vec!["a".into()], vec![]))).alert());
        assert!(card(Some(vms(vec![], vec!["pve2".into()]))).alert());
        let jobs = |failed, warnings| Content::Backups { jobs: 2, failed, warnings, unknown: 0, repositories_down: vec![] };
        assert!(!card(Some(jobs(vec![], vec!["w".into()]))).alert());
        assert!(card(Some(jobs(vec!["f".into()], vec![]))).alert());
        let failed = Reading { ok: None, failed: Some((2, "délai".into())) };
        assert!(!Card { servers: vec![(Uuid::nil(), "s".into(), Some(failed))], ..Default::default() }.alert());
    }

    #[test]
    fn long_lists_are_shortened_and_worst_comes_first() {
        let failed: Vec<String> = (1..=6).map(|i| format!("j{i}")).collect();
        let d = describe(&Content::Backups { jobs: 8, failed, warnings: vec![], unknown: 1, repositories_down: vec![] });
        assert_eq!(d[0], (Tone::Error, "6 sauvegardes en échec : j1, j2, j3, j4 et 2 autres".into()));
        assert_eq!(d.last().unwrap().1, "1 travail réussi sur 8");
    }
}
