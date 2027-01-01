//! Barre latérale : filtre, favoris, récents et arbre des dossiers, avec
//! rangement par glisser-déposer, choix de plusieurs fiches et renommage sur place (F2).
use eframe::egui::{self, Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke};
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

use hublot_core::model::{type_label, ENTRY_TYPES};
use hublot_core::query::{self, Query};
use hublot_core::tree::Tree;
use hublot_core::{fuzzy, Database, Entry, Item, LaunchGroup, Protocol, Spot, WebKind};
use uuid::Uuid;

use crate::app::{HublotApp, Removal, Tab};
use crate::live_ui::Health;
use crate::side_rows::{self, focus_ring, hover_fill, one_line, FolderLook, Look, Rows};
use crate::theme::{self, ic, Palette};

enum Act {
    Open(Uuid),
    OpenNewTab(Uuid),
    Connect(Uuid),
    External(Uuid),
    ExportRdp(Uuid),
    Edit(Uuid),
    Rename(Uuid),
    Duplicate(Uuid),
    Favorite(Uuid),
    CopyHost(Uuid),
    CopyPassword(Uuid),
    Diagnose(Uuid),
    Health(Uuid),
    Move(Vec<Uuid>, String),
    Delete(Vec<Uuid>),
    EditMany(Vec<Uuid>),
    UndoMany,
    UndoDelete,
    Client(String),
    Inventory(String),
    /// Maj+clic : tout ce qui sépare de la dernière fiche cliquée ; Ctrl+Maj+clic : une de plus ou de moins.
    MarkTo(Uuid),
    MarkOne(Uuid),
    Unmark,
    ConnectAll(Vec<Uuid>),
    Place(Vec<Item>, String, Spot),
    Shift(Item, bool),
    SortByName(String),
    NewIn(Protocol, WebKind, String),
    /// Nouveau dossier, rangé dans celui-ci (vide : à la racine).
    NewFolder(String),
    DeleteFolder(String),
    RenameFolder(String),
    FolderLook(String),
    FolderSettings(String),
    NewGroup(String, Vec<Uuid>),
    AddToGroup(Uuid, Vec<Uuid>),
    EditGroup(Uuid),
    LaunchGroup(Uuid),
    DeleteGroup(Uuid),
}

/// Ce qu'on fait glisser dans l'arbre.
struct Dragged {
    /// Ligne prise par la souris.
    source: Item,
    items: Vec<Item>,
}

/// Ligne de l'arbre. Toutes ont la même hauteur : seules celles à l'écran sont dessinées.
#[derive(Debug, PartialEq)]
enum Row {
    Folder {
        path: String,
        depth: usize,
        count: usize,
        open: bool,
    },
    /// Position dans `Database::entries`.
    Entry {
        index: usize,
        depth: usize,
    },
    /// Position dans `Database::groups`.
    Group {
        index: usize,
        depth: usize,
    },
}

impl Row {
    fn item(&self, db: &Database) -> Item {
        match self {
            Row::Folder { path, .. } => Item::Folder(path.clone()),
            Row::Entry { index, .. } => Item::Entry(db.entries[*index].id),
            Row::Group { index, .. } => Item::Group(db.groups[*index].id),
        }
    }

    fn depth(&self) -> usize {
        match self {
            Row::Folder { depth, .. } | Row::Entry { depth, .. } | Row::Group { depth, .. } => *depth,
        }
    }
}

/// Dépôt au-dessus d'une ligne : ce qui se passera, et le repère à dessiner.
#[derive(Debug, PartialEq)]
enum Landing {
    /// Entre deux lignes ; le trait est au-dessus ou au-dessous, au niveau `depth`.
    Between {
        folder: String,
        spot: Spot,
        above: bool,
        depth: usize,
    },
    IntoFolder(String),
    IntoGroup(Uuid),
}

/// Où tombe ce qu'on lâche sur `row`, `at` allant de 0 (haut) à 1 (bas).
fn landing(db: &Database, row: &Row, at: f32, dragged: &[Item]) -> Landing {
    let (item, depth) = (row.item(db), row.depth());
    let folder = db.parent_folder(&item).unwrap_or_default();
    // Une fiche se met dans un groupe, un dossier s'ouvre à tout : le milieu de la ligne sert à ça.
    let holds = match row {
        Row::Folder { .. } => true,
        Row::Group { .. } => dragged.iter().all(|i| matches!(i, Item::Entry(_))),
        Row::Entry { .. } => false,
    };
    let edge = if holds { 0.25 } else { 0.5 };
    if at < edge {
        return Landing::Between { folder, spot: Spot::Before(item), above: true, depth };
    }
    match row {
        // Sous un dossier déplié : tout en haut de son contenu.
        Row::Folder { path, open: true, .. } if at >= 1.0 - edge => {
            Landing::Between { folder: path.clone(), spot: Spot::First, above: false, depth: depth + 1 }
        }
        Row::Folder { path, .. } if at < 1.0 - edge => Landing::IntoFolder(path.clone()),
        Row::Group { index, .. } if holds && at < 1.0 - edge => Landing::IntoGroup(db.groups[*index].id),
        _ => Landing::Between { folder, spot: Spot::After(item), above: false, depth },
    }
}

/// Lignes de l'arbre, gardées tant que rien de ce qu'elles montrent ne change.
#[derive(Default)]
pub struct TreeCache {
    key: Option<u64>,
    rows: Vec<Row>,
    folders: Vec<String>,
    /// Lignes dessinées à la dernière image, hauteur visible, défilement et pas des lignes.
    shown: std::ops::Range<usize>,
    height: f32,
    offset: f32,
    step: f32,
}

