//! Import (Remote Desktop Manager .rdm/.xml, mRemoteNG, KeePass, CSV, JSON) : lecture en tâche de
//! fond, aperçu (arborescence, doublons, non reconnues), choix, puis rapport.
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Context;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::import::{self, keepass, BadFile, DupPolicy, ImportResult, Report};
use hublot_core::{msg, tr, trn, Database, Protocol, Vault};
use zeroize::{Zeroize, Zeroizing};

use crate::app::{HublotApp, Tab};
use crate::rdm_steps::{self, StepAct};
use crate::theme::{self, ic, Palette};

type Parsed = Arc<Mutex<Option<Result<ImportResult, (String, Option<BadFile>)>>>>;

/// Base KeePass choisie : elle ne s'ouvre qu'avec sa clé, demandée dans l'onglet.
#[derive(Default)]
struct Locked {
    password: Zeroizing<String>,
    key_file: Option<PathBuf>,
    error: Option<String>,
    /// La saisie a déjà été mise dans le champ : elle n'y revient qu'après une erreur.
    focused: bool,
    job: Option<Job>,
}

/// Ouverture en cours dans un fil à part.
struct Job {
    cancel: Arc<AtomicBool>,
    out: Arc<Mutex<Option<Result<ImportResult, String>>>>,
}

/// Annulée, ou onglet fermé : le calcul s'arrête et son résultat est jeté.
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn read_file(path: &Path) -> anyhow::Result<Zeroizing<Vec<u8>>> {
    let why = || tr!("lecture de {}", path.display());
    let file = std::fs::File::open(path).with_context(why)?;
    let size = file.metadata().with_context(why)?.len();
    if size > keepass::MAX_FILE as u64 {
        anyhow::bail!(tr!("{} dépasse 256 Mo : Hublot ne l'ouvre pas.", path.display()));
    }
    // Taille réservée d'avance : un fichier-clé ne laisse pas de copie derrière lui.
    let mut data = Zeroizing::new(Vec::with_capacity(size as usize + 1));
    file.take(keepass::MAX_FILE as u64 + 1).read_to_end(&mut data).with_context(why)?;
    Ok(data)
}

impl Locked {
    fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        // Champ vide avec un fichier-clé : pas de mot de passe. Sans fichier-clé : un mot de passe vide.
        let password = Some(self.password.clone()).filter(|p| !p.is_empty() || self.key_file.is_none());
        let key_file = self.key_file.clone();
        let job = Job { cancel: Arc::default(), out: Arc::default() };
        let (cancel, out, ctx) = (job.cancel.clone(), job.out.clone(), ctx.clone());
        std::thread::spawn(move || {
            let read = || -> anyhow::Result<ImportResult> {
                let key = key_file.as_deref().map(read_file).transpose()?;
                let data = read_file(&path)?;
                Ok(keepass::read(&data, password.as_ref().map(|p| p.as_str()), key.as_ref().map(|k| &k[..]), &cancel)?)
            };
            *out.lock().unwrap() = Some(read().map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
        (self.error, self.job) = (None, Some(job));
    }

    /// La base une fois ouverte ; une erreur reste affichée ici.
    fn poll(&mut self) -> Option<ImportResult> {
        let done = self.job.as_ref()?.out.lock().unwrap().take()?;
        self.job = None;
        match done {
            Ok(res) => return Some(res),
            Err(e) => {
                self.error = Some(e);
                self.password.zeroize();
                self.focused = false;
            }
        }
        None
    }

    /// Demande le mot de passe et le fichier-clé. Rend vrai pour choisir un autre fichier.
    fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, path: &Path) -> bool {
        let mut other = false;
        let busy = self.job.is_some();
        ui.label(RichText::new(tr!("Ouvrir cette base KeePass")).size(16.0).family(theme::semibold()));
        ui.label(RichText::new(tr!("Donne ce qui l'ouvre dans KeePass. Hublot s'en sert une fois et ne le garde pas.")).color(p.muted));
        ui.add_space(theme::SPACE_M);
        let mut go = false;
        ui.add_enabled_ui(!busy, |ui| {
            let label = ui.label(tr!("Mot de passe de la base"));
            let field = egui::TextEdit::singleline(&mut *self.password).password(true).desired_width(320.0);
            let field = ui.add(field).labelled_by(label.id);
            if !busy && !std::mem::replace(&mut self.focused, true) {
                field.request_focus();
            }
            go = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("Fichier-clé, si ta base en a un"));
            ui.horizontal_wrapped(|ui| {
                if let Some(key) = &self.key_file {
                    let name = key.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    ui.label(RichText::new(name).monospace().size(12.0)).on_hover_text(key.display().to_string());
                    if ui.button(tr!("Retirer le fichier-clé")).clicked() {
                        self.key_file = None;
                    }
                } else if theme::icon_button(ui, ic::KEY, tr!("Choisir le fichier-clé")).clicked() {
                    self.key_file = rfd::FileDialog::new().set_title(tr!("Fichier-clé de la base KeePass")).pick_file();
                }
            });
        });
        ui.add_space(theme::SPACE_M);
        if let Some(e) = &self.error {
            theme::error_text(ui, e);
            ui.add_space(theme::SPACE_M);
        }
        if busy {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(tr!("Ouverture de la base… Selon ses réglages, cela peut prendre un moment."));
            });
            ui.add_space(theme::SPACE_M);
            if ui.button(tr!("Annuler")).clicked() {
                self.job = None;
            }
            return false;
        }
        ui.horizontal_wrapped(|ui| {
            go |= theme::primary_button(ui, ic::LOCK, tr!("Ouvrir la base")).clicked();
            other = theme::icon_button(ui, ic::FOLDER_OPEN, tr!("Choisir un autre fichier")).clicked();
        });
        if go {
            self.open(ui.ctx(), path.to_path_buf());
        }
        other
    }
}

