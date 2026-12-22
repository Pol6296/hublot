//! Onglet Supervision (Problèmes, Dashboards, Mode TV), pastilles de l'arbre et bloc de la fiche.
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Shape, Stroke};
use hublot_core::supervision::zabbix::severity_label;
use hublot_core::supervision::{Link, ServerKind, TvContent, TvPage};
use hublot_core::Entry;

use super::settings::{note, panel};
use super::state::{EntryState, Health, LOCKED};
use super::{duration, now, tv, Row};
use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic, Palette};

const ROW_H: f32 = 32.0;
const TEXT: f32 = 14.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Problems,
    Dashboards,
    Tv,
}

impl Section {
    const ALL: [Section; 3] = [Self::Problems, Self::Dashboards, Self::Tv];

    fn label(self) -> &'static str {
        match self {
            Self::Problems => "Problèmes",
            Self::Dashboards => "Dashboards",
            Self::Tv => "Mode TV",
        }
    }

    /// Nom utilisé en ligne de commande.
    pub fn from_arg(s: &str) -> Option<Self> {
        match s {
            "problemes" => Some(Self::Problems),
            "dashboards" => Some(Self::Dashboards),
            "tv" => Some(Self::Tv),
            _ => None,
        }
    }
}

/// Action qui change d'onglet : faite une fois le dock dessiné, sinon il rendrait la main à l'onglet cliqué.
pub enum Next {
    Connect(uuid::Uuid),
    Dashboard(String, String),
    AddServer,
}

#[derive(Default)]
pub struct ViewState {
    next: Option<Next>,
    pub section: Section,
    filter: String,
    /// Écrans branchés, relus à l'ouverture de la section.
    screens: Option<Vec<tv::Screen>>,
    /// Écran choisi, par sa position.
    rect: Option<[i32; 4]>,
    /// Recherche dans le menu d'ajout à la playlist.
    pick: String,
    /// Durée modifiée, à enregistrer une fois la saisie finie.
    unsaved: bool,
}

impl ViewState {
    fn screens(&mut self) {
        if self.screens.is_none() {
            self.found(tv::screens());
        }
    }

    /// Écrans relus : celui déjà choisi le reste. Sinon un autre que le principal
    /// (origine 0, 0), s'il existe : celui-là sert à travailler.
    fn found(&mut self, list: Vec<tv::Screen>) {
        if self.rect.is_none_or(|r| list.iter().all(|s| s.rect != r)) {
            self.rect = list.iter().find(|s| s.rect[..2] != [0, 0]).or(list.first()).map(|s| s.rect);
        }
        self.screens = Some(list);
    }

    /// Écran choisi, s'il est toujours branché.
    pub fn screen(&mut self) -> Option<[i32; 4]> {
        self.screens();
        let rect = self.rect?;
        let list = tv::screens();
        let there = list.iter().any(|s| s.rect == rect);
        self.found(list);
        there.then_some(rect)
    }
}

/// Mots d'une gravité, en milieu de phrase.
fn severity_text(severity: u8) -> String {
    severity_label(severity).to_lowercase()
}

fn severity_color(p: &Palette, severity: u8) -> Color32 {
    match severity {
        4.. => p.danger,
        2 | 3 => p.warn,
        _ => p.muted,
    }
}

/// Jauge à cinq crans : la gravité se lit sans la couleur.
fn gauge(painter: &egui::Painter, p: &Palette, left: egui::Pos2, severity: u8) {
    for i in 0..5u8 {
        let r = Rect::from_min_size(left + egui::vec2(f32::from(i) * 6.0, -5.0), egui::vec2(4.0, 12.0));
        if i < severity {
            painter.rect_filled(r, CornerRadius::same(1), severity_color(p, severity));
        } else {
            painter.rect_stroke(r, CornerRadius::same(1), Stroke::new(1.0, p.muted), egui::StrokeKind::Inside);
        }
    }
}
const GAUGE_W: f32 = 28.0;

