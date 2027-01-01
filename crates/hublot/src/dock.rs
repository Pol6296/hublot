//! Disposition modulable : volets et onglets dans un dock (`egui_dock`).
//! Zones imbriquables, séparateurs redimensionnables, onglet glissé vers un
//! bord pour créer une zone, focus propre à chaque zone.
use eframe::egui::{self, RichText, WidgetText};
use egui_dock::tab_viewer::OnCloseResponse;
use egui_dock::{DockArea, DockState, Node, NodeIndex, Split, TabViewer, Tree};

use crate::app::{HublotApp, Tab};
use crate::sidebar::SidePane;
use crate::theme::{self, ic, Palette};

/// Ce que contient un onglet du dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Volet latéral (arbre, favoris).
    Side(SidePane),
    /// Écran d'accueil, affiché quand aucun document n'est ouvert.
    Home,
    /// Document (fiche, éditeur, session…), désigné par sa clé dans `HublotApp::tab_keys`.
    Doc(u64),
}

impl Pane {
    fn is_doc_area(self) -> bool {
        matches!(self, Pane::Doc(_) | Pane::Home)
    }
}

/// Retire un onglet du dock ; une zone vidée disparaît.
/// (`retain_tabs` d'egui_dock 0.23 laisse un arbre incohérent quand une zone se vide.)
pub fn remove_pane<T: PartialEq>(dock: &mut DockState<T>, pane: &T) {
    while let Some(path) = dock.find_tab(pane) {
        let empty = match dock.leaf_mut(path.node_path()) {
            Ok(leaf) => {
                leaf.remove_tab(path.tab);
                leaf.tabs().is_empty()
            }
            Err(_) => return,
        };
        if empty {
            let tree = &mut dock[path.surface];
            if !tree.is_empty() {
                tree.remove_leaf(path.node);
            }
        }
    }
}

/// Taille en points d'une zone latérale : (volet, séparation horizontale) → largeur ou hauteur.
pub type SideSizes = std::collections::HashMap<(SidePane, bool), f32>;

/// Volets de la zone `node` si elle n'en contient pas d'autres.
fn side_only(tree: &Tree<Pane>, node: NodeIndex) -> Option<Vec<SidePane>> {
    match tree.iter().nth(node.0)? {
        Node::Empty => None,
        Node::Leaf(l) => l.tabs().iter().map(|p| if let Pane::Side(s) = p { Some(*s) } else { None }).collect(),
        _ => {
            let mut v = side_only(tree, node.left())?;
            v.extend(side_only(tree, node.right())?);
            Some(v)
        }
    }
}

/// Séparations entre une zone latérale et les documents : (nœud, volets, volets en premier, horizontale, taille à partager).
fn side_splits(tree: &Tree<Pane>, node: NodeIndex, size: egui::Vec2, out: &mut Vec<(NodeIndex, Vec<SidePane>, bool, bool, f32)>) {
    let (fraction, horizontal) = match tree.iter().nth(node.0) {
        Some(Node::Horizontal(s)) => (s.fraction, true),
        Some(Node::Vertical(s)) => (s.fraction, false),
        _ => return,
    };
    let total = if horizontal { size.x } else { size.y };
    match (side_only(tree, node.left()), side_only(tree, node.right())) {
        (Some(_), Some(_)) => return,
        (Some(panes), None) => out.push((node, panes, true, horizontal, total)),
        (None, Some(panes)) => out.push((node, panes, false, horizontal, total)),
        (None, None) => {}
    }
    let part = |f: f32| if horizontal { egui::vec2(size.x * f, size.y) } else { egui::vec2(size.x, size.y * f) };
    side_splits(tree, node.left(), part(fraction), out);
    side_splits(tree, node.right(), part(1.0 - fraction), out);
}

fn fraction_mut(tree: &mut Tree<Pane>, node: NodeIndex) -> Option<&mut f32> {
    match tree.iter_mut().nth(node.0)? {
        Node::Horizontal(s) | Node::Vertical(s) => Some(&mut s.fraction),
        _ => None,
    }
}

