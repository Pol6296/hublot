//! Lignes de la colonne de gauche : trois présentations, et l'état « ouvert dans un onglet ».
use std::collections::HashMap;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke};
use hublot_core::{Entry, EntryStatus, FolderMeta, LaunchGroup, SidebarStyle};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::icon_ui::{self, IconCache};
use crate::live_ui::{self, Health};
use crate::theme::{self, ic, Palette};

/// Mesures d'une présentation. Toutes les lignes ont la même hauteur : seules celles à l'écran sont dessinées.
#[derive(Clone, Copy, PartialEq)]
pub struct Rows {
    pub style: SidebarStyle,
    pub h: f32,
    pub gap: f32,
    pub indent: f32,
    icon: f32,
    text: f32,
}

impl Rows {
    pub fn of(style: SidebarStyle) -> Self {
        match style {
            SidebarStyle::Classique => Self { style, h: 28.0, gap: 1.0, indent: 16.0, icon: 16.0, text: 14.0 },
            SidebarStyle::Compact => Self { style, h: 24.0, gap: 0.0, indent: 12.0, icon: 14.0, text: 13.0 },
            SidebarStyle::Confort => Self { style, h: 44.0, gap: 4.0, indent: 18.0, icon: 18.0, text: 14.5 },
        }
    }

    pub fn step(&self) -> f32 {
        self.h + self.gap
    }

    /// Ligne du volet Outils : une seule ligne de texte.
    pub fn tool_h(&self) -> f32 {
        self.h.min(34.0)
    }

    fn roomy(&self) -> bool {
        self.style == SidebarStyle::Confort
    }

    /// Hauteurs du nom et de la seconde ligne.
    fn lines(&self, rect: Rect) -> (f32, f32) {
        let y = rect.center().y;
        if self.roomy() {
            (y - 8.0, y + 10.0)
        } else {
            (y, y)
        }
    }
}

/// Onglets ouverts sur une fiche. Un onglet ouvert ne dit rien de l'état de la connexion.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Presence {
    pub tabs: usize,
    /// L'un d'eux est l'onglet actif.
    pub active: bool,
}

impl Presence {
    fn words(&self) -> Option<String> {
        let n = match self.tabs {
            0 => return None,
            1 => "Ouverte dans un onglet".to_string(),
            n => format!("Ouverte dans {n} onglets"),
        };
        Some(if self.active { format!("{n}, affichée en ce moment") } else { n })
    }
}

/// Fiches ouvertes, déduites des onglets à chaque image : aucune seconde liste à tenir à jour.
#[derive(Default)]
pub struct Opened {
    entries: HashMap<Uuid, Presence>,
    /// Par dossier, sous-dossiers compris, pour un dossier replié.
    folders: HashMap<String, Presence>,
}

impl Opened {
    pub fn of(&self, id: Uuid) -> Presence {
        self.entries.get(&id).copied().unwrap_or_default()
    }

    pub fn in_folder(&self, path: &str) -> Presence {
        self.folders.get(path).copied().unwrap_or_default()
    }
}

impl HublotApp {
    pub fn opened(&self) -> Opened {
        let mut out = Opened::default();
        for (i, t) in self.tabs.iter().enumerate() {
            let id = match t {
                Tab::Editor(ed) => Some(ed.entry.id),
                t => t.entry_id(),
            };
            let Some(e) = id.and_then(|id| self.db.get(id)) else { continue };
            let add = |p: &mut Presence| {
                p.tabs += 1;
                p.active |= i == self.active;
            };
            add(out.entries.entry(e.id).or_default());
            let mut folder = e.folder.as_str();
            while !folder.is_empty() {
                add(out.folders.entry(folder.to_string()).or_default());
                folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
            }
        }
        out
    }
}