impl TreeCache {
    /// `true` si les lignes ont changé.
    fn refresh(&mut self, db: &Database, open: &BTreeSet<String>, filter: &str, health: &dyn Fn(Uuid) -> Health) -> bool {
        let query = Query::parse(filter);
        let mut h = std::hash::DefaultHasher::new();
        (db.entries.len(), open, filter).hash(&mut h);
        for e in &db.entries {
            (e.id, &e.name, &e.folder, e.priority, e.position, &e.host, &e.username, &e.tags).hash(&mut h);
            if query.has_filters() {
                (e.type_label(), &e.domain, e.favorite, e.status.label()).hash(&mut h);
            }
            if query.uses_state() {
                (health(e.id) as u8).hash(&mut h);
            }
        }
        for g in &db.groups {
            (g.id, &g.name, &g.folder, g.position).hash(&mut h);
        }
        for (path, m) in db.folders.iter().filter(|(_, m)| m.kept || m.position.is_some()) {
            (path, m.kept, m.position).hash(&mut h);
        }
        let key = h.finish();
        if self.key == Some(key) {
            return false;
        }
        self.key = Some(key);
        self.folders = db.folder_tree();
        self.rows = if filter.trim().is_empty() { tree_rows(db, open) } else { filter_rows(db, &query, health) };
        true
    }

    /// Fiches affichées de `a` à `b`, dans l'ordre de l'arbre.
    fn between(&self, db: &Database, a: Uuid, b: Uuid) -> Vec<Uuid> {
        let ids: Vec<Uuid> = self.entries(db).collect();
        let at = |id| ids.iter().position(|x| *x == id);
        match (at(a), at(b)) {
            (Some(a), Some(b)) => ids[a.min(b)..=a.max(b)].to_vec(),
            _ => vec![b],
        }
    }

    fn entries<'a>(&'a self, db: &'a Database) -> impl Iterator<Item = Uuid> + 'a {
        self.rows.iter().filter_map(|r| if let Row::Entry { index, .. } = r { db.entries.get(*index).map(|e| e.id) } else { None })
    }
}

fn filter_rows(db: &Database, query: &Query, health: &dyn Fn(Uuid) -> Health) -> Vec<Row> {
    // Un filtre porte sur une fiche : les groupes n'y répondent pas.
    let named = |g: &LaunchGroup| !query.has_filters() && fuzzy::score(&query.text, &format!("{} {}", g.name, g.folder)).is_some();
    let groups = db.groups.iter().enumerate().filter(|(_, g)| named(g));
    groups
        .map(|(index, _)| Row::Group { index, depth: 0 })
        .chain(query.rank(&db.entries, health).into_iter().map(|index| Row::Entry { index, depth: 0 }))
        .collect()
}

/// Contenu de chaque dossier dans l'ordre de l'arbre ; un dossier fermé masque le sien.
fn tree_rows(db: &Database, open: &BTreeSet<String>) -> Vec<Row> {
    fn walk(tree: &Tree, at: &HashMap<Uuid, usize>, open: &BTreeSet<String>, folder: &str, depth: usize, rows: &mut Vec<Row>) {
        for item in tree.children(folder) {
            match item {
                Item::Folder(path) => {
                    let is_open = open.contains(path);
                    rows.push(Row::Folder { path: path.clone(), depth, count: tree.count(path), open: is_open });
                    if is_open {
                        walk(tree, at, open, path, depth + 1, rows);
                    }
                }
                Item::Group(id) => rows.push(Row::Group { index: at[id], depth }),
                Item::Entry(id) => rows.push(Row::Entry { index: at[id], depth }),
            }
        }
    }
    let ids = db.entries.iter().map(|e| e.id).enumerate().chain(db.groups.iter().map(|g| g.id).enumerate());
    let at = ids.map(|(i, id)| (id, i)).collect();
    let mut rows = Vec::new();
    walk(&db.tree(), &at, open, "", 0, &mut rows);
    rows
}

/// Volets latéraux déplaçables dans le dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SidePane {
    Tree,
    Favorites,
    Tools,
}

impl SidePane {
    pub const ALL: [(SidePane, &'static str); 3] =
        [(SidePane::Tree, msg!("Volet Connexions")), (SidePane::Tools, msg!("Volet Outils")), (SidePane::Favorites, msg!("Volet Favoris"))];
}

fn favs_empty_hint(db: &hublot_core::Database) -> bool {
    !db.entries.iter().any(|e| e.favorite) && db.recent(1).is_empty()
}

fn section(ui: &mut egui::Ui, p: &Palette, glyph: &str, title: &str) -> egui::Response {
    ui.add_space(theme::SPACE_M);
    let r = ui
        .horizontal(|ui| {
            ui.add_space(theme::SPACE_M);
            ui.label(theme::icon(glyph, 12.0).color(p.muted));
            ui.add(egui::Label::new(RichText::new(title).small().strong().color(p.muted)).truncate());
            ui.allocate_space(egui::vec2(ui.available_width(), 1.0));
        })
        .response;
    ui.add_space(theme::SPACE_S);
    r
}

/// Ligne d'un groupe de lancement.
#[allow(clippy::too_many_arguments)]
fn group_row(
    ui: &mut egui::Ui,
    p: &Palette,
    rows: &Rows,
    db: &Database,
    g: &LaunchGroup,
    depth: usize,
    ordered: bool,
    act: &mut Option<Act>,
) {
    let resp = side_rows::group_row(ui, p, rows, g, depth);
    if resp.drag_started() || resp.dragged() {
        let source = Item::Group(g.id);
        resp.dnd_set_drag_payload(Dragged { items: vec![source.clone()], source });
    }
    if resp.double_clicked() {
        *act = Some(Act::LaunchGroup(g.id));
    }
    resp.context_menu(|ui| {
        for (label, a) in [(tr!("Tout lancer"), Act::LaunchGroup(g.id)), (tr!("Modifier le groupe…"), Act::EditGroup(g.id))] {
            if ui.button(label).clicked() {
                *act = Some(a);
                ui.close();
            }
        }
        if ordered {
            shift_menu(ui, &Item::Group(g.id), act);
        }
        ui.separator();
        if ui.button(RichText::new(tr!("Supprimer le groupe")).color(ui.visuals().error_fg_color)).clicked() {
            *act = Some(Act::DeleteGroup(g.id));
            ui.close();
        }
    });
    resp.on_hover_ui(|ui| {
        ui.label(tr!("Double-clic : tout lancer"));
        for e in g.entries.iter().filter_map(|id| db.get(*id)).take(15) {
            ui.label(RichText::new(&e.name).small().color(p.muted));
        }
    });
}

/// « Monter » et « Descendre » parmi les voisins.
fn shift_menu(ui: &mut egui::Ui, item: &Item, act: &mut Option<Act>) {
    for (label, hint, up) in [(tr!("Monter"), "Alt+↑", true), (tr!("Descendre"), "Alt+↓", false)] {
        let hint = if matches!(item, Item::Entry(_)) { hint } else { "" };
        if ui.add(egui::Button::new(label).shortcut_text(hint)).clicked() {
            *act = Some(Act::Shift(item.clone(), up));
            ui.close();
        }
    }
}

/// Dossiers où ranger une ou plusieurs fiches ; `current` est grisé.
fn move_menu(ui: &mut egui::Ui, ids: &[Uuid], current: Option<&str>, folders: &[String], act: &mut Option<Act>) {
    ui.menu_button(tr!("Déplacer vers"), |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (label, f) in std::iter::once((tr!("(racine)"), "")).chain(folders.iter().map(|f| (f.as_str(), f.as_str()))) {
                if ui.add_enabled(current != Some(f), egui::Button::new(label)).clicked() {
                    *act = Some(Act::Move(ids.to_vec(), f.to_string()));
                    ui.close();
                }
            }
        });
    });
}

