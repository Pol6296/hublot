//! Import (Remote Desktop Manager .rdm/.xml, mRemoteNG, CSV, JSON) : lecture en tâche de
//! fond, aperçu (arborescence, doublons, non reconnues), choix, puis rapport.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::import::{self, DupPolicy, ImportResult, Report};
use hublot_core::{Database, Vault};

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic, Palette};

type Parsed = Arc<Mutex<Option<Result<ImportResult, String>>>>;

pub struct ImportState {
    pub path: PathBuf,
    parsed: Parsed,
    pub result: Option<ImportResult>,
    pub error: Option<String>,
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
            let r = import::parse_file(&p).map_err(|e| format!("{e:#}"));
            *out.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        Self {
            path,
            parsed,
            result: None,
            error: None,
            include: Vec::new(),
            dups: Default::default(),
            policy: DupPolicy::Skip,
            prefix: String::new(),
            report: None,
            encrypted: 0,
        }
    }

    pub fn file_name(&self) -> String {
        self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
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
            Err(e) => self.error = Some(e),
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

pub const EXPORT_HELP: &str =
    "Dans Remote Desktop Manager : Fichier › Exporter › Exporter toutes les entrées, au format .rdm (XML) ou CSV.";

/// Où trouver le fichier de mRemoteNG.
const MREMOTENG_HELP: &str = "Depuis mRemoteNG : prends directement confCons.xml, dans %APPDATA%\\mRemoteNG.";

/// Demande le fichier à importer ; `None` si annulé.
pub fn pick_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Importer des connexions")
        .add_filter("Remote Desktop Manager, mRemoteNG, CSV, export Hublot, fichier .rdp", &["rdm", "xml", "csv", "json", "rdp"])
        .pick_file()
}

/// Carte chiffre + libellé. Taille connue d'avance : la rangée passe à la
/// ligne au lieu de déborder quand la fenêtre est étroite.
fn stat(ui: &mut egui::Ui, p: &Palette, value: usize, label: &str, color: egui::Color32) {
    let label = hublot_core::accord!("{value} {label}");
    let label = label.split_once(' ').map_or("", |(_, l)| l);
    let painter = ui.painter();
    let number = painter.layout_no_wrap(value.to_string(), egui::FontId::new(22.0, theme::semibold()), color);
    let text = painter.layout_no_wrap(label.to_owned(), egui::FontId::proportional(11.5), p.muted);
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
    egui::CollapsingHeader::new(RichText::new(format!("Réglages non repris  ·  {}", res.dropped.len())).color(p.muted))
        .id_salt("import-dropped")
        .show(ui, |ui| {
            for (what, n) in &res.dropped {
                ui.label(RichText::new(hublot_core::accord!("{what} : {n} connexion(s)")).color(p.muted));
            }
        });
    ui.add_space(theme::SPACE_M);
}

impl HublotApp {
    /// Choisit un fichier puis ouvre l'onglet d'aperçu.
    pub fn start_import(&mut self) {
        if self.demo {
            self.toasts.info("Import désactivé en mode démo");
            return;
        }
        let Some(path) = pick_file() else { return };
        let ctx = self.ctx.clone();
        self.open_tab(Tab::Import(Box::new(ImportState::start(&ctx, path))));
    }

