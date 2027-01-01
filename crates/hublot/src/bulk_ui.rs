//! Fenêtre « Modifier N connexions » : les champs à changer, l'aperçu, puis l'annulation.
use std::collections::HashSet;

use eframe::egui::{self, RichText};
use hublot_core::bulk::{self, Changes, Field, Plan, RdpField, Undo};
use hublot_core::{Browser, Database, OpenMode, Protocol};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::editor::Editor;
use crate::theme::{self, ic, Palette};

pub struct BulkEdit {
    ids: Vec<Uuid>,
    changes: Changes,
    add: String,
    remove: String,
    /// Aperçu à valider ; `None` = choix des champs.
    plan: Option<Plan>,
    error: Option<String>,
    /// Modification faite : la fenêtre propose encore de l'annuler.
    done: bool,
}

/// Champs de la première section ; ceux de l'affichage RDP viennent ensuite.
const DISPLAY: usize = 7;

fn tags(text: &str) -> Vec<String> {
    text.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
}

impl HublotApp {
    pub fn edit_many(&mut self, ids: Vec<Uuid>) {
        let mut changes = Changes::default();
        // Départ : les valeurs de la première fiche, plus proches du but que des champs vides.
        if let Some(first) = ids.iter().find_map(|id| self.db.get(*id)) {
            changes.model = first.clone();
        }
        self.bulk = Some(BulkEdit { ids, changes, add: String::new(), remove: String::new(), plan: None, error: None, done: false });
    }

    /// Fiches qu'un onglet d'édition a commencé à modifier.
    fn busy_entries(&self) -> HashSet<Uuid> {
        let dirty = |t: &Tab| match t {
            Tab::Editor(ed) if ed.unsaved() => Some(ed.entry.id),
            _ => None,
        };
        self.tabs.iter().filter_map(dirty).collect()
    }

    /// Les éditeurs ouverts sans modification reprennent la fiche telle qu'enregistrée.
    fn refresh_editors(&mut self) {
        for t in &mut self.tabs {
            if let Tab::Editor(ed) = t {
                if let Some(e) = self.db.get(ed.entry.id).filter(|e| !ed.unsaved() && **e != ed.entry) {
                    **ed = Editor::new(e.clone(), false);
                }
            }
        }
    }

    /// La modification groupée peut encore s'annuler.
    pub fn can_undo_bulk(&self) -> Option<usize> {
        self.bulk_undo.as_ref().filter(|u| u.possible(&self.db)).map(Undo::touched)
    }

    pub fn undo_bulk(&mut self) {
        let Some(undo) = &self.bulk_undo else { return };
        if undo.needs_vault() && self.vault.is_none() {
            self.pending_undo = true;
            return self.ask_vault();
        }
        if !self.busy_entries().is_disjoint(&undo.ids().collect()) {
            return self.toasts.warn(tr!("Une de ces fiches est en cours de modification dans un onglet"));
        }
        match undo.apply(&mut self.db, self.vault.as_mut(), &self.db_path) {
            Ok(()) => {
                self.toasts.ok(trn!("Modification annulée : {n} fiche(s) remise(s) comme avant", n = undo.touched()));
                self.bulk_undo = None;
                self.bulk = None;
                self.refresh_editors();
            }
            Err(e) => self.toasts.error(tr!("Annulation impossible : {e}", e = format_args!("{e:#}"))),
        }
    }

    fn preview_bulk(&mut self) {
        let busy = self.busy_entries();
        let Some(b) = &mut self.bulk else { return };
        (b.changes.add_tags, b.changes.remove_tags) = (tags(&b.add), tags(&b.remove));
        if b.changes.fields.contains(&Field::Password) && !b.changes.password.is_empty() && self.vault.is_none() {
            return self.ask_vault();
        }
        match bulk::plan(&self.db, self.vault.as_ref(), &b.ids, &b.changes, &busy) {
            Ok(plan) => (b.plan, b.error) = (Some(plan), None),
            Err(e) => b.error = Some(format!("{e:#}")),
        }
    }

