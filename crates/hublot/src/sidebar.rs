//! Barre latérale : filtre, favoris, récents et arbre des dossiers, avec
//! glisser-déposer d'une fiche vers un dossier et renommage sur place (F2).
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke};
use hublot_core::model::tree_cmp;
use hublot_core::{fuzzy, Entry, EntryStatus, ExtTool, FolderMeta, Protocol};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::icon_ui::{self, IconCache};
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
    Tool(ExtTool, Uuid),
    Move(Uuid, String),
    Delete(Uuid),
    NewIn(Protocol, String),
    RenameFolder(String),
    FolderLook(String),
}

const ROW_H: f32 = 28.0;

/// Volets latéraux déplaçables dans le dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SidePane {
    Tree,
    Favorites,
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
            ui.label(RichText::new(title).small().strong().color(p.muted));
            ui.allocate_space(egui::vec2(ui.available_width(), 1.0));
        })
        .response;
    ui.add_space(theme::SPACE_S);
    r
}

/// Ligne d'une connexion, dessinée à la main pour un rendu dense et net.
/// Texte sur une ligne, coupé par « … » au-delà de `max_width`.
fn one_line(painter: &egui::Painter, text: &str, font: FontId, color: Color32, max_width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap =
        egui::text::TextWrapping { max_width: max_width.max(12.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

fn entry_row(ui: &mut egui::Ui, p: &Palette, icons: &IconCache, e: &Entry, selected: bool, indent: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), Sense::click_and_drag());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = resp.hovered();
        if selected {
            painter.rect_filled(rect, CornerRadius::same(5), p.accent_soft);
            painter.rect_filled(
                Rect::from_min_size(rect.min + egui::vec2(0.0, 6.0), egui::vec2(3.0, ROW_H - 12.0)),
                CornerRadius::same(2),
                p.accent,
            );
        } else if hovered {
            painter.rect_filled(rect, CornerRadius::same(5), p.raised);
        }
        let x = rect.left() + 10.0 + indent;
        icon_ui::paint(
            painter,
            icons,
            e.icon.as_ref(),
            theme::protocol_icon(e.protocol),
            egui::pos2(x, rect.center().y),
            14.0,
            HublotApp::entry_tint(p, e),
        );
        let name_color = theme::entry_color(p, e);
        // Place gardée à droite pour l'étoile et la pastille d'état.
        let name_galley = one_line(painter, &e.name, FontId::proportional(14.0), name_color, rect.right() - (x + 22.0) - 34.0);
        let mut end = x + 22.0 + name_galley.size().x;
        painter.galley(egui::pos2(x + 22.0, rect.center().y - name_galley.size().y / 2.0), name_galley, name_color);
        if e.favorite {
            let r = painter.text(
                egui::pos2(end + 6.0, rect.center().y),
                Align2::LEFT_CENTER,
                ic::STAR_FILLED,
                FontId::new(10.0, egui::FontFamily::Name("icons".into())),
                p.warn,
            );
            end = r.right();
        }
        if let Some(c) = theme::status_color(p, e.status) {
            painter.circle_filled(egui::pos2(end + 9.0, rect.center().y), 3.5, c);
        }
    }
    let status = if e.status == EntryStatus::Normal { String::new() } else { format!("\n{}", e.status.label()) };
    resp.on_hover_text(format!("{} · {}:{}{status}", e.protocol.label(), e.host, e.port))
}

#[allow(clippy::too_many_arguments)]
fn folder_row(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &IconCache,
    meta: &FolderMeta,
    name: &str,
    count: usize,
    open: bool,
    indent: f32,
    drop_hover: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if drop_hover {
            painter.rect(rect, CornerRadius::same(5), p.accent_soft, Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::same(5), p.raised);
        }
        let x = rect.left() + 6.0 + indent;
        painter.text(
            egui::pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            if open { ic::CHEVRON_DOWN } else { ic::CHEVRON_RIGHT },
            FontId::new(9.0, egui::FontFamily::Name("icons".into())),
            p.muted,
        );
        let tint = meta.color.as_deref().and_then(icon_ui::parse_hex);
        icon_ui::paint(
            painter,
            icons,
            meta.icon.as_ref(),
            icon_ui::folder_glyph(open),
            egui::pos2(x + 14.0, rect.center().y),
            14.0,
            tint.unwrap_or(p.warn),
        );
        // Le nom s'arrête avant le compteur, coupé par « … » s'il est trop long.
        let color = tint.unwrap_or(p.text);
        let galley = one_line(painter, name, FontId::new(14.0, theme::semibold()), color, rect.right() - (x + 36.0) - 34.0);
        painter.galley(egui::pos2(x + 36.0, rect.center().y - galley.size().y / 2.0), galley, color);
        painter.text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(11.5),
            p.muted,
        );
    }
    resp
}