/// Groupes où ajouter une ou plusieurs fiches ; `folder` accueille un nouveau groupe.
fn group_menu(ui: &mut egui::Ui, ids: &[Uuid], folder: &str, groups: &[LaunchGroup], act: &mut Option<Act>) {
    ui.menu_button(tr!("Ajouter à un groupe"), |ui| {
        for g in groups {
            let new = ids.iter().any(|id| !g.entries.contains(id));
            if ui.add_enabled(new, egui::Button::new(&g.name)).on_hover_text(&g.folder).clicked() {
                *act = Some(Act::AddToGroup(g.id, ids.to_vec()));
                ui.close();
            }
        }
        if ui.button(tr!("Nouveau groupe…")).clicked() {
            *act = Some(Act::NewGroup(folder.to_string(), ids.to_vec()));
            ui.close();
        }
    });
}

/// Menu de plusieurs fiches choisies avec Maj.
fn marks_menu(ui: &mut egui::Ui, ids: &[Uuid], folder: &str, folders: &[String], groups: &[LaunchGroup], act: &mut Option<Act>) {
    ui.label(RichText::new(tr!("{} connexions choisies", ids.len())).strong());
    ui.separator();
    if ui.add(egui::Button::new(tr!("Tout ouvrir")).shortcut_text(tr!("Entrée"))).clicked() {
        *act = Some(Act::ConnectAll(ids.to_vec()));
        ui.close();
    }
    group_menu(ui, ids, folder, groups, act);
    move_menu(ui, ids, None, folders, act);
    if ui.add(egui::Button::new(tr!("Modifier les {} connexions…", ids.len())).shortcut_text("Ctrl+E")).clicked() {
        *act = Some(Act::EditMany(ids.to_vec()));
        ui.close();
    }
    ui.separator();
    let label = RichText::new(tr!("Supprimer les {} connexions…", ids.len())).color(ui.visuals().error_fg_color);
    if ui.add(egui::Button::new(label).shortcut_text(tr!("Suppr"))).clicked() {
        *act = Some(Act::Delete(ids.to_vec()));
        ui.close();
    }
}

/// Vitesse de défilement demandée par un glisser près du bord, pour l'image suivante.
fn scroll_id() -> egui::Id {
    egui::Id::unique("arbre-defile")
}

/// Pendant un glisser : repère du dépôt, étiquette sous la souris, défilement près des bords.
#[allow(clippy::too_many_arguments)]
fn drag_over(
    ui: &mut egui::Ui,
    p: &Palette,
    m: &Rows,
    db: &Database,
    rows: &[Row],
    dragged: &Dragged,
    top: f32,
    area: Rect,
    ordered: bool,
    act: &mut Option<Act>,
) {
    let Some(pos) = ui.ctx().pointer_interact_pos() else { return };
    let name = match (&dragged.source, dragged.items.len()) {
        (_, n) if n > 1 => tr!("{n} connexions", n = n),
        (Item::Entry(id), _) => db.get(*id).map(|e| e.name.clone()).unwrap_or_default(),
        (Item::Group(id), _) => db.group(*id).map(|g| g.name.clone()).unwrap_or_default(),
        (Item::Folder(path), _) => path.rsplit('/').next().unwrap_or(path).to_string(),
    };
    let tip = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("glisser")));
    let galley = one_line(&tip, &name, FontId::proportional(13.0), p.text, 220.0);
    let label = Rect::from_min_size(pos + egui::vec2(14.0, 6.0), galley.size() + egui::vec2(16.0, 8.0));
    tip.rect(label, CornerRadius::same(5), p.raised, Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
    tip.galley(label.min + egui::vec2(8.0, 4.0), galley, p.text);

    let column = area.x_range().contains(pos.x);
    if column {
        // Près du haut ou du bas : la liste défile, d'autant plus vite qu'on s'approche du bord.
        let edge = 24.0;
        let speed = ((area.top() + edge - pos.y).max(0.0) - (pos.y - area.bottom() + edge).max(0.0)).clamp(-edge, edge) * 0.4;
        if speed != 0.0 {
            ui.ctx().data_mut(|d| d.insert_temp(scroll_id(), speed));
            ui.ctx().request_repaint();
        }
    }
    if !area.contains(pos) {
        return;
    }
    let step = m.step();
    let at = ((pos.y - top) / step).max(0.0);
    let found = match rows.get(at as usize) {
        Some(row) => {
            let y = top + at.floor() * step;
            let rect = Rect::from_min_max(egui::pos2(area.left(), y), egui::pos2(area.right(), y + m.h));
            (landing(db, row, at.fract(), &dragged.items), rect)
        }
        // Sous la dernière ligne : à la fin de la racine.
        None => {
            let y = top + rows.len() as f32 * step - step;
            let rect = Rect::from_min_max(egui::pos2(area.left(), y), egui::pos2(area.right(), y + m.h));
            let last = db.tree().children("").last().cloned();
            let spot = last.map_or(Spot::First, Spot::After);
            (Landing::Between { folder: String::new(), spot, above: false, depth: 0 }, rect)
        }
    };
    let painter = ui.painter().with_clip_rect(area);
    let (landing, rect) = found;
    let into = |painter: &egui::Painter| {
        painter.rect(rect, CornerRadius::same(5), p.accent.gamma_multiply(0.18), Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
    };
    let done = match landing {
        Landing::IntoGroup(id) => {
            into(&painter);
            let ids = dragged.items.iter().filter_map(|i| if let Item::Entry(id) = i { Some(*id) } else { None }).collect();
            Act::AddToGroup(id, ids)
        }
        _ if !ordered => return,
        Landing::IntoFolder(path) => {
            into(&painter);
            Act::Place(dragged.items.clone(), path, Spot::Auto)
        }
        Landing::Between { folder, spot, above, depth } => {
            let y = if above { rect.top() - m.gap / 2.0 } else { rect.bottom() + m.gap / 2.0 };
            // En haut et en bas de la liste, le trait reste visible.
            let y = y.clamp(area.top() + 1.0, area.bottom() - 1.0);
            let x = rect.left() + 6.0 + depth as f32 * m.indent;
            painter.hline(x..=rect.right(), y, Stroke::new(2.0, p.accent));
            painter.circle(egui::pos2(x, y), 3.0, p.sidebar, Stroke::new(2.0, p.accent));
            Act::Place(dragged.items.clone(), folder, spot)
        }
    };
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        *act = Some(done);
    }
}