/// Pastille d'environ 10 points : une forme par état, la couleur en plus.
pub fn mark(painter: &egui::Painter, p: &Palette, c: egui::Pos2, health: Health) {
    match health {
        Health::Ok => {
            painter.circle_filled(c, 4.5, p.ok);
        }
        Health::Problem(severity) => {
            let points = vec![c + egui::vec2(0.0, -5.5), c + egui::vec2(5.5, 4.5), c + egui::vec2(-5.5, 4.5)];
            painter.add(Shape::convex_polygon(points, if severity >= 4 { p.danger } else { p.warn }, Stroke::NONE));
        }
        Health::Maintenance => {
            painter.rect_filled(Rect::from_center_size(c, egui::vec2(11.0, 4.0)), CornerRadius::same(1), p.muted);
        }
        Health::Unknown => {
            painter.circle_stroke(c, 4.0, Stroke::new(1.5, p.muted));
        }
        Health::Choose => {
            painter.text(c, Align2::CENTER_CENTER, "?", FontId::new(14.0, theme::semibold()), p.text);
        }
    }
}

/// État d'une fiche en une phrase.
pub fn summary(s: &EntryState) -> String {
    match s.health {
        Health::Unknown => format!("Zabbix : état inconnu ({})", s.reason),
        Health::Choose if s.lost => "Zabbix : l'hôte choisi n'existe plus".into(),
        Health::Choose => "Zabbix : hôte à choisir".into(),
        Health::Ok => "Zabbix : aucun problème".into(),
        Health::Maintenance => "Zabbix : en maintenance".into(),
        Health::Problem(severity) => format!("Zabbix : problème, gravité « {} »", severity_text(severity)),
    }
}

/// Texte coupé par « … » dans une colonne ; le survol de la ligne le montre en entier.
fn cell(ui: &egui::Ui, x: f32, y: f32, width: f32, text: &str, color: Color32) {
    let line = text.replace(['\n', '\r', '\t'], " ");
    let mut job = egui::text::LayoutJob::simple_singleline(line, FontId::proportional(TEXT), color);
    job.wrap = egui::text::TextWrapping {
        max_width: (width - theme::SPACE_ML).max(12.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(x, y - g.size().y / 2.0), g, color);
}

/// Ligne cliquable d'un tableau, avec survol et focus visibles.
fn table_row(ui: &mut egui::Ui, p: &Palette, id: (&str, usize), label: impl Fn() -> String) -> egui::Response {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), ROW_H));
    let r = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), p.raised);
    }
    if r.has_focus() {
        ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label()));
    r
}

fn header(ui: &mut egui::Ui, p: &Palette, columns: &[(&str, f32)]) {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), 24.0));
    let mut x = rect.left() + theme::SPACE_M;
    for (title, w) in columns {
        ui.painter().text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, title, FontId::new(13.0, theme::semibold()), p.muted);
        x += w;
    }
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, p.border));
}

/// Message d'un écran vide : ce qui manque, puis quoi faire.
fn empty(ui: &mut egui::Ui, p: &Palette, title: &str, help: &str) {
    ui.add_space(theme::SPACE_XL);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(17.0).family(theme::semibold()));
        ui.add_space(theme::SPACE_S);
        ui.label(RichText::new(help).color(p.muted));
        ui.add_space(theme::SPACE_L);
    });
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

impl HublotApp {
    pub fn supervision_next(&mut self) {
        match self.supervision.view.next.take() {
            Some(Next::Connect(id)) => {
                self.selected = Some(id);
                self.connect(id);
            }
            Some(Next::Dashboard(url, title)) => self.open_dashboard(&url, &title),
            Some(Next::AddServer) => self.open_supervision_settings(),
            None => {}
        }
    }

    pub fn open_supervision(&mut self, section: Section) {
        self.supervision.view.section = section;
        self.open_tab(Tab::Supervision);
    }