    fn apply_bulk(&mut self) {
        // Refait : une session a pu mettre une fiche à jour, ou le coffre se verrouiller, pendant la lecture.
        if let Some(b) = &mut self.bulk {
            b.plan = None;
        }
        self.preview_bulk();
        let Some(b) = &mut self.bulk else { return };
        if self.demo || self.read_only {
            let text = if self.demo {
                tr!("Indisponible en mode démo")
            } else {
                tr!("le carnet n'a pas pu être lu au démarrage : il ne sera pas remplacé")
            };
            b.error = Some(text.into());
            return;
        }
        let Some(plan) = b.plan.take().filter(|p| p.touched() > 0) else { return };
        match bulk::apply(&mut self.db, self.vault.as_mut(), &self.db_path, plan, &b.changes) {
            Ok(undo) => {
                hublot_core::applog::info(&hublot_core::accord!("Modification groupée : {} fiche(s)", undo.touched()));
                b.changes.password = Default::default();
                (b.done, b.error) = (true, None);
                self.bulk_undo = Some(undo);
                self.refresh_editors();
            }
            Err(e) => b.error = Some(format!("{e:#}")),
        }
    }

    pub fn bulk_modal(&mut self, ctx: &egui::Context) {
        // Le coffre demandé par l'aperçu passe devant.
        if self.vault_dialog.is_some() {
            return;
        }
        let undoable = self.can_undo_bulk().is_some();
        let Some(b) = &mut self.bulk else { return };
        let p = theme::palette(ctx);
        let screen = ctx.content_rect();
        let list_h = (screen.height() - 230.0).clamp(90.0, 480.0);
        let (mut close, mut preview, mut back, mut apply, mut undo) = (false, false, false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("bulk")).show(ctx, |ui| {
            ui.set_width((screen.width() - 80.0).clamp(300.0, 640.0));
            let touched = b.plan.as_ref().map(Plan::touched);
            let title = match touched {
                _ if b.done => tr!("Modification faite").to_string(),
                Some(n) => trn!("{n} fiche(s) à modifier", n = n),
                None => trn!("Modifier {n} connexion(s)", n = b.ids.len()),
            };
            ui.label(RichText::new(title).heading());
            ui.add_space(theme::SPACE_S);
            if b.done {
                let text = tr!("« Annuler la modification » remet tout, mots de passe compris, tant que Hublot est ouvert et qu'aucune de ces fiches n'a changé. Tu la retrouves aussi avec Ctrl+K.");
                ui.label(RichText::new(text).color(p.muted));
            } else if let Some(plan) = &b.plan {
                preview_ui(ui, &p, plan, list_h);
            } else {
                ui.label(RichText::new(tr!("Coche ce qui doit changer. Le reste ne bouge pas.")).color(p.muted));
                ui.add_space(theme::SPACE_M);
                egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| fields_ui(ui, &p, b, &self.db));
            }
            if let Some(e) = &b.error {
                ui.add_space(theme::SPACE_M);
                theme::error_text(ui, e);
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                if b.done {
                    close = theme::primary_button(ui, ic::CHECK, tr!("Fermer")).clicked();
                    undo = ui.add_enabled(undoable, egui::Button::new(tr!("Annuler la modification"))).clicked();
                } else if let Some(n) = touched {
                    apply = ui.add_enabled_ui(n > 0, |ui| theme::primary_button(ui, ic::CHECK, tr!("Appliquer")).clicked()).inner;
                    back = ui.button(tr!("Retour")).clicked();
                    close = ui.button(tr!("Annuler")).clicked();
                } else {
                    let some = !b.changes.fields.is_empty();
                    preview = ui.add_enabled_ui(some, |ui| theme::primary_button(ui, ic::SEARCH, tr!("Aperçu")).clicked()).inner;
                    close = ui.button(tr!("Annuler")).clicked();
                }
            });
        });
        if back {
            (b.plan, b.error) = (None, None);
        } else if preview {
            self.preview_bulk();
        } else if apply {
            self.apply_bulk();
        } else if undo {
            self.undo_bulk();
        } else if close || resp.should_close() {
            self.bulk = None;
        }
    }

    /// Fenêtre remplie, pour la démo et les captures.
    pub fn demo_bulk(&mut self, preview: bool) {
        self.edit_many(self.db.entries.iter().take(9).map(|e| e.id).collect());
        let Some(b) = &mut self.bulk else { return };
        b.changes.fields.extend([Field::Username, Field::Port, Field::AddTags, Field::Rdp(RdpField::Clipboard)]);
        b.changes.model.username = "support".into();
        b.changes.model.port = 3390;
        b.changes.model.rdp.redirect_clipboard = !b.changes.model.rdp.redirect_clipboard;
        b.add = tr!("à vérifier").into();
        if preview {
            self.preview_bulk();
        }
    }
}