    pub fn import_ui(&mut self, ui: &mut egui::Ui, p: &Palette, tab_index: usize) {
        let vault_open = self.vault.is_some();
        let Some(Tab::Import(st)) = self.tabs.get_mut(tab_index) else { return };
        st.poll();
        let mut run = false;
        let mut ask_vault = false;
        let mut close = false;

        ui.label(RichText::new("Importer des connexions").heading());
        ui.label(RichText::new(st.file_name()).monospace().size(12.0).color(p.muted)).on_hover_text(st.path.display().to_string());
        ui.add_space(theme::SPACE_L);

        if let Some(e) = &st.error {
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::WARNING, 16.0).color(p.danger));
                theme::error_text(ui, e);
            });
            ui.add_space(8.0);
            ui.label(RichText::new(EXPORT_HELP).color(p.muted));
            ui.label(RichText::new(MREMOTENG_HELP).color(p.muted));
            return;
        }
        let Some(res) = &st.result else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Lecture du fichier…");
            });
            return;
        };

        if let Some(r) = &st.report {
            ui.horizontal(|ui| {
                ui.label(theme::icon(ic::CHECK, 18.0).color(p.ok));
                ui.label(RichText::new("Import terminé").size(18.0).family(theme::semibold()));
            });
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                stat(ui, p, r.added, "ajoutée(s)", p.ok);
                stat(ui, p, r.merged, "complétée(s)", p.text);
                stat(ui, p, r.skipped, "doublon(s) ignoré(s)", p.muted);
                stat(ui, p, r.passwords, "mot(s) de passe au coffre", p.ok);
                if r.passwords_skipped > 0 {
                    stat(ui, p, r.passwords_skipped, "mot(s) de passe non importé(s)", p.warn);
                }
            });
            let encrypted = st.encrypted;
            ui.add_space(theme::SPACE_L);
            dropped_ui(ui, p, res);
            if encrypted > 0 && res.mremoteng {
                ui.label(
                    RichText::new(hublot_core::accord!(
                        "{encrypted} mot(s) de passe chiffré(s) par mRemoteNG : Hublot ne sait pas (le|les) lire. Saisis tes mots de passe dans les fiches, ou dans un compte partagé."
                    ))
                    .color(p.warn),
                );
                ui.add_space(theme::SPACE_M);
            } else if encrypted > 0 {
                ui.label(
                    RichText::new(hublot_core::accord!("{encrypted} mot(s) de passe chiffré(s) par RDM dans ce fichier : non importé(s)."))
                        .color(p.warn),
                );
                ui.add_space(theme::SPACE_M);
                if theme::primary_button(ui, ic::KEY, "Récupérer les mots de passe depuis RDM").clicked() {
                    self.ask_rdm();
                }
                ui.add_space(theme::SPACE_M);
            }
            if theme::icon_button(ui, ic::CLOSE, "Fermer").clicked() {
                self.close_tab(tab_index);
            }
            return;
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
            stat(ui, p, selected.len(), "connexion(s) cochée(s)", p.text);
            stat(ui, p, folders.len(), "dossier(s)", p.text);
            stat(ui, p, n_pw, "mot(s) de passe en clair", p.ok);
            stat(ui, p, n_dup, "doublon(s)", if n_dup > 0 { p.warn } else { p.muted });
            if n_enc > 0 {
                stat(ui, p, n_enc, "mot(s) de passe chiffré(s)", p.warn);
            }
            if n_remote > 0 {
                stat(ui, p, n_remote, "avec programme distant ou passerelle", p.warn);
            }
            if !res.unsupported.is_empty() {
                stat(ui, p, res.unsupported.len(), "non reconnue(s)", p.muted);
            }
        });
        ui.add_space(theme::SPACE_L);

        // Options.
        egui::Grid::new("import-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Doublons");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.policy, DupPolicy::Skip, "Ignorer");
                ui.selectable_value(&mut st.policy, DupPolicy::Merge, "Compléter la fiche existante");
                ui.selectable_value(&mut st.policy, DupPolicy::Duplicate, "Importer quand même");
            });
            ui.end_row();
            ui.label("Ranger dans");
            ui.add(
                egui::TextEdit::singleline(&mut st.prefix)
                    .hint_text("dossiers d'origine (ex. RDM pour tout regrouper)")
                    .desired_width(320.0),
            );
            ui.end_row();
        });
        if n_enc > 0 {
            ui.add_space(theme::SPACE_M);
            let text = if res.mremoteng {
                hublot_core::accord!("{n_enc} mot(s) de passe chiffré(s) par mRemoteNG : Hublot ne sait pas (le|les) lire, (il ne sera pas importé|ils ne seront pas importés).")
            } else {
                hublot_core::accord!("{n_enc} mot(s) de passe chiffré(s) par RDM : ce fichier ne permet pas de (le|les) lire. Après l'import, Hublot pourra (le|les) récupérer directement dans RDM.")
            };
            ui.label(RichText::new(text).small().color(p.warn));
        }
        if !res.dropped.is_empty() {
            ui.add_space(theme::SPACE_M);
            dropped_ui(ui, p, res);
        }
        if n_pw > 0 && !vault_open {
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::icon(ic::LOCK, 13.0).color(p.warn));
                ui.label(RichText::new("Le coffre est fermé : sans lui, les mots de passe ne seront pas importés.").color(p.warn));
                if ui.link("Ouvrir le coffre").clicked() {
                    ask_vault = true;
                }
            });
        }
        ui.add_space(theme::SPACE_L);
        ui.horizontal(|ui| {
            // Un doublon ignoré n'est pas importé, même coché.
            let n = selected.len() - if st.policy == DupPolicy::Skip { n_dup } else { 0 };
            let label = hublot_core::accord!("Importer {n} connexion(s)");
            if ui.add_enabled_ui(n > 0, |ui| theme::primary_button(ui, ic::IMPORT, &label)).inner.clicked() {
                run = true;
            }
            if ui.button("Annuler").clicked() {
                close = true;
            }
            ui.add_space(theme::SPACE_ML);
            if ui.small_button("Tout cocher").clicked() {
                st.include.iter_mut().for_each(|b| *b = true);
            }
            if ui.small_button("Décocher les doublons").clicked() {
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
                ("", "") => "(racine)".to_string(),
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
                            ui.checkbox(&mut st.include[i], "");
                            let c = theme::protocol_color(p, it.entry.protocol);
                            ui.label(theme::icon(theme::protocol_icon(it.entry.protocol), 12.0).color(c));
                            ui.label(&it.entry.name);
                            ui.label(RichText::new(&it.entry.host).monospace().size(12.0).color(p.muted));
                            if it.password.is_some() {
                                ui.label(theme::icon(ic::KEY, 11.0).color(p.ok))
                                    .on_hover_text("Mot de passe en clair : ira dans le coffre");
                            } else if it.encrypted_password {
                                ui.label(theme::icon(ic::KEY, 11.0).color(p.warn)).on_hover_text(if res.mremoteng {
                                    "Mot de passe chiffré par mRemoteNG : à ressaisir"
                                } else {
                                    "Mot de passe chiffré par RDM : à récupérer dans RDM après l'import"
                                });
                            }
                            if dups[i] {
                                ui.label(RichText::new("déjà présente").small().color(p.warn));
                            }
                        });
                    }
                });
        }
        if !res.unsupported.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("Non reconnues  ·  {}", res.unsupported.len())).color(p.muted))
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Ces entrées (identifiants, documents…) n'ont pas d'équivalent dans Hublot et seront ignorées.")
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

    fn run_import(&mut self, tab_index: usize) {
        let Some(Tab::Import(st)) = self.tabs.get_mut(tab_index) else { return };
        match st.apply(&mut self.db, self.vault.as_mut()) {
            Ok(n) => {
                self.save();
                self.toasts.ok(hublot_core::accord!("{n} connexion(s) importée(s)"));
            }
            Err(e) => self.toasts.error(format!("Import interrompu : {e:#}")),
        }
    }
}