    /// Onglet Supervision. Dessiné sans défilement extérieur : chaque section a le sien.
    pub fn supervision_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        // Fenêtre basse : la place va au tableau, l'onglet porte déjà ce nom.
        if ui.available_height() >= 420.0 {
            ui.label(RichText::new("Supervision").heading());
            ui.add_space(theme::SPACE_M);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_S;
            for s in Section::ALL {
                let on = self.supervision.view.section == s;
                let button = egui::Button::selectable(on, RichText::new(s.label()).color(p.text)).min_size(egui::vec2(104.0, 32.0));
                if ui.add(button).clicked() {
                    self.supervision.view.section = s;
                    self.supervision.view.screens = None;
                }
            }
        });
        ui.add_space(theme::SPACE_L);
        match self.supervision.view.section {
            Section::Problems => self.problems_ui(ui, p),
            Section::Dashboards => self.dashboards_ui(ui, p),
            Section::Tv => {
                egui::ScrollArea::vertical().id_salt("supervision-tv").auto_shrink([false, false]).show(ui, |ui| self.tv_ui(ui, p));
            }
        }
    }

    /// Serveurs dont l'état est inconnu : raison et âge des données. Puis les autres, en une ligne.
    fn servers_banner(&mut self, ui: &mut egui::Ui, p: &Palette, kind: ServerKind) {
        let now = now();
        let locked = self.vault.is_none();
        let mut unknown = Vec::new();
        let (mut fine, mut oldest) = (0, 0);
        for s in self.supervision.servers(kind) {
            let poll = self.supervision.polls.get(&s.id);
            let last = poll.and_then(|p| p.last_ok);
            if !locked && poll.is_some_and(|p| p.known(now)) {
                fine += 1;
                oldest = oldest.max(now - last.unwrap_or(now));
                continue;
            }
            let failure = poll.and_then(|p| p.failure.clone());
            let why = match (locked, failure, last) {
                (true, ..) => LOCKED.to_string(),
                (_, Some(f), _) => f,
                (_, None, None) => "premier relevé en cours".into(),
                (_, None, Some(_)) => "relevé trop ancien".into(),
            };
            let age = last.map_or("aucune donnée".to_string(), |t| format!("données d'il y a {}", duration(now - t)));
            unknown.push(format!("{} : état inconnu, {why} ({age})", s.name));
        }
        if !unknown.is_empty() {
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.warn))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("supervision-unknown").max_height(120.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        unknown.iter().for_each(|t| note(ui, p, ic::WARNING, p.warn, t));
                    });
                    if locked {
                        ui.add_space(theme::SPACE_M);
                        if theme::primary_button(ui, ic::UNLOCK, "Ouvrir le coffre").clicked() {
                            self.ask_vault();
                        }
                    }
                });
            ui.add_space(theme::SPACE_M);
        }
        if fine > 0 {
            ui.horizontal(|ui| {
                let text = format!("{} à jour, relevé il y a {}", plural(fine, "serveur", "serveurs"), duration(oldest));
                ui.label(theme::icon(ic::CHECK, 13.0).color(p.ok));
                ui.label(RichText::new(text).size(13.0));
                if theme::ghost_icon(ui, ic::REFRESH, "Relever maintenant").clicked() {
                    self.supervision.refresh_now();
                }
            });
            ui.add_space(theme::SPACE_M);
        }
    }

    fn no_server(&mut self, ui: &mut egui::Ui, p: &Palette, title: &str, help: &str) {
        empty(ui, p, title, help);
        ui.vertical_centered(|ui| {
            if theme::primary_button(ui, ic::ADD, "Ajouter un serveur").clicked() {
                self.supervision.view.next = Some(Next::AddServer);
            }
        });
    }

    fn problems_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.supervision.servers(ServerKind::Zabbix).next().is_none() {
            self.no_server(ui, p, "Aucun serveur Zabbix", "Ajoute-en un pour voir ici les problèmes de tes clients.");
            return;
        }
        self.servers_banner(ui, p, ServerKind::Zabbix);
        let now = now();
        let board = &self.supervision.board;
        if board.rows.is_empty() {
            if board.servers.iter().all(|s| s.known(now)) {
                empty(ui, p, "Aucun problème", "Tous les serveurs ont répondu au dernier relevé.");
            } else {
                empty(ui, p, "État inconnu", "Impossible de dire s'il y a des problèmes tant qu'un serveur ne répond pas.");
            }
            return;
        }
        // Nombre de problèmes par gravité, de la pire à la moindre.
        let mut count = [0usize; 6];
        board.rows.iter().for_each(|r| count[usize::from(r.severity.min(5))] += 1);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_L;
            ui.label(RichText::new(plural(board.rows.len(), "problème", "problèmes")).size(17.0).family(theme::semibold()));
            for severity in (0..6u8).rev().filter(|s| count[usize::from(*s)] > 0) {
                // Largeur connue d'avance : le compteur passe à la ligne si la fenêtre est étroite.
                let text = format!("{} {}", count[usize::from(severity)], severity_text(severity));
                let g = ui.painter().layout_no_wrap(text.clone(), FontId::proportional(TEXT), p.text);
                let width = GAUGE_W + theme::SPACE_M + g.size().x;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(width, 20.0), Sense::hover());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
                gauge(ui.painter(), p, r.left_center(), severity);
                let at = egui::pos2(r.left() + GAUGE_W + theme::SPACE_M, r.center().y - g.size().y / 2.0);
                ui.painter().galley(at, g, p.text);
            }
        });
        ui.add_space(theme::SPACE_M);

        // Colonnes fixes d'abord ; le reste se partage entre hôte, client et problème.
        let full = ui.available_width() - 2.0 * theme::SPACE_M;
        let (severity_w, since_w) = (140.0, 88.0);
        let ack_w = if full >= 720.0 { 84.0 } else { 0.0 };
        let rest = (full - severity_w - since_w - ack_w).max(150.0);
        // Trop étroit : le client reste au survol.
        let (host, client) = if rest >= 360.0 { (0.32, 0.2) } else { (0.42, 0.0) };
        let widths = [severity_w, rest * host, rest * client, rest * (1.0 - host - client), since_w, ack_w];
        let title = |i: usize, t: &'static str| if widths[i] > 0.0 { t } else { "" };
        let titles = ["Gravité", "Hôte", title(2, "Client"), "Problème", "Depuis", title(5, "Acquitté")];
        header(ui, p, &std::array::from_fn::<_, 6, _>(|i| (titles[i], widths[i])));
        let mut open: Option<Option<uuid::Uuid>> = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("supervision-problems").auto_shrink([false, false]).show_rows(
            ui,
            ROW_H,
            board.rows.len(),
            |ui, range| {
                for i in range {
                    let r = &board.rows[i];
                    // Serveur sans état : dernier problème connu, à vérifier.
                    let current = board.current(r, now);
                    let ink = if current { p.text } else { p.muted };
                    let full_text =
                        || format!("{}{}", problem_text(r, now), if current { "" } else { "\nÀ vérifier : ce serveur ne répond plus" });
                    let resp = table_row(ui, p, ("probleme", i), full_text);
                    let y = resp.rect.center().y;
                    let mut x = resp.rect.left() + theme::SPACE_M;
                    gauge(ui.painter(), p, egui::pos2(x, y), r.severity);
                    cell(ui, x + GAUGE_W + theme::SPACE_M, y, severity_w - GAUGE_W, severity_label(r.severity), ink);
                    x += severity_w;
                    let since = duration(now - r.since);
                    let ack = if r.acknowledged { "Oui" } else { "" };
                    for (text, w) in [&r.host, &r.client, &r.name, &since, ack].into_iter().zip(&widths[1..]) {
                        if *w > 0.0 {
                            cell(ui, x, y, *w, text, ink);
                        }
                        x += w;
                    }
                    if resp.double_clicked() || resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        open = Some(r.entry);
                    }
                    resp.on_hover_text(full_text());
                }
            },
        );
        match open {
            Some(Some(id)) => self.supervision.view.next = Some(Next::Connect(id)),
            Some(None) => self.toasts.info("Aucune fiche ne correspond à cet hôte"),
            None => {}
        }
    }

    fn dashboards_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.supervision.servers(ServerKind::Grafana).next().is_none() {
            self.no_server(ui, p, "Aucun serveur Grafana", "Ajoute-en un pour ouvrir ses dashboards dans Hublot.");
            return;
        }
        self.servers_banner(ui, p, ServerKind::Grafana);
        let total: usize = self.supervision.polls.values().map(|p| p.dashboards.len()).sum();
        if total == 0 {
            let now = now();
            let known =
                self.supervision.servers(ServerKind::Grafana).all(|s| self.supervision.polls.get(&s.id).is_some_and(|p| p.known(now)));
            if known && self.vault.is_some() {
                empty(ui, p, "Aucun dashboard", "Ce jeton n'en voit aucun : vérifie ses droits dans Grafana.");
            } else {
                empty(ui, p, "Liste pas encore lue", "Les dashboards s'affichent dès que le serveur répond.");
            }
            return;
        }
        ui.horizontal(|ui| {
            let l = ui.label("Filtrer");
            ui.add(egui::TextEdit::singleline(&mut self.supervision.view.filter).hint_text("Titre ou dossier").desired_width(260.0))
                .labelled_by(l.id);
        });
        ui.add_space(theme::SPACE_M);
        let filter = self.supervision.view.filter.trim().to_lowercase();
        let list: Vec<(&str, &hublot_core::supervision::grafana::Dashboard)> = self
            .supervision
            .servers(ServerKind::Grafana)
            .filter_map(|s| Some((s.name.as_str(), self.supervision.polls.get(&s.id)?)))
            .flat_map(|(name, p)| p.dashboards.iter().map(move |d| (name, d)))
            .filter(|(_, d)| filter.is_empty() || format!("{} {}", d.title, d.folder).to_lowercase().contains(&filter))
            .collect();
        if list.is_empty() {
            empty(ui, p, "Aucun résultat", "Essaie un autre mot du titre ou du dossier.");
            return;
        }
        let full = ui.available_width() - 2.0 * theme::SPACE_M;
        let widths = [full * 0.5, full * 0.28, full * 0.22];
        header(ui, p, &[("Dashboard", widths[0]), ("Dossier", widths[1]), ("Serveur", widths[2])]);
        let mut open = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("supervision-dashboards").auto_shrink([false, false]).show_rows(
            ui,
            ROW_H,
            list.len(),
            |ui, range| {
                for i in range {
                    let (server, d) = list[i];
                    let resp = table_row(ui, p, ("dashboard", i), || format!("Ouvrir {}", d.title));
                    let mut x = resp.rect.left() + theme::SPACE_M;
                    for (text, w) in [d.title.as_str(), &d.folder, server].into_iter().zip(widths) {
                        cell(ui, x, resp.rect.center().y, w, text, p.text);
                        x += w;
                    }
                    if resp
                        .on_hover_text(format!("{}\n{} · {server}", d.title, d.folder))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        open = Some((d.url.clone(), d.title.clone()));
                    }
                }
            },
        );
        if let Some((url, title)) = open {
            self.supervision.view.next = Some(Next::Dashboard(url, title));
        }
    }

    fn tv_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let running = self.supervision.tv.is_some();
        let (mut launch, mut stop) = (false, false);
        panel(ui, p, "Écran", "La TV s'ouvre en plein écran, et continue si tu réduis Hublot.", |ui| {
            let view = &mut self.supervision.view;
            view.screens();
            let screens = view.screens.clone().unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                let l = ui.label("Afficher sur");
                let shown = screens.iter().find(|s| Some(s.rect) == view.rect).map_or("Aucun écran", |s| s.label.as_str());
                egui::ComboBox::from_id_salt("tv-screen")
                    .selected_text(shown)
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        for s in &screens {
                            ui.selectable_value(&mut view.rect, Some(s.rect), &s.label);
                        }
                    })
                    .response
                    .labelled_by(l.id);
                if theme::ghost_icon(ui, ic::REFRESH, "Chercher les écrans branchés").clicked() {
                    view.screens = None;
                }
            });
            ui.add_space(theme::SPACE_ML);
            if running {
                stop = theme::primary_button(ui, ic::CLOSE, "Arrêter").clicked();
                ui.add_space(theme::SPACE_S);
                ui.label(RichText::new("La TV est affichée. Échap la ferme aussi, quand elle est au premier plan.").color(p.muted));
            } else {
                launch = theme::primary_button(ui, ic::PLAY, "Lancer").clicked();
            }
        });
        let hint = if running { "Relance la TV pour appliquer un changement." } else { "Les pages défilent dans cet ordre." };
        panel(ui, p, "Pages", hint, |ui| self.playlist_ui(ui, p));
        if launch {
            self.launch_tv();
        }
        if stop {
            self.stop_tv();
        }
    }

    fn playlist_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        enum Act {
            Up(usize),
            Down(usize),
            Remove(usize),
            Add(TvContent),
        }
        let mut act = None;
        let sup = &mut self.supervision;
        if sup.config.tv.is_empty() {
            ui.label(RichText::new("Aucune page choisie : la TV montre « Problèmes ».").color(p.muted));
            ui.add_space(theme::SPACE_M);
        }
        let count = sup.config.tv.len();
        let mut editing = false;
        for (i, page) in sup.config.tv.iter_mut().enumerate() {
            let title = match &page.content {
                TvContent::Problems => "Problèmes",
                TvContent::Dashboard { title, .. } => title.as_str(),
            };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let small = |ui: &mut egui::Ui, on: bool, glyph: &str, verb: &str| {
                    let r = ui.add_enabled_ui(on, |ui| theme::ghost_icon(ui, glyph, verb)).inner;
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, format!("{verb} : {title}")));
                    r.clicked()
                };
                if small(ui, true, ic::CLOSE, "Retirer") {
                    act = Some(Act::Remove(i));
                }
                if small(ui, i + 1 < count, ic::DOWN, "Descendre") {
                    act = Some(Act::Down(i));
                }
                if small(ui, i > 0, ic::UP, "Monter") {
                    act = Some(Act::Up(i));
                }
                let r = ui.add(egui::DragValue::new(&mut page.seconds).range(5..=3600).suffix(" s"));
                let r = r.on_hover_text("Durée d'affichage, de 5 à 3600 secondes");
                sup.view.unsaved |= r.changed();
                editing |= r.has_focus() || r.dragged();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let glyph = if page.content == TvContent::Problems { ic::WARNING } else { ic::BOARD };
                    ui.label(theme::icon(glyph, 13.0).color(p.muted));
                    ui.add(egui::Label::new(title).truncate());
                });
            });
        }
        ui.add_space(theme::SPACE_M);
        ui.horizontal_wrapped(|ui| {
            if theme::icon_button(ui, ic::ADD, "Ajouter Problèmes").clicked() {
                act = Some(Act::Add(TvContent::Problems));
            }
            let mut boards = Vec::new();
            for s in sup.config.servers.iter().filter(|s| s.kind == ServerKind::Grafana) {
                boards.extend(sup.polls.get(&s.id).iter().flat_map(|p| &p.dashboards).map(|d| (s.id, d)));
            }
            let pick = &mut sup.view.pick;
            ui.add_enabled_ui(!boards.is_empty(), |ui| {
                ui.menu_button("Ajouter un dashboard", |ui| {
                    ui.set_width(320.0);
                    let l = ui.label("Filtrer");
                    ui.add(egui::TextEdit::singleline(pick).desired_width(f32::INFINITY)).labelled_by(l.id);
                    let wanted = pick.trim().to_lowercase();
                    boards.retain(|(_, d)| format!("{} {}", d.title, d.folder).to_lowercase().contains(&wanted));
                    if boards.is_empty() {
                        ui.label(RichText::new("Aucun résultat").color(p.muted));
                    }
                    egui::ScrollArea::vertical().max_height(280.0).show_rows(ui, 28.0, boards.len(), |ui, range| {
                        for (server, d) in &boards[range] {
                            let button = egui::Button::new(&d.title).truncate().frame_when_inactive(false);
                            if ui.add_sized([ui.available_width(), 28.0], button).on_hover_text(&d.folder).clicked() {
                                act = Some(Act::Add(TvContent::Dashboard { server: *server, title: d.title.clone(), url: d.url.clone() }));
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_disabled_hover_text("Ajoute un serveur Grafana, puis attends sa liste de dashboards");
            });
        });
        let mut config = self.supervision.config.clone();
        match act {
            Some(Act::Up(i)) => config.tv.swap(i, i - 1),
            Some(Act::Down(i)) => config.tv.swap(i, i + 1),
            Some(Act::Remove(i)) => {
                config.tv.remove(i);
            }
            Some(Act::Add(content)) => config.tv.push(TvPage { content, seconds: 30 }),
            // Une écriture par saisie, pas une par image.
            None if self.supervision.view.unsaved && !editing => {}
            None => return,
        }
        self.supervision.view.unsaved = false;
        self.commit_supervision(config);
    }

    /// Bloc Zabbix d'une fiche : état, problèmes, et choix de l'hôte s'il le faut.
    pub fn supervision_card(&mut self, ui: &mut egui::Ui, p: &Palette, e: &Entry) {
        let Some(state) = self.supervision.states.get(&e.id).cloned() else { return };
        let now = now();
        let linked = self.supervision.config.links.iter().any(|l| l.entry == e.id);
        let server_name = |id| self.supervision.config.server(id).map(|s| s.name.clone()).unwrap_or_default();
        let mut choice: Option<Option<Link>> = None;
        ui.add_space(theme::SPACE_L);
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(720.0));
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 20.0), Sense::hover());
                    mark(ui.painter(), p, r.center(), state.health);
                    ui.add(egui::Label::new(RichText::new(summary(&state)).family(theme::semibold())).wrap());
                });
                if let Some(h) = &state.host {
                    let poll = self.supervision.polls.get(&h.server);
                    let age = poll.and_then(|p| p.last_ok).map(|t| format!(", relevé il y a {}", duration(now - t))).unwrap_or_default();
                    ui.label(RichText::new(format!("{} sur {}{age}", h.name, server_name(h.server))).color(p.muted));
                    let all = poll.and_then(|p| p.snapshot.as_ref()).map_or(&[][..], |s| &s.problems);
                    let mine: Vec<_> = all.iter().filter(|x| x.hosts.iter().any(|(id, _)| *id == h.hostid)).collect();
                    if !mine.is_empty() {
                        ui.add_space(theme::SPACE_M);
                    }
                    for x in mine.iter().take(8) {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(GAUGE_W, 20.0), Sense::hover());
                            gauge(ui.painter(), p, r.left_center(), x.severity);
                            let ack = if x.acknowledged { ", acquitté" } else { "" };
                            let text = format!("{} · {} (depuis {}{ack})", severity_label(x.severity), x.name, duration(now - x.since));
                            ui.add(egui::Label::new(text).wrap());
                        });
                    }
                    if mine.len() > 8 {
                        ui.label(RichText::new(format!("et {} de plus dans Supervision", mine.len() - 8)).color(p.muted));
                    }
                }
                if state.health == Health::Choose {
                    let help = match (state.lost, state.choices.is_empty()) {
                        (true, true) => "Aucun autre hôte n'a cette adresse ni ce nom.",
                        (true, false) => "Choisis son remplaçant.",
                        _ => "Plusieurs hôtes ont cette adresse ou ce nom. Lequel est cette fiche ?",
                    };
                    ui.label(RichText::new(help).color(p.muted));
                    ui.add_space(theme::SPACE_M);
                    ui.horizontal_wrapped(|ui| {
                        for h in &state.choices {
                            let label = format!("{} · {}", h.name, server_name(h.server));
                            if ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, 32.0))).clicked() {
                                choice = Some(Some(Link { entry: e.id, server: h.server, hostid: h.hostid.clone() }));
                            }
                        }
                    });
                }
                if linked {
                    ui.add_space(theme::SPACE_M);
                    if theme::icon_button(ui, ic::CLOSE, "Oublier l'hôte choisi").clicked() {
                        choice = Some(None);
                    }
                }
            });
        if let Some(link) = choice {
            let mut config = self.supervision.config.clone();
            config.links.retain(|l| l.entry != e.id);
            config.links.extend(link);
            self.commit_supervision(config);
            self.refresh_supervision();
        }
    }
}