fn fields_ui(ui: &mut egui::Ui, p: &Palette, b: &mut BulkEdit, db: &Database) {
    let rows = |ui: &mut egui::Ui, id: &str, b: &mut BulkEdit, fields: &mut dyn Iterator<Item = Field>| {
        let label_w = (ui.available_width() * 0.5).min(290.0);
        egui::Grid::new(id).num_columns(2).spacing([theme::SPACE_ML, theme::SPACE_M]).show(ui, |ui| {
            for f in fields {
                let mut on = b.changes.fields.contains(&f);
                ui.vertical(|ui| {
                    ui.set_width(label_w);
                    if ui.checkbox(&mut on, f.label()).changed() {
                        if on {
                            b.changes.fields.insert(f);
                        } else {
                            b.changes.fields.remove(&f);
                        }
                    }
                });
                if on {
                    ui.push_id(f, |ui| value_ui(ui, b, f, db));
                } else {
                    ui.label(RichText::new(tr!("ne pas changer")).color(p.muted));
                }
                ui.end_row();
            }
        });
    };
    rows(ui, "bulk-common", b, &mut Field::COMMON.into_iter());
    if b.ids.iter().any(|id| db.get(*id).is_some_and(|e| e.protocol == Protocol::Rdp)) {
        let (display, local) = RdpField::ALL.split_at(DISPLAY);
        for (title, id, list) in [(tr!("Affichage RDP"), "bulk-display", display), (tr!("Ressources locales RDP"), "bulk-local", local)] {
            ui.add_space(theme::SPACE_M);
            let open = list.iter().any(|f| b.changes.fields.contains(&Field::Rdp(*f)));
            egui::CollapsingHeader::new(title).id_salt(id).default_open(open).show(ui, |ui| {
                rows(ui, id, b, &mut list.iter().map(|f| Field::Rdp(*f)));
            });
        }
    }
}

fn value_ui(ui: &mut egui::Ui, b: &mut BulkEdit, field: Field, db: &Database) {
    let width = (ui.available_width() - theme::SPACE_M).clamp(90.0, 280.0);
    let text =
        |ui: &mut egui::Ui, v: &mut String, hint: &str| _ = ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(width));
    let shown = bulk::shown(db, field, &b.changes.model);
    let m = &mut b.changes.model;
    let list = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
        egui::ComboBox::from_id_salt("valeur").selected_text(&shown).width(width).truncate().show_ui(ui, |ui| add(ui));
    };
    match field {
        Field::Username => text(ui, &mut m.username, ""),
        Field::Domain => text(ui, &mut m.domain, ""),
        Field::Password => _ = ui.add(egui::TextEdit::singleline(&mut *b.changes.password).password(true).desired_width(width)),
        Field::Port => _ = ui.add(egui::DragValue::new(&mut m.port).range(1..=65535)),
        Field::AddTags => text(ui, &mut b.add, tr!("prod, client…")),
        Field::RemoveTags => text(ui, &mut b.remove, tr!("prod, client…")),
        Field::Account => list(ui, &mut |ui| {
            ui.selectable_value(&mut m.credential, None, tr!("Identifiants de la fiche"));
            for c in &db.credentials {
                ui.selectable_value(&mut m.credential, Some(c.id), &c.name).on_hover_text(c.full_username());
            }
        }),
        Field::Via => list(ui, &mut |ui| {
            ui.selectable_value(&mut m.via, None, tr!("Connexion directe"));
            for j in db.entries.iter().filter(|e| e.protocol == Protocol::Ssh) {
                ui.selectable_value(&mut m.via, Some(j.id), &j.name).on_hover_text(&j.folder);
            }
        }),
        Field::Browser => list(ui, &mut |ui| {
            ui.selectable_value(&mut m.open_mode, OpenMode::Integrated, "Hublot");
            for x in Browser::ALL {
                if ui.selectable_label(m.open_mode == OpenMode::External && m.browser == x, x.label()).clicked() {
                    (m.open_mode, m.browser) = (OpenMode::External, x);
                }
            }
        }),
        Field::Rdp(f) => crate::editor_rdp::field_ui(ui, f, &mut m.rdp, width),
    }
}