#[derive(Default)]
pub struct ImportState {
    /// `None` : consignes affichées, fichier pas encore choisi.
    pub path: Option<PathBuf>,
    parsed: Parsed,
    /// Base KeePass pas encore ouverte.
    locked: Option<Locked>,
    pub result: Option<ImportResult>,
    pub error: Option<String>,
    /// Cause reconnue de `error`.
    pub bad: Option<BadFile>,
    /// Une case par entrée lue : importer ou non.
    include: Vec<bool>,
    /// Déjà présentes dans le carnet, et taille du carnet lors du calcul.
    dups: (usize, Vec<bool>),
    policy: DupPolicy,
    /// Type choisi pour les adresses qui ne le disent pas.
    kind: Option<Protocol>,
    /// Dossier parent facultatif (ex. « RDM ») pour ranger l'import à part.
    prefix: String,
    pub report: Option<Report>,
    /// Fiches importées dont le mot de passe est resté chiffré dans le fichier.
    encrypted: usize,
}

impl ImportState {
    /// Fichier lu, fiches à cocher.
    pub fn choosing(&self) -> bool {
        self.result.is_some() && self.error.is_none() && self.report.is_none()
    }

    pub fn start(ctx: &egui::Context, path: PathBuf) -> Self {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("kdbx")) {
            return Self { path: Some(path), locked: Some(Locked::default()), ..Default::default() };
        }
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
        // Les étapes de RDM n'ont pas de quoi ouvrir une base : l'onglet d'import s'en charge avant d'arriver ici.
        if self.locked.take().is_some() {
            self.error = Some(tr!("une base KeePass s'ouvre depuis le menu, « Importer des connexions »").into());
        }
        if self.result.is_some() || self.error.is_some() {
            return;
        }
        let Some(r) = self.parsed.lock().unwrap().take() else { return };
        match r {
            Ok(res) => self.loaded(res),
            Err((e, bad)) => (self.error, self.bad) = (Some(e), bad),
        }
    }

    fn loaded(&mut self, res: ImportResult) {
        self.include = vec![true; res.items.len()];
        self.result = Some(res);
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

/// Ce qui reste dans la base KeePass, compté.
fn keepass_note(ui: &mut egui::Ui, p: &Palette, res: &ImportResult) {
    let Some(k) = res.keepass else { return };
    let parts = [
        (k.recycled, trn!("{} entrée(s) de la corbeille", k.recycled)),
        (k.history, trn!("{} ancienne(s) version(s)", k.history)),
        (k.attachments, trn!("{} pièce(s) jointe(s)", k.attachments)),
        (k.fields, trn!("{} champ(s) personnalisé(s)", k.fields)),
        (k.notes, trn!("{} note(s) protégée(s)", k.notes)),
    ];
    let parts: Vec<String> = parts.into_iter().filter(|(n, _)| *n > 0).map(|(_, text)| text).collect();
    if !parts.is_empty() {
        ui.label(RichText::new(tr!("Non importé : {}.", parts.join(", "))).color(p.muted));
        ui.add_space(theme::SPACE_M);
    }
}

/// Où trouver la base de KeePass.
const KEEPASS_HELP: &str = msg!("Depuis KeePass ou KeePassXC : prends directement ta base .kdbx. Hublot demande son mot de passe.");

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
        .add_filter(
            tr!("Remote Desktop Manager, mRemoteNG, KeePass, CSV, export Hublot, fichier .rdp"),
            &["rdm", "xml", "kdbx", "csv", "json", "rdp"],
        )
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
        if let Some(res) = st.locked.as_mut().and_then(Locked::poll) {
            st.locked = None;
            st.loaded(res);
        }
        if st.locked.is_none() {
            st.poll();
        }
        let mut run = false;
        let mut ask_vault = false;
        let mut close = false;

        ui.label(RichText::new(tr!("Importer des connexions")).heading());
        if let Some(path) = st.path.as_ref().filter(|_| st.error.is_none()) {
            ui.label(RichText::new(st.file_name()).monospace().size(12.0).color(p.muted)).on_hover_text(path.display().to_string());
        }
        ui.add_space(theme::SPACE_L);

        if let (Some(locked), Some(path)) = (&mut st.locked, &st.path) {
            if locked.ui(ui, p, path) {
                self.import_step(tab_index, StepAct::PickFile);
            }
            return;
        }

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
                ui.label(RichText::new(hublot_core::lang::tr(KEEPASS_HELP)).color(p.muted));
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
            keepass_note(ui, p, res);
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
            stat(ui, p, n_pw, if res.keepass.is_some() { msg!("mot(s) de passe") } else { msg!("mot(s) de passe en clair") }, p.ok);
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
        let mut kind = st.kind;
        // Entrées cochées dont le type reste à choisir.
        let waiting: BTreeSet<usize> = res.untyped.iter().map(|(i, _)| *i).filter(|i| st.kind.is_none() && st.include[*i]).collect();
        egui::Grid::new("import-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label(tr!("Doublons"));
            let across = if narrow { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.with_layout(across, |ui| {
                ui.selectable_value(&mut st.policy, DupPolicy::Skip, tr!("Ignorer"));
                ui.selectable_value(&mut st.policy, DupPolicy::Merge, tr!("Compléter la fiche existante"));
                ui.selectable_value(&mut st.policy, DupPolicy::Duplicate, tr!("Importer quand même"));
            });
            ui.end_row();
            if !res.untyped.is_empty() {
                ui.label(tr!("Type à donner"));
                ui.with_layout(across, |ui| {
                    for proto in Protocol::ALL.into_iter().filter(|x| !matches!(x, Protocol::OpenVpn | Protocol::Serial)) {
                        ui.selectable_value(&mut kind, Some(proto), proto.label());
                    }
                });
                ui.end_row();
            }
            ui.label(tr!("Ranger dans"));
            ui.add(
                egui::TextEdit::singleline(&mut st.prefix)
                    .hint_text(tr!("dossiers d'origine (ex. RDM pour tout regrouper)"))
                    .desired_width(320.0),
            );
            ui.end_row();
        });
        if !res.untyped.is_empty() {
            ui.add_space(theme::SPACE_M);
            let text = trn!(
                "{} adresse(s) ne (dit|disent) pas (son|leur) type de connexion : choisis-en un pour (elle|toutes).",
                res.untyped.len()
            );
            ui.label(RichText::new(text).color(if waiting.is_empty() { p.muted } else { p.warn }));
        }
        if res.keepass.is_some_and(|k| k != Default::default()) {
            ui.add_space(theme::SPACE_M);
            keepass_note(ui, p, res);
        }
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
        ui.horizontal_wrapped(|ui| {
            // Un doublon ignoré n'est pas importé, même coché.
            let n = selected.len() - if st.policy == DupPolicy::Skip { n_dup } else { 0 };
            let label = trn!("Importer {n} connexion(s)", n = n);
            if ui.add_enabled_ui(n > 0 && waiting.is_empty(), |ui| theme::primary_button(ui, ic::IMPORT, &label)).inner.clicked() {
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
                            if waiting.contains(&i) {
                                ui.label(RichText::new(tr!("type à choisir")).small().color(p.warn));
                            } else {
                                let c = theme::protocol_color(p, it.entry.protocol);
                                ui.label(theme::icon(theme::protocol_icon(it.entry.protocol), 12.0).color(c));
                            }
                            ui.label(&it.entry.name);
                            ui.label(RichText::new(&it.entry.host).monospace().size(12.0).color(p.muted));
                            if it.password.is_some() {
                                ui.label(theme::icon(ic::KEY, 11.0).color(p.ok)).on_hover_text(if res.keepass.is_some() {
                                    tr!("Mot de passe : ira dans le coffre")
                                } else {
                                    tr!("Mot de passe en clair : ira dans le coffre")
                                });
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

        if let (true, Some(proto), Some(res)) = (kind != st.kind, kind, &mut st.result) {
            res.set_untyped(proto);
            st.kind = kind;
            // Le type compte pour reconnaître un doublon.
            st.dups = Default::default();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{click, drawn_app, step, texts, vault};
    use std::time::{Duration, Instant};

    const KEY: &str = "clé fictive";
    /// Base KDBX 4 fictive, écrite en Python : « Bastion » en ssh://, « Routeur » sans type, un champ personnalisé.
    const BASE: &str = "\
        A9mimmf7S7UAAAQAAhAAAADWA4ori29MtaUkM5ox27WaAwQAAAABAAAABCAAAACXEjFcjy8AklsKoCmk/HZMgqGfqABHIRIZKIaMGfv+ygcMAAAACrMGgjA1\
        Zhu426IcC4sAAAAAAUIFAAAAJFVVSUQQAAAAnimLGVbbR3OyPfw+xvCh5kIBAAAAUyAAAABpEQzvv+oBjf755Gat/BgXT4VTmuKBcRglwcGGy0SDhAQBAAAA\
        UAQAAAACAAAABQEAAABNCAAAAAAAAQAAAAAABQEAAABJCAAAAAIAAAAAAAAABAEAAABWBAAAABMAAAAAAAQAAAANCg0K/I+sdteZFsne3JV/pTam2RbMiN8r\
        6zvGy2RC7PtRT4te1gT42uOE37aAoKEAKyzIHUAhAxDp4U/pAPzkdAl0Wmby4qe956JYxmXu2ViHYL9TC+7kaK4fhUjmQkfNXXMaLAEAAP4rG2hpPs2IB3bS\
        7SkxmjMeS9BI2taDhC0lu6I1q5cC3afWIuOKlnXmUG34u+e3PyoxdcByID3pbABbKawVt6MmTv32afadA9LR5EIrcSc8kxs8l+mkaEjwbkVsyxIfaAyCSrUM\
        02R7khP0imMNyYMINFkj/JtfWjVWFTiRxS2q+kt1V8WU0A86QtqnuXTZ4ytlx5NdWHz2K0hYJcTXx2vegtPvVWHahLsR/5/pYAOxQmWAq2T2RP5E5aDksSZ0\
        lyeQZUOR5nzbStpuK60Wfh1s+EiKoQGQmOij6vfoIbkIsayIut0OiGlJ/veYTmf+y+Be2crKLca+9em/IkZBjwrbtRWLxC6aKH04fSHJDyEzweyjBPZfYJom\
        5aUi14ZvTmih93Gywlnlkt7cObwXbEAak1YEn7hyhZiMQrkbKaVbM9UoRQkdDGrQ3vouFgAAAByy7SX1E+0gJToslEWx32gaCpL/JsgsK7+w0U3crALmsIHx\
        rKdEzoB8Ts2wKuTmLhAFgBmcPgAAAAA=";
    /// En-tête valide, avec un milliard de tours d'AES-KDF : bien plus long que l'essai.
    const SLOW: &str = "\
        A9mimmf7S7UAAAQAAhAAAADWA4ori29MtaUkM5ox27WaAwQAAAABAAAABCAAAACXEjFcjy8AklsKoCmk/HZMgqGfqABHIRIZKIaMGfv+ygcMAAAACrMGgjA1\
        Zhu426IcC10AAAAAAUIFAAAAJFVVSUQQAAAAydnzmmKKRGC/dA0IwYpP6kIBAAAAUyAAAABpEQzvv+oBjf755Gat/BgXT4VTmuKBcRglwcGGy0SDhAUBAAAA\
        UggAAAAAypo7AAAAAAAABAAAAA0KDQoAhWhXpNT0zrWfatSqSACl/yXVwmThgAcinvpY0ODIngAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    fn with_base(dir: &Path, base: &str) -> HublotApp {
        let mut app = drawn_app(dir);
        app.demo = false;
        app.db = Database::default();
        app.vault = Some(vault(dir));
        let file = dir.join("clients.kdbx");
        std::fs::write(&file, hublot_core::rdpfile::b64_decode(base).unwrap()).unwrap();
        app.open_tab(Tab::Import(Box::new(ImportState::start(&app.ctx, file))));
        app
    }

    fn state(app: &mut HublotApp) -> &mut ImportState {
        let Some(Tab::Import(st)) = app.tabs.last_mut() else { panic!("onglet d'import attendu") };
        st
    }

    fn screen(app: &mut HublotApp) -> String {
        step(app, vec![]);
        texts(&step(app, vec![]))
    }

    fn until(app: &mut HublotApp, ready: impl Fn(&mut HublotApp) -> bool) {
        let limit = Instant::now() + Duration::from_secs(60);
        while !ready(app) {
            assert!(Instant::now() < limit, "rien ne vient");
            std::thread::sleep(Duration::from_millis(5));
            step(app, vec![]);
        }
    }

    /// Saisit le mot de passe au clavier, comme dans la fenêtre, puis valide par Entrée.
    fn unlock(app: &mut HublotApp, password: &str) {
        screen(app);
        step(app, vec![egui::Event::Text(password.into())]);
        let key = egui::Key::Enter;
        step(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        until(app, |app| state(app).locked.as_ref().is_none_or(|l| l.job.is_none()));
    }

    #[test]
    fn base_keepass_du_mot_de_passe_aux_fiches() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_base(dir.path(), BASE);
        let s = screen(&mut app);
        assert!(s.contains("clients.kdbx") && s.contains("Ouvrir cette base KeePass"), "{s}");

        unlock(&mut app, "autre");
        let s = screen(&mut app);
        assert!(s.contains("Mot de passe ou fichier-clé incorrect") && s.contains("clients.kdbx"), "{s}");
        assert!(state(&mut app).locked.as_ref().unwrap().password.is_empty());

        unlock(&mut app, KEY);
        let s = screen(&mut app);
        assert!(s.contains("Non importé : 1 champ personnalisé."), "{s}");
        assert!(s.contains("1 adresse ne dit pas son type de connexion") && s.contains("type à choisir"), "{s}");
        assert!(!s.contains("fictif-1") && !s.contains(KEY), "{s}");
        // Sans type choisi, rien ne part.
        click(&mut app, "Importer 2 connexions");
        assert!(app.db.entries.is_empty());
        click(&mut app, "SSH");
        assert!(!screen(&mut app).contains("type à choisir"));
        click(&mut app, "Importer 2 connexions");
        let of = |app: &HublotApp, name: &str| {
            let e = app.db.entries.iter().find(|e| e.name == name).unwrap();
            let password = app.vault.as_ref().unwrap().get(e.id).unwrap().to_string();
            (e.protocol, format!("{}|{}:{}|{}", e.folder, e.host, e.port, e.username), password)
        };
        assert_eq!(of(&app, "Bastion"), (Protocol::Ssh, "Clients|bastion.exemple:22|".into(), "fictif-1".into()));
        assert_eq!(of(&app, "Routeur"), (Protocol::Ssh, "Clients|routeur.exemple:2022|root".into(), "fictif-2".into()));
        assert!(!std::fs::read_to_string(&app.db_path).unwrap().contains("fictif-"));
        assert!(screen(&mut app).contains("Non importé : 1 champ personnalisé."));
    }

    /// De la plus petite fenêtre à la plus grande, aucun texte n'est coupé sur le côté ni posé sur un autre.
    #[test]
    fn rien_de_coupe_ni_de_superpose() {
        fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<(egui::Rect, egui::Rect, String)>) {
            match shape {
                egui::Shape::Text(t) => out.push((t.visual_bounding_rect(), clip, t.galley.text().to_string())),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
                _ => {}
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_base(dir.path(), BASE);
        let check = |app: &mut HublotApp, what: &str| {
            for size in [(760.0, 440.0), (760.0, 2400.0), (1180.0, 740.0), (1900.0, 1000.0)] {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                let ctx = app.ctx.clone();
                let mut texts = vec![];
                for _ in 0..4 {
                    let input = egui::RawInput { screen_rect: Some(screen), focused: true, ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| app.draw(ui));
                    out.textures_delta.clear();
                    texts.clear();
                    out.shapes.iter().for_each(|s| walk(&s.shape, s.clip_rect, &mut texts));
                }
                texts.retain(|(r, clip, t)| !t.trim().is_empty() && r.intersect(*clip).is_positive() && clip.height() > 26.0);
                for (i, (r, clip, t)) in texts.iter().enumerate() {
                    assert!(r.left() >= clip.left() - 2.0 && r.right() <= clip.right() + 2.0, "{what} {size:?} coupé : {t}");
                    for (s, other, u) in &texts[i + 1..] {
                        let both = r.shrink(2.0).intersect(s.shrink(2.0)).intersect(*clip).intersect(*other);
                        assert!(!both.is_positive(), "{what} {size:?} superposés : {t} / {u}");
                    }
                }
            }
        };
        check(&mut app, "mot de passe");
        unlock(&mut app, "autre");
        state(&mut app).locked.as_mut().unwrap().key_file = Some(format!("{}.keyx", "un-nom-de-fichier-cle-".repeat(6)).into());
        check(&mut app, "erreur");
        state(&mut app).locked.as_mut().unwrap().key_file = None;
        unlock(&mut app, KEY);
        check(&mut app, "aperçu");
    }

    /// Une entrée décochée n'a pas besoin de type.
    #[test]
    fn type_inutile_pour_une_entree_decochee() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_base(dir.path(), BASE);
        unlock(&mut app, KEY);
        let st = state(&mut app);
        let i = st.result.as_ref().unwrap().untyped[0].0;
        st.include[i] = false;
        screen(&mut app);
        click(&mut app, "Importer 1 connexion");
        assert_eq!(app.db.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Bastion"]);
    }

    #[test]
    fn annuler_arrete_le_calcul_et_garde_le_fichier() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_base(dir.path(), SLOW);
        // Annulé, puis onglet fermé : dans les deux cas le fil s'arrête et rend ce qu'il tenait.
        for close in [false, true] {
            screen(&mut app);
            click(&mut app, "Ouvrir la base");
            let out = state(&mut app).locked.as_ref().unwrap().job.as_ref().expect("calcul lancé").out.clone();
            assert!(screen(&mut app).contains("Ouverture de la base"));
            if close {
                app.close_tab(app.tabs.len() - 1);
            } else {
                click(&mut app, "Annuler");
                let s = screen(&mut app);
                assert!(s.contains("Ouvrir la base") && s.contains("clients.kdbx"), "{s}");
            }
            until(&mut app, |_| Arc::strong_count(&out) == 1);
        }
    }

    /// L'assistant RDM ne sait pas demander le mot de passe : il le dit au lieu d'attendre sans fin.
    #[test]
    fn base_choisie_dans_l_assistant_rdm() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.open_migration();
        app.welcome.as_mut().unwrap().import = Some(ImportState::start(&app.ctx, "clients.kdbx".into()));
        let s = screen(&mut app);
        assert!(s.contains("Importer des connexions") && !s.contains("Lecture du fichier"), "{s}");
    }
}