fn problem_text(r: &Row, now: i64) -> String {
    let ack = if r.acknowledged { ", acquitté" } else { "" };
    format!("{}\n{} · {}\n{} depuis {}{ack}", r.name, r.host, r.client, severity_label(r.severity), duration(now - r.since))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecran_choisi_garde_tant_qu_il_est_branche() {
        let screen = |x: i32| tv::Screen { label: format!("écran {x}"), rect: [x, 0, 1920, 1080] };
        let mut v = ViewState::default();
        v.found(vec![screen(0), screen(1920)]);
        assert_eq!(v.rect, Some([1920, 0, 1920, 1080]), "pas celui où l'on travaille");
        v.rect = Some(screen(0).rect);
        v.found(vec![screen(-1920), screen(0), screen(1920)]);
        assert_eq!(v.rect, Some(screen(0).rect), "choix gardé");
        v.rect = Some(screen(1920).rect);
        v.found(vec![screen(0)]);
        assert_eq!(v.rect, Some(screen(0).rect), "écran débranché");
        v.found(vec![]);
        assert_eq!(v.rect, None);
        // Débranché au moment de lancer : la TV ne s'ouvre pas hors de tout écran.
        v.rect = Some([99_999, 99_999, 1, 1]);
        v.screens = Some(vec![]);
        assert_eq!(v.screen(), None);
    }
}