fn entry_menu(ui: &mut egui::Ui, e: &Entry, folders: &[String], tools: &[(ExtTool, bool)], act: &mut Option<Act>) {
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
    item(ui, ic::PLAY, "Se connecter", "Entrée", Act::Connect(e.id));
    item(ui, ic::EXPORT, "Ouvrir en externe", "", Act::External(e.id));
    item(ui, ic::INFO, "Ouvrir dans un nouvel onglet", "Ctrl+clic", Act::OpenNewTab(e.id));
    item(ui, ic::EDIT, "Modifier", "Ctrl+E", Act::Edit(e.id));
    item(ui, ic::RENAME, "Renommer", "F2", Act::Rename(e.id));
    item(ui, ic::DUPLICATE, "Dupliquer", "Ctrl+D", Act::Duplicate(e.id));
    item(
        ui,
        if e.favorite { ic::STAR } else { ic::STAR_FILLED },
        if e.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" },
        "",
        Act::Favorite(e.id),
    );
    ui.separator();
    item(ui, ic::COPY, "Copier l'hôte", "", Act::CopyHost(e.id));
    if e.protocol == Protocol::Rdp {
        item(ui, ic::EXPORT, "Exporter en .rdp…", "", Act::ExportRdp(e.id));
    }
    item(ui, ic::KEY, "Copier le mot de passe", "", Act::CopyPassword(e.id));
    let usable: Vec<ExtTool> = tools.iter().filter(|(t, found)| *found && t.applies_to(e.protocol)).map(|(t, _)| *t).collect();
    if !usable.is_empty() {
        ui.menu_button("Ouvrir avec", |ui| {
            for t in usable {
                if ui.button(t.label()).clicked() {
                    *act = Some(Act::Tool(t, e.id));
                    ui.close();
                }
            }
        });
    }
    ui.menu_button("Déplacer vers", |ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            if ui.add_enabled(!e.folder.is_empty(), egui::Button::new("(racine)")).clicked() {
                *act = Some(Act::Move(e.id, String::new()));
                ui.close();
            }
            for f in folders {
                if ui.add_enabled(*f != e.folder, egui::Button::new(f)).clicked() {
                    *act = Some(Act::Move(e.id, f.clone()));
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    let danger = ui.visuals().error_fg_color;
    if ui.add(egui::Button::new(RichText::new("Supprimer…").color(danger)).shortcut_text("Suppr").frame_when_inactive(false)).clicked() {
        *act = Some(Act::Delete(e.id));
        ui.close();
    }
}

impl HublotApp {
    /// Volet « Connexions » (filtre et arbre) ou « Favoris » (favoris et récents),
    /// affiché dans un onglet du dock.
    pub fn side_pane(&mut self, ui: &mut egui::Ui, pane: SidePane) {
        let p = theme::palette(ui.ctx());
        let mut act: Option<Act> = None;
        let folders = self.db.folder_tree();
        let tools: Vec<(ExtTool, bool)> =
            ExtTool::ALL.iter().filter(|t| t.per_entry()).map(|t| (*t, self.tool_path(*t).is_some())).collect();
        let selected = self.selected;
        let mut tree_toggle: Option<bool> = None;
        let mut folder_click: Option<String> = None;

        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(8, 12)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            // Filtre
            if pane == SidePane::Tree {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ic::SEARCH, 13.0).color(p.muted));
                    let mut r = None;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_S;
                        let small = |ui: &mut egui::Ui, glyph: &str, tip: &str| {
                            ui.add(egui::Button::new(theme::icon(glyph, 12.0).color(p.muted)).frame(false).min_size(egui::vec2(22.0, 22.0)))
                                .on_hover_text(tip)
                                .clicked()
                        };
                        if small(ui, ic::COLLAPSE_ALL, "Tout replier") {
                            tree_toggle = Some(false);
                        }
                        if small(ui, ic::EXPAND_ALL, "Tout déplier") {
                            tree_toggle = Some(true);
                        }
                        ui.add_space(theme::SPACE_S);
                        r = Some(
                            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filtrer").desired_width(ui.available_width())),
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

            egui::ScrollArea::vertical().id_salt(pane).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let row = |ui: &mut egui::Ui, e: &Entry, indent: f32, renaming: &mut Option<(Uuid, String)>, act: &mut Option<Act>| {
                    if let Some((rid, buf)) = renaming.as_mut() {
                        if *rid == e.id {
                            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
                            r.request_focus();
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                *renaming = None;
                            } else if r.lost_focus() {
                                *act = Some(Act::Rename(Uuid::nil()));
                            }
                            return;
                        }
                    }
                    let resp = entry_row(ui, &p, &self.icon_cache, e, selected == Some(e.id), indent);
                    if resp.drag_started() || resp.dragged() {
                        resp.dnd_set_drag_payload(e.id);
                    }
                    if resp.double_clicked() {
                        *act = Some(Act::Connect(e.id));
                    } else if resp.clicked() {
                        *act = Some(if ui.input(|i| i.modifiers.ctrl) { Act::OpenNewTab(e.id) } else { Act::Open(e.id) });
                    } else if resp.middle_clicked() {
                        *act = Some(Act::OpenNewTab(e.id));
                    }
                    resp.context_menu(|ui| entry_menu(ui, e, &folders, &tools, act));
                };

                if pane == SidePane::Tree && !self.filter.trim().is_empty() {
                    let ranked = fuzzy::rank(&self.filter, &self.db.entries, |e| e.search_key());
                    section(ui, &p, ic::SEARCH, &format!("{} résultat(s)", ranked.len()));
                    if ranked.is_empty() {
                        ui.add_space(theme::SPACE_L);
                        ui.vertical_centered(|ui| ui.label(RichText::new("Aucune connexion ne correspond.").color(p.muted)));
                    }
                    for (e, _) in ranked {
                        row(ui, e, 0.0, &mut self.renaming, &mut act);
                    }
                    return;
                }

                if self.db.entries.is_empty() {
                    ui.add_space(theme::SPACE_XXL);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Ton carnet est vide").strong());
                        ui.label(RichText::new("Crée une connexion avec Ctrl+N ou importe tes entrées.").small().color(p.muted));
                    });
                    return;
                }

                if pane == SidePane::Favorites {
                    let favs: Vec<&Entry> = self.db.entries.iter().filter(|e| e.favorite).collect();
                    if !favs.is_empty() {
                        section(ui, &p, ic::STAR, "Favoris");
                        for e in favs {
                            // Le renommage sur place ne s'affiche que dans l'arbre (une seule ligne éditable).
                            row(ui, e, 0.0, &mut None, &mut act);
                        }
                    }
                    let recent: Vec<&Entry> = self.db.recent(5);
                    if !recent.is_empty() {
                        section(ui, &p, ic::RECENT, "Récents");
                        for e in recent {
                            row(ui, e, 0.0, &mut None, &mut act);
                        }
                    }
                    if favs_empty_hint(&self.db) {
                        ui.add_space(theme::SPACE_L);
                        ui.label(RichText::new("Ajoute des favoris avec l'étoile d'une fiche.").small().color(p.muted));
                    }
                    return;
                }

                // Racine : cible de dépôt pour sortir une fiche de son dossier.
                let root = section(ui, &p, ic::DESKTOP, "Connexions");
                if root.dnd_hover_payload::<Uuid>().is_some() {
                    ui.painter().rect_stroke(root.rect, CornerRadius::same(5), Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
                }
                if let Some(id) = root.dnd_release_payload::<Uuid>() {
                    act = Some(Act::Move(*id, String::new()));
                }

                let mut by_name: Vec<&Entry> = self.db.entries.iter().collect();
                by_name.sort_by(|a, b| tree_cmp(a, b));

                // Dossiers, dans l'ordre de l'arbre ; un dossier fermé masque ses descendants.
                let mut hidden_prefix: Option<String> = None;
                for f in &folders {
                    if let Some(h) = &hidden_prefix {
                        if f.starts_with(&format!("{h}/")) {
                            continue;
                        }
                        hidden_prefix = None;
                    }
                    let depth = f.matches('/').count() as f32;
                    let name = f.rsplit('/').next().unwrap_or(f);
                    let count = self.db.entries.iter().filter(|e| e.folder == *f || e.folder.starts_with(&format!("{f}/"))).count();
                    let open = self.open_folders.contains(f);
                    let drop_target = ui.ctx().dragged_id().is_some();
                    let meta = self.db.folder_meta(f);
                    let resp = folder_row(ui, &p, &self.icon_cache, &meta, name, count, open, depth * 14.0, false);
                    let hovering = drop_target && resp.dnd_hover_payload::<Uuid>().is_some();
                    if hovering {
                        ui.painter().rect_stroke(resp.rect, CornerRadius::same(5), Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
                    }
                    if let Some(id) = resp.dnd_release_payload::<Uuid>() {
                        act = Some(Act::Move(*id, f.clone()));
                    }
                    if resp.clicked() {
                        folder_click = Some(f.clone());
                    }
                    resp.context_menu(|ui| {
                        ui.menu_button("Nouvelle connexion ici", |ui| {
                            for proto in Protocol::ALL {
                                if ui.button(proto.label()).clicked() {
                                    act = Some(Act::NewIn(proto, f.clone()));
                                    ui.close();
                                }
                            }
                        });
                        if ui.button("Renommer le dossier…").clicked() {
                            act = Some(Act::RenameFolder(f.clone()));
                            ui.close();
                        }
                        if ui.button("Icône et couleur…").clicked() {
                            act = Some(Act::FolderLook(f.clone()));
                            ui.close();
                        }
                    });
                    if !open {
                        hidden_prefix = Some(f.clone());
                        continue;
                    }
                    for e in by_name.iter().filter(|e| e.folder == *f) {
                        row(ui, e, (depth + 1.0) * 14.0, &mut self.renaming, &mut act);
                    }
                }
                for e in by_name.iter().filter(|e| e.folder.is_empty()) {
                    row(ui, e, 0.0, &mut self.renaming, &mut act);
                }
                ui.add_space(theme::SPACE_L);
            });
        });

        match tree_toggle {
            Some(true) => self.expand_all(),
            Some(false) => self.collapse_all(),
            None => {}
        }
        if let Some(f) = folder_click {
            if !self.open_folders.remove(&f) {
                self.open_folders.insert(f);
            }
        }
        match act {
            None => {}
            Some(Act::Open(id)) => self.preview(id),
            Some(Act::OpenNewTab(id)) => self.show_entry(id),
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
            Some(Act::Rename(id)) => {
                self.renaming = self.db.get(id).map(|e| (id, e.name.clone()));
            }
            Some(Act::Duplicate(id)) => self.duplicate(id),
            Some(Act::Favorite(id)) => self.toggle_favorite(id),
            Some(Act::CopyHost(id)) => {
                if let Some(e) = self.db.get(id) {
                    ui.ctx().copy_text(e.host.clone());
                    self.toasts.ok("Hôte copié");
                }
            }
            Some(Act::CopyPassword(id)) => self.copy_password(&ui.ctx().clone(), id),
            Some(Act::Tool(t, id)) => self.launch_tool(t, Some(id)),
            Some(Act::Move(id, folder)) => self.move_entry(id, &folder),
            Some(Act::Delete(id)) => self.confirm_delete = Some(id),
            Some(Act::NewIn(proto, folder)) => self.new_entry(proto, Some(folder)),
            Some(Act::RenameFolder(f)) => self.folder_rename = Some((f.clone(), f)),
            Some(Act::FolderLook(f)) => self.folder_look = Some((f.clone(), self.db.folder_meta(&f))),
        }
    }

    /// Clic simple : affiche la fiche dans l'onglet de fiche courant (aperçu),
    /// sans multiplier les onglets.
    pub fn preview(&mut self, id: Uuid) {
        self.selected = Some(id);
        if let Some(i) = self.tabs.iter().position(|t| matches!(t, Tab::Entry(x) if *x == id)) {
            self.active = i;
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
        self.signature_modal(ctx);
    }

    fn folder_rename_modal(&mut self, ctx: &egui::Context) {
        let p = theme::palette(ctx);
        let Some((from, buf)) = self.folder_rename.as_mut() else { return };
        let mut done = None;
        let resp = egui::Modal::new(egui::Id::unique("folder-rename")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new("Renommer le dossier").heading());
            ui.add_space(theme::SPACE_M);
            ui.label(RichText::new("Les sous-dossiers suivent. Utilise / pour changer de niveau.").color(p.muted));
            ui.add_space(theme::SPACE_M);
            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
            r.request_focus();
            ui.add_space(theme::SPACE_M);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, ic::RENAME, "Renommer").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
                if ui.button("Annuler").clicked() {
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
                self.folder_rename = None;
                let n = self.db.rename_folder(&from, &to);
                if n > 0 {
                    self.save();
                    self.toasts.ok(format!("Dossier renommé ({n} connexion(s))"));
                }
            }
            Some(false) => self.folder_rename = None,
            None => {}
        }
    }
}
