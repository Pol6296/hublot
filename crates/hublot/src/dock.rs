//! Disposition modulable : volets et onglets dans un dock (`egui_dock`).
//! Zones imbriquables, séparateurs redimensionnables, onglet glissé vers un
//! bord pour créer une zone, focus propre à chaque zone.
use eframe::egui::{self, RichText, WidgetText};
use egui_dock::tab_viewer::OnCloseResponse;
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};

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

/// Disposition par défaut : favoris au-dessus de l'arbre à gauche, documents à droite.
pub fn default_layout() -> DockState<Pane> {
    let mut d = DockState::new(vec![Pane::Side(SidePane::Favorites)]);
    let tree = d.main_surface_mut();
    tree.split_below(NodeIndex::root(), 0.3, vec![Pane::Side(SidePane::Tree)]);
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
        if i < self.tab_keys.len() {
            let key = self.tab_keys.remove(i);
            remove_pane(&mut self.dock, &Pane::Doc(key));
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if self.active > i {
            self.active -= 1;
        }
        tab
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
        let stale: Vec<Pane> =
            self.dock.iter_all_tabs().map(|(_, p)| *p).filter(|p| matches!(p, Pane::Doc(k) if !keys.contains(k))).collect();
        for p in stale {
            remove_pane(&mut self.dock, &p);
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
            }
        }
    }

    /// Volets visibles dans la disposition.
    pub fn side_visible(&self, pane: SidePane) -> bool {
        self.dock.find_tab(&Pane::Side(pane)).is_some()
    }

    /// Affiche ou masque un volet latéral.
    pub fn toggle_side(&mut self, pane: SidePane) {
        if self.side_visible(pane) {
            remove_pane(&mut self.dock, &Pane::Side(pane));
        } else if self.dock.main_surface().is_empty() {
            self.dock = DockState::new(vec![Pane::Side(pane)]);
        } else {
            self.dock.main_surface_mut().split_left(NodeIndex::root(), 0.23, vec![Pane::Side(pane)]);
        }
    }

    pub fn reset_layout(&mut self) {
        self.dock = default_layout();
        self.dock_synced = None;
        self.show_status_bar = true;
        self.toasts.info("Disposition réinitialisée");
    }

    /// Zone principale : le dock entier.
    pub fn center(&mut self, ui: &mut egui::Ui) {
        self.sync_dock();
        let p = theme::palette(ui.ctx());
        let mut dock = std::mem::replace(&mut self.dock, DockState::new(Vec::new()));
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
            let mut viewer = Viewer { app: self, p, closed: &mut closed };
            DockArea::new(&mut dock)
                .id(egui::Id::unique("hublot-dock"))
                .style(style)
                .show_leaf_collapse_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_inside(ui, &mut viewer);
        });
        self.dock = dock;
        for pane in closed {
            if let Pane::Doc(k) = pane {
                if let Some(i) = self.tab_index(k) {
                    self.take_tab(i);
                }
            }
        }
        // Le focus choisi à la souris devient l'onglet actif.
        if let Some((_, Pane::Doc(k))) = self.dock.find_active_focused().map(|(r, p)| (r, *p)) {
            if let Some(i) = self.tab_index(k) {
                if self.dock_synced != Some(k) {
                    if let Some(Tab::Entry(id)) = self.tabs.get(i) {
                        self.selected = Some(*id);
                    }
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
            Pane::Side(SidePane::Tree) => (ic::DESKTOP, "Connexions".to_string()),
            Pane::Side(SidePane::Favorites) => (ic::STAR, "Favoris".to_string()),
            Pane::Home => (ic::INFO, "Accueil".to_string()),
            Pane::Doc(k) => match self.app.tab_index(k).and_then(|i| self.app.tabs.get(i)) {
                Some(t) => crate::tabs::tab_title(self.app, t),
                None => (ic::CLOSE, "(fermé)".into()),
            },
        };
        let title: String = if title.chars().count() > 26 { title.chars().take(25).collect::<String>() + "…" } else { title };
        let color = match *tab {
            Pane::Doc(k) => self
                .app
                .tab_index(k)
                .and_then(|i| match self.app.tabs.get(i) {
                    Some(Tab::Entry(id)) => self.app.db.get(*id).filter(|e| e.color.is_some()).map(|e| HublotApp::entry_tint(&self.p, e)),
                    _ => None,
                })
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
                egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 24)).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| self.app.empty_state(ui, &p));
                });
            }
            Pane::Doc(k) => {
                let Some(i) = self.app.tab_index(k) else {
                    ui.label(RichText::new("Onglet fermé").color(p.muted));
                    return;
                };
                if self.app.tabs[i].is_session() {
                    self.app.session_ui(ui, i);
                    return;
                }
                egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 24)).show(ui, |ui| {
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
        OnCloseResponse::Close
    }

    fn on_tab_button(&mut self, tab: &mut Pane, response: &egui::Response) {
        if response.middle_clicked() && matches!(tab, Pane::Doc(_)) {
            self.closed.push(*tab);
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Pane, _path: egui_dock::NodePath) {
        if let Pane::Side(_) = tab {
            ui.label(RichText::new("Fermer le volet le masque ; le menu le réaffiche.").small());
        }
    }
}