/// Texte sur une ligne, coupé par « … » au-delà de `max_width`.
pub fn one_line(painter: &egui::Painter, text: &str, font: FontId, color: Color32, max_width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap =
        egui::text::TextWrapping { max_width: max_width.max(12.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// Seconde ligne d'une présentation Confort, coupée avant `right`.
fn second_line(painter: &egui::Painter, p: &Palette, text: &str, at: egui::Pos2, right: f32) {
    let line = one_line(painter, text, FontId::proportional(12.0), p.muted, right - at.x);
    painter.galley(egui::pos2(at.x, at.y - line.size().y / 2.0), line, p.muted);
}

/// Identité d'une ligne, indépendante de sa position : un glisser survit au défilement.
pub fn entry_id(ui: &egui::Ui, list: &str, id: Uuid) -> egui::Id {
    ui.scope_id().with((list, id))
}

pub fn folder_id(ui: &egui::Ui, path: &str) -> egui::Id {
    ui.scope_id().with(("dossier", path))
}

pub fn group_id(ui: &egui::Ui, id: Uuid) -> egui::Id {
    ui.scope_id().with(("groupe", id))
}

/// Fond d'une ligne survolée, en fondu : plus rapide à disparaître qu'à apparaître.
pub fn hover_fill(ui: &egui::Ui, p: &Palette, rect: Rect, id: egui::Id, hovered: bool) {
    let ctx = ui.ctx();
    let time = if hovered { ui.style().animation_time } else { crate::perf_ui::exit_time(ctx) };
    let shown = ctx.animate_bool_with_time(id.with("survol"), hovered, time);
    if shown > 0.0 {
        ui.painter().rect_filled(rect, CornerRadius::same(5), p.raised.gamma_multiply(shown));
    }
}

/// Contour de la ligne qui a le clavier : ni un survol, ni une sélection.
pub fn focus_ring(ui: &egui::Ui, p: &Palette, rect: Rect, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.5, p.text), egui::StrokeKind::Inside);
    }
}

fn icons_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("icons".into()))
}

/// Traits verticaux sous chaque dossier parent.
fn guides(painter: &egui::Painter, p: &Palette, rows: &Rows, rect: Rect, depth: usize) {
    for d in 0..depth {
        let x = rect.left() + 11.0 + d as f32 * rows.indent;
        painter.vline(x, rect.top()..=rect.bottom() + rows.gap, Stroke::new(1.0, p.border));
    }
}

/// Petite fenêtre : pleine pour l'onglet actif, vide pour les autres, avec leur nombre à partir de deux.
/// Renvoie le bord gauche de ce qui est dessiné.
fn tab_mark(painter: &egui::Painter, p: &Palette, right: f32, y: f32, at: Presence) -> f32 {
    if at.tabs == 0 {
        return right;
    }
    let body = Rect::from_min_max(egui::pos2(right - 12.0, y - 5.0), egui::pos2(right, y + 5.0));
    if at.active {
        painter.rect_filled(body, CornerRadius::same(2), p.accent);
    } else {
        painter.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.2, p.muted), egui::StrokeKind::Inside);
        let bar = Rect::from_min_size(body.min, egui::vec2(12.0, 3.5));
        painter.rect_filled(bar, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, p.muted);
    }
    if at.tabs < 2 {
        return body.left();
    }
    let color = if at.active { p.accent } else { p.muted };
    let font = FontId::proportional(11.5);
    painter.text(egui::pos2(body.left() - 4.0, y), Align2::RIGHT_CENTER, at.tabs.to_string(), font, color).left()
}

/// Ce qui change d'une image à l'autre sur la ligne d'une fiche.
pub struct Look {
    pub health: Option<Health>,
    /// Ligne ajoutée à l'infobulle, propre au type de fiche.
    pub note: Option<String>,
    pub selected: bool,
    pub opened: Presence,
    pub depth: usize,
}

