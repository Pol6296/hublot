//! Venir de Remote Desktop Manager en trois étapes : exporter, importer, récupérer les mots de
//! passe. Un seul bloc, montré par l'accueil, l'onglet d'import et les réglages.
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};
use hublot_core::import::BadFile;
use hublot_core::{tr, trn};

use crate::app::{HublotApp, Tab};
use crate::import_ui::{self, ImportState};
use crate::theme::{self, ic, Palette};

/// Bouton cliqué dans les étapes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepAct {
    PickFile,
    Import,
    Vault,
    Passwords,
    /// « Je les saisirai moi-même. »
    ByHand,
}

/// Ce que Hublot sait de l'avancement, en dehors du fichier choisi.
#[derive(Clone, Copy)]
pub struct Progress {
    pub vault_open: bool,
    pub vault_exists: bool,
    /// Mots de passe encore à demander à RDM.
    pub pending: usize,
    /// Le carnet a déjà des fiches.
    pub entries: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Active,
    Done,
}

/// Étape numérotée : cochée une fois faite, grisée tant que la précédente ne l'est pas.
fn step(ui: &mut egui::Ui, p: &Palette, n: usize, title: &str, state: State, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 26.0), Sense::hover());
        let center = egui::pos2(rect.left() + 12.0, rect.center().y);
        let (color, on) = match state {
            State::Waiting => (p.muted, p.muted),
            State::Active => (p.button, p.on_accent),
            State::Done => (p.ok, p.ok),
        };
        if state == State::Active {
            ui.painter().circle_filled(center, 12.0, color);
        } else {
            ui.painter().circle_stroke(center, 11.0, Stroke::new(1.5, color));
        }
        let (text, font) = match state {
            State::Done => (ic::CHECK.to_string(), FontId::new(11.0, egui::FontFamily::Name("icons".into()))),
            _ => (n.to_string(), FontId::new(13.0, theme::semibold())),
        };
        ui.painter().text(center, Align2::CENTER_CENTER, text, font, on);
        ui.vertical(|ui| {
            let c = if state == State::Waiting { p.muted } else { p.text };
            ui.label(RichText::new(title).size(16.0).family(theme::semibold()).color(c));
            body(ui);
        });
    });
    ui.add_space(theme::SPACE_L);
}

