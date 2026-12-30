//! Onglet d'un serveur Veeam Backup & Replication : travaux, historique et dépôts.
//! Les appels au serveur vivent dans un fil ; l'interface n'attend jamais.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};
use hublot_core::hyper::Error;
use hublot_core::lang::{decimal, percent};
use hublot_core::veeam::{Job, JobOp, Outcome, Overview, Veeam};
use hublot_core::Entry;
use zeroize::Zeroizing;

use crate::hyper_ui::{base, door, Door, HyperAction, State};
use crate::journal_ui::table_row;
use crate::theme::{self, ic, Palette};

/// Relecture quand l'onglet est à l'écran.
const REFRESH: Duration = Duration::from_secs(30);
const TIMEOUT_MS: i32 = 15_000;
const ROW_H: f32 = 32.0;
const NARROW: f32 = 700.0;

enum Cmd {
    Refresh,
    Do(Box<Job>, JobOp),
}

enum Event {
    Ready,
    Failed(Error),
    Overview(Result<Overview, Error>),
    Done(Box<Job>, JobOp, Result<(), Error>),
}

struct Worker {
    client: Veeam,
    rx: Receiver<Cmd>,
    tx: Sender<Event>,
    ctx: egui::Context,
    visible: Arc<AtomicBool>,
}

impl Worker {
    fn send(&self, ev: Event) {
        let _ = self.tx.send(ev);
        self.ctx.request_repaint();
    }

    /// Refait la connexion une fois si la session a expiré.
    fn call<T>(&mut self, f: impl Fn(&mut Veeam) -> Result<T, Error>) -> Result<T, Error> {
        match f(&mut self.client) {
            Err(Error::Expired) => {
                self.client.login()?;
                f(&mut self.client)
            }
            other => other,
        }
    }

