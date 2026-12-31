//! Import (Remote Desktop Manager .rdm/.xml, mRemoteNG, CSV, JSON) : lecture en tâche de
//! fond, aperçu (arborescence, doublons, non reconnues), choix, puis rapport.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::import::{self, BadFile, DupPolicy, ImportResult, Report};
use hublot_core::{msg, tr, trn, Database, Vault};

use crate::app::{HublotApp, Tab};
use crate::rdm_steps::{self, StepAct};
use crate::theme::{self, ic, Palette};

type Parsed = Arc<Mutex<Option<Result<ImportResult, (String, Option<BadFile>)>>>>;

#[derive(Default)]
pub struct ImportState {
    /// `None` : consignes affichées, fichier pas encore choisi.
    pub path: Option<PathBuf>,
    parsed: Parsed,
    pub result: Option<ImportResult>,
    pub error: Option<String>,
    /// Cause reconnue de `error`.
    pub bad: Option<BadFile>,
    /// Une case par entrée lue : importer ou non.
    include: Vec<bool>,
    /// Déjà présentes dans le carnet, et taille du carnet lors du calcul.
    dups: (usize, Vec<bool>),
    policy: DupPolicy,
    /// Dossier parent facultatif (ex. « RDM ») pour ranger l'import à part.
    prefix: String,
    pub report: Option<Report>,
    /// Fiches importées dont le mot de passe est resté chiffré dans le fichier.
    encrypted: usize,
}

impl ImportState {
    pub fn start(ctx: &egui::Context, path: PathBuf) -> Self {
        let parsed: Parsed = Arc::new(Mutex::new(None));
        let (out, p, ctx) = (parsed.clone(), path.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = import::parse_file(&p).map_err(|e| (format!("{e:#}"), e.downcast_ref().copied()));
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        Self { path: Some(path), parsed, ..Default::default() }
    }

    /// Fichier déjà lu, pour les captures et l'audit.
    pub fn parsed(name: PathBuf, text: &str) -> Self {
        let r = import::parse_rdm_xml(text).map_err(|e| (format!("{e:#}"), e.downcast_ref().copied()));
        Self { path: Some(name), parsed: Arc::new(Mutex::new(Some(r))), ..Default::default() }
    }

    pub fn file_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn poll(&mut self) {
        if self.result.is_some() || self.error.is_some() {
            return;
        }
        let Some(r) = self.parsed.lock().unwrap().take() else { return };
        match r {
            Ok(res) => {
                self.include = vec![true; res.items.len()];
                self.result = Some(res);
            }
            Err((e, bad)) => (self.error, self.bad) = (Some(e), bad),
        }
    }

    /// Importe les entrées cochées ; rend le nombre de fiches ajoutées ou complétées.
    pub fn apply(&mut self, db: &mut Database, vault: Option<&mut Vault>) -> anyhow::Result<usize> {
        let Some(res) = self.result.as_ref() else { return Ok(0) };
        let prefix = import::folder_path(&self.prefix);
        let items: Vec<_> = res
            .items
            .iter()
            .zip(&self.include)
            .filter(|(_, keep)| **keep)
            .map(|(it, _)| {
                let mut it = it.clone();
                if !prefix.is_empty() {
                    it.entry.folder = if it.entry.folder.is_empty() { prefix.clone() } else { format!("{prefix}/{}", it.entry.folder) };
                }
                it
            })
            .collect();
        self.encrypted = items.iter().filter(|i| i.encrypted_password).count();
        let report = import::apply(db, vault, items, self.policy)?;
        let n = report.added + report.merged;
        self.report = Some(report);
        Ok(n)
    }
}

/// Où trouver le fichier de mRemoteNG.
const MREMOTENG_HELP: &str = msg!("Depuis mRemoteNG : prends directement confCons.xml, dans %APPDATA%\\mRemoteNG.");

/// « X fiches importées, Y mots de passe à récupérer ».
pub fn summary(r: &Report) -> String {
    match r.to_recover {
        0 => trn!("{} fiche(s) importée(s)", r.added),
        n => trn!("{} fiche(s) importée(s), {} mot(s) de passe à récupérer", r.added, n),
    }
}

/// Avant l'import : ce que ce fichier dit, ou ne dit pas, des mots de passe.
pub fn password_notes(ui: &mut egui::Ui, p: &Palette, res: &ImportResult) {
    let note = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).color(p.warn));
    };
    let later = res.items.iter().filter(|i| i.in_rdm && i.password.is_none()).count();
    if res.items.is_empty() {
        note(ui, tr!("Aucune connexion que Hublot sache reprendre dans ce fichier.").into());
    } else if res.without_credentials {
        note(
            ui,
            tr!("Cet export a été fait sans les identifiants : il ne dit pas quelles fiches ont un mot de passe. Tu peux continuer : \
                 l'étape 3 demandera les mots de passe à RDM. Tu peux aussi refaire l'export en cochant « Inclure les identifiants ».")
            .into(),
        );
    } else if later > 0 {
        note(ui, trn!("{} mot(s) de passe illisible(s) dans ce fichier : à récupérer dans RDM à l'étape 3, juste après.", later));
    }
}

