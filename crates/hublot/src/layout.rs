//! Sauvegarde de la disposition (`layout.json` à côté de l'exe) : volets,
//! zones, tailles et onglets durables. Les éditeurs, imports et sessions
//! ne sont pas restaurés ; `resume_ui` propose de rouvrir les sessions. Un fichier illisible ramène la disposition par défaut.
use std::path::{Path, PathBuf};

use eframe::egui;
use egui_dock::DockState;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::dock::Pane;
use crate::sidebar::SidePane;

pub const VERSION: u32 = 1;

/// Onglet tel qu'il est enregistré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedPane {
    Tree,
    Favorites,
    Home,
    Entry(Uuid),
    Tools,
    Settings,
    MultiPing,
    Scanner,
    /// Volet « Outils » (la page des outils est `Tools`).
    ToolsPane,
}

/// Volets latéraux et leur nom enregistré.
const SIDES: [(SidePane, SavedPane); 3] =
    [(SidePane::Tree, SavedPane::Tree), (SidePane::Favorites, SavedPane::Favorites), (SidePane::Tools, SavedPane::ToolsPane)];

fn saved_side(pane: SidePane) -> SavedPane {
    SIDES.iter().find(|s| s.0 == pane).map_or(SavedPane::Tree, |s| s.1)
}

fn side_of(pane: SavedPane) -> Option<SidePane> {
    SIDES.iter().find(|s| s.1 == pane).map(|s| s.0)
}

#[derive(Serialize, Deserialize)]
pub struct LayoutFile {
    pub version: u32,
    pub status_bar: bool,
    pub dock: DockState<SavedPane>,
    /// Dossiers dépliés dans l'arbre (absent des fichiers d'avant : tout replié).
    #[serde(default)]
    pub open_folders: Vec<String>,
    /// Taille des volets latéraux : (volet, largeur plutôt que hauteur, points).
    #[serde(default)]
    pub side_sizes: Vec<(SavedPane, bool, f32)>,
    /// Le volet Outils a déjà été proposé : fermé ensuite, il le reste.
    #[serde(default)]
    pub tools_pane: bool,
    /// Fiches des sessions ouvertes, dans l'ordre : rien d'autre qu'un identifiant.
    #[serde(default)]
    pub sessions: Vec<Uuid>,
}

/// Les rectangles d'affichage sont recalculés à chaque image ; non dessinés,
/// ils valent l'infini, que JSON ne sait pas relire : on les remet à zéro.
fn clear_rects(dock: &mut DockState<SavedPane>) {
    for surface in dock.iter_surfaces_mut() {
        if let Some(tree) = surface.node_tree_mut() {
            for node in tree.iter_mut() {
                match node {
                    egui_dock::Node::Leaf(leaf) => {
                        leaf.rect = egui::Rect::ZERO;
                        leaf.viewport = egui::Rect::ZERO;
                        leaf.scroll = 0.0;
                    }
                    n => n.set_rect(egui::Rect::ZERO),
                }
            }
        }
    }
}

pub fn to_json(file: &LayoutFile) -> String {
    serde_json::to_string_pretty(file).unwrap_or_default()
}

/// `None` si le fichier est illisible ou d'une autre version.
pub fn from_json(text: &str) -> Option<LayoutFile> {
    let f: LayoutFile = serde_json::from_str(text).ok()?;
    (f.version == VERSION && is_sound(&f.dock)).then_some(f)
}

/// Retire les fiches qui n'existent plus.
pub fn prune(dock: &DockState<SavedPane>, exists: impl Fn(Uuid) -> bool) -> DockState<SavedPane> {
    let mut d = dock.map_tabs(|p| *p);
    let gone: Vec<SavedPane> = d.iter_all_tabs().map(|(_, p)| *p).filter(|p| matches!(p, SavedPane::Entry(id) if !exists(*id))).collect();
    for p in gone {
        crate::dock::remove_pane(&mut d, &p);
    }
    d
}

/// Arbre cohérent : chaque zone a des onglets et chaque séparation deux enfants.
pub fn is_sound<T>(dock: &DockState<T>) -> bool {
    let tree = dock.main_surface();
    let nodes: Vec<&egui_dock::Node<T>> = tree.iter().collect();
    if nodes.is_empty() {
        return false;
    }
    nodes.iter().enumerate().all(|(i, n)| {
        let child = |j: usize| nodes.get(j).is_some_and(|c| !c.is_empty());
        match n {
            egui_dock::Node::Leaf(l) => !l.tabs.is_empty(),
            egui_dock::Node::Empty => i != 0,
            _ => child(2 * i + 1) && child(2 * i + 2),
        }
    })
}

pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name("layout.json")
}