/// Ligne d'une connexion, et son bouton « Se connecter » s'il a été cliqué.
pub fn entry_row(
    ui: &mut egui::Ui,
    p: &Palette,
    rows: &Rows,
    icons: &IconCache,
    e: &Entry,
    look: &Look,
    list: &str,
) -> (egui::Response, bool) {
    let id = entry_id(ui, list, e.id);
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), rows.h));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let mut launch = false;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        guides(painter, p, rows, rect, look.depth);
        if look.selected {
            painter.rect_filled(rect, CornerRadius::same(5), p.accent_soft);
        } else {
            hover_fill(ui, p, rect, id, resp.contains_pointer());
        }
        if look.opened.active {
            let bar = Rect::from_min_size(rect.min + egui::vec2(0.0, 4.0), egui::vec2(3.0, rows.h - 8.0));
            painter.rect_filled(bar, CornerRadius::same(2), p.accent);
        }
        let x = rect.left() + 10.0 + look.depth as f32 * rows.indent;
        let (y, y2) = rows.lines(rect);
        // Le logo reste entre les deux lignes de texte.
        let at = egui::pos2(x - 1.0, rect.center().y);
        icon_ui::paint(painter, icons, e.icon.as_ref(), theme::entry_glyph(e), at, rows.icon, HublotApp::entry_tint(p, e));
        let left = x + rows.icon + if rows.roomy() { 10.0 } else { 6.0 };

        // À droite : état du serveur, puis onglets ; le nom prend le reste.
        let mut right = rect.right() - 6.0;
        if let Some(h) = look.health {
            live_ui::mark(painter, p, egui::pos2(right - 6.0, y), h);
            right -= 18.0;
        }
        right = tab_mark(painter, p, right, y, look.opened);

        let shown = rows.roomy() && (resp.contains_pointer() || resp.has_focus() || look.selected);
        let button = Rect::from_center_size(egui::pos2(rect.right() - 17.0, y2), egui::vec2(24.0, 18.0));
        let extra = if e.favorite { 18.0 } else { 0.0 } + if e.status == EntryStatus::Normal { 0.0 } else { 14.0 };
        let color = theme::entry_color(p, e);
        let name = one_line(painter, &e.name, FontId::proportional(rows.text), color, right - 6.0 - left - extra);
        let mut end = left + name.size().x;
        painter.galley(egui::pos2(left, y - name.size().y / 2.0), name, color);
        if e.favorite {
            let at = egui::pos2(end + 6.0, y);
            end = painter.text(at, Align2::LEFT_CENTER, ic::STAR_FILLED, icons_font(10.0), p.warn).right();
        }
        if let Some(c) = theme::status_color(p, e.status) {
            painter.circle_filled(egui::pos2(end + 9.0, y), 3.5, c);
        }
        if rows.roomy() {
            let what = format!("{} · {}", e.type_label(), e.target_label());
            second_line(painter, p, &what, egui::pos2(left, y2), if shown { button.left() } else { rect.right() } - 8.0);
        }
        focus_ring(ui, p, rect, &resp);
        if shown {
            let b = ui.interact(button, id.with("lancer"), Sense::click());
            let color = if b.hovered() { p.text } else { p.accent };
            ui.painter().text(button.center(), Align2::CENTER_CENTER, ic::PLAY, icons_font(13.0), color);
            focus_ring(ui, p, button, &b);
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Se connecter à {}", e.name)));
            launch = b.on_hover_text("Se connecter").clicked();
        }
    }
    let facts = || {
        let mut out = vec![format!("{} · {}", e.type_label(), e.target_label())];
        if !e.folder.is_empty() {
            out.push(e.folder.replace('/', " › "));
        }
        out.extend(look.opened.words());
        if e.status != EntryStatus::Normal {
            out.push(e.status.label().into());
        }
        match &look.note {
            Some(n) => out.push(n.clone()),
            None => out.extend(look.health.map(|h| live_ui::label(h).to_string())),
        }
        out
    };
    resp.widget_info(|| {
        let text = format!("{}, {}", e.name, facts().join(", "));
        egui::WidgetInfo::selected(egui::Role::Button, true, look.selected, text)
    });
    let resp = resp.on_hover_ui(|ui| {
        ui.label(egui::RichText::new(&e.name).strong());
        for f in facts() {
            ui.label(f);
        }
    });
    (resp, launch)
}

pub struct FolderLook<'a> {
    pub path: &'a str,
    pub depth: usize,
    pub count: usize,
    pub open: bool,
    /// Onglets de ses fiches, montrés quand il est replié.
    pub opened: Presence,
}