/// Après l'import : les mots de passe de mRemoteNG ne se récupèrent pas.
pub fn mremoteng_note(ui: &mut egui::Ui, p: &Palette, st: &ImportState) {
    if st.encrypted > 0 && st.result.as_ref().is_some_and(|r| r.mremoteng) {
        let text = trn!(
            "{} mot(s) de passe chiffré(s) par mRemoteNG : Hublot ne sait pas (le|les) lire. Saisis tes mots de passe dans les fiches, ou dans un compte partagé.",
            st.encrypted
        );
        ui.label(RichText::new(text).color(p.warn));
    }
}

/// Demande le fichier à importer ; `None` si annulé.
pub fn pick_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr!("Importer des connexions"))
        .add_filter(tr!("Remote Desktop Manager, mRemoteNG, CSV, export Hublot, fichier .rdp"), &["rdm", "xml", "csv", "json", "rdp"])
        .pick_file()
}

/// Carte chiffre + libellé. Taille connue d'avance : la rangée passe à la
/// ligne au lieu de déborder quand la fenêtre est étroite.
fn stat(ui: &mut egui::Ui, p: &Palette, value: usize, label: &str, color: egui::Color32) {
    let label = hublot_core::lang::agree(label, value);
    let painter = ui.painter();
    let number = painter.layout_no_wrap(value.to_string(), egui::FontId::new(22.0, theme::semibold()), color);
    let text = painter.layout_no_wrap(label, egui::FontId::proportional(11.5), p.muted);
    let size = egui::vec2(number.size().x.max(text.size().x).max(96.0) + 24.0, 62.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(8), p.surface, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    painter.galley(rect.min + egui::vec2(12.0, 8.0), number, color);
    painter.galley(egui::pos2(rect.min.x + 12.0, rect.max.y - 8.0 - text.size().y), text, p.muted);
}

/// Réglages du fichier que Hublot ne reprend pas.
fn dropped_ui(ui: &mut egui::Ui, p: &Palette, res: &ImportResult) {
    if res.dropped.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(RichText::new(tr!("Réglages non repris  ·  {}", res.dropped.len())).color(p.muted))
        .id_salt("import-dropped")
        .show(ui, |ui| {
            for (what, n) in &res.dropped {
                ui.label(RichText::new(trn!("{what} : {n} connexion(s)", what = what, n = n)).color(p.muted));
            }
        });
    ui.add_space(theme::SPACE_M);
}

impl HublotApp {
    /// Ouvre l'onglet d'import : les consignes d'abord, le fichier ensuite.
    pub fn start_import(&mut self) {
        self.open_tab(Tab::Import(Box::default()));
    }

    /// Bouton des étapes, dans l'onglet d'import.
    fn import_step(&mut self, tab_index: usize, act: StepAct) {
        match act {
            StepAct::PickFile => {
                if let Some(st) = self.pick_import() {
                    self.tabs[tab_index] = Tab::Import(Box::new(st));
                }
            }
            StepAct::Import => self.run_import(tab_index),
            _ => self.rdm_step(act),
        }
    }

    pub fn import_ui(&mut self, ui: &mut egui::Ui, p: &Palette, tab_index: usize) {
        let vault_open = self.vault.is_some();
        let progress = self.rdm_progress();
        let Some(Tab::Import(st)) = self.tabs.get_mut(tab_index) else { return };
        st.poll();
        let mut run = false;
        let mut ask_vault = false;
        let mut close = false;

        ui.label(RichText::new(tr!("Importer des connexions")).heading());
        if let Some(path) = st.path.as_ref().filter(|_| st.error.is_none()) {
            ui.label(RichText::new(st.file_name()).monospace().size(12.0).color(p.muted)).on_hover_text(path.display().to_string());
        }
        ui.add_space(theme::SPACE_L);

        // Pas encore de fichier lisible : les consignes, puis les autres origines.
        if st.path.is_none() || st.error.is_some() {
            let mut act = None;
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width().min(crate::settings_ui::PAGE_W));
                ui.label(RichText::new(tr!("Depuis Remote Desktop Manager")).size(16.0).family(theme::semibold()));
                ui.add_space(theme::SPACE_M);
                act = rdm_steps::steps_ui(ui, p, Some(st), progress);
                ui.separator();
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(tr!("Depuis un autre logiciel")).size(16.0).family(theme::semibold()));
                ui.label(RichText::new(hublot_core::lang::tr(MREMOTENG_HELP)).color(p.muted));
                ui.label(RichText::new(tr!("Hublot lit aussi un fichier CSV, un fichier .rdp et son propre export JSON.")).color(p.muted));
                ui.add_space(theme::SPACE_M);
                if theme::icon_button(ui, ic::FOLDER_OPEN, tr!("Choisir un fichier")).clicked() {
                    act = Some(StepAct::PickFile);
                }
            });
            if let Some(act) = act {
                self.import_step(tab_index, act);
            }
            return;
        }
        let Some(res) = &st.result else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!("Lecture du fichier…"));
            });
            return;
        };

        if let Some(r) = &st.report {
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::CHECK, 18.0).color(p.ok));
                ui.label(
                    RichText::new(if res.rdm { tr!("Import terminé").into() } else { summary(r) }).size(18.0).family(theme::semibold()),
                );
            });
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                stat(ui, p, r.added, msg!("ajoutée(s)"), p.ok);
                stat(ui, p, r.merged, msg!("complétée(s)"), p.text);
                stat(ui, p, r.skipped, msg!("doublon(s) ignoré(s)"), p.muted);
                stat(ui, p, r.passwords, msg!("mot(s) de passe au coffre"), p.ok);
                if r.passwords_skipped > 0 {
                    stat(ui, p, r.passwords_skipped, msg!("mot(s) de passe non importé(s)"), p.warn);
                }
            });
            ui.add_space(theme::SPACE_L);
            dropped_ui(ui, p, res);
            mremoteng_note(ui, p, st);
            let mut act = None;
            if res.rdm {
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width().min(crate::settings_ui::PAGE_W));
                    act = rdm_steps::steps_ui(ui, p, Some(st), progress);
                });
            }
            ui.add_space(theme::SPACE_M);
            if theme::icon_button(ui, ic::CLOSE, tr!("Fermer")).clicked() {
                self.close_tab(tab_index);
            } else if let Some(act) = act {
                self.import_step(tab_index, act);
            }
            return;
        }

        if res.rdm {
            ui.label(RichText::new(tr!("Étape 2 sur 3 : importer ce fichier. Les mots de passe viennent ensuite.")).strong());
            ui.add_space(theme::SPACE_M);
        }
        // Synthèse.
        let selected: Vec<usize> = (0..res.items.len()).filter(|i| st.include[*i]).collect();
        if st.dups.1.len() != res.items.len() || st.dups.0 != self.db.entries.len() {
            st.dups = (self.db.entries.len(), import::duplicates(&self.db, &res.items));
        }
        let dups = &st.dups.1;
        let n_dup = selected.iter().filter(|i| dups[**i]).count();
        let n_pw = selected.iter().filter(|i| res.items[**i].password.is_some()).count();
        let n_enc = selected.iter().filter(|i| res.items[**i].encrypted_password).count();
        // Fiches qui lancent un programme sur le serveur ou passent par une passerelle :
        // à vérifier si l'export ne vient pas de toi.
        let n_remote = selected
            .iter()
            .filter(|i| {
                let r = &res.items[**i].entry.rdp;
                !r.alternate_shell.trim().is_empty() || r.remote_app || !r.gateway_host.trim().is_empty()
            })
            .count();
        let mut folders: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, it) in res.items.iter().enumerate() {
            folders.entry(it.entry.folder.clone()).or_default().push(i);
        }
        ui.horizontal_wrapped(|ui| {
            stat(ui, p, selected.len(), msg!("connexion(s) cochée(s)"), p.text);
            stat(ui, p, folders.len(), msg!("dossier(s)"), p.text);
            stat(ui, p, n_pw, msg!("mot(s) de passe en clair"), p.ok);
            stat(ui, p, n_dup, msg!("doublon(s)"), if n_dup > 0 { p.warn } else { p.muted });
            if n_enc > 0 {
                stat(ui, p, n_enc, msg!("mot(s) de passe chiffré(s)"), p.warn);
            }
            if n_remote > 0 {
                stat(ui, p, n_remote, msg!("avec programme distant ou passerelle"), p.warn);
            }
            if !res.unsupported.is_empty() {
                stat(ui, p, res.unsupported.len(), msg!("non reconnue(s)"), p.muted);
            }
        });
        ui.add_space(theme::SPACE_L);

        // Options.
        let narrow = ui.available_width() < 640.0;
        egui::Grid::new("import-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(tr!("Doublons"));
            let across = if narrow { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.with_layout(across, |ui| {
                ui.selectable_value(&mut st.policy, DupPolicy::Skip, tr!("Ignorer"));
                ui.selectable_value(&mut st.policy, DupPolicy::Merge, tr!("Compléter la fiche existante"));
                ui.selectable_value(&mut st.policy, DupPolicy::Duplicate, tr!("Importer quand même"));
            });
            ui.end_row();
            ui.label(tr!("Ranger dans"));
            ui.add(
                egui::TextEdit::singleline(&mut st.prefix)
                    .hint_text(tr!("dossiers d'origine (ex. RDM pour tout regrouper)"))
                    .desired_width(320.0),
            );
            ui.end_row();
        });
        if n_enc > 0 && res.mremoteng {
            ui.add_space(theme::SPACE_M);
            let text = trn!(
                "{} mot(s) de passe chiffré(s) par mRemoteNG : Hublot ne sait pas (le|les) lire, (il ne sera pas importé|ils ne seront pas importés).",
                n_enc
            );
            ui.label(RichText::new(text).small().color(p.warn));
        } else if res.rdm {
            ui.add_space(theme::SPACE_M);
            password_notes(ui, p, res);
        }
        if !res.dropped.is_empty() {
            ui.add_space(theme::SPACE_M);
            dropped_ui(ui, p, res);
        }
        if n_pw > 0 && !vault_open {
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::icon(ic::LOCK, 13.0).color(p.warn));
                ui.label(RichText::new(tr!("Le coffre est fermé : sans lui, les mots de passe ne seront pas importés.")).color(p.warn));
                if ui.link(tr!("Ouvrir le coffre")).clicked() {
                    ask_vault = true;
                }
            });
        }
        ui.add_space(theme::SPACE_L);
        ui.horizontal(|ui| {
            // Un doublon ignoré n'est pas importé, même coché.
            let n = selected.len() - if st.policy == DupPolicy::Skip { n_dup } else { 0 };
            let label = trn!("Importer {n} connexion(s)", n = n);
            if ui.add_enabled_ui(n > 0, |ui| theme::primary_button(ui, ic::IMPORT, &label)).inner.clicked() {
                run = true;
            }
            if ui.button(tr!("Annuler")).clicked() {
                close = true;
            }
            ui.add_space(theme::SPACE_ML);
            if ui.small_button(tr!("Tout cocher")).clicked() {
                st.include.iter_mut().for_each(|b| *b = true);
            }
            if ui.small_button(tr!("Décocher les doublons")).clicked() {
                for (i, d) in dups.iter().enumerate() {
                    if *d {
                        st.include[i] = false;
                    }
                }
            }
        });
        ui.add_space(theme::SPACE_L);

        // Aperçu par dossier.
        for (folder, idx) in &folders {
            let shown = match (st.prefix.trim(), folder.as_str()) {
                ("", "") => tr!("(racine)").to_string(),
                ("", f) => f.to_string(),
                (pre, "") => pre.to_string(),
                (pre, f) => format!("{pre}/{f}"),
            };
            egui::CollapsingHeader::new(RichText::new(format!("{shown}  ·  {}", idx.len())).strong())
                .id_salt(("import-folder", folder.as_str()))
                .default_open(folders.len() <= 12)
                .show(ui, |ui| {
                    for &i in idx {
                        let it = &res.items[i];
                        ui.horizontal(|ui| {
                            let check = ui.checkbox(&mut st.include[i], "");
                            check.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, st.include[i], &it.entry.name));
                            let c = theme::protocol_color(p, it.entry.protocol);
                            ui.label(theme::icon(theme::protocol_icon(it.entry.protocol), 12.0).color(c));
                            ui.label(&it.entry.name);
                            ui.label(RichText::new(&it.entry.host).monospace().size(12.0).color(p.muted));
                            if it.password.is_some() {
                                ui.label(theme::icon(ic::KEY, 11.0).color(p.ok))
                                    .on_hover_text(tr!("Mot de passe en clair : ira dans le coffre"));
                            } else if it.encrypted_password {
                                ui.label(theme::icon(ic::KEY, 11.0).color(p.warn)).on_hover_text(if res.mremoteng {
                                    tr!("Mot de passe chiffré par mRemoteNG : à ressaisir")
                                } else {
                                    tr!("Mot de passe chiffré par RDM : à récupérer à l'étape 3, après l'import")
                                });
                            }
                            if dups[i] {
                                ui.label(RichText::new(tr!("déjà présente")).small().color(p.warn));
                            }
                        });
                    }
                });
        }
        if !res.unsupported.is_empty() {
            egui::CollapsingHeader::new(RichText::new(tr!("Non reconnues  ·  {}", res.unsupported.len())).color(p.muted))
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(tr!("Ces entrées (identifiants, documents…) n'ont pas d'équivalent dans Hublot et seront ignorées."))
                            .small()
                            .color(p.muted),
                    );
                    for u in &res.unsupported {
                        ui.label(RichText::new(u).color(p.muted));
                    }
                });
        }

        if ask_vault {
            self.ask_vault();
        }
        if close {
            self.close_tab(tab_index);
        }
        if run {
            self.run_import(tab_index);
        }
    }

    pub(crate) fn run_import(&mut self, tab_index: usize) {
        let Some(Tab::Import(st)) = self.tabs.get_mut(tab_index) else { return };
        match st.apply(&mut self.db, self.vault.as_mut()) {
            Ok(n) => {
                self.save();
                self.toasts.ok(trn!("{n} connexion(s) importée(s)", n = n));
            }
            Err(e) => self.toasts.error(tr!("Import interrompu : {e}", e = format_args!("{e:#}"))),
        }
    }
}