impl HublotApp {
    fn saved_layout(&self) -> LayoutFile {
        // Les onglets non durables (éditeurs, imports) deviennent l'accueil :
        // la structure des zones reste intacte.
        let dock = self.whole_dock().map_tabs(|p| match *p {
            Pane::Side(s) => saved_side(s),
            Pane::Home => SavedPane::Home,
            Pane::Doc(k) => match self.tab_keys.iter().position(|x| *x == k).and_then(|i| self.tabs.get(i)) {
                Some(Tab::Entry(id)) => SavedPane::Entry(*id),
                // Une session se retrouve en fiche : rien ne se connecte au démarrage.
                Some(Tab::Session(s)) => SavedPane::Entry(s.entry_id),
                Some(Tab::Tools) => SavedPane::Tools,
                Some(Tab::Settings) => SavedPane::Settings,
                Some(Tab::MultiPing(_)) => SavedPane::MultiPing,
                Some(Tab::Scanner(_)) => SavedPane::Scanner,
                _ => SavedPane::Home,
            },
        });
        let mut dock = dock;
        clear_rects(&mut dock);
        let mut side_sizes: Vec<_> = self.side_sizes.iter().map(|((p, h), v)| (saved_side(*p), *h, v.round())).collect();
        side_sizes.sort_by_key(|(p, h, _)| (SIDES.iter().position(|s| s.1 == *p), *h));
        LayoutFile {
            version: VERSION,
            status_bar: self.show_status_bar,
            dock,
            open_folders: self.open_folders.iter().cloned().collect(),
            side_sizes,
            tools_pane: true,
            sessions: self.sessions_to_keep(),
        }
    }

    /// Restaure la disposition enregistrée (au démarrage, hors démo).
    pub fn load_layout(&mut self) {
        let path = path_for(&self.db_path);
        let Ok(raw) = std::fs::read(&path) else { return };
        let text = hublot_core::sealed::decode(&path, raw).ok().and_then(|t| String::from_utf8(t.to_vec()).ok());
        let Some(file) = text.and_then(|t| from_json(&t)) else {
            self.toasts.warn(tr!("Disposition illisible : disposition par défaut"));
            return;
        };
        let mut dock = prune(&file.dock, |id| self.db.get(id).is_some());
        if !file.tools_pane && dock.find_tab(&SavedPane::ToolsPane).is_none() {
            // Disposition d'avant la 0.14 : les outils arrivent à côté des connexions.
            crate::dock::add_beside(&mut dock, &SavedPane::Tree, SavedPane::ToolsPane);
        }
        let demo = self.demo;
        let mut tabs = Vec::new();
        let mut keys = Vec::new();
        let mut next = self.next_key;
        let restored = dock.map_tabs(|p| match *p {
            SavedPane::Home => Pane::Home,
            other => {
                if let Some(s) = side_of(other) {
                    return Pane::Side(s);
                }
                let tab = match other {
                    SavedPane::Entry(id) => Tab::Entry(id),
                    SavedPane::Tools => Tab::Tools,
                    SavedPane::Settings => Tab::Settings,
                    SavedPane::MultiPing => Tab::MultiPing(Box::new(crate::netui::MultiPingState::new(false))),
                    _ => Tab::Scanner(Box::new(crate::netui::ScannerState::new(demo))),
                };
                next += 1;
                tabs.push(tab);
                keys.push(next);
                Pane::Doc(next)
            }
        });
        self.tabs = tabs;
        self.tab_keys = keys;
        self.next_key = next;
        self.active = 0;
        self.dock = restored;
        self.dock_synced = None;
        self.side_sizes = file
            .side_sizes
            .iter()
            .filter(|(_, _, v)| v.is_finite() && *v > 0.0)
            .filter_map(|(p, h, v)| Some(((side_of(*p)?, *h), *v)))
            .collect();
        self.show_status_bar = file.status_bar;
        self.open_folders = file.open_folders.iter().cloned().collect();
        self.plan_resume(&file.sessions);
        self.sessions_kept = self.sessions_to_keep();
        self.layout_saved = to_json(&self.saved_layout());
    }

    /// Écrit la disposition quand elle a changé : vérifié toutes les 2 s, et tout de suite
    /// quand une session s'ouvre ou se ferme, pour survivre à un arrêt brutal.
    pub fn persist_layout(&mut self) {
        if self.demo {
            return;
        }
        let sessions = self.sessions_to_keep();
        if self.sessions_kept == sessions && self.layout_check.elapsed() < std::time::Duration::from_secs(2) {
            return;
        }
        self.sessions_kept = sessions;
        self.layout_check = std::time::Instant::now();
        self.write_layout();
    }

