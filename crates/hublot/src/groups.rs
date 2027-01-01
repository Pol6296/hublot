//! Groupes de lancement : plusieurs connexions d'un client ouvertes d'un coup.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::store::normalize_folder;
use hublot_core::{fuzzy, LaunchGroup};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::session::Session;
use crate::theme::{self, ic};

/// Attente maximale d'une session avant d'ouvrir la suivante.
const MAX_WAIT: Duration = Duration::from_secs(3);
/// Au démarrage, chaque session se connecte avant la suivante : attente maximale.
const RESUME_WAIT: Duration = Duration::from_secs(10);
const ROW_H: f32 = 26.0;

/// Connexions d'un groupe pas encore ouvertes.
#[derive(Default)]
pub struct LaunchQueue {
    todo: VecDeque<Uuid>,
    /// Première fiche du groupe : son onglet revient devant à la fin.
    first: Option<Uuid>,
    current: Option<(Uuid, Instant)>,
    /// Sessions de la dernière fois : la suivante attend que celle-ci soit connectée.
    resume: bool,
}

impl LaunchQueue {
    pub fn busy(&self) -> bool {
        self.current.is_some() || !self.todo.is_empty()
    }

    /// Sessions de la dernière fois pas encore ouvertes.
    pub fn resuming(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.current.iter().map(|c| c.0).chain(self.todo.iter().copied()).filter(|_| self.resume)
    }
}

/// Fenêtre de création ou de modification.
pub struct GroupEditor {
    group: LaunchGroup,
    is_new: bool,
    filter: String,
    /// Fiches proposées, celles du dossier du groupe d'abord.
    choices: Vec<Uuid>,
}

impl HublotApp {
    pub fn new_group(&mut self, folder: &str, entries: Vec<Uuid>) {
        let name = match folder.rsplit('/').next() {
            Some(client) if !client.is_empty() => tr!("Régie {client}", client = client),
            _ => tr!("Régie").into(),
        };
        self.edit_group_with(LaunchGroup { id: Uuid::new_v4(), name, folder: normalize_folder(folder), entries, position: None }, true);
    }

    pub fn edit_group(&mut self, id: Uuid) {
        if let Some(g) = self.db.group(id).cloned() {
            self.edit_group_with(g, false);
        }
    }

    fn edit_group_with(&mut self, group: LaunchGroup, is_new: bool) {
        let below = format!("{}/", group.folder);
        let mut all: Vec<_> = self.db.entries.iter().collect();
        all.sort_by_cached_key(|e| {
            let near = group.folder.is_empty() || e.folder == group.folder || e.folder.starts_with(&below);
            (group.entries.iter().position(|id| *id == e.id).unwrap_or(usize::MAX), !near, e.folder.to_lowercase(), e.name.to_lowercase())
        });
        let choices = all.into_iter().map(|e| e.id).collect();
        self.group_editor = Some(GroupEditor { group, is_new, filter: String::new(), choices });
    }

    pub fn add_to_group(&mut self, group: Uuid, entries: &[Uuid]) {
        let Some(g) = self.db.groups.iter_mut().find(|g| g.id == group) else { return };
        let new: Vec<Uuid> = entries.iter().copied().filter(|e| !g.entries.contains(e)).collect();
        if new.is_empty() {
            self.toasts.info(tr!("Déjà dans « {} »", g.name));
            return;
        }
        let n = new.len();
        g.entries.extend(new);
        let name = g.name.clone();
        self.save();
        self.toasts.ok(if n == 1 {
            tr!("Ajoutée à « {name} »", name = name)
        } else {
            tr!("{n} connexions ajoutées à « {name} »", n = n, name = name)
        });
    }

    pub fn delete_group(&mut self, id: Uuid) {
        if let Some(g) = self.db.remove_group(id) {
            self.save();
            self.toasts.ok(tr!("Groupe « {} » supprimé ; ses fiches sont gardées", g.name));
        }
    }

    /// Ouvre toutes les connexions du groupe, l'une après l'autre.
    pub fn launch_group(&mut self, id: Uuid) {
        let Some(g) = self.db.group(id) else { return };
        let todo: VecDeque<Uuid> = g.entries.iter().copied().filter(|e| self.db.get(*e).is_some()).collect();
        if todo.is_empty() {
            self.toasts.info(tr!("« {} » est vide : ajoute des connexions avec « Modifier »", g.name));
            return;
        }
        self.launch_all(todo);
    }

    /// Ouvre plusieurs connexions, l'une après l'autre. Les sessions de la dernière fois qui attendent encore suivent.
    pub fn launch_all(&mut self, entries: impl Into<VecDeque<Uuid>>) {
        let mut todo = entries.into();
        let first = todo.front().copied();
        let LaunchQueue { todo: waiting, current, resume, .. } = std::mem::take(&mut self.launch_queue);
        if resume {
            let waiting: Vec<_> = waiting.into_iter().filter(|id| !todo.contains(id)).collect();
            todo.extend(waiting);
        }
        self.launch_queue = LaunchQueue { first, todo, current: current.filter(|_| resume), resume };
        self.ctx.request_repaint();
    }

    pub fn launch_resumed(&mut self, sessions: Vec<Uuid>) {
        self.launch_all(sessions);
        self.launch_queue.resume = true;
    }

    /// Le coffre a été refusé : ne pas le redemander pour chaque fiche restante.
    pub fn cancel_launch(&mut self) {
        self.launch_queue = LaunchQueue::default();
    }

