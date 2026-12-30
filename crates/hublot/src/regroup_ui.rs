//! Fenêtre « Regrouper les comptes répétés » : rien n'est coché d'avance.
use eframe::egui::{self, RichText};
use hublot_core::regroup::{self, Proposal};

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic};

pub struct Regroup {
    list: Vec<(Proposal, bool)>,
    /// Fiches sans mot de passe enregistré, donc non comparées.
    missing: usize,
}

impl HublotApp {
    pub fn open_regroup(&mut self) {
        let Some(vault) = &self.vault else {
            self.pending_regroup = self.vault_exists();
            return self.ask_vault();
        };
        let list = regroup::propose(&self.db, vault).into_iter().map(|p| (p, false)).collect();
        self.regroup = Some(Regroup { list, missing: regroup::without_password(&self.db, vault) });
    }

    /// Propositions fictives, pour les captures.
    pub fn demo_regroup(&mut self) {
        let make = |client: &str, user: &str, domain: &str, name: &str| {
            let of = |f: &str| f.ends_with(client);
            Proposal {
                client: client.into(),
                username: user.into(),
                domain: domain.into(),
                name: name.into(),
                existing: None,
                entries: self.db.entries.iter().filter(|e| of(&e.folder)).take(4).map(|e| e.id).collect(),
            }
        };
        let list = vec![
            (make(tr!("Armateur du Nord"), "admin", "ARMATEUR", tr!("admin Armateur du Nord")), true),
            (make("Chantier Naval", "support", "", tr!("support Chantier Naval")), false),
        ];
        self.regroup = Some(Regroup { list, missing: 3 });
    }

    pub fn regroup_modal(&mut self, ctx: &egui::Context) {
        let Some(mut r) = self.regroup.take() else { return };
        let p = theme::palette(ctx);
        let (mut close, mut apply) = (false, false);
        let list_h = (ctx.content_rect().height() - 300.0).clamp(120.0, 460.0);
        let resp = egui::Modal::new(egui::Id::unique("regroup")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(tr!("Regrouper les comptes répétés")).heading());
            ui.add_space(theme::SPACE_S);
            let help = tr!("Chez un même client, ces fiches se connectent avec le même compte. \
                        Coche celles à relier à un compte partagé : son mot de passe se changera une seule fois.");
            ui.label(RichText::new(help).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            if r.list.is_empty() {
                ui.label(tr!("Aucun compte répété à regrouper."));
            } else {
                let all = r.list.iter().all(|(_, on)| *on);
                if ui.link(if all { tr!("Tout décocher") } else { tr!("Tout cocher") }).clicked() {
                    r.list.iter_mut().for_each(|(_, on)| *on = !all);
                }
                egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, (g, on)) in r.list.iter_mut().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.separator();
                            let client = if g.client.is_empty() { tr!("Racine") } else { &g.client };
                            ui.checkbox(on, RichText::new(trn!("{client} : {} fiche(s)", g.entries.len(), client = client)).strong());
                            ui.horizontal(|ui| {
                                ui.add_space(theme::SPACE_XL);
                                ui.label(RichText::new(g.full_username()).monospace());
                                ui.label(tr!("vers"));
                                if g.existing.is_some() {
                                    ui.label(tr!("le compte existant « {} »", g.name));
                                } else {
                                    ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(ui.available_width() - 8.0));
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(theme::SPACE_XL);
                                let names: Vec<&str> = g.entries.iter().filter_map(|id| Some(self.db.get(*id)?.name.as_str())).collect();
                                ui.label(RichText::new(names.join(", ")).small().color(p.muted));
                            });
                        });
                    }
                });
            }
            if r.missing > 0 {
                ui.add_space(theme::SPACE_M);
                let text = trn!("{} fiche(s) sans mot de passe enregistré : non comparée(s).", r.missing);
                ui.label(RichText::new(text).color(p.muted));
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                let chosen = r.list.iter().filter(|(_, on)| *on);
                let ok = chosen.clone().count() > 0 && chosen.clone().all(|(g, _)| !g.name.trim().is_empty());
                if !r.list.is_empty() {
                    apply = ui.add_enabled_ui(ok, |ui| theme::primary_button(ui, ic::CHECK, tr!("Regrouper"))).inner.clicked();
                }
                close = ui.button(if r.list.is_empty() { tr!("Fermer") } else { tr!("Annuler") }).clicked();
            });
        });
        if apply && !self.demo {
            self.apply_regroup(&r);
        } else if !close && !resp.should_close() {
            self.regroup = Some(r);
        }
    }

    fn apply_regroup(&mut self, r: &Regroup) {
        // Verrouillé pendant que la fenêtre était ouverte.
        let Some(vault) = self.vault.as_mut() else {
            self.toasts.warn(tr!("Coffre verrouillé : rien n'a été regroupé"));
            return;
        };
        let (mut accounts, mut linked, mut error) = (0, 0, None);
        for (g, _) in r.list.iter().filter(|(_, on)| *on) {
            match regroup::apply(&mut self.db, vault, g) {
                Ok(n) => (accounts, linked) = (accounts + 1, linked + n),
                Err(e) => error = Some(tr!("{} : {e}", g.name, e = format_args!("{e:#}"))),
            }
        }
        // Une fiche ouverte dans l'éditeur ne doit pas défaire le lien en s'enregistrant.
        for t in &mut self.tabs {
            if let Tab::Editor(ed) = t {
                if let Some(e) = self.db.get(ed.entry.id) {
                    ed.entry.credential = e.credential;
                }
            }
        }
        self.save();
        match error {
            Some(e) => self.toasts.error(tr!("Regroupement incomplet. {e}", e = e)),
            None => {
                self.toasts.ok(trn!("{linked} fiche(s) reliée(s) à {accounts} compte(s) partagé(s)", linked = linked, accounts = accounts))
            }
        }
    }
}