    /// Écrit la disposition si elle a changé.
    pub fn write_layout(&mut self) {
        // Carnet chiffré pas encore ouvert : la disposition enregistrée n'a pas été lue.
        if self.demo || self.locked_notebook.is_some() {
            return;
        }
        let json = to_json(&self.saved_layout());
        if json == self.layout_saved {
            return;
        }
        let path = path_for(&self.db_path);
        let tmp = path.with_extension("json.tmp");
        let written = hublot_core::sealed::encode(&path, json.as_bytes())
            .is_ok_and(|b| std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, &path)).is_ok());
        if written {
            self.layout_saved = json;
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_dock::NodeIndex;

    fn sample() -> LayoutFile {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let mut dock = DockState::new(vec![SavedPane::Favorites]);
        let tree = dock.main_surface_mut();
        tree.split_below(NodeIndex::root(), 0.3, vec![SavedPane::Tree]);
        let [_, right] = tree.split_right(NodeIndex::root(), 0.25, vec![SavedPane::Entry(a), SavedPane::Settings]);
        tree.split_below(right, 0.6, vec![SavedPane::Entry(b), SavedPane::MultiPing]);
        clear_rects(&mut dock);
        LayoutFile {
            version: VERSION,
            status_bar: false,
            dock,
            open_folders: vec!["Clients".into(), "Clients/Armateur".into()],
            side_sizes: vec![(SavedPane::Tree, true, 300.0)],
            tools_pane: false,
            sessions: vec![b, a],
        }
    }

    fn tabs(d: &DockState<SavedPane>) -> Vec<SavedPane> {
        d.iter_all_tabs().map(|(_, t)| *t).collect()
    }

    #[test]
    fn aller_retour_sans_perte() {
        let f = sample();
        let json = to_json(&f);
        let back = from_json(&json).expect("relu");
        assert_eq!(to_json(&back), json);
        assert_eq!(tabs(&back.dock), tabs(&f.dock));
        assert!(!back.status_bar);
        assert_eq!(back.dock.main_surface().num_tabs(), 6);
        assert_eq!(back.open_folders, f.open_folders);
        assert_eq!(back.sessions, f.sessions);
    }

    #[test]
    fn ancien_fichier_sans_dossiers_ouverts() {
        let mut v: serde_json::Value = serde_json::from_str(&to_json(&sample())).unwrap();
        v.as_object_mut().unwrap().remove("open_folders");
        let back = from_json(&v.to_string()).expect("relu");
        assert!(back.open_folders.is_empty(), "absent : tout replié");
    }

    #[test]
    fn fichier_illisible_ou_autre_version() {
        assert!(from_json("pas du json").is_none());
        assert!(from_json("{}").is_none());
        let mut f = sample();
        f.version = VERSION + 1;
        assert!(from_json(&to_json(&f)).is_none());
    }

    #[test]
    fn fiches_disparues_retirees() {
        let f = sample();
        let kept = prune(&f.dock, |id| id == Uuid::from_u128(1));
        let t = tabs(&kept);
        assert!(t.contains(&SavedPane::Entry(Uuid::from_u128(1))));
        assert!(!t.contains(&SavedPane::Entry(Uuid::from_u128(2))));
        assert!(t.contains(&SavedPane::MultiPing));
        assert!(is_sound(&kept));
    }

    #[test]
    fn zone_videe_supprimee_proprement() {
        // Zone de droite vidée : l'arbre reste cohérent (cas réel d'egui_dock 0.23).
        let mut f = sample();
        crate::dock::remove_pane(&mut f.dock, &SavedPane::Entry(Uuid::from_u128(2)));
        crate::dock::remove_pane(&mut f.dock, &SavedPane::MultiPing);
        assert!(is_sound(&f.dock));
        crate::dock::remove_pane(&mut f.dock, &SavedPane::Entry(Uuid::from_u128(1)));
        crate::dock::remove_pane(&mut f.dock, &SavedPane::Settings);
        assert!(is_sound(&f.dock));
        assert_eq!(tabs(&f.dock), vec![SavedPane::Favorites, SavedPane::Tree]);
        let back = from_json(&to_json(&f)).expect("relu");
        assert!(is_sound(&back.dock));
    }

    #[test]
    fn arbre_corrompu_refuse() {
        // Racine séparée dont les enfants sont vides et les feuilles orphelines plus bas.
        assert!(from_json(&to_json(&sample())).is_some());
        let bad = r#"{"version":1,"status_bar":true,"dock":{"surfaces":[{"Main":{"nodes":[{"Vertical":{"rect":{"min":{"x":0.0,"y":0.0},"max":{"x":0.0,"y":0.0}},"fraction":0.3,"fully_collapsed":false,"collapsed_leaf_count":0}},"Empty","Empty",{"Leaf":{"rect":{"min":{"x":0.0,"y":0.0},"max":{"x":0.0,"y":0.0}},"viewport":{"min":{"x":0.0,"y":0.0},"max":{"x":0.0,"y":0.0}},"tabs":["Favorites"],"active":0,"scroll":0.0,"collapsed":false,"tab_bar_hidden":false}}],"focused_node":2,"collapsed":false,"collapsed_leaf_count":0}}],"focused_surface":null,"translations":null}}"#;
        let parsed: Result<LayoutFile, _> = serde_json::from_str(bad);
        if let Ok(f) = parsed {
            assert!(!is_sound(&f.dock));
        }
        assert!(from_json(bad).is_none());
    }
}