/// Types de fiches à créer dans `folder`.
fn new_entry_menu(ui: &mut egui::Ui, label: &str, folder: &str, act: &mut Option<Act>) {
    ui.menu_button(label, |ui| {
        theme::menu_list(ui, |ui| {
            for (proto, kind) in ENTRY_TYPES {
                if ui.button(type_label(proto, kind)).clicked() {
                    *act = Some(Act::NewIn(proto, kind, folder.to_string()));
                    ui.close();
                }
            }
        });
    });
}

/// Ligne du volet Outils ; `true` au clic.
fn tool_row(ui: &mut egui::Ui, p: &Palette, rows: &Rows, glyph: &str, name: &str, tip: &str, selected: bool) -> bool {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), rows.tool_h()));
    let resp = ui.interact(rect, ui.scope_id().with(("outil", name)), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, CornerRadius::same(5), p.accent_soft);
    } else {
        hover_fill(ui, p, rect, resp.id, resp.hovered());
    }
    let (x, y) = (rect.left() + 10.0, rect.center().y);
    let painter = ui.painter();
    painter.text(egui::pos2(x, y), Align2::LEFT_CENTER, glyph, FontId::new(14.0, egui::FontFamily::Name("icons".into())), p.accent);
    let galley = one_line(painter, name, FontId::proportional(14.0), p.text, rect.right() - (x + 22.0) - 8.0);
    painter.galley(egui::pos2(x + 22.0, y - galley.size().y / 2.0), galley, p.text);
    focus_ring(ui, p, rect, &resp);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    resp.on_hover_text(tip).clicked()
}