fn preview_ui(ui: &mut egui::Ui, p: &Palette, plan: &Plan, height: f32) {
    if plan.lines.is_empty() {
        ui.label(tr!("Rien à changer : ces fiches ont déjà ces valeurs, ou ne les acceptent pas."));
    }
    ui.add_space(theme::SPACE_S);
    let kept: usize = plan.skipped.len();
    let row = ui.text_style_height(&egui::TextStyle::Body) + theme::SPACE_S;
    let some = |v: &str| if v.is_empty() { tr!("(vide)").to_string() } else { v.to_string() };
    egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show_rows(
        ui,
        row,
        plan.lines.len() + if kept > 0 { kept + 1 } else { 0 },
        |ui, range| {
            for i in range {
                let line = if let Some(l) = plan.lines.get(i) {
                    let what =
                        if l.field == Field::Password { l.after.clone() } else { format!("{} → {}", some(&l.before), some(&l.after)) };
                    RichText::new(format!("{}  ·  {}", l.name, tr!("{} : {}", l.field.label(), what)))
                } else if i == plan.lines.len() {
                    RichText::new(tr!("Laissé tel quel")).strong()
                } else {
                    let s = &plan.skipped[i - plan.lines.len() - 1];
                    RichText::new(trn!("{} : {n} fiche(s), {why}", s.field.label(), n = s.names.len(), why = s.why)).color(p.muted)
                };
                let resp = ui.add(egui::Label::new(line).truncate());
                if let Some(s) = i.checked_sub(plan.lines.len() + 1).and_then(|k| plan.skipped.get(k)) {
                    let more = s.names.len().saturating_sub(15);
                    let mut names = s.names.iter().take(15).cloned().collect::<Vec<_>>().join("\n");
                    if more > 0 {
                        names = format!("{names}\n{}", trn!("et {} autre(s)", more));
                    }
                    resp.on_hover_text(names);
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, key, step};

    #[test]
    fn ctrl_e_modifie_toutes_les_fiches_choisies() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let ids: Vec<Uuid> = a.db.entries.iter().map(|e| e.id).collect();
        assert!(ids.len() > 1);
        (a.marks, a.selected) = (ids.clone(), Some(ids[0]));
        step(&mut a, vec![key(egui::Key::E, egui::Modifiers::CTRL)]);
        assert_eq!(a.bulk.as_ref().map(|b| &b.ids), Some(&ids));
        assert!(!a.tabs.iter().any(|t| matches!(t, Tab::Editor(_))), "aucune fiche ouverte seule");
    }

    #[test]
    fn aperçu_puis_application_puis_annulation() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let before = a.db.clone();
        a.edit_many(a.db.entries.iter().map(|e| e.id).collect());
        assert!(a.overlay_open());
        step(&mut a, vec![]);
        a.bulk.as_mut().unwrap().changes.fields.insert(Field::AddTags);
        a.bulk.as_mut().unwrap().add = "prod, client".into();
        a.preview_bulk();
        step(&mut a, vec![]);
        assert_eq!(a.db.entries, before.entries, "l'aperçu n'écrit rien");
        // Un éditeur ouvert sans modification suit, sinon il remettrait l'ancienne fiche.
        a.open_tab(Tab::Editor(Box::new(Editor::new(before.entries[0].clone(), false))));
        a.apply_bulk();
        assert!(a.db.entries.iter().all(|e| e.tags.ends_with(&["prod".into(), "client".into()])));
        assert_eq!(Database::load(&a.db_path).unwrap(), a.db);
        let shown = a.tabs.iter().find_map(|t| if let Tab::Editor(ed) = t { Some(ed.entry.tags.clone()) } else { None });
        assert_eq!(shown.unwrap(), a.db.entries[0].tags);
        step(&mut a, vec![]);
        assert_eq!(a.can_undo_bulk(), Some(before.entries.len()));
        a.undo_bulk();
        assert_eq!(a.db.entries, before.entries);
        assert!(a.can_undo_bulk().is_none() && a.bulk.is_none());
    }

    #[test]
    fn mot_de_passe_demande_le_coffre_sans_perdre_la_saisie() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        hublot_core::Vault::create(&a.vault_path, "essai fictif").unwrap();
        a.edit_many(a.db.entries.iter().map(|e| e.id).collect());
        let b = a.bulk.as_mut().unwrap();
        b.changes.fields.insert(Field::Password);
        b.changes.password = zeroize::Zeroizing::new("nouveau-fictif".into());
        a.preview_bulk();
        assert!(a.vault_dialog.is_some() && a.bulk.as_ref().unwrap().plan.is_none());
        a.vault_dialog = None;
        a.vault = Some(hublot_core::Vault::open(&a.vault_path, "essai fictif").unwrap());
        a.preview_bulk();
        a.apply_bulk();
        assert_eq!(a.bulk.as_ref().unwrap().error, None);
        let id = a.db.entries[0].id;
        assert_eq!(a.vault.as_ref().unwrap().get(id), Some("nouveau-fictif"));
        assert!(a.bulk.as_ref().unwrap().changes.password.is_empty(), "oublié une fois écrit");
        // Verrouillé entre-temps : l'annulation demande le coffre.
        let vault = a.vault.take();
        a.undo_bulk();
        assert!(a.vault_dialog.is_some() && a.pending_undo);
        a.vault = vault;
        a.undo_bulk();
        assert_eq!(a.vault.as_ref().unwrap().get(id), None);
    }

    /// Coffre verrouillé pendant la lecture de l'aperçu : rien n'est tenté sans lui.
    #[test]
    fn coffre_verrouille_avant_d_appliquer() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        a.vault = Some(hublot_core::Vault::create(&a.vault_path, "essai fictif").unwrap());
        a.edit_many(a.db.entries.iter().map(|e| e.id).collect());
        let b = a.bulk.as_mut().unwrap();
        b.changes.fields.insert(Field::Password);
        b.changes.password = zeroize::Zeroizing::new("nouveau-fictif".into());
        a.preview_bulk();
        a.vault = None;
        a.apply_bulk();
        let b = a.bulk.as_ref().unwrap();
        assert!(a.vault_dialog.is_some() && b.error.is_none() && !b.done);
        assert!(!a.db_path.exists(), "rien d'écrit");
    }

    /// Le clic droit dans le vide ne propose l'annulation que tant qu'elle peut réussir.
    #[test]
    fn annulation_proposee_seulement_si_possible() {
        use crate::app::tests::{drawn_app, right_click, texts};
        let dir = tempfile::tempdir().unwrap();
        let mut a = drawn_app(dir.path());
        (a.demo, a.db_path) = (false, dir.path().join("data.json"));
        a.edit_many(a.db.entries.iter().map(|e| e.id).collect());
        let b = a.bulk.as_mut().unwrap();
        b.changes.fields.insert(Field::AddTags);
        b.add = "prod".into();
        a.preview_bulk();
        a.apply_bulk();
        a.bulk = None;
        for possible in [true, false] {
            if !possible {
                a.db.entries[0].name = "changée depuis".into();
            }
            for _ in 0..3 {
                step(&mut a, vec![]);
            }
            right_click(&mut a, egui::pos2(80.0, 700.0));
            let menu = texts(&step(&mut a, vec![]));
            assert!(menu.contains("Nouveau dossier…"), "{menu}");
            assert_eq!(menu.contains("Annuler la modification de"), possible, "{menu}");
            step(
                &mut a,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
            );
        }
    }

    #[test]
    fn fiche_en_cours_d_edition_laissee() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let first = a.db.entries[0].clone();
        let mut ed = Editor::new(first.clone(), false);
        ed.entry.notes = "en cours".into();
        a.open_tab(Tab::Editor(Box::new(ed)));
        a.edit_many(a.db.entries.iter().map(|e| e.id).collect());
        a.bulk.as_mut().unwrap().changes.fields.insert(Field::AddTags);
        a.bulk.as_mut().unwrap().add = "prod".into();
        a.preview_bulk();
        a.apply_bulk();
        assert_eq!(a.db.entries[0], first);
        assert!(a.db.entries[1].tags.contains(&"prod".to_string()));
    }
}
