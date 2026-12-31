//! Onglet « Bilan des mots de passe ».
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::pwcheck::{self, Level};
use hublot_core::pwreport::{self, Row};

use crate::app::{HublotApp, Tab};
use crate::journal_ui::table_row;
use crate::theme::{self, ic, Palette};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Show {
    #[default]
    Issues,
    Weak,
    Old,
    All,
}

impl Show {
    const ALL: [(Show, &'static str); 4] =
        [(Show::Issues, msg!("À revoir")), (Show::Weak, msg!("Faibles")), (Show::Old, msg!("Plus d'un an")), (Show::All, msg!("Tous"))];

    fn keeps(self, r: &Row) -> bool {
        match self {
            Show::Issues => r.issues() > 0,
            Show::Weak => r.weak(),
            Show::Old => r.old(),
            Show::All => true,
        }
    }
}

#[derive(Default)]
pub struct ReportState {
    rx: Option<Receiver<Vec<Row>>>,
    rows: Option<Vec<Row>>,
    /// Fiches sans mot de passe dans le coffre.
    missing: usize,
    show: Show,
}

impl ReportState {
    #[cfg(test)]
    pub fn ready(&self) -> bool {
        self.rows.is_some()
    }

    /// Bilan fictif du mode démo.
    fn demo(db: &hublot_core::Database) -> Self {
        let mut rows: Vec<Row> = db
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let (score, level, time) = [
                    (1, Level::Faible, trn!("{} minute(s)", 3)),
                    (4, Level::Fort, tr!("des siècles").into()),
                    (2, Level::Moyen, trn!("{} jour(s)", 4)),
                    (3, Level::Fort, trn!("{} an(s)", 7)),
                ][i % 4]
                    .clone();
                Row {
                    id: e.id,
                    name: e.name.clone(),
                    folder: e.folder.clone(),
                    shared: false,
                    level,
                    score,
                    crack_time: time,
                    days: Some([12, 420, 96, 700, 31][i % 5]),
                }
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.issues()));
        Self { rows: Some(rows), missing: 2, ..Default::default() }
    }
}

impl HublotApp {
    pub fn open_report(&mut self) {
        let st = if self.demo { ReportState::demo(&self.db) } else { ReportState::default() };
        self.open_tab(Tab::Report(Box::new(st)));
    }

    pub fn report_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let mut protect = false;
        let Some(Tab::Report(st)) = self.tabs.get_mut(i) else { return };
        ui.label(RichText::new(tr!("Bilan des mots de passe")).heading());
        ui.add_space(theme::SPACE_S);
        ui.label(RichText::new(tr!("Tous les mots de passe du coffre, examinés sur ce PC : rien n'est envoyé.")).color(p.muted));
        let sealed = !self.demo && hublot_core::sealed::is_sealed_file(&self.db_path);
        ui.horizontal_wrapped(|ui| {
            let (glyph, text, color) = if sealed {
                (ic::LOCK, tr!("Coffre et carnet chiffrés."), p.ok)
            } else {
                (ic::UNLOCK, tr!("Coffre chiffré. Le carnet (noms, adresses, comptes) est lisible."), p.muted)
            };
            ui.label(theme::icon(glyph, 12.0).color(color));
            ui.label(RichText::new(text).color(p.muted));
            if !sealed && ui.link(tr!("Protection du carnet")).clicked() {
                protect = true;
            }
        });
        ui.add_space(theme::SPACE_L);
        if let Some(rows) = st.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            st.rows = Some(rows);
            st.rx = None;
        }
        let mut unlock = false;
        let mut again = false;
        match &self.vault {
            None if !self.demo => {
                ui.label(tr!("Le coffre est verrouillé."));
                ui.add_space(theme::SPACE_M);
                unlock = theme::primary_button(ui, ic::UNLOCK, tr!("Ouvrir le coffre")).clicked();
                // Un bilan fait plus tôt ne reste pas affiché coffre fermé.
                st.rows = None;
                st.rx = None;
            }
            vault => {
                let mut open = None;
                if let Some(rows) = &st.rows {
                    ui.horizontal_wrapped(|ui| {
                        for (show, label) in Show::ALL {
                            let (n, label) = (rows.iter().filter(|r| show.keeps(r)).count(), hublot_core::lang::tr(label));
                            ui.selectable_value(&mut st.show, show, format!("{label} ({n})"));
                        }
                        if !self.demo && theme::icon_button(ui, ic::REFRESH, tr!("Refaire le bilan")).clicked() {
                            again = true;
                        }
                    });
                    ui.add_space(theme::SPACE_M);
                    if st.missing > 0 {
                        let text = trn!("{} fiche(s) sans mot de passe dans le coffre : pas de score.", st.missing);
                        ui.label(RichText::new(text).color(p.muted));
                        ui.add_space(theme::SPACE_S);
                    }
                    open = rows_ui(ui, p, rows, st.show);
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("Examen en cours…"));
                    });
                    again = st.rx.is_none();
                }
                if let (true, Some(v)) = (again, vault) {
                    let items = pwreport::collect(&self.db, v);
                    st.missing = pwreport::missing(&self.db, v);
                    let (tx, rx) = channel();
                    st.rx = Some(rx);
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(pwreport::analyze(&items, crate::backup_ui::now_unix()));
                        ctx.request_repaint();
                    });
                }
                match open {
                    Some((id, true)) => self.edit_account(id),
                    Some((id, false)) => self.edit(id),
                    None => {}
                }
            }
        }
        if protect {
            self.settings_page = crate::settings_ui::SettingsPage::Passwords;
            self.open_tab(Tab::Settings);
        }
        if unlock {
            self.ask_vault();
        }
    }
}