pub fn folder_row(ui: &mut egui::Ui, p: &Palette, rows: &Rows, icons: &IconCache, meta: &FolderMeta, f: &FolderLook) -> egui::Response {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), rows.h));
    let resp = ui.interact(rect, folder_id(ui, f.path), Sense::click_and_drag());
    let name = f.path.rsplit('/').next().unwrap_or(f.path);
    let compact = rows.style == SidebarStyle::Compact;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        guides(painter, p, rows, rect, f.depth);
        // Un client se repère de loin ; ses sous-dossiers restent plus discrets.
        if f.depth == 0 && !compact {
            painter.rect_filled(rect, CornerRadius::same(5), p.raised.gamma_multiply(if rows.roomy() { 0.8 } else { 0.5 }));
        }
        hover_fill(ui, p, rect, resp.id, resp.hovered());
        let (y, y2) = rows.lines(rect);
        let x = rect.left() + 6.0 + f.depth as f32 * rows.indent;
        // Le chevron tourne vers le bas en dépliant.
        let time = if f.open { ui.style().animation_time } else { crate::perf_ui::exit_time(ui.ctx()) };
        let turn = ui.ctx().animate_bool_with_time(resp.id.with("chevron"), f.open, time);
        let glyph = if turn >= 1.0 { ic::CHEVRON_DOWN } else { ic::CHEVRON_RIGHT };
        let galley = painter.layout_no_wrap(glyph.into(), icons_font(9.0), p.muted);
        let at = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        let angle = if turn >= 1.0 { 0.0 } else { turn * std::f32::consts::FRAC_PI_2 };
        painter.add(egui::epaint::TextShape::new(at, galley, p.muted).with_angle_and_anchor(angle, Align2::CENTER_CENTER));
        let tint = meta.color.as_deref().and_then(icon_ui::parse_hex);
        // En compact, seul un dossier dont l'icône a été choisie en garde une.
        let icon = !compact || meta.icon.is_some();
        if icon {
            let at = egui::pos2(x + 14.0, rect.center().y);
            icon_ui::paint(painter, icons, meta.icon.as_ref(), icon_ui::folder_glyph(f.open), at, rows.icon - 2.0, tint.unwrap_or(p.warn));
        }
        let left = x + 14.0 + if icon { rows.icon + 6.0 } else { 0.0 };
        let mut right = rect.right() - 6.0;
        let small = FontId::proportional(11.5);
        if rows.style == SidebarStyle::Classique {
            right =
                painter.text(egui::pos2(right - 4.0, y), Align2::RIGHT_CENTER, f.count.to_string(), small.clone(), p.muted).left() - 4.0;
        }
        if !f.open {
            right = tab_mark(painter, p, right, y, f.opened);
        }
        let color = tint.unwrap_or(if f.depth == 0 { p.text } else { p.text.lerp_to_gamma(p.muted, 0.35) });
        let count = if compact { 30.0 } else { 0.0 };
        let galley = one_line(painter, name, FontId::new(rows.text, theme::semibold()), color, right - 6.0 - left - count);
        let end = left + galley.size().x;
        painter.galley(egui::pos2(left, y - galley.size().y / 2.0), galley, color);
        match rows.style {
            SidebarStyle::Classique => {}
            SidebarStyle::Compact => drop(painter.text(egui::pos2(end + 6.0, y), Align2::LEFT_CENTER, f.count.to_string(), small, p.muted)),
            SidebarStyle::Confort => {
                let text = hublot_core::accord!("{} connexion(s)", f.count);
                second_line(painter, p, &text, egui::pos2(left, y2), rect.right() - 6.0);
            }
        }
        focus_ring(ui, p, rect, &resp);
    }
    let facts = || {
        let mut out = vec![f.path.replace('/', " › "), hublot_core::accord!("{} connexion(s)", f.count)];
        if f.opened.tabs > 0 {
            out.push(hublot_core::accord!("{} onglet(s) ouvert(s)", f.opened.tabs));
        }
        out
    };
    resp.widget_info(|| {
        let state = if f.open { "déplié" } else { "replié" };
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Dossier {}, {state}", facts().join(", ")))
    });
    resp.on_hover_ui(|ui| {
        for t in facts() {
            ui.label(t);
        }
    })
}

/// Ligne d'un groupe de lancement.
pub fn group_row(ui: &mut egui::Ui, p: &Palette, rows: &Rows, g: &LaunchGroup, depth: usize) -> egui::Response {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), rows.h));
    let resp = ui.interact(rect, group_id(ui, g.id), Sense::click_and_drag());
    let painter = ui.painter();
    guides(painter, p, rows, rect, depth);
    hover_fill(ui, p, rect, resp.id, resp.hovered());
    let (y, y2) = rows.lines(rect);
    let x = rect.left() + 10.0 + depth as f32 * rows.indent;
    painter.text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, ic::PLAY, icons_font(rows.icon - 3.0), p.accent);
    let left = x + rows.icon + 6.0;
    let galley = one_line(painter, &g.name, FontId::new(rows.text, theme::semibold()), p.text, rect.right() - left - 34.0);
    painter.galley(egui::pos2(left, y - galley.size().y / 2.0), galley, p.text);
    let count = hublot_core::accord!("{} connexion(s)", g.entries.len());
    if rows.roomy() {
        second_line(painter, p, &format!("Groupe · {count}"), egui::pos2(left, y2), rect.right() - 6.0);
    } else {
        let at = egui::pos2(rect.right() - 10.0, y);
        painter.text(at, Align2::RIGHT_CENTER, g.entries.len().to_string(), FontId::proportional(11.5), p.muted);
    }
    focus_ring(ui, p, rect, &resp);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Groupe {}, {count}", g.name)));
    resp
}