/// Redonne aux zones latérales la taille choisie, quelle que soit la place des documents.
/// Renvoie les séparations réglées, pour reconnaître ensuite un déplacement à la souris.
fn hold_sides(tree: &mut Tree<Pane>, size: egui::Vec2, sizes: &mut SideSizes) -> Vec<(NodeIndex, f32)> {
    let mut held: Vec<(NodeIndex, f32)> = Vec::new();
    // De haut en bas : chaque réglage change la place des séparations suivantes.
    loop {
        let mut splits = Vec::new();
        side_splits(tree, NodeIndex::root(), size, &mut splits);
        let Some((node, panes, first, horizontal, total)) = splits.into_iter().find(|s| held.iter().all(|(n, _)| *n != s.0)) else {
            return held;
        };
        let Some(f) = fraction_mut(tree, node) else { return held };
        let share = if first { *f } else { 1.0 - *f };
        if total > 1.0 {
            let wanted = panes.iter().find_map(|p| sizes.get(&(*p, horizontal)).copied()).unwrap_or(share * total);
            let share = (wanted / total).clamp(0.05, 0.8);
            *f = if first { share } else { 1.0 - share };
            for p in panes {
                sizes.insert((p, horizontal), wanted);
            }
        }
        held.push((node, *f));
    }
}

/// Séparateur déplacé à la souris : sa nouvelle place devient la taille à garder.
fn learn_sides(tree: &Tree<Pane>, size: egui::Vec2, held: &[(NodeIndex, f32)], sizes: &mut SideSizes) {
    let mut splits = Vec::new();
    side_splits(tree, NodeIndex::root(), size, &mut splits);
    for (node, panes, first, horizontal, total) in splits {
        let now = match tree.iter().nth(node.0) {
            Some(Node::Horizontal(s) | Node::Vertical(s)) => s.fraction,
            _ => continue,
        };
        if held.iter().any(|(n, f)| *n == node && (f - now).abs() > 1e-5) {
            let share = if first { now } else { 1.0 - now };
            for p in panes {
                sizes.insert((p, horizontal), share * total);
            }
        }
    }
}

/// Première zone sous `node` : ses onglets et celui de devant.
fn first_leaf(tree: &Tree<Pane>, node: NodeIndex) -> Option<(Vec<Pane>, egui_dock::TabIndex)> {
    match tree.iter().nth(node.0)? {
        Node::Empty => None,
        Node::Leaf(l) => Some((l.tabs().to_vec(), l.active)),
        _ => first_leaf(tree, node.left()),
    }
}

/// Recopie dans la zone `at`, qui en a déjà la première zone, l'arbre `from` à partir de `node`.
fn graft(tree: &mut Tree<Pane>, at: NodeIndex, from: &Tree<Pane>, node: NodeIndex) {
    let (split, fraction) = match from.iter().nth(node.0) {
        Some(Node::Horizontal(s)) => (Split::Right, s.fraction),
        Some(Node::Vertical(s)) => (Split::Below, s.fraction),
        _ => {
            if let (Some(Node::Leaf(l)), Some((_, active))) = (tree.iter_mut().nth(at.0), first_leaf(from, node)) {
                l.active = active;
            }
            return;
        }
    };
    let Some((tabs, _)) = first_leaf(from, node.right()) else { return };
    let [first, second] = tree.split_tabs(at, split, fraction, tabs);
    graft(tree, first, from, node.left());
    graft(tree, second, from, node.right());
}

/// `docs` entouré des volets latéraux de `full`, chacun à sa place.
fn with_sides(docs: &DockState<Pane>, full: &DockState<Pane>) -> DockState<Pane> {
    let from = full.main_surface();
    // De l'extérieur vers les documents.
    let mut around = Vec::new();
    let mut node = NodeIndex::root();
    while let Some(Node::Horizontal(s) | Node::Vertical(s)) = from.iter().nth(node.0) {
        let horizontal = matches!(from.iter().nth(node.0), Some(Node::Horizontal(_)));
        let (side, split, rest) = match (side_only(from, node.left()), side_only(from, node.right())) {
            (Some(_), None) => (node.left(), if horizontal { Split::Left } else { Split::Above }, node.right()),
            (None, Some(_)) => (node.right(), if horizontal { Split::Right } else { Split::Below }, node.left()),
            _ => break,
        };
        around.push((side, split, s.fraction));
        node = rest;
    }
    let mut out = docs.clone();
    let tree = out.main_surface_mut();
    for (side, split, fraction) in around.into_iter().rev() {
        let Some((tabs, _)) = first_leaf(from, side) else { continue };
        let [_, new] = tree.split_tabs(NodeIndex::root(), split, fraction, tabs);
        graft(tree, new, from, side);
    }
    // Volet coincé entre deux documents : il revient à gauche.
    let lost: Vec<Pane> = full.iter_all_tabs().map(|(_, p)| *p).filter(|p| !p.is_doc_area() && out.find_tab(p).is_none()).collect();
    if !lost.is_empty() {
        out.main_surface_mut().split_left(NodeIndex::root(), 0.23, lost);
    }
    // Ajouter une zone lui donne le focus : il reste au document.
    let front = docs.focused_leaf().and_then(|path| docs.leaf(path).ok()).and_then(|l| l.tabs().get(l.active.0));
    if let Some(path) = front.and_then(|p| out.find_tab(p)) {
        out.set_focused_node_and_surface(path.node_path());
    }
    out
}