    fn run(mut self) {
        if let Err(e) = self.client.login() {
            return self.send(Event::Failed(e));
        }
        self.send(Event::Ready);
        let mut next = Instant::now();
        loop {
            match self.rx.recv_timeout(next.saturating_duration_since(Instant::now()).min(Duration::from_secs(1))) {
                Ok(Cmd::Refresh) => next = Instant::now(),
                Ok(Cmd::Do(job, op)) => {
                    let r = self.call(|c| c.act(&job, op));
                    self.send(Event::Done(job, op, r));
                    next = Instant::now() + Duration::from_secs(2);
                }
                Err(RecvTimeoutError::Disconnected) => return self.client.logout(),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if Instant::now() >= next && self.visible.load(Ordering::Relaxed) {
                let r = self.call(|c| c.overview());
                // Mot de passe changé depuis : ne pas insister, le compte serait bloqué.
                let refused = matches!(r, Err(Error::Login(_)));
                self.send(Event::Overview(r));
                if refused {
                    return;
                }
                next = Instant::now() + REFRESH;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Jobs,
    History,
    Repositories,
}

pub struct VeeamHost {
    entry: Entry,
    password: Zeroizing<String>,
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
    visible: Arc<AtomicBool>,
    state: State,
    data: Overview,
    loaded: bool,
    /// Dernière actualisation en échec : ce qui est affiché date.
    stale: Option<String>,
    view: View,
    filter: String,
    selected: Option<String>,
    confirm: Option<(Job, JobOp)>,
    /// Travail dont une action est en route.
    busy: Option<String>,
    demo: bool,
}

impl VeeamHost {
    pub fn new(ctx: &egui::Context, entry: Entry, password: Option<Zeroizing<String>>) -> Self {
        let mut h = Self::idle(entry, password.unwrap_or_default());
        if h.password.is_empty() || h.entry.username.trim().is_empty() {
            h.state = State::Login(String::new());
        } else {
            h.start(ctx);
        }
        h
    }

    fn idle(entry: Entry, password: Zeroizing<String>) -> Self {
        Self {
            entry,
            password,
            tx: channel().0,
            rx: channel().1,
            visible: Arc::new(AtomicBool::new(true)),
            state: State::Connecting,
            data: Default::default(),
            loaded: false,
            stale: None,
            view: View::Jobs,
            filter: String::new(),
            selected: None,
            confirm: None,
            busy: None,
            demo: false,
        }
    }

    /// Sauvegardes fictives, sans aucun appel réseau.
    pub fn demo(entry: Entry, data: Overview, dialog: &str) -> Self {
        let mut h = Self::idle(entry, Default::default());
        h.view = match dialog {
            "veeam-historique" => View::History,
            "veeam-depots" => View::Repositories,
            _ => View::Jobs,
        };
        h.selected = data.jobs.get(1).map(|j| j.id.clone());
        if dialog == "veeam-confirmer" {
            h.confirm = data.jobs.get(1).map(|j| (j.clone(), JobOp::Retry));
        }
        (h.data, h.loaded, h.state, h.demo) = (data, true, State::Ready, true);
        h
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (etx, erx) = channel();
        (self.tx, self.rx, self.state, self.busy) = (tx, erx, State::Connecting, None);
        match crate::http::WinHttp::new(&base(&self.entry), self.entry.cert_sha256.as_deref(), TIMEOUT_MS, Default::default()) {
            Ok(http) => {
                let client = Veeam::new(&self.entry.full_username(), self.password.clone(), Box::new(http));
                let w = Worker { client, rx, tx: etx, ctx: ctx.clone(), visible: self.visible.clone() };
                std::thread::spawn(move || w.run());
            }
            Err(e) => self.state = State::Failed(e.to_string()),
        }
    }

    /// Certificat accepté : enregistré par l'application, puis nouvelle tentative.
    pub fn trust(&mut self, ctx: &egui::Context, sha: &str) {
        self.entry.cert_sha256 = Some(sha.to_string());
        self.start(ctx);
    }

    pub fn connecting(&self) -> bool {
        matches!(self.state, State::Connecting) || self.ready() && !self.loaded
    }

    pub fn ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }

    pub fn ended(&self) -> bool {
        matches!(self.state, State::Failed(_))
    }

    /// Dernier refus ou échec affiché.
    pub fn failure(&self) -> Option<String> {
        self.state.failure()
    }

    pub fn modal(&self) -> bool {
        self.confirm.is_some()
    }

    /// Liste vide : une lecture ratée ne dit rien du serveur.
    fn none(&self, text: &'static str) -> &'static str {
        if self.stale.is_some() {
            tr!("Liste indisponible.")
        } else {
            text
        }
    }

    /// Onglet caché : les travaux ne sont plus relus.
    pub fn set_visible(&self, on: bool) {
        self.visible.store(on, Ordering::Relaxed);
    }

    fn poll(&mut self, out: &mut Vec<HyperAction>) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Ready => self.state = State::Ready,
                Event::Failed(e) | Event::Overview(Err(e @ Error::Login(_))) => {
                    out.push(HyperAction::Reading(Err(e.to_string())));
                    self.state = match e {
                        Error::Certificate(sha) => State::Certificate(sha, false),
                        Error::CertificateChanged(sha) => State::Certificate(sha, true),
                        Error::Login(_) => {
                            // Un champ encore plein ferait taper le nouveau à la suite.
                            self.password = Default::default();
                            State::Login(e.to_string())
                        }
                        e => State::Failed(e.to_string()),
                    }
                }
                Event::Overview(Ok(o)) => {
                    out.push(HyperAction::Reading(Ok((&o).into())));
                    (self.data, self.loaded, self.stale) = (o, true, None);
                }
                Event::Overview(Err(e)) => {
                    out.push(HyperAction::Reading(Err(e.to_string())));
                    (self.loaded, self.stale) = (true, Some(e.to_string()));
                }
                Event::Done(job, op, r) => {
                    self.busy = None;
                    out.push(match r {
                        Ok(()) => HyperAction::Ok(tr!("{} : demande envoyée à Veeam ({})", job.name, op.label().to_lowercase())),
                        Err(e) => HyperAction::Error(tr!("{} : {}. {e}", job.name, op.label().to_lowercase(), e = e)),
                    });
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> Vec<HyperAction> {
        let mut out = Vec::new();
        self.poll(&mut out);
        let p = theme::palette(ui.ctx());
        if !self.ready() {
            match door(ui, &p, &self.state, &mut self.entry, &mut self.password, &mut Default::default()) {
                Some(Door::Trust(sha)) => out.push(HyperAction::Trust(sha)),
                Some(Door::Restart) => self.start(&ui.ctx().clone()),
                Some(Door::Code) | None => {}
            }
            return out;
        }
        if !self.demo {
            ui.ctx().request_repaint_after(REFRESH);
        }
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
            self.head_ui(ui, &p, &mut out);
            if !self.loaded {
                ui.spinner();
                return;
            }
            match self.view {
                View::Jobs => self.jobs_ui(ui, &p),
                View::History => self.history_ui(ui, &p),
                View::Repositories => self.repositories_ui(ui, &p),
            }
        });
        self.confirm_ui(ui.ctx(), &p, &mut out);
        out
    }

    fn head_ui(&mut self, ui: &mut egui::Ui, p: &Palette, out: &mut Vec<HyperAction>) {
        let name = if self.data.server.is_empty() { &self.entry.name } else { &self.data.server };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(name).heading());
            if !self.data.version.is_empty() {
                ui.label(RichText::new(format!("Veeam {}", self.data.version)).color(p.muted));
            }
        });
        let count = |o: Outcome| self.data.jobs.iter().filter(|j| j.last == o).count();
        let running = self.data.jobs.iter().filter(|j| j.running()).count();
        ui.horizontal_wrapped(|ui| {
            let (failed, warned, good) = (count(Outcome::Failed), count(Outcome::Warning), count(Outcome::Success));
            for (n, text, color) in [
                (failed, tr!("{} en échec", failed), p.danger),
                (warned, tr!("{} avec avertissement", warned), p.warn),
                (good, trn!("{} réussi(s)", good), p.ok),
                (running, tr!("{} en cours", running), p.accent),
            ] {
                ui.label(RichText::new(text).color(if n > 0 { color } else { p.muted }));
                ui.add_space(theme::SPACE_S);
            }
        });
        if let Some(why) = &self.stale {
            theme::error_text(ui, tr!("Non actualisé : {why}", why = why));
        }
        for m in &self.data.missing {
            ui.label(RichText::new(m).small().color(p.muted));
        }
        ui.add_space(theme::SPACE_M);
        ui.horizontal_wrapped(|ui| {
            for (v, label) in [(View::Jobs, tr!("Travaux")), (View::History, tr!("Historique")), (View::Repositories, tr!("Dépôts"))] {
                ui.selectable_value(&mut self.view, v, label);
            }
            ui.add_space(theme::SPACE_M);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr!("Filtrer")).desired_width(150.0));
            if theme::ghost_icon(ui, ic::REFRESH, tr!("Actualiser maintenant")).clicked() {
                self.send(Cmd::Refresh, out);
            }
        });
        ui.add_space(theme::SPACE_M);
    }

    fn send(&self, cmd: Cmd, out: &mut Vec<HyperAction>) {
        if self.demo {
            out.push(HyperAction::Ok(tr!("Démo : action simulée").into()));
        } else {
            let _ = self.tx.send(cmd);
        }
    }

    fn matches(&self, text: &str) -> bool {
        text.to_lowercase().contains(&self.filter.trim().to_lowercase())
    }

    fn jobs_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let selected = self.selected.as_ref().and_then(|id| self.data.jobs.iter().find(|j| j.id == *id)).cloned();
        ui.horizontal_wrapped(|ui| match &selected {
            None => {
                ui.label(RichText::new(tr!("Sélectionne un travail pour le démarrer, le relancer ou l'arrêter.")).color(p.muted));
            }
            Some(j) => {
                ui.label(RichText::new(&j.name).strong());
                self.job_buttons(ui, j);
            }
        });
        ui.add_space(theme::SPACE_M);
        let rows: Vec<Job> =
            self.data.jobs.iter().filter(|j| self.matches(&format!("{} {} {}", j.name, j.kind, j.repository))).cloned().collect();
        // Volet étroit : l'essentiel, sans date coupée (part nulle = colonne retirée).
        let narrow = ui.available_width() < NARROW;
        let w = if narrow { [0.3, 0.0, 0.2, 0.24, 0.26, 0.0, 0.0] } else { [0.24, 0.16, 0.13, 0.14, 0.12, 0.12, 0.09] };
        head(
            ui,
            p,
            &[tr!("Travail"), tr!("Type"), tr!("État"), tr!("Dernier résultat"), tr!("Dernier passage"), tr!("Prochain"), tr!("Objets")],
            &w,
        );
        if rows.is_empty() {
            return empty(ui, p, self.data.jobs.is_empty(), self.none(tr!("Aucun travail visible avec ce compte.")));
        }
        egui::ScrollArea::vertical().id_salt("veeam-jobs").auto_shrink(false).show_rows(ui, ROW_H, rows.len(), |ui, range| {
            for j in &rows[range] {
                let state = match j.progress.filter(|_| j.running()) {
                    Some(n) => format!("{} {}", j.status_label(), percent(n as f64)),
                    None => j.status_label().to_string(),
                };
                let objects = j.objects.to_string();
                let cells: [(&str, f32, Color32); 7] = [
                    (&j.name, w[0], p.text),
                    (&j.kind, w[1], p.muted),
                    (&state, w[2], if j.running() { p.accent } else { p.muted }),
                    (j.last.label(), w[3], color(p, j.last)),
                    (dash(&j.last_run), w[4], p.text),
                    (dash(&j.next_run), w[5], p.text),
                    (&objects, w[6], p.muted),
                ];
                let r = row(ui, p, &cells, false);
                if self.selected.as_ref() == Some(&j.id) {
                    ui.painter().rect_stroke(r.rect, theme::RADIUS as f32, egui::Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
                }
                if r.clicked() || r.secondary_clicked() {
                    self.selected = Some(j.id.clone());
                }
                r.context_menu(|ui| self.job_buttons(ui, j));
            }
        });
    }

    fn job_buttons(&mut self, ui: &mut egui::Ui, j: &Job) {
        for op in JobOp::ALL {
            let on = self.busy.is_none() && op.allowed(j);
            if ui.add_enabled(on, egui::Button::new(op.label())).clicked() {
                self.confirm = Some((j.clone(), op));
                ui.close();
            }
        }
    }

    fn history_ui(&self, ui: &mut egui::Ui, p: &Palette) {
        let rows: Vec<_> = self.data.sessions.iter().filter(|s| self.matches(&format!("{} {} {}", s.name, s.kind, s.message))).collect();
        let narrow = ui.available_width() < NARROW;
        let w = if narrow { [0.3, 0.0, 0.24, 0.22, 0.0, 0.24] } else { [0.24, 0.16, 0.14, 0.12, 0.12, 0.22] };
        head(ui, p, &[tr!("Travail"), tr!("Type"), tr!("Résultat"), tr!("Début"), tr!("Fin"), tr!("Message")], &w);
        if rows.is_empty() {
            return empty(ui, p, self.data.sessions.is_empty(), self.none(tr!("Aucun passage récent visible avec ce compte.")));
        }
        egui::ScrollArea::vertical().id_salt("veeam-history").auto_shrink(false).show_rows(ui, ROW_H, rows.len(), |ui, range| {
            for s in &rows[range] {
                let (label, c) = if s.running { (tr!("En cours"), p.accent) } else { (s.outcome.label(), color(p, s.outcome)) };
                let end = if s.running { "—" } else { dash(&s.end) };
                let cells: [(&str, f32, Color32); 6] = [
                    (&s.name, w[0], p.text),
                    (&s.kind, w[1], p.muted),
                    (label, w[2], c),
                    (dash(&s.start), w[3], p.text),
                    (end, w[4], p.text),
                    (dash(&s.message), w[5], p.muted),
                ];
                let r = row(ui, p, &cells, false);
                if !s.message.is_empty() {
                    r.on_hover_text(&s.message);
                }
            }
        });
    }

    fn repositories_ui(&self, ui: &mut egui::Ui, p: &Palette) {
        let rows: Vec<_> = self.data.repositories.iter().filter(|r| self.matches(&format!("{} {} {}", r.name, r.host, r.path))).collect();
        let w = [0.24, 0.18, 0.26, 0.2, 0.12];
        head(ui, p, &[tr!("Dépôt"), tr!("Serveur"), tr!("Chemin"), tr!("Occupation"), tr!("État")], &w);
        if rows.is_empty() {
            return empty(ui, p, self.data.repositories.is_empty(), self.none(tr!("Aucun dépôt visible avec ce compte.")));
        }
        egui::ScrollArea::vertical().id_salt("veeam-repos").auto_shrink(false).show_rows(ui, ROW_H, rows.len(), |ui, range| {
            for r in &rows[range] {
                let used = r.used();
                let text = used.map_or("—".into(), |u| {
                    tr!("{} de {}", percent(u as f64 * 100.0), decimal(format!("{:.1} {}", r.capacity_gb / 1024.0, tr!("To"))))
                });
                let full = used.is_some_and(|u| u > 0.9);
                let (state, c) = match r.online {
                    Some(true) => (tr!("En ligne"), p.ok),
                    Some(false) => (tr!("Hors ligne"), p.danger),
                    None => ("—", p.muted),
                };
                let cells: [(&str, f32, Color32); 5] = [
                    (&r.name, w[0], p.text),
                    (dash(&r.host), w[1], p.muted),
                    (dash(&r.path), w[2], p.muted),
                    (&text, w[3], if full { p.danger } else { p.text }),
                    (state, w[4], c),
                ];
                row(ui, p, &cells, false);
            }
        });
    }

    fn confirm_ui(&mut self, ctx: &egui::Context, p: &Palette, out: &mut Vec<HyperAction>) {
        let Some((job, op)) = &self.confirm else { return };
        let (title, text) = match op {
            JobOp::Start => (
                tr!("Démarrer « {} » ?", job.name),
                tr!("Le travail part maintenant, avec ses réglages habituels. Il peut ralentir les serveurs sauvegardés."),
            ),
            JobOp::Retry => (tr!("Relancer « {} » ?", job.name), tr!("Seuls les objets en échec au dernier passage sont repris.")),
            JobOp::Stop => (
                tr!("Arrêter « {} » ?", job.name),
                tr!("Veeam termine l'objet en cours, puis s'arrête. Les objets restants ne seront pas sauvegardés."),
            ),
        };
        let mut decision = None;
        let resp = egui::Modal::new(egui::Id::unique("veeam-confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("Serveur : {}", self.entry.name)).small().color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let fill = if *op == JobOp::Stop { p.danger } else { p.accent };
                let b = egui::Button::new(RichText::new(op.label()).color(p.on_accent)).fill(fill).min_size(egui::vec2(0.0, 32.0));
                if ui.add(b).clicked() {
                    decision = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    decision = Some(false);
                }
            });
        });
        if resp.should_close() {
            decision = Some(false);
        }
        let Some(yes) = decision else { return };
        if let Some((job, op)) = self.confirm.take().filter(|_| yes) {
            if !self.demo {
                self.busy = Some(job.id.clone());
            }
            self.send(Cmd::Do(Box::new(job), op), out);
        }
    }
}