/// Aperçu d'une présentation dans les réglages, dessiné avec les vraies mesures réduites de moitié.
pub fn preview(ui: &mut egui::Ui, p: &Palette, style: SidebarStyle, selected: bool) -> egui::Response {
    let size = egui::vec2(188.0, 134.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let rows = Rows::of(style);
    let frame = Rect::from_min_size(rect.min, egui::vec2(size.x, 106.0));
    let painter = ui.painter().with_clip_rect(frame);
    painter.rect_filled(frame, CornerRadius::same(6), p.sidebar);
    let k = 0.62;
    // Dossier, sous-dossier, puis des fiches.
    let mut y = frame.top() + 6.0;
    for (depth, folder, width) in
        [(0, true, 60.0), (1, true, 46.0), (2, false, 70.0), (2, false, 52.0), (1, false, 64.0), (0, true, 50.0), (1, false, 58.0)]
    {
        let r = Rect::from_min_size(egui::pos2(frame.left() + 6.0, y), egui::vec2(frame.width() - 12.0, rows.h * k));
        y += rows.step() * k;
        for d in 0..depth {
            let x = r.left() + 6.0 + d as f32 * rows.indent * k;
            painter.vline(x, r.top()..=r.bottom() + rows.gap * k, Stroke::new(1.0, p.border));
        }
        if folder && depth == 0 && style != SidebarStyle::Compact {
            painter.rect_filled(r, CornerRadius::same(3), p.raised);
        }
        let x = r.left() + 5.0 + depth as f32 * rows.indent * k;
        let up = if rows.roomy() { r.center().y - 4.5 } else { r.center().y };
        let mut left = x;
        if !folder || style != SidebarStyle::Compact {
            let icon = Rect::from_center_size(egui::pos2(x + 5.0, r.center().y), egui::Vec2::splat(rows.icon * k * 0.8));
            painter.rect_filled(icon, CornerRadius::same(2), if folder { p.warn } else { p.accent });
            left += 14.0;
        }
        let line = Stroke::new(if folder { 3.0 } else { 2.0 }, if folder { p.text } else { p.muted });
        painter.hline(left..=left + width, up, line);
        if rows.roomy() {
            painter.hline(left..=left + width * 0.6, r.center().y + 4.5, Stroke::new(1.5, p.border));
        }
    }
    let line = match (selected, resp.hovered() || resp.has_focus()) {
        (true, _) => Stroke::new(2.0, p.accent),
        (_, true) => Stroke::new(1.0, p.text),
        _ => Stroke::new(1.0, p.border),
    };
    ui.painter().rect_stroke(frame, CornerRadius::same(6), line, egui::StrokeKind::Outside);
    let at = egui::pos2(rect.left() + 2.0, frame.bottom() + 15.0);
    let color = if selected { p.text } else { p.muted };
    ui.painter().text(at, Align2::LEFT_CENTER, style.label(), FontId::proportional(13.0), color);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, format!("Colonne {}", style.label())));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;

    #[test]
    fn onglets_ouverts_suivis_par_identifiant() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::app(dir.path());
        // Deux fiches du même nom : seul l'identifiant les distingue.
        let mut twin = app.db.entries[0].clone();
        twin.id = Uuid::new_v4();
        twin.folder = "Clients/Nord".into();
        let (first, second) = (app.db.entries[0].id, twin.id);
        app.db.upsert(twin.clone());
        let at = |tabs, active| Presence { tabs, active };
        assert_eq!(app.opened().of(second), at(0, false));

        app.open_tab(Tab::Entry(second));
        assert_eq!(app.opened().of(second), at(1, true));
        assert_eq!(app.opened().of(first), at(0, false), "même nom, autre fiche");
        assert_eq!(app.opened().in_folder("Clients"), at(1, true), "dossier parent replié");

        app.open_tab(Tab::Settings);
        assert_eq!(app.opened().of(second), at(1, false), "ouverte, mais plus au premier plan");

        app.open_tab(Tab::Editor(Box::new(Editor::new(twin, false))));
        assert_eq!(app.opened().of(second), at(2, true), "fiche et éditeur");
        app.tabs.swap(0, 2);
        app.active = 1;
        assert_eq!(app.opened().of(second), at(2, false), "l'ordre des onglets ne compte pas");

        app.close_tab(2);
        assert_eq!(app.opened().of(second).tabs, 1, "il en reste une");
        app.close_tab(0);
        assert_eq!(app.opened().of(second), at(0, false));
        assert_eq!(app.opened().in_folder("Clients/Nord"), at(0, false));
    }

    #[test]
    fn trois_presentations_differentes() {
        let [a, b, c] = SidebarStyle::ALL.map(Rows::of);
        assert!(b.h < a.h && a.h < c.h, "densité");
        assert!(b.indent < a.indent && a.indent < c.indent, "hiérarchie");
        assert!(c.roomy() && !a.roomy() && !b.roomy(), "disposition");
        assert!(b.h >= 24.0, "cible assez grande");
    }
}