/// Ajoute `new` dans la zone de `beside`, sans le mettre devant ; `false` si cette zone n'existe pas.
pub fn add_beside<T: PartialEq>(dock: &mut DockState<T>, beside: &T, new: T) -> bool {
    let Some(path) = dock.find_tab(beside) else { return false };
    dock.leaf_mut(path.node_path()).map(|l| l.tabs.push(new)).is_ok()
}

/// Disposition par défaut : favoris au-dessus de l'arbre et des outils à gauche, documents à droite.
pub fn default_layout() -> DockState<Pane> {
    let mut d = DockState::new(vec![Pane::Side(SidePane::Favorites)]);
    let tree = d.main_surface_mut();
    tree.split_below(NodeIndex::root(), 0.3, vec![Pane::Side(SidePane::Tree), Pane::Side(SidePane::Tools)]);
    tree.split_right(NodeIndex::root(), 0.23, vec![Pane::Home]);
    d
}

impl HublotApp {
    /// Clé du dock de l'onglet `i`.
    pub fn tab_key(&self, i: usize) -> Option<u64> {
        self.tab_keys.get(i).copied()
    }

    fn tab_index(&self, key: u64) -> Option<usize> {
        self.tab_keys.iter().position(|k| *k == key)
    }

    /// Retire l'onglet `i` (contenu et clé) et renvoie son contenu.
    pub fn take_tab(&mut self, i: usize) -> Tab {
        let tab = self.tabs.remove(i);
        hublot_core::applog::info(&format!("Onglet fermé : {}", crate::tabs::tab_title(self, &tab).1));
        if i < self.tab_keys.len() {
            let key = self.tab_keys.remove(i);
            self.remove_doc_pane(key);
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if self.active > i {
            self.active -= 1;
        }
        if matches!(tab, Tab::Tools) {
            self.tools.stop_trace();
        }
        tab
    }

    /// Ferme un document. Le dernier laisse sa place à l'accueil : sans cela la zone
    /// disparaîtrait, et sa recréation déplacerait les volets.
    fn remove_doc_pane(&mut self, key: u64) {
        let pane = Pane::Doc(key);
        if !self.dock.iter_all_tabs().any(|(_, p)| p.is_doc_area() && *p != pane) {
            if let Some(path) = self.dock.find_tab(&pane) {
                if let Some(slot) = self.dock.leaf_mut(path.node_path()).ok().and_then(|l| l.tabs.get_mut(path.tab.0)) {
                    *slot = Pane::Home;
                    return;
                }
            }
        }
        remove_pane(&mut self.dock, &pane);
    }

    /// Feuille où ranger un nouveau document : celle qui a le focus si elle
    /// contient des documents, sinon la première qui en contient.
    fn docs_leaf(&self) -> Option<egui_dock::NodePath> {
        let has_docs = |path: egui_dock::NodePath| self.dock.leaf(path).is_ok_and(|l| l.tabs().iter().any(|p| p.is_doc_area()));
        if let Some(path) = self.dock.focused_leaf().filter(|p| has_docs(*p)) {
            return Some(path);
        }
        self.dock.iter_leaves().find(|(_, l)| l.tabs().iter().any(|p| p.is_doc_area())).map(|(path, _)| path)
    }

    fn insert_doc_pane(&mut self, pane: Pane) {
        match self.docs_leaf() {
            Some(path) => {
                if let Ok(leaf) = self.dock.leaf_mut(path) {
                    leaf.append_tab(pane);
                }
            }
            None if self.dock.main_surface().is_empty() => self.dock = DockState::new(vec![pane]),
            None => {
                self.dock.main_surface_mut().split_right(NodeIndex::root(), 0.23, vec![pane]);
            }
        }
    }

    /// Met le dock en accord avec la liste des onglets (ajouts, fermetures,
    /// écran d'accueil quand il n'y a plus de document).
    fn sync_dock(&mut self) {
        while self.tab_keys.len() < self.tabs.len() {
            self.next_key += 1;
            self.tab_keys.push(self.next_key);
        }
        let keys = self.tab_keys.clone();
        let doc = |p: &Pane| if let Pane::Doc(k) = p { Some(*k) } else { None };
        let stale: Vec<u64> = self.dock.iter_all_tabs().filter_map(|(_, p)| doc(p)).filter(|k| !keys.contains(k)).collect();
        for k in stale {
            self.remove_doc_pane(k);
        }
        for k in &keys {
            if self.dock.find_tab(&Pane::Doc(*k)).is_none() {
                self.insert_doc_pane(Pane::Doc(*k));
            }
        }
        let homes = self.dock.iter_all_tabs().filter(|(_, p)| **p == Pane::Home).count();
        if keys.is_empty() && homes == 0 {
            self.insert_doc_pane(Pane::Home);
        } else if !keys.is_empty() && homes > 0 || homes > 1 {
            remove_pane(&mut self.dock, &Pane::Home);
            if keys.is_empty() {
                self.insert_doc_pane(Pane::Home);
            }
        }
        // L'onglet demandé par le code (clic dans l'arbre, Ctrl+Tab…) passe au premier plan.
        if let Some(k) = self.tab_key(self.active) {
            if self.dock_synced != Some(k) {
                if let Some(path) = self.dock.find_tab(&Pane::Doc(k)) {
                    let _ = self.dock.set_active_tab(path);
                    self.dock.set_focused_node_and_surface(path.node_path());
                }
                self.dock_synced = Some(k);
                self.tab_reveal = Some(k);
            }
        }
    }

    /// Volets visibles dans la disposition.
    pub fn side_visible(&self, pane: SidePane) -> bool {
        self.dock.find_tab(&Pane::Side(pane)).is_some()
    }

    /// Le volet est affiché, et pas caché derrière un autre onglet.
    fn side_in_front(&self, pane: SidePane) -> bool {
        self.dock.iter_leaves().any(|(_, l)| l.tabs().get(l.active.0) == Some(&Pane::Side(pane)))
    }

    /// Met le volet « Outils » devant « Connexions », pour les captures.
    pub fn show_tools_pane(&mut self) {
        if let Some(path) = self.dock.find_tab(&Pane::Side(SidePane::Tools)) {
            let _ = self.dock.set_active_tab(path);
        }
    }

    /// Masque tous les volets latéraux, ou les remet à leur place.
    pub fn toggle_column(&mut self) {
        if self.column_hidden.is_some() {
            self.show_column();
            return;
        }
        let sides: Vec<Pane> = self.dock.iter_all_tabs().map(|(_, p)| *p).filter(|p| !p.is_doc_area()).collect();
        if sides.is_empty() {
            // Volets fermés un par un : la touche rend au moins les connexions.
            self.toggle_side(SidePane::Tree);
            return;
        }
        // Les documents d'abord : sans eux, retirer les volets viderait la fenêtre.
        self.sync_dock();
        self.column_hidden = Some(self.dock.clone());
        for s in sides {
            remove_pane(&mut self.dock, &s);
        }
    }

    pub fn show_column(&mut self) {
        if self.column_hidden.is_some() {
            self.dock = self.whole_dock();
            self.column_hidden = None;
            self.dock_synced = None;
        }
    }

    /// Disposition à enregistrer : une colonne masquée y garde sa place.
    pub fn whole_dock(&self) -> DockState<Pane> {
        self.column_hidden.as_ref().map_or_else(|| self.dock.clone(), |full| with_sides(&self.dock, full))
    }

    /// Affiche ou masque un volet latéral.
    pub fn toggle_side(&mut self, pane: SidePane) {
        if self.column_hidden.is_some() {
            self.show_column();
            if self.side_visible(pane) {
                return;
            }
        }
        if self.side_visible(pane) {
            remove_pane(&mut self.dock, &Pane::Side(pane));
        } else if self.dock.main_surface().is_empty() {
            self.dock = DockState::new(vec![Pane::Side(pane)]);
        } else if pane == SidePane::Tools && add_beside(&mut self.dock, &Pane::Side(SidePane::Tree), Pane::Side(pane)) {
            if let Some(path) = self.dock.find_tab(&Pane::Side(pane)) {
                let _ = self.dock.set_active_tab(path);
            }
        } else {
            self.dock.main_surface_mut().split_left(NodeIndex::root(), 0.23, vec![Pane::Side(pane)]);
        }
    }

    pub fn reset_layout(&mut self) {
        self.dock = default_layout();
        self.column_hidden = None;
        self.side_sizes.clear();
        self.dock_synced = None;
        self.show_status_bar = true;
        self.toasts.info(tr!("Disposition réinitialisée"));
    }

    /// Zone principale : le dock entier.
    pub fn center(&mut self, ui: &mut egui::Ui) {
        self.sync_dock();
        let before = self.tab_key(self.active);
        if !self.tabs.get(self.active).is_some_and(Tab::is_session) {
            crate::session::forget_keyboard(ui.ctx());
        }
        let p = theme::palette(ui.ctx());
        self.tools_in_front = self.side_in_front(SidePane::Tools);
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
        dock.translations.tab_context_menu.close_button = tr!("Fermer").into();
        dock.translations.accessibility.close_button = tr!("Fermer l'onglet").into();
        let mut style = egui_dock::Style::from_egui(ui.style());
        style.tab_bar.bg_fill = p.sidebar;
        style.tab.active.bg_fill = p.bg;
        style.tab.focused.bg_fill = p.bg;
        style.tab.inactive.bg_fill = p.sidebar;
        style.tab.hovered.bg_fill = p.raised;
        style.tab.active.text_color = p.text;
        style.tab.focused.text_color = p.text;
        style.tab.inactive.text_color = p.muted;
        style.tab.tab_body.bg_fill = p.bg;
        // Pas de cadre dans le cadre : chaque volet dessine son propre fond.
        style.tab.tab_body.inner_margin = egui::Margin::ZERO;
        style.tab.tab_body.stroke = egui::Stroke::NONE;
        style.tab.tab_body.corner_radius = egui::CornerRadius::ZERO;
        style.main_surface_border_stroke = egui::Stroke::NONE;
        style.dock_area_padding = None;
        style.separator.color_idle = p.border;
        style.separator.color_hovered = p.accent;
        style.separator.color_dragged = p.accent;
        style.overlay.selection_color = p.accent.gamma_multiply(0.35);
        let mut closed: Vec<Pane> = Vec::new();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::ZERO)).show(ui, |ui| {
            let size = ui.available_size();
            let held = hold_sides(dock.main_surface_mut(), size, &mut self.side_sizes);
            let zones = dock.iter_leaves().count();
            let mut viewer = Viewer { app: self, p, closed: &mut closed };
            DockArea::new(&mut dock)
                .id(egui::Id::unique("hublot-dock"))
                .style(style)
                .show_leaf_collapse_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_inside(ui, &mut viewer);
            // Une zone fermée ou déplacée change l'arbre : seul un vrai glissement du séparateur compte.
            if ui.input(|i| i.pointer.any_down()) && dock.iter_leaves().count() == zones {
                learn_sides(dock.main_surface(), size, &held, &mut self.side_sizes);
            }
        });
        // L'onglet qui passe devant défile jusqu'à l'écran quand la barre déborde.
        if let Some(rect) = self.tab_seen.take() {
            self.tab_reveal = None;
            if let Some((_, leaf)) =
                self.tab_key(self.active).and_then(|k| dock.iter_leaves_mut().find(|(_, l)| l.tabs().contains(&Pane::Doc(k))))
            {
                let (left, right) = (leaf.rect.left(), leaf.rect.right());
                if rect.right() > right || rect.left() < left {
                    leaf.scroll += if rect.left() < left { left - rect.left() } else { right - rect.right() };
                    ui.ctx().request_repaint();
                }
            }
        }
        self.dock = dock;
        for pane in closed {
            if let Pane::Doc(k) = pane {
                if let Some(i) = self.tab_index(k) {
                    self.request_close(i);
                }
            }
        }
        // Une page vient d'ouvrir un onglet : c'est lui qui passe devant, pas la page cliquée.
        if self.tab_key(self.active) != before {
            return;
        }
        // Le focus choisi à la souris devient l'onglet actif.
        if let Some((_, Pane::Doc(k))) = self.dock.find_active_focused().map(|(r, p)| (r, *p)) {
            if let Some(i) = self.tab_index(k) {
                if self.dock_synced != Some(k) {
                    if let Some(id) = self.tabs.get(i).and_then(Tab::entry_id) {
                        self.selected = Some(id);
                    }
                    crate::session::want_keyboard(ui.ctx());
                }
                self.active = i;
                self.dock_synced = Some(k);
            }
        }
    }
}