fn head(ui: &mut egui::Ui, p: &Palette, names: &[&str], w: &[f32]) {
    let cells: Vec<_> = names.iter().zip(w).map(|(n, w)| (*n, *w, p.muted)).collect();
    row(ui, p, &cells, true);
}

fn row(ui: &mut egui::Ui, p: &Palette, cells: &[(&str, f32, Color32)], head: bool) -> egui::Response {
    let shown: Vec<_> = cells.iter().filter(|c| c.1 > 0.0).copied().collect();
    table_row(ui, p, &shown, head)
}

fn empty(ui: &mut egui::Ui, p: &Palette, none: bool, text: &str) {
    ui.add_space(theme::SPACE_L);
    ui.label(RichText::new(if none { text } else { tr!("Rien ne correspond au filtre.") }).color(p.muted));
}

fn dash(s: &str) -> &str {
    if s.is_empty() {
        "—"
    } else {
        s
    }
}

fn color(p: &Palette, o: Outcome) -> Color32 {
    match o {
        Outcome::None => p.muted,
        Outcome::Success => p.ok,
        Outcome::Warning => p.warn,
        Outcome::Failed => p.danger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn draw(ctx: &egui::Context, h: &mut VeeamHost, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| {
            h.ui(ui);
        });
        out.textures_delta.clear();
        let text = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.visual_bounding_rect().center())),
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect()
    }

    fn click(ctx: &egui::Context, h: &mut VeeamHost, label: &str) {
        for _ in 0..3 {
            draw(ctx, h, vec![]);
        }
        let pos = draw(ctx, h, vec![]).into_iter().rfind(|(t, _)| t == label).unwrap_or_else(|| panic!("« {label} » absent")).1;
        let button =
            |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(ctx, h, vec![egui::Event::PointerMoved(pos)]);
        draw(ctx, h, vec![button(true)]);
        draw(ctx, h, vec![button(false)]);
    }

    /// Faux serveur Veeam en HTTP : connexion, lecture, session expirée, action, déconnexion.
    fn server() -> (String, std::sync::mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let (mut tokens, mut expired) = (0, false);
            for s in l.incoming() {
                let mut s = s.unwrap();
                let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
                let text = loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    got.extend_from_slice(&buf[..n]);
                    let t = String::from_utf8_lossy(&got).into_owned();
                    let len = t.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|v| v.trim().parse().ok()));
                    let whole = t.split_once("\r\n\r\n").is_some_and(|(_, b)| b.len() >= len.unwrap_or(0usize));
                    if n == 0 || whole {
                        break t;
                    }
                };
                let line = text.lines().next().unwrap_or_default().to_string();
                let auth = text.contains(&format!("Bearer jeton-{tokens}"));
                let (code, body) = if line.contains("/oauth2/token") {
                    tokens += 1;
                    (200, format!(r#"{{"access_token":"jeton-{tokens}"}}"#))
                } else if !auth {
                    (401, String::new())
                } else if line.contains("/jobs/states") && !expired {
                    expired = true;
                    (401, String::new())
                } else if line.contains("/jobs/states") {
                    (
                        200,
                        r#"{"data":[{"id":"j1","name":"Nuit","status":"inactive","lastResult":"Failed"}],"pagination":{"total":1}}"#.into(),
                    )
                } else if line.contains("repositories") {
                    (403, String::new())
                } else {
                    (200, "{}".into())
                };
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = tx.send(line);
            }
        });
        (url, rx)
    }

    #[test]
    fn du_mot_de_passe_a_l_action_confirmee() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, hublot_core::ThemeChoice::Dark);
        let (url, seen) = server();
        let mut e = Entry::new("Veeam", hublot_core::Protocol::Web);
        (e.host, e.web_kind, e.username) = (url, hublot_core::WebKind::Veeam, "essai".into());
        let mut h = VeeamHost::new(&ctx, e, Some(Zeroizing::new("fictif".into())));
        let limit = Instant::now() + Duration::from_secs(20);
        while h.connecting() {
            assert!(Instant::now() < limit && !h.ended(), "jamais connecté");
            draw(&ctx, &mut h, vec![]);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!((h.data.jobs.len(), h.data.missing.len()), (1, 1), "session expirée rouverte, dépôts refusés");
        click(&ctx, &mut h, "Nuit");
        click(&ctx, &mut h, "Relancer les échecs");
        let sent = |l: &str| l.starts_with("POST") && l.contains("/jobs/");
        assert!(!seen.try_iter().any(|l| sent(&l)), "rien avant la confirmation");
        click(&ctx, &mut h, "Annuler");
        assert!(h.confirm.is_none() && !seen.try_iter().any(|l| sent(&l)));
        click(&ctx, &mut h, "Relancer les échecs");
        click(&ctx, &mut h, "Relancer les échecs");
        let next = || seen.recv_timeout(Duration::from_secs(10)).expect("requête attendue");
        while !next().contains("POST /api/v1/jobs/j1/retry") {}
        drop(h);
        while !next().contains("/oauth2/logout") {}
    }
}