fn entry_menu(ui: &mut egui::Ui, e: &Entry, folders: &[String], groups: &[LaunchGroup], ordered: bool, act: &mut Option<Act>) {
    let mut item = |ui: &mut egui::Ui, glyph: &str, label: &str, hint: &str, a: Act| {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            glyph,
            0.0,
            egui::TextFormat {
                font_id: FontId::new(12.0, egui::FontFamily::Name("icons".into())),
                color: ui.visuals().weak_text_color(),
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        job.append(
            label,
            8.0,
            egui::TextFormat {
                font_id: FontId::proportional(14.0),
                color: ui.visuals().text_color(),
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        if ui.add(egui::Button::new(job).shortcut_text(hint).frame_when_inactive(false)).clicked() {
            *act = Some(a);
            ui.close();
        }
    };
    item(ui, ic::PLAY, tr!("Se connecter"), tr!("Entrée"), Act::Connect(e.id));
    // Le profil s'ouvre toujours dans OpenVPN GUI, qui garde ses identifiants.
    let vpn = e.protocol == Protocol::OpenVpn;
    let serial = e.protocol == Protocol::Serial;
    if !vpn && !e.only_here() {
        item(ui, ic::EXPORT, tr!("Ouvrir en externe"), "", Act::External(e.id));
    }
    item(ui, ic::INFO, tr!("Ouvrir dans un nouvel onglet"), tr!("Ctrl+clic"), Act::OpenNewTab(e.id));
    item(ui, ic::EDIT, tr!("Modifier"), "Ctrl+E", Act::Edit(e.id));
    item(ui, ic::RENAME, tr!("Renommer"), "F2", Act::Rename(e.id));
    item(ui, ic::DUPLICATE, tr!("Dupliquer"), "Ctrl+D", Act::Duplicate(e.id));
    item(
        ui,
        if e.favorite { ic::STAR } else { ic::STAR_FILLED },
        if e.favorite { tr!("Retirer des favoris") } else { tr!("Ajouter aux favoris") },
        "",
        Act::Favorite(e.id),
    );
    ui.separator();
    item(ui, ic::COPY, if vpn { tr!("Copier le nom du profil") } else { tr!("Copier l'hôte") }, "", Act::CopyHost(e.id));
    if e.protocol == Protocol::Rdp {
        item(ui, ic::EXPORT, tr!("Exporter en .rdp…"), "", Act::ExportRdp(e.id));
    }
    if !vpn && !serial {
        item(ui, ic::KEY, tr!("Copier le mot de passe"), "", Act::CopyPassword(e.id));
    }
    if !serial {
        item(ui, ic::HELP, tr!("Diagnostiquer"), "", Act::Diagnose(e.id));
    }
    if e.is_board() {
        item(ui, ic::PULSE, tr!("Santé"), "", Act::Health(e.id));
    }
    group_menu(ui, &[e.id], &e.folder, groups, act);
    move_menu(ui, &[e.id], Some(&e.folder), folders, act);
    if ordered {
        shift_menu(ui, &Item::Entry(e.id), act);
    }
    ui.separator();
    let danger = ui.visuals().error_fg_color;
    if ui
        .add(egui::Button::new(RichText::new(tr!("Supprimer…")).color(danger)).shortcut_text(tr!("Suppr")).frame_when_inactive(false))
        .clicked()
    {
        *act = Some(Act::Delete(vec![e.id]));
        ui.close();
    }
}

impl HublotApp {
    /// Volet « Connexions » (filtre et arbre) ou « Favoris » (favoris et récents),
    /// affiché dans un onglet du dock.
    pub fn side_pane(&mut self, ui: &mut egui::Ui, pane: SidePane) {
        let p = theme::palette(ui.ctx());
        if pane == SidePane::Tools {
            return self.tools_pane(ui, &p);
        }
        let mut act: Option<Act> = None;
        let rows = Rows::of(self.db.settings.sidebar);
        let opened = self.opened();
        let mut tree = std::mem::take(&mut self.tree);
        let health = |id| self.health.of(id).unwrap_or(Health::Unknown);
        if tree.refresh(&self.db, &self.open_folders, &self.filter, &health) && !self.marks.is_empty() {
            // Une fiche qu'on ne voit plus n'est plus choisie : rien ne se supprime à l'aveugle.
            let shown: std::collections::HashSet<Uuid> = tree.entries(&self.db).collect();
            self.marks.retain(|id| shown.contains(id));
        }
        let selected = self.selected;
        let marks = &self.marks;
        // Sous un filtre, les lignes ne sont plus à leur place : on ne range pas.
        let ordered = pane == SidePane::Tree && self.filter.trim().is_empty();
        let mut tree_toggle: Option<bool> = None;
        let mut folder_click: Option<String> = None;

        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(8, 12)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            // Sous les lignes : le clic droit dans le vide ajoute à la racine.
            let empty = ui.interact(ui.max_rect().expand2(egui::vec2(8.0, 12.0)), ui.scope_id().with("vide"), Sense::click());
            empty.context_menu(|ui| {
                new_entry_menu(ui, tr!("Nouvelle connexion"), "", &mut act);
                if ui.button(tr!("Nouveau dossier…")).clicked() {
                    act = Some(Act::NewFolder(String::new()));
                    ui.close();
                }
                if self.deleted.is_some() && ui.add(egui::Button::new(tr!("Annuler la suppression")).shortcut_text("Ctrl+Z")).clicked() {
                    act = Some(Act::UndoDelete);
                    ui.close();
                }
                let undo = self.bulk_undo.as_ref().filter(|u| u.possible(&self.db));
                if let Some(n) = undo.map(hublot_core::bulk::Undo::touched) {
                    if ui.button(trn!("Annuler la modification de {n} fiche(s)", n = n)).clicked() {
                        act = Some(Act::UndoMany);
                        ui.close();
                    }
                }
                if self.db.is_arranged("") && ui.button(tr!("Ranger par nom")).clicked() {
                    act = Some(Act::SortByName(String::new()));
                    ui.close();
                }
            });
            // Filtre
            if pane == SidePane::Tree {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ic::SEARCH, 13.0).color(p.muted));
                    let mut r = None;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_S;
                        let small = |ui: &mut egui::Ui, glyph: &str, tip: &str| {
                            let r = ui.add(
                                egui::Button::new(theme::icon(glyph, 12.0).color(p.muted)).frame(false).min_size(egui::vec2(24.0, 24.0)),
                            );
                            theme::named(r, tip).clicked()
                        };
                        if small(ui, ic::COLLAPSE_ALL, tr!("Tout replier")) {
                            tree_toggle = Some(false);
                        }
                        if small(ui, ic::EXPAND_ALL, tr!("Tout déplier")) {
                            tree_toggle = Some(true);
                        }
                        ui.add_space(theme::SPACE_S);
                        r = Some(
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter).hint_text(tr!("Filtrer")).desired_width(ui.available_width()),
                            )
                            .on_hover_text(hublot_core::lang::tr(query::HELP)),
                        );
                    });
                    let Some(r) = r else { return };
                    if self.focus_filter {
                        r.request_focus();
                        self.focus_filter = false;
                    }
                    if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.filter.clear();
                    }
                });
            }

            let folders = &tree.folders;
            let row =
                |ui: &mut egui::Ui, e: &Entry, depth: usize, list: &str, renaming: &mut Option<(Uuid, String)>, act: &mut Option<Act>| {
                    if let Some((_, buf)) = renaming.as_mut().filter(|(id, _)| *id == e.id) {
                        let r = ui.add_sized([ui.available_width(), rows.h], egui::TextEdit::singleline(buf));
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            *renaming = None;
                        } else if r.lost_focus() {
                            *act = Some(Act::Rename(Uuid::nil()));
                        } else if !r.has_focus() {
                            r.request_focus();
                        }
                        return;
                    }
                    let in_tree = pane == SidePane::Tree;
                    let marked = in_tree && marks.len() > 1 && marks.contains(&e.id);
                    let lit = if in_tree && marks.len() > 1 { marked } else { selected == Some(e.id) };
                    let look = Look {
                        health: if e.protocol == Protocol::OpenVpn { self.openvpn.health(e) } else { self.health.of(e.id) },
                        note: self.openvpn.note(e),
                        selected: lit,
                        opened: opened.of(e.id),
                        depth,
                    };
                    let (resp, launch) = side_rows::entry_row(ui, &p, &rows, &self.icon_cache, e, &look, list);
                    if launch {
                        *act = Some(Act::Connect(e.id));
                        return;
                    }
                    if resp.drag_started() || resp.dragged() {
                        let source = Item::Entry(e.id);
                        let items = if marked { marks.iter().map(|id| Item::Entry(*id)).collect() } else { vec![source.clone()] };
                        resp.dnd_set_drag_payload(Dragged { source, items });
                    }
                    let keys = ui.input(|i| i.modifiers);
                    if in_tree && resp.clicked() && keys.shift {
                        *act = Some(if keys.ctrl { Act::MarkOne(e.id) } else { Act::MarkTo(e.id) });
                    } else if resp.secondary_clicked() && !marked {
                        *act = Some(Act::Unmark);
                    } else if resp.double_clicked() {
                        *act = Some(Act::Connect(e.id));
                    } else if resp.clicked() {
                        *act = Some(if keys.ctrl { Act::OpenNewTab(e.id) } else { Act::Open(e.id) });
                    } else if resp.middle_clicked() {
                        *act = Some(Act::OpenNewTab(e.id));
                    }
                    resp.context_menu(|ui| {
                        // Petite fenêtre ou grande échelle : le menu défile au lieu de sortir de l'écran.
                        let height = ui.ctx().content_rect().height() - 24.0;
                        egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
                            if marked {
                                marks_menu(ui, marks, &e.folder, folders, &self.db.groups, act);
                            } else {
                                entry_menu(ui, e, folders, &self.db.groups, ordered, act);
                            }
                        });
                    });
                };

            if self.db.entries.is_empty() && (pane == SidePane::Favorites || folders.is_empty() && self.db.groups.is_empty()) {
                ui.add_space(theme::SPACE_XXL);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(tr!("Ton carnet est vide")).strong());
                    ui.label(RichText::new(tr!("Clic droit ici, ou Ctrl+N, pour ajouter une connexion.")).small().color(p.muted));
                });
                return;
            }

            if pane == SidePane::Favorites {
                egui::ScrollArea::vertical().id_salt(pane).auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = rows.gap;
                    let favs: Vec<&Entry> = self.db.entries.iter().filter(|e| e.favorite).collect();
                    if !favs.is_empty() {
                        section(ui, &p, ic::STAR, tr!("Favoris"));
                        for e in favs {
                            // Le renommage sur place ne s'affiche que dans l'arbre (une seule ligne éditable).
                            row(ui, e, 0, "favoris", &mut None, &mut act);
                        }
                    }
                    let recent: Vec<&Entry> = self.db.recent(5);
                    if !recent.is_empty() {
                        section(ui, &p, ic::RECENT, tr!("Récents"));
                        for e in recent {
                            row(ui, e, 0, "recents", &mut None, &mut act);
                        }
                    }
                    if favs_empty_hint(&self.db) {
                        ui.add_space(theme::SPACE_L);
                        ui.label(RichText::new(tr!("Ajoute des favoris avec l'étoile d'une fiche.")).small().color(p.muted));
                    }
                });
                return;
            }

            if self.filter.trim().is_empty() {
                // Racine : cible de dépôt pour sortir une fiche de son dossier.
                let root = section(ui, &p, ic::DESKTOP, tr!("Connexions"));
                if root.dnd_hover_payload::<Dragged>().is_some() {
                    ui.painter().rect_stroke(root.rect, CornerRadius::same(5), Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
                }
                if let Some(d) = root.dnd_release_payload::<Dragged>() {
                    act = Some(Act::Place(d.items.clone(), String::new(), Spot::Auto));
                }
            } else {
                section(ui, &p, ic::SEARCH, &trn!("{} résultat(s)", tree.rows.len()));
                if tree.rows.is_empty() {
                    ui.add_space(theme::SPACE_L);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(tr!("Aucune connexion ne correspond.")).color(p.muted));
                        ui.label(RichText::new(hublot_core::lang::tr(query::HELP)).small().color(p.muted));
                    });
                }
            }

            let find = |id: Uuid| tree.rows.iter().position(|r| matches!(r, Row::Entry { index, .. } if self.db.entries[*index].id == id));
            let mut area = egui::ScrollArea::vertical().id_salt(pane).auto_shrink([false, false]);
            // Fiche demandée hors de l'écran : on l'amène au milieu.
            if let Some(at) = self.tree_scroll.take().and_then(find).filter(|at| !tree.shown.contains(at)) {
                area = area.vertical_scroll_offset((at as f32 * rows.step() - tree.height / 2.0).max(0.0));
            } else if tree.step > 0.0 && tree.step != rows.step() {
                // Autre présentation : les mêmes lignes restent à l'écran.
                area = area.vertical_scroll_offset(tree.offset * rows.step() / tree.step);
            }
            let dragged = egui::DragAndDrop::payload::<Dragged>(ui.ctx());
            ui.spacing_mut().item_spacing.y = rows.gap;
            let out = area.show_rows(ui, rows.h, tree.rows.len(), |ui, range| {
                // La ligne qu'on fait glisser reste déclarée même sortie de l'écran, sinon egui lâche tout.
                if let Some(speed) = ui.data_mut(|d| d.remove_temp::<f32>(scroll_id())) {
                    ui.scroll_with_delta(egui::vec2(0.0, speed));
                }
                let top = ui.cursor().top() - range.start as f32 * rows.step();
                if let Some(d) = &dragged {
                    if !tree.rows[range.clone()].iter().any(|r| r.item(&self.db) == d.source) {
                        let away = Rect::from_min_size(egui::pos2(-100.0, -100.0), egui::vec2(1.0, 1.0));
                        let id = match &d.source {
                            Item::Entry(id) => side_rows::entry_id(ui, "arbre", *id),
                            Item::Group(id) => side_rows::group_id(ui, *id),
                            Item::Folder(path) => side_rows::folder_id(ui, path),
                        };
                        ui.interact(away, id, Sense::click_and_drag());
                    }
                }
                // Dossier qui vient d'être déplié : ses lignes arrivent en fondu.
                let time = ui.style().animation_time;
                let fresh =
                    self.unfolding.as_ref().map(|(f, at)| (format!("{f}/"), at.elapsed().as_secs_f32() / time)).filter(|(_, t)| *t < 1.0);
                let inside =
                    |folder: &str| fresh.as_ref().is_some_and(|(f, _)| folder.starts_with(f.as_str()) || folder == &f[..f.len() - 1]);
                for r in &tree.rows[range.clone()] {
                    let below = match r {
                        Row::Entry { index, .. } => inside(&self.db.entries[*index].folder),
                        Row::Group { index, .. } => inside(&self.db.groups[*index].folder),
                        Row::Folder { path, .. } => path.rsplit_once('/').is_some_and(|(parent, _)| inside(parent)),
                    };
                    let shown = fresh.as_ref().filter(|_| below).map_or(1.0, |(_, t)| *t);
                    ui.set_opacity(shown);
                    if shown < 1.0 {
                        ui.ctx().request_repaint();
                    }
                    let (f, depth, count, open) = match r {
                        Row::Entry { index, depth } => {
                            row(ui, &self.db.entries[*index], *depth, "arbre", &mut self.renaming, &mut act);
                            continue;
                        }
                        Row::Group { index, depth } => {
                            group_row(ui, &p, &rows, &self.db, &self.db.groups[*index], *depth, ordered, &mut act);
                            continue;
                        }
                        Row::Folder { path, depth, count, open } => (path, *depth, *count, *open),
                    };
                    let meta = self.db.folder_meta(f);
                    let look = FolderLook { path: f, depth, count, open, opened: opened.in_folder(f) };
                    let resp = side_rows::folder_row(ui, &p, &rows, &self.icon_cache, &meta, &look);
                    if resp.drag_started() || resp.dragged() {
                        let source = Item::Folder(f.clone());
                        resp.dnd_set_drag_payload(Dragged { items: vec![source.clone()], source });
                    }
                    if resp.clicked() {
                        folder_click = Some(f.clone());
                    }
                    resp.context_menu(|ui| {
                        new_entry_menu(ui, tr!("Nouvelle connexion ici"), f, &mut act);
                        if ui.button(tr!("Nouveau sous-dossier…")).clicked() {
                            act = Some(Act::NewFolder(f.clone()));
                            ui.close();
                        }
                        if ui.button(tr!("Nouveau groupe de lancement…")).clicked() {
                            act = Some(Act::NewGroup(f.clone(), Vec::new()));
                            ui.close();
                        }
                        if ui
                            .button(tr!("Réglages du dossier…"))
                            .on_hover_text(tr!("Compte, domaine et options RDP repris par ses fiches"))
                            .clicked()
                        {
                            act = Some(Act::FolderSettings(f.clone()));
                            ui.close();
                        }
                        if ui.button(tr!("Page client…")).on_hover_text(tr!("Contacts, contrat et consignes")).clicked() {
                            act = Some(Act::Client(f.clone()));
                            ui.close();
                        }
                        let inside = self.db.entries_in(f);
                        if !inside.is_empty()
                            && ui
                                .button(tr!("Inventaire…"))
                                .on_hover_text(tr!("Liste des serveurs à imprimer ou à envoyer, sans compte ni mot de passe"))
                                .clicked()
                        {
                            act = Some(Act::Inventory(f.clone()));
                            ui.close();
                        }
                        if inside.len() > 1 && ui.button(tr!("Modifier les {} connexions…", inside.len())).clicked() {
                            act = Some(Act::EditMany(inside));
                            ui.close();
                        }
                        if ui.button(tr!("Renommer le dossier…")).clicked() {
                            act = Some(Act::RenameFolder(f.clone()));
                            ui.close();
                        }
                        if ui.button(tr!("Icône et couleur…")).clicked() {
                            act = Some(Act::FolderLook(f.clone()));
                            ui.close();
                        }
                        shift_menu(ui, &Item::Folder(f.clone()), &mut act);
                        if self.db.is_arranged(f) && ui.button(tr!("Ranger son contenu par nom")).clicked() {
                            act = Some(Act::SortByName(f.clone()));
                            ui.close();
                        }
                        ui.separator();
                        let label = if self.db.folder_is_empty(f) {
                            tr!("Supprimer le dossier vide")
                        } else {
                            tr!("Supprimer le dossier et son contenu…")
                        };
                        if ui.button(RichText::new(label).color(ui.visuals().error_fg_color)).clicked() {
                            act = Some(Act::DeleteFolder(f.clone()));
                            ui.close();
                        }
                    });
                }
                ui.set_opacity(1.0);
                (range, top)
            });
            let (range, top) = out.inner;
            tree.shown = range;
            tree.height = out.inner_rect.height();
            (tree.offset, tree.step) = (out.state.clamped_offset().y, rows.step());
            if let Some(d) = &dragged {
                drag_over(ui, &p, &rows, &self.db, &tree.rows, d, top, out.inner_rect, ordered, &mut act);
            }
        });
        self.tree = tree;

        match tree_toggle {
            Some(true) => self.expand_all(),
            Some(false) => self.collapse_all(),
            None => {}
        }
        if let Some(f) = folder_click {
            self.unfolding = None;
            if !self.open_folders.remove(&f) {
                self.unfolding = Some((f.clone(), std::time::Instant::now()));
                self.open_folders.insert(f);
            }
        }
        match act {
            None => {}
            Some(Act::Open(id)) => {
                self.marks.clear();
                self.preview(id);
            }
            Some(Act::OpenNewTab(id)) => self.show_entry(id),
            Some(Act::MarkTo(id)) => {
                let from = self.selected.unwrap_or(id);
                self.marks = self.tree.between(&self.db, from, id);
                self.selected = Some(if self.marks.contains(&from) { from } else { id });
            }
            Some(Act::MarkOne(id)) => {
                if self.marks.is_empty() {
                    self.marks.extend(self.selected);
                }
                let had = self.marks.contains(&id);
                // Gardées dans l'ordre de l'arbre : c'est celui de l'ouverture et du rangement.
                self.marks = self.tree.entries(&self.db).filter(|x| if *x == id { !had } else { self.marks.contains(x) }).collect();
                self.selected = if had { self.marks.first().copied() } else { Some(id) };
            }
            Some(Act::Unmark) => self.marks.clear(),
            Some(Act::ConnectAll(ids)) => self.launch_all(ids),
            Some(Act::Place(items, folder, spot)) => self.place(&items, &folder, spot),
            Some(Act::Shift(item, up)) => self.shift(&item, up),
            Some(Act::SortByName(f)) => {
                self.db.sort_by_name(&f);
                self.save();
            }
            Some(Act::Connect(id)) => {
                self.selected = Some(id);
                self.connect(id);
            }
            Some(Act::External(id)) => {
                self.selected = Some(id);
                self.connect_external(id);
            }
            Some(Act::ExportRdp(id)) => self.export_rdp(id),
            Some(Act::Edit(id)) => self.edit(id),
            Some(Act::Rename(id)) if id.is_nil() => self.commit_rename(),
            Some(Act::Rename(id)) => self.start_rename(id),
            Some(Act::Duplicate(id)) => self.duplicate(id),
            Some(Act::Favorite(id)) => self.toggle_favorite(id),
            Some(Act::CopyHost(id)) => {
                if let Some(e) = self.db.get(id) {
                    ui.ctx().copy_text(e.host.clone());
                    self.toasts.ok(tr!("Hôte copié"));
                }
            }
            Some(Act::CopyPassword(id)) => self.copy_password(id),
            Some(Act::Diagnose(id)) => self.diagnose(id),
            Some(Act::Health(id)) => self.open_health(id),
            Some(Act::Move(ids, folder)) => {
                let items: Vec<Item> = ids.into_iter().map(Item::Entry).collect();
                self.place(&items, &folder, Spot::Auto);
            }
            Some(Act::EditMany(ids)) => self.edit_many(ids),
            Some(Act::UndoMany) => self.undo_bulk(),
            Some(Act::UndoDelete) => self.undo_delete(),
            Some(Act::Delete(ids)) => self.confirm_delete = Some(Removal { entries: ids, folder: None }),
            Some(Act::NewIn(proto, kind, folder)) => self.new_entry(proto, kind, Some(folder)),
            Some(Act::NewFolder(parent)) => {
                let start = if parent.is_empty() { parent } else { format!("{parent}/") };
                self.folder_rename = Some((String::new(), start));
            }
            Some(Act::DeleteFolder(f)) => {
                if self.db.remove_empty_folder(&f) {
                    self.save();
                    self.toasts.ok(tr!("Dossier « {f} » supprimé", f = f));
                } else {
                    self.confirm_delete = Some(Removal { entries: self.db.entries_in(&f), folder: Some(f) });
                }
            }
            Some(Act::RenameFolder(f)) => self.folder_rename = Some((f.clone(), f)),
            Some(Act::NewGroup(folder, entries)) => self.new_group(&folder, entries),
            Some(Act::AddToGroup(group, entries)) => self.add_to_group(group, &entries),
            Some(Act::EditGroup(id)) => self.edit_group(id),
            Some(Act::LaunchGroup(id)) => self.launch_group(id),
            Some(Act::DeleteGroup(id)) => self.delete_group(id),
            Some(Act::Client(f)) => self.open_client(&f),
            Some(Act::Inventory(f)) => self.export_inventory(&f),
            Some(Act::FolderSettings(f)) => self.open_folder_settings(&f),
            Some(Act::FolderLook(f)) => self.folder_look = Some((f.clone(), self.db.folder_meta(&f))),
        }
    }

    /// Volet « Outils » : un clic ouvre l'outil.
    fn tools_pane(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let rows = Rows::of(self.db.settings.sidebar);
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(8, 12)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::vertical().id_salt("volet-outils").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = rows.gap;
                let (mut multiping, mut scanner, mut tools) = (false, false, false);
                match self.tabs.get(self.active) {
                    Some(Tab::MultiPing(_)) => multiping = true,
                    Some(Tab::Scanner(_)) => scanner = true,
                    Some(Tab::Tools) => tools = true,
                    _ => {}
                }
                section(ui, p, ic::NETWORK, tr!("Surveiller et scanner"));
                if tool_row(ui, p, &rows, ic::NETWORK, tr!("Multi-ping"), tr!("Surveiller plusieurs hôtes en continu"), multiping) {
                    self.open_multiping();
                }
                if tool_row(
                    ui,
                    p,
                    &rows,
                    ic::SEARCH,
                    tr!("Scanner réseau et ports"),
                    tr!("Trouver les équipements et leurs ports ouverts"),
                    scanner,
                ) {
                    self.open_scanner();
                }
                section(ui, p, ic::TOOLS, tr!("Outils"));
                for (i, (glyph, name, tip)) in crate::tools_ui::ToolsState::list().enumerate() {
                    if tool_row(ui, p, &rows, glyph, name, tip, tools && self.tools.current() == i) {
                        self.tools.open(i);
                        self.open_tab(Tab::Tools);
                    }
                }
            });
        });
    }

    /// Clic simple : affiche la fiche dans l'onglet de fiche courant (aperçu),
    /// sans multiplier les onglets.
    pub fn preview(&mut self, id: Uuid) {
        self.selected = Some(id);
        if self.focus_entry(id) {
            // Fiche ou session déjà ouverte.
        } else if let Some(Tab::Entry(cur)) = self.tabs.get_mut(self.active) {
            *cur = id;
        } else {
            self.open_tab(Tab::Entry(id));
        }
    }

    /// Fenêtres de l'arbre, dessinées une fois par image quel que soit l'état des volets.
    pub fn side_modals(&mut self, ctx: &egui::Context) {
        self.folder_rename_modal(ctx);
        self.folder_look_modal(ctx);
        self.folder_settings_modal(ctx);
        self.account_modal(ctx);
        self.group_modal(ctx);
        self.signature_modal(ctx);
        self.unsaved_modal(ctx);
        self.guard_window(ctx);
        self.closing_modal(ctx);
        self.broadcast_modal(ctx);
        self.regroup_modal(ctx);
        self.bulk_modal(ctx);
        self.restore_modal(ctx);
        self.protection_modal(ctx);
        self.diagnosis_modal(ctx);
    }

    fn folder_rename_modal(&mut self, ctx: &egui::Context) {
        let p = theme::palette(ctx);
        let Some((from, buf)) = self.folder_rename.as_mut() else { return };
        let mut done = None;
        // Sans nom de départ : création.
        let (title, hint, glyph, verb) = if from.is_empty() {
            (tr!("Nouveau dossier"), tr!("Utilise / pour créer un dossier dans un autre."), ic::ADD, tr!("Créer"))
        } else {
            (tr!("Renommer le dossier"), tr!("Les sous-dossiers suivent. Utilise / pour changer de niveau."), ic::RENAME, tr!("Renommer"))
        };
        let resp = egui::Modal::new(egui::Id::unique("folder-rename")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new(hint).color(p.muted));
            ui.add_space(theme::SPACE_M);
            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
            r.request_focus();
            ui.add_space(theme::SPACE_M);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, glyph, verb).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    done = Some(false);
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        match done {
            Some(true) => {
                let (from, to) = (from.clone(), buf.clone());
                if from.is_empty() {
                    if self.create_folder(&to) {
                        self.folder_rename = None;
                    }
                    return;
                }
                self.folder_rename = None;
                self.rename_folder(&from, &to);
            }
            Some(false) => self.folder_rename = None,
            None => {}
        }
    }
}