struct Viewer<'a> {
    app: &'a mut HublotApp,
    p: Palette,
    closed: &'a mut Vec<Pane>,
}

impl TabViewer for Viewer<'_> {
    type Tab = Pane;

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::unique(("pane", format!("{tab:?}")))
    }

    fn title(&mut self, tab: &mut Pane) -> WidgetText {
        let (glyph, title) = match *tab {
            Pane::Side(SidePane::Tree) => (ic::DESKTOP, tr!("Connexions").to_string()),
            Pane::Side(SidePane::Tools) => (ic::TOOLS, tr!("Outils").to_string()),
            Pane::Side(SidePane::Favorites) => (ic::STAR, tr!("Favoris").to_string()),
            Pane::Home => (ic::INFO, tr!("Accueil").to_string()),
            Pane::Doc(k) => match self.app.tab_index(k).and_then(|i| self.app.tabs.get(i)) {
                Some(t) => crate::tabs::tab_title(self.app, t),
                None => (ic::CLOSE, tr!("(fermé)").into()),
            },
        };
        let title: String = if title.chars().count() > 26 { title.chars().take(25).collect::<String>() + "…" } else { title };
        let color = match *tab {
            Pane::Doc(k) => self
                .app
                .tab_index(k)
                .and_then(|i| self.app.tabs.get(i)?.entry_id())
                .and_then(|id| self.app.db.get(id))
                .map(|e| HublotApp::entry_tint(&self.p, e))
                .unwrap_or(self.p.muted),
            _ => self.p.muted,
        };
        let mut job = egui::text::LayoutJob::default();
        job.append(
            glyph,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::new(12.0, egui::FontFamily::Name("icons".into())),
                color,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        job.append(
            &title,
            8.0,
            // Couleur explicite : sans elle, le titre reste gris clair (#A0A0A0) quel que
            // soit le thème, illisible sur fond clair.
            egui::TextFormat {
                font_id: egui::FontId::proportional(13.5),
                color: self.p.text,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        job.into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) {
        let p = self.p;
        match *tab {
            Pane::Side(s) => self.app.side_pane(ui, s),
            Pane::Home => {
                theme::fade_in(ui, "accueil");
                egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 24)).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| self.app.empty_state(ui, &p));
                });
            }
            Pane::Doc(k) => {
                let Some(i) = self.app.tab_index(k) else {
                    ui.label(RichText::new(tr!("Onglet fermé")).color(p.muted));
                    return;
                };
                if self.app.tabs[i].is_session() {
                    // Jamais de fondu sur un bureau distant : son image suit le réseau.
                    self.app.session_ui(ui, i);
                    return;
                }
                theme::fade_in(ui, ("page", k));
                egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 24)).show(ui, |ui| {
                    // Le wiki fait défiler son sommaire et sa page séparément.
                    if matches!(self.app.tabs[i], crate::app::Tab::Wiki) {
                        self.app.doc_ui(ui, &p, i);
                        return;
                    }
                    egui::ScrollArea::vertical().id_salt(("doc", k)).auto_shrink([false, false]).show(ui, |ui| {
                        self.app.doc_ui(ui, &p, i);
                    });
                });
            }
        }
    }

    /// Pas de fenêtres flottantes : un bureau RDP doit rester dans la fenêtre principale.
    fn allowed_in_windows(&self, _tab: &mut Pane) -> bool {
        false
    }

    fn is_closeable(&self, tab: &Pane) -> bool {
        *tab != Pane::Home
    }

    fn on_close(&mut self, tab: &mut Pane) -> OnCloseResponse {
        self.closed.push(*tab);
        // Un document est retiré par `take_tab`, qui garde la zone en place.
        if matches!(tab, Pane::Doc(_)) {
            OnCloseResponse::Ignore
        } else {
            OnCloseResponse::Close
        }
    }

    fn on_tab_button(&mut self, tab: &mut Pane, response: &egui::Response) {
        if self.app.tab_reveal.is_some_and(|k| *tab == Pane::Doc(k)) {
            self.app.tab_seen = Some(response.rect);
        }
        if response.middle_clicked() && matches!(tab, Pane::Doc(_)) {
            self.closed.push(*tab);
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Pane, _path: egui_dock::NodePath) {
        if let Pane::Side(_) = tab {
            ui.label(RichText::new(tr!("Fermer le volet le masque ; le menu le réaffiche.")).small());
        }
    }
}
