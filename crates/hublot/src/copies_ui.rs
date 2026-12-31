//! Ménage des copies du carnet laissées par les anciennes versions.
use eframe::egui::{self, RichText};
use hublot_core::copies::{self, OldCopy};

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Taille totale, au dixième de Mo.
fn weight(list: &[OldCopy]) -> String {
    let mb = list.iter().map(|c| c.size).sum::<u64>() as f64 / 1e6;
    hublot_core::lang::decimal(format!("{:.1} {}", mb.max(0.1), tr!("Mo")))
}

impl HublotApp {
    /// Au démarrage : une proposition par version au plus.
    pub fn offer_cleanup(&mut self) {
        let asked = self.db.settings.copies_asked == CURRENT;
        if asked || self.demo || self.read_only || !self.started_up() || self.vault_dialog.is_some() || self.resume_asking() {
            return;
        }
        self.db.settings.copies_asked = CURRENT.into();
        let found = copies::removable(&self.db_path);
        if !found.is_empty() {
            self.save();
            self.cleanup = Some(found);
        }
    }

    /// Bloc de Réglages › Sauvegardes.
    pub fn copies_block(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let stale = self.copies_seen.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 5);
        if stale {
            let found = if self.demo { example() } else { copies::removable(&self.db_path) };
            self.copies_seen = Some((std::time::Instant::now(), found));
        }
        let Some((_, found)) = &self.copies_seen else { return };
        let hint = tr!("Hublot copie le carnet avant chaque changement de format. Les plus anciennes ne servent plus.");
        let mut open = false;
        crate::settings_ui::block(ui, p, tr!("Anciennes copies du carnet"), hint, |ui| {
            if found.is_empty() {
                ui.label(tr!("Rien à supprimer."));
                return;
            }
            ui.label(trn!("{n} ancienne(s) copie(s) du carnet, {}.", weight(found), n = found.len()));
            ui.add_space(theme::SPACE_M);
            open = theme::icon_button(ui, ic::CLOSE, tr!("N'en garder que 2…")).clicked();
        });
        if open {
            self.cleanup = Some(found.clone());
        }
    }

    pub fn cleanup_modal(&mut self, ctx: &egui::Context) {
        let Some(list) = &self.cleanup else { return };
        let p = theme::palette(ctx);
        let (mut go, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("cleanup")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(tr!("Supprimer les anciennes copies du carnet ?")).heading());
            ui.add_space(theme::SPACE_S);
            let text = trn!(
                "{n} ancienne(s) copie(s) du carnet, {}. Les 2 plus récentes et tes sauvegardes restent.",
                weight(list),
                n = list.len()
            );
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(theme::SPACE_M);
            let height = (ctx.content_rect().height() - 260.0).clamp(60.0, 200.0);
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
                for c in list {
                    let name = c.path.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(RichText::new(name).monospace().size(12.0));
                }
            });
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let label = trn!("Supprimer {} copie(s)", list.len());
                go = theme::primary_button(ui, ic::CLOSE, &label).clicked();
                close = ui.button(tr!("Tout garder")).clicked();
            });
        });
        if go {
            let list = self.cleanup.take().unwrap_or_default();
            self.copies_seen = None;
            if self.demo {
                return self.toasts.info(tr!("Indisponible en mode démo"));
            }
            let failed = copies::remove(&self.db_path, &list);
            if failed.len() < list.len() {
                self.toasts.ok(trn!("{} copie(s) supprimée(s)", list.len() - failed.len()));
            }
            for (path, e) in failed {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.toasts.error(tr!("{name} n'a pas pu être supprimée : {e}", name = name, e = e));
            }
        } else if close || resp.should_close() {
            self.cleanup = None;
        }
    }

    pub fn demo_cleanup(&mut self) {
        self.cleanup = Some(example());
    }
}

/// Copies fictives, pour la démo et les captures.
fn example() -> Vec<OldCopy> {
    [16, 15, 12, 9, 5]
        .map(|v| OldCopy { path: format!("data.json.v{v}.bak").into(), schema: v, size: 180_000 + u64::from(v) * 9_000 })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::app;

    #[test]
    fn une_proposition_par_version_et_rien_sans_clic() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        for v in 15..=18 {
            std::fs::write(hublot_core::migrate::backup_path(&a.db_path, v), "copie").unwrap();
        }
        a.offer_cleanup();
        assert_eq!(a.cleanup.as_ref().map(Vec::len), Some(2));
        assert!(a.overlay_open());
        crate::app::tests::step(&mut a, vec![]);
        assert_eq!(copies::removable(&a.db_path).len(), 2, "montrer ne supprime rien");
        a.cleanup = None;
        a.offer_cleanup();
        assert!(a.cleanup.is_none(), "déjà proposé par cette version");
        assert_eq!(hublot_core::Database::load(&a.db_path).unwrap().settings.copies_asked, CURRENT);
    }
}