    /// Chaque image : ouvre la connexion suivante. Un bureau RDP ou une page web ne
    /// démarre qu'une fois son onglet dessiné, d'où l'attente entre deux.
    pub fn poll_launch_queue(&mut self) {
        if !self.launch_queue.busy() {
            return;
        }
        self.ctx.request_repaint_after(Duration::from_millis(30));
        if self.vault_dialog.is_some() || self.bw.prompt.is_some() || self.vpn.busy() {
            // Le mot de passe maître est demandé, ou le VPN s'établit : la file reprend ensuite.
            if let Some((_, since)) = &mut self.launch_queue.current {
                *since = Instant::now();
            }
            return;
        }
        if let Some((id, since)) = self.launch_queue.current {
            // Un VPN du groupe s'établit avant les connexions qui en ont besoin.
            let vpn = self.db.get(id).is_some_and(|e| self.openvpn.connecting(e));
            let resume = self.launch_queue.resume;
            let pending = |s: &Session| if resume { !s.connected() && !s.ended() } else { !s.started() };
            let waiting = vpn || self.tabs.iter().any(|t| matches!(t, Tab::Session(s) if s.entry_id == id && pending(s)));
            if waiting && since.elapsed() < if resume { RESUME_WAIT } else { MAX_WAIT } {
                return;
            }
        }
        match self.launch_queue.todo.pop_front() {
            Some(id) => {
                self.launch_queue.current = Some((id, Instant::now()));
                self.connect(id);
            }
            None => {
                let first = self.launch_queue.first;
                self.launch_queue = LaunchQueue::default();
                if let Some(i) = first.and_then(|id| self.entry_tab(id)) {
                    self.active = i;
                    self.selected = first;
                }
            }
        }
    }

    pub fn group_modal(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.group_editor.take() else { return };
        let p = theme::palette(ctx);
        let mut done = None;
        let list_h = (ctx.content_rect().height() - 330.0).clamp(90.0, 320.0);
        let resp = egui::Modal::new(egui::Id::unique("launch-group")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(RichText::new(if ed.is_new { tr!("Nouveau groupe de lancement") } else { tr!("Modifier le groupe") }).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(
                RichText::new(tr!("Un double-clic sur le groupe ouvre toutes ses connexions, dans l'ordre où tu les coches."))
                    .color(p.muted),
            );
            ui.add_space(theme::SPACE_M);
            egui::Grid::new("group-fields").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(tr!("Nom"));
                ui.add(egui::TextEdit::singleline(&mut ed.group.name).desired_width(360.0));
                ui.end_row();
                ui.label(tr!("Dossier"));
                ui.add(egui::TextEdit::singleline(&mut ed.group.folder).hint_text(tr!("(racine)")).desired_width(360.0));
                ui.end_row();
                ui.label(tr!("Chercher"));
                ui.add(egui::TextEdit::singleline(&mut ed.filter).hint_text(tr!("nom, adresse, dossier")).desired_width(360.0));
                ui.end_row();
            });
            ui.add_space(theme::SPACE_M);
            let shown: Vec<_> = ed
                .choices
                .iter()
                .filter_map(|id| self.db.get(*id))
                .filter(|e| ed.filter.trim().is_empty() || fuzzy::score(&ed.filter, &e.search_key()).is_some())
                .collect();
            egui::ScrollArea::vertical().id_salt("group-list").max_height(list_h).auto_shrink([false, false]).show_rows(
                ui,
                ROW_H,
                shown.len(),
                |ui, range| {
                    for e in &shown[range] {
                        let at = ed.group.entries.iter().position(|id| *id == e.id);
                        ui.push_id(e.id, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_height(ROW_H);
                                let mut on = at.is_some();
                                // Le numéro d'ordre reste visible à droite d'un nom long.
                                let room = ui.available_width() - 48.0;
                                let name = ui.scope(|ui| {
                                    ui.set_max_width(room * 0.6);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    ui.checkbox(&mut on, &e.name)
                                });
                                if name.inner.changed() {
                                    match at {
                                        Some(i) => drop(ed.group.entries.remove(i)),
                                        None => ed.group.entries.push(e.id),
                                    }
                                }
                                ui.label(theme::icon(crate::icon_ui::shown_glyph(e), 12.0).color(HublotApp::entry_tint(&p, e)));
                                ui.scope(|ui| {
                                    ui.set_max_width((ui.available_width() - 48.0).max(0.0));
                                    ui.add(egui::Label::new(RichText::new(&e.folder).small().color(p.muted)).truncate());
                                });
                                if let Some(i) = at {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.add_space(theme::SPACE_ML);
                                        ui.label(RichText::new((i + 1).to_string()).small().color(p.accent));
                                    });
                                }
                            });
                        });
                    }
                },
            );
            ui.add_space(theme::SPACE_M);
            let n = ed.group.entries.len();
            let ready = n > 0 && !ed.group.name.trim().is_empty();
            ui.horizontal(|ui| {
                if ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, ic::CHECK, tr!("Enregistrer"))).inner.clicked() {
                    done = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    done = Some(false);
                }
                ui.label(RichText::new(trn!("{n} connexion(s)", n = n)).color(p.muted));
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        match done {
            None => self.group_editor = Some(ed),
            Some(false) => {}
            Some(true) => {
                let mut g = ed.group;
                g.name = g.name.trim().to_string();
                g.folder = normalize_folder(&g.folder);
                self.reveal(&g.folder);
                self.toasts.ok(tr!("Groupe « {} » enregistré", g.name));
                self.db.upsert_group(g);
                self.save();
            }
        }
    }
}