/// Tableau ; renvoie la ligne cliquée et si c'est un compte partagé.
fn rows_ui(ui: &mut egui::Ui, p: &Palette, rows: &[Row], show: Show) -> Option<(uuid::Uuid, bool)> {
    let shown: Vec<&Row> = rows.iter().filter(|r| show.keeps(r)).collect();
    if shown.is_empty() {
        let text = if rows.is_empty() { tr!("Le coffre ne contient aucun mot de passe.") } else { tr!("Rien à signaler ici.") };
        ui.label(RichText::new(text).color(p.muted));
        return None;
    }
    let mut open = None;
    let head = [
        (tr!("Fiche ou compte"), 0.26),
        (tr!("Dossier"), 0.24),
        (tr!("Score"), 0.16),
        (tr!("Temps pour le deviner"), 0.2),
        (tr!("Inchangé depuis"), 0.14),
    ];
    table_row(ui, p, &head.map(|(t, w)| (t, w, p.muted)), true);
    let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 100.0).max(240.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("report").max_height(height).auto_shrink([false, true]).show_rows(
            ui,
            28.0,
            shown.len(),
            |ui, range| {
                for r in &shown[range] {
                    let color = match r.level {
                        Level::Faible => p.danger,
                        Level::Moyen => p.warn,
                        Level::Fort => p.ok,
                    };
                    let folder = if r.shared { tr!("Compte partagé") } else { &r.folder };
                    let score = format!("{} · {}/4", r.level.label(), r.score);
                    let days = r.days.map(|d| trn!("{d} jour(s)", d = d)).unwrap_or_else(|| tr!("date inconnue").into());
                    let cells = [
                        (r.name.as_str(), 0.26, p.text),
                        (folder, 0.24, p.muted),
                        (&score, 0.16, color),
                        (&r.crack_time, 0.2, p.muted),
                        (&days, 0.14, if r.old() { p.warn } else { p.muted }),
                    ];
                    let resp = table_row(ui, p, &cells, false).on_hover_text(hublot_core::lang::tr(pwcheck::CRITERIA));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        open = Some((r.id, r.shared));
                    }
                }
            },
        );
    });
    ui.add_space(theme::SPACE_M);
    let tip = tr!("Clique une ligne pour changer le mot de passe. Le score juge chaque mot de passe pour lui-même. \
               La durée part du dernier changement fait dans Hublot, ou de l'arrivée de la fiche ici.");
    ui.label(RichText::new(tip).small().color(p.muted));
    open
}