/// Consigne précédée d'une icône ; le texte passe à la ligne sous lui-même.
fn point(ui: &mut egui::Ui, glyph: &str, color: egui::Color32, text: RichText) {
    ui.horizontal_top(|ui| {
        ui.add_sized([18.0, 20.0], egui::Label::new(theme::icon(glyph, 12.0).color(color)));
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Encadré pour un fichier refusé ou un rappel.
pub fn notice(ui: &mut egui::Ui, p: &Palette, color: egui::Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(add);
        });
    ui.add_space(theme::SPACE_L);
}

/// Pourquoi ce fichier est refusé, et quoi faire. Rien n'a été importé.
fn refused(ui: &mut egui::Ui, p: &Palette, st: &ImportState, act: &mut Option<StepAct>) {
    let why = match st.bad {
        Some(BadFile::Encrypted) => {
            tr!("Il a sans doute été exporté avec une clé maîtresse : seul RDM sait l'ouvrir. Refais l'export (étape 1) en laissant \
             « Chiffrer avec la clé maîtresse » décoché, puis choisis le nouveau fichier.")
        }
        Some(BadFile::Empty) => tr!("L'export n'a rien écrit. Refais-le dans RDM (étape 1), puis choisis le nouveau fichier."),
        Some(BadFile::Damaged) => {
            tr!("L'export ou la copie s'est arrêté avant la fin. Refais l'export (étape 1), puis choisis le nouveau fichier.")
        }
        Some(BadFile::Foreign) => tr!("Choisis le fichier .rdm enregistré par RDM à l'étape 1."),
        Some(BadFile::NoEntries) => tr!("Dans RDM, ouvre le coffre qui contient tes connexions, puis refais l'export (étape 1)."),
        None => tr!("Vérifie que c'est le bon fichier, puis réessaie."),
    };
    notice(ui, p, p.danger, |ui| {
        ui.add(egui::Label::new(RichText::new(st.file_name()).monospace().size(12.0).color(p.muted)).truncate());
        theme::error_text(ui, st.error.as_deref().unwrap_or_default());
        ui.add_space(theme::SPACE_S);
        ui.label(why);
        ui.label(RichText::new(tr!("Rien n'a été importé.")).color(p.muted));
        ui.add_space(theme::SPACE_M);
        if theme::primary_button(ui, ic::FOLDER_OPEN, tr!("Choisir un autre fichier")).clicked() {
            *act = Some(StepAct::PickFile);
        }
    });
}

/// Les trois étapes. `import` : le fichier choisi ici, s'il y en a un.
pub fn steps_ui(ui: &mut egui::Ui, p: &Palette, mut import: Option<&mut ImportState>, s: Progress) -> Option<StepAct> {
    let mut act = None;
    if let Some(st) = import.as_deref_mut() {
        st.poll();
    }
    let import = import.as_deref();
    let failed = import.is_some_and(|st| st.error.is_some());
    let imported = import.is_some_and(|st| st.report.is_some());
    let from_rdm = import.and_then(|st| st.result.as_ref()).is_none_or(|r| r.rdm);
    let chosen = import.is_some_and(|st| st.path.is_some()) && !failed;
    // Reprise plus tard : des fiches importées attendent encore leur mot de passe.
    let resumed = !chosen && !failed && s.pending > 0;
    if let Some(st) = import.filter(|_| failed) {
        refused(ui, p, st, &mut act);
    }

    let state = if chosen || resumed { State::Done } else { State::Active };
    step(ui, p, 1, tr!("Exporter depuis RDM, sans chiffrer le fichier"), state, |ui| {
        if state == State::Done {
            return;
        }
        point(ui, ic::EXPORT, p.muted, RichText::new(tr!("Dans RDM, ouvre Fichier › Exporter › Exporter le coffre (.rdm).")));
        point(ui, ic::CHECK, p.ok, RichText::new(tr!("Coche « Inclure les identifiants ».")));
        let not = tr!("Ne coche pas « Chiffrer avec la clé maîtresse » : Hublot ne pourrait rien lire.");
        point(ui, ic::CLOSE, p.danger, RichText::new(not).strong());
        ui.label(RichText::new(tr!("Ces noms peuvent varier un peu selon ta version de RDM.")).small().color(p.muted));
        if !failed {
            ui.add_space(theme::SPACE_M);
            if theme::primary_button(ui, ic::FOLDER_OPEN, tr!("J'ai mon fichier : le choisir")).clicked() {
                act = Some(StepAct::PickFile);
            }
        }
    });

    let state = match (imported || resumed, chosen) {
        (true, _) => State::Done,
        (_, true) => State::Active,
        _ => State::Waiting,
    };
    step(ui, p, 2, tr!("Importer ce fichier dans Hublot"), state, |ui| match import.filter(|_| chosen) {
        Some(st) => file_ui(ui, p, st, s, &mut act),
        None if resumed => {
            if ui.button(tr!("Importer un autre fichier")).clicked() {
                act = Some(StepAct::PickFile);
            }
        }
        None => {
            ui.label(RichText::new(tr!("Hublot montre ce qu'il a trouvé. Rien n'est ajouté avant ton accord.")).color(p.muted));
        }
    });

    let state = match (s.pending > 0, imported && from_rdm) {
        (true, _) if resumed || imported => State::Active,
        (false, true) => State::Done,
        _ => State::Waiting,
    };
    step(ui, p, 3, tr!("Récupérer les mots de passe"), state, |ui| {
        if state == State::Done {
            ui.label(RichText::new(tr!("Il ne reste aucun mot de passe à récupérer.")).color(p.muted));
            return;
        }
        // Juste après l'import, l'étape 2 vient de le dire.
        if resumed {
            ui.label(RichText::new(trn!("{} mot(s) de passe à récupérer", s.pending)).strong());
        }
        let why =
            tr!("C'est une étape à part : l'export ne suffit pas. Hublot demande les mots de passe directement à RDM, sur ce PC, et les \
             range dans ton coffre.");
        ui.label(RichText::new(why).color(p.muted));
        if state == State::Active {
            if !s.vault_open {
                let first = if s.vault_exists {
                    tr!("Hublot te demandera d'abord d'ouvrir ton coffre.")
                } else {
                    tr!("Hublot te fera d'abord créer ton coffre, protégé par un mot de passe maître.")
                };
                ui.label(RichText::new(first).color(p.muted));
            }
            ui.add_space(theme::SPACE_M);
            ui.horizontal_wrapped(|ui| {
                if theme::primary_button(ui, ic::KEY, tr!("Récupérer les mots de passe maintenant")).clicked() {
                    act = Some(StepAct::Passwords);
                }
                by_hand(ui, &mut act);
            });
        } else if s.entries && !chosen {
            ui.add_space(theme::SPACE_M);
            if theme::icon_button(ui, ic::KEY, tr!("Mes fiches sont déjà importées : récupérer")).clicked() {
                act = Some(StepAct::Passwords);
            }
        }
    });
    act
}

fn by_hand(ui: &mut egui::Ui, act: &mut Option<StepAct>) {
    let tip = tr!("Le rappel disparaît. Tu pourras toujours les récupérer depuis Réglages › Mots de passe.");
    if theme::icon_button(ui, ic::EDIT, tr!("Je les saisirai moi-même")).on_hover_text(tip).clicked() {
        *act = Some(StepAct::ByHand);
    }
}

/// Étape 2 : ce que le fichier contient, puis le bilan de l'import.
fn file_ui(ui: &mut egui::Ui, p: &Palette, st: &ImportState, s: Progress, act: &mut Option<StepAct>) {
    if let Some(r) = &st.report {
        ui.label(RichText::new(import_ui::summary(r)).strong());
        if r.skipped > 0 {
            ui.label(RichText::new(trn!("{} fiche(s) déjà présente(s), laissée(s) telle(s) quelle(s).", r.skipped)).color(p.muted));
        }
        if r.passwords > 0 {
            ui.label(RichText::new(trn!("{} mot(s) de passe rangé(s) dans le coffre.", r.passwords)).color(p.muted));
        }
        import_ui::mremoteng_note(ui, p, st);
        if st.result.as_ref().is_some_and(|r| r.rdm) {
            let clean = tr!("L'export n'est pas chiffré : supprime ce fichier quand tu as fini.");
            ui.label(RichText::new(clean).color(p.muted));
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
    let folders: std::collections::BTreeSet<&str> = res.items.iter().map(|i| i.entry.folder.as_str()).filter(|f| !f.is_empty()).collect();
    ui.label(trn!("{file} : {} connexion(s) dans {} dossier(s).", res.items.len(), folders.len(), file = st.file_name()));
    if !res.unsupported.is_empty() {
        let text = trn!("{} élément(s) sans équivalent dans Hublot (sera laissé|seront laissés) de côté.", res.unsupported.len());
        ui.label(RichText::new(text).color(p.muted)).on_hover_text(res.unsupported.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    }
    import_ui::password_notes(ui, p, res);
    ui.add_space(theme::SPACE_M);
    let clear = res.items.iter().filter(|i| i.password.is_some()).count();
    let vault_first = clear > 0 && !s.vault_open;
    if vault_first {
        ui.label(
            RichText::new(trn!("{} mot(s) de passe lisible(s) dans ce fichier. Il faut le coffre pour (le|les) garder.", clear))
                .color(p.warn),
        );
        ui.add_space(theme::SPACE_M);
    }
    ui.horizontal_wrapped(|ui| {
        if vault_first {
            let label = if s.vault_exists { tr!("Ouvrir le coffre") } else { tr!("Créer le coffre") };
            if theme::primary_button(ui, ic::LOCK, label).clicked() {
                *act = Some(StepAct::Vault);
            }
            if ui.button(tr!("Importer sans ces mots de passe")).clicked() {
                *act = Some(StepAct::Import);
            }
        } else if !res.items.is_empty() && theme::primary_button(ui, ic::IMPORT, tr!("Importer")).clicked() {
            *act = Some(StepAct::Import);
        }
        if ui.button(tr!("Choisir un autre fichier")).clicked() {
            *act = Some(StepAct::PickFile);
        }
    });
}

impl HublotApp {
    pub fn rdm_progress(&self) -> Progress {
        Progress {
            vault_open: self.vault.is_some(),
            vault_exists: self.vault_exists(),
            pending: self.db.settings.rdm_pending.len(),
            entries: !self.db.entries.is_empty(),
        }
    }

    /// Fichier choisi par l'utilisateur, prêt à être lu.
    pub fn pick_import(&mut self) -> Option<ImportState> {
        if self.demo {
            self.toasts.info(tr!("Import désactivé en mode démo"));
            return None;
        }
        import_ui::pick_file().map(|path| ImportState::start(&self.ctx, path))
    }

    /// Suite d'un clic dans les étapes. L'accueil et l'onglet d'import traitent eux-mêmes leur fichier.
    pub fn rdm_step(&mut self, act: StepAct) {
        match act {
            StepAct::Vault => self.ask_vault(),
            StepAct::Passwords => self.ask_rdm(),
            StepAct::ByHand => {
                self.db.settings.rdm_pending.clear();
                self.save();
                self.toasts.info(tr!("C'est noté. Pour les récupérer plus tard : Réglages › Mots de passe"));
            }
            StepAct::PickFile => {
                if let Some(st) = self.pick_import() {
                    self.open_tab(Tab::Import(Box::new(st)));
                }
            }
            StepAct::Import => {}
        }
    }

    /// Rappel de l'accueil, tant que des fiches importées de RDM n'ont pas leur mot de passe.
    pub fn rdm_reminder(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let n = self.db.settings.rdm_pending.len();
        if n == 0 {
            return;
        }
        let mut act = None;
        let width = ui.available_width().min(560.0);
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            notice(ui, p, p.warn, |ui| {
                ui.horizontal_top(|ui| {
                    ui.label(theme::icon(ic::KEY, 14.0).color(p.warn));
                    ui.add(egui::Label::new(RichText::new(trn!("{} mot(s) de passe de RDM à récupérer", n)).strong()).wrap());
                });
                ui.label(
                    RichText::new(tr!("Tes fiches sont importées. Il reste l'étape 3 : demander les mots de passe à RDM.")).color(p.muted),
                );
                ui.add_space(theme::SPACE_M);
                ui.horizontal_wrapped(|ui| {
                    if theme::primary_button(ui, ic::KEY, tr!("Récupérer maintenant")).clicked() {
                        act = Some(StepAct::Passwords);
                    }
                    by_hand(ui, &mut act);
                });
            });
        });
        if let Some(act) = act {
            self.rdm_step(act);
        }
    }
}
