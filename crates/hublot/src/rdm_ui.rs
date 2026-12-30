//! « Récupérer les mots de passe depuis RDM » : contrôle du PC, lecture par le module officiel de
//! Devolutions, puis rangement dans le coffre.
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::rdm::{self, Found, RdmError, Recovered, Tools};
use hublot_core::{tr, trn};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::rdm_steps::StepAct;
use crate::theme::{self, ic, Palette};

pub enum RdmDialog {
    /// Nombre de fiches à remplir, et contrôle du PC (`None` : en cours).
    Intro {
        count: usize,
        check: Receiver<Tools>,
        tools: Option<Tools>,
    },
    Running {
        rx: Receiver<Result<Found, RdmError>>,
        ids: Vec<Uuid>,
    },
    Done(Recovered),
    Failed(RdmError),
}

/// Ce qui interroge le PC et RDM ; remplacé dans les essais.
#[derive(Clone, Copy)]
pub struct RdmAccess {
    pub check: fn() -> Tools,
    pub read: fn(&[String]) -> Result<Found, RdmError>,
}

impl Default for RdmAccess {
    fn default() -> Self {
        Self { check: rdm::check, read: rdm::read }
    }
}

/// Retrait des explications, sous le texte de la ligne et non sous son icône.
const INDENT: f32 = 26.0;

/// Une commande à recopier ; vrai si elle vient d'être copiée.
fn command(ui: &mut egui::Ui, text: &str) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(INDENT - theme::SPACE_M);
        let copy = theme::ghost_icon(ui, ic::COPY, tr!("Copier la commande")).clicked();
        ui.add(egui::Label::new(RichText::new(text).monospace().size(12.0)).wrap());
        if copy {
            ui.ctx().copy_text(text.into());
        }
        copy
    })
    .inner
}

/// RDM, PowerShell 7 et module : ce qui est là, et quoi installer ensuite. Une seule commande à la
/// fois, dans l'ordre.
fn tools_ui(ui: &mut egui::Ui, p: &Palette, t: &Tools) -> bool {
    let line = |ui: &mut egui::Ui, ok: bool, text: String| {
        ui.horizontal_top(|ui| {
            let (glyph, color) = if ok { (ic::CHECK, p.ok) } else { (ic::WARNING, p.warn) };
            ui.add_sized([18.0, 20.0], egui::Label::new(theme::icon(glyph, 12.0).color(color)));
            ui.add(egui::Label::new(if ok { RichText::new(text) } else { RichText::new(text).strong() }).wrap());
        });
    };
    let help = |ui: &mut egui::Ui, text: &str| {
        ui.horizontal_top(|ui| {
            ui.add_space(INDENT);
            ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
        });
    };
    let mut copied = false;
    if t.rdm {
        line(ui, true, tr!("Remote Desktop Manager est sur ce PC").into());
    } else {
        line(ui, false, tr!("Remote Desktop Manager n'a pas été trouvé sur ce PC").into());
        help(ui, tr!("Installe-le, ou lance Hublot sur le PC où tu utilises RDM. S'il est bien ici, essaie quand même."));
    }
    ui.add_space(theme::SPACE_S);
    if t.powershell_ok() {
        line(ui, true, tr!("PowerShell 7 est installé").into());
    } else {
        match t.powershell {
            None => {
                line(ui, false, tr!("Il manque PowerShell 7").into());
                help(ui, tr!("Celui de Windows ne suffit pas. Ouvre le Terminal, colle cette commande et valide :"));
            }
            Some((a, b)) => {
                line(ui, false, tr!("PowerShell {}.{} est trop ancien", a, b));
                help(ui, tr!("Il faut la version 7.6 ou plus récente. Ouvre le Terminal, colle cette commande et valide :"));
            }
        }
        copied |= command(ui, rdm::POWERSHELL_COMMAND);
    }
    ui.add_space(theme::SPACE_S);
    if t.module {
        line(ui, true, tr!("Le module Devolutions est installé").into());
    } else {
        line(ui, false, tr!("Il manque le module Devolutions, qui lit RDM").into());
        if t.powershell_ok() {
            help(ui, tr!("Ouvre PowerShell 7 depuis le menu Démarrer, colle cette commande et valide :"));
            copied |= command(ui, rdm::INSTALL_COMMAND);
        } else {
            help(ui, tr!("À installer ensuite, une fois PowerShell 7 prêt."));
        }
    }
    copied
}

/// Noms repliés, avec leur nombre.
fn names(ui: &mut egui::Ui, title: String, list: &[String]) {
    if list.is_empty() {
        return;
    }
    ui.add_space(theme::SPACE_S);
    ui.collapsing(title, |ui| {
        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
            list.iter().for_each(|n| drop(ui.label(n)));
        });
    });
}

fn done_ui(ui: &mut egui::Ui, p: &Palette, r: &Recovered) {
    ui.horizontal(|ui| {
        let (glyph, color) = if r.filled > 0 { (ic::CHECK, p.ok) } else { (ic::INFO, p.muted) };
        ui.label(theme::icon(glyph, 16.0).color(color));
        ui.label(RichText::new(trn!("{} mot(s) de passe ajouté(s) au coffre.", r.filled)).strong());
    });
    if let Some(why) = &r.stopped {
        ui.add_space(theme::SPACE_S);
        theme::error_text(ui, tr!("La lecture s'est arrêtée en route : {}", why));
        ui.label(tr!("Ce qui est déjà dans le coffre y reste. Réessaie : Hublot ne demandera que ce qui manque."));
        names(ui, trn!("{} fiche(s) encore à récupérer", r.missing.len()), &r.missing);
    } else {
        names(ui, trn!("{} fiche(s) sans mot de passe trouvé dans RDM", r.missing.len()), &r.missing);
    }
    names(ui, trn!("{} fiche(s) avec plusieurs mots de passe possibles, laissée(s) vide(s)", r.ambiguous.len()), &r.ambiguous);
    if r.stopped.is_none() && r.missing.len() + r.ambiguous.len() > 0 {
        ui.add_space(theme::SPACE_S);
        ui.label(RichText::new(tr!("Pour celles-là, modifie la fiche et saisis le mot de passe.")).color(p.muted));
    }
}

impl HublotApp {
    /// Fiches à remplir : celles de l'import RDM d'abord, sinon toutes celles sans mot de passe.
    fn rdm_targets(&self) -> Vec<Uuid> {
        match self.db.settings.rdm_pending.as_slice() {
            [] => rdm::wanted(&self.db, self.vault.as_ref()),
            pending => pending.to_vec(),
        }
    }

    /// Ouvre la fenêtre de récupération, après le coffre s'il est fermé.
    pub fn ask_rdm(&mut self) {
        if self.demo {
            self.toasts.info(tr!("Récupération désactivée en mode démo"));
            return;
        }
        if self.vault.is_none() {
            self.pending_rdm = true;
            self.ask_vault();
            return;
        }
        let (tx, check) = channel();
        let (ctx, look) = (self.ctx.clone(), self.rdm_access.check);
        std::thread::spawn(move || {
            let _ = tx.send(look());
            ctx.request_repaint();
        });
        self.rdm = Some(RdmDialog::Intro { count: self.rdm_targets().len(), check, tools: None });
    }

    fn start_rdm(&mut self, ctx: &egui::Context) {
        if self.vault.is_none() {
            return self.ask_rdm();
        }
        let ids = self.rdm_targets();
        let names: Vec<String> = ids.iter().filter_map(|id| self.db.get(*id)).map(|e| e.name.trim().to_string()).collect();
        let (tx, rx) = channel();
        let (ctx, read) = (ctx.clone(), self.rdm_access.read);
        std::thread::spawn(move || {
            let _ = tx.send(read(&names));
            ctx.request_repaint();
        });
        self.rdm = Some(RdmDialog::Running { rx, ids });
    }

    fn poll_rdm(&mut self) {
        if let Some(RdmDialog::Intro { check, tools: tools @ None, .. }) = &mut self.rdm {
            *tools = check.try_recv().ok();
        }
        let Some(RdmDialog::Running { rx, ids }) = &self.rdm else { return };
        let Ok(result) = rx.try_recv() else { return };
        let next = match (result, self.vault.as_mut()) {
            (Err(e), _) => RdmDialog::Failed(e),
            (Ok(_), None) => {
                RdmDialog::Failed(RdmError::Other(tr!("Le coffre s'est verrouillé pendant la lecture. Rien n'a été rangé.").into()))
            }
            (Ok(found), Some(v)) => match rdm::fill(&self.db, v, ids, &found) {
                Ok(r) => RdmDialog::Done(r),
                Err(e) => RdmDialog::Failed(RdmError::Other(tr!("Écriture du coffre impossible : {}", format!("{e:#}")))),
            },
        };
        let filled = matches!(&next, RdmDialog::Done(r) if r.filled > 0);
        self.rdm = Some(next);
        if filled {
            // Les fiches remplies quittent la liste d'attente.
            self.save();
        }
    }

    pub fn rdm_window(&mut self, ctx: &egui::Context) {
        self.poll_rdm();
        let Some(dialog) = &self.rdm else { return };
        let p = theme::palette(ctx);
        let pending = !self.db.settings.rdm_pending.is_empty();
        let (mut start, mut again, mut close, mut by_hand, mut copied) = (false, false, false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("rdm-recovery")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new(tr!("Récupérer les mots de passe depuis RDM")).heading());
            ui.add_space(theme::SPACE_M);
            match dialog {
                RdmDialog::Intro { count: 0, .. } => {
                    ui.label(tr!("Toutes tes fiches ont déjà un mot de passe dans le coffre."));
                }
                RdmDialog::Intro { count, tools, .. } => {
                    ui.label(RichText::new(trn!("{} mot(s) de passe à récupérer", count)).strong());
                    let how = tr!(
                        "Hublot les demande à RDM avec le module officiel de Devolutions. Ils vont directement dans le coffre : rien n'est \
                         écrit en clair, et les mots de passe déjà enregistrés ne changent pas."
                    );
                    ui.label(RichText::new(how).color(p.muted));
                    ui.add_space(theme::SPACE_ML);
                    match tools {
                        Some(t) => copied = tools_ui(ui, &p, t),
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(tr!("Vérification de ce PC…"));
                            });
                        }
                    }
                }
                RdmDialog::Running { .. } => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("Lecture dans RDM… cela peut prendre quelques minutes."));
                    });
                }
                RdmDialog::Done(r) => done_ui(ui, &p, r),
                RdmDialog::Failed(e) => {
                    theme::error_text(ui, e.to_string());
                    ui.add_space(theme::SPACE_S);
                    let hint = match e {
                        RdmError::Other(_) => tr!("Ouvre RDM, vérifie que tes connexions s'affichent, puis réessaie."),
                        _ => tr!("Réessaie : Hublot dira ce qu'il faut installer."),
                    };
                    ui.label(RichText::new(hint).color(p.muted));
                }
            }
            ui.add_space(theme::SPACE_L);
            ui.horizontal_wrapped(|ui| {
                match dialog {
                    RdmDialog::Intro { count: 1.., tools: Some(t), .. } => {
                        if t.ready() {
                            let label = if t.rdm { tr!("Récupérer") } else { tr!("Essayer quand même") };
                            start = theme::primary_button(ui, ic::KEY, label).clicked();
                        } else {
                            again = theme::primary_button(ui, ic::REFRESH, tr!("Vérifier à nouveau")).clicked();
                        }
                    }
                    RdmDialog::Failed(RdmError::Other(_)) | RdmDialog::Done(Recovered { stopped: Some(_), .. }) => {
                        start = theme::primary_button(ui, ic::REFRESH, tr!("Réessayer")).clicked()
                    }
                    RdmDialog::Failed(_) => again = theme::primary_button(ui, ic::REFRESH, tr!("Réessayer")).clicked(),
                    _ => {}
                }
                let label = match dialog {
                    RdmDialog::Running { .. } => tr!("Abandonner"),
                    RdmDialog::Intro { count: 1.., .. } => tr!("Plus tard"),
                    _ => tr!("Fermer"),
                };
                close = ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, 32.0))).clicked();
                if pending && !matches!(dialog, RdmDialog::Running { .. }) {
                    by_hand = theme::icon_button(ui, ic::EDIT, tr!("Je les saisirai moi-même")).clicked();
                }
            });
        });
        let running = matches!(dialog, RdmDialog::Running { .. });
        if copied {
            self.toasts.ok(tr!("Commande copiée"));
        }
        if start {
            self.start_rdm(ctx);
        } else if again {
            self.ask_rdm();
        } else if by_hand {
            self.rdm = None;
            self.rdm_step(StepAct::ByHand);
        } else if close || (resp.should_close() && !running) {
            self.rdm = None;
        }
    }

    /// États de l'import RDM pour l'audit et les captures : données fictives, rien n'est lancé.
    pub fn demo_rdm(&mut self, stage: &str) {
        let file = |text: &str| {
            let mut st = crate::import_ui::ImportState::parsed("export-rdm.rdm".into(), text);
            st.poll();
            st
        };
        let entry = |i: usize, extra: &str| {
            format!(
                "<Connection><ConnectionType>RDPConfigured</ConnectionType><Name>SRV-{i:02}</Name><Group>Clients\\Exemple</Group>\
                 <Url>192.0.2.{i}</Url>{extra}</Connection>"
            )
        };
        let export = |extra: &str| format!("<RDMExport>{}</RDMExport>", (1..13).map(|i| entry(i, extra)).collect::<String>());
        let safe = export("<SafePassword>factice</SafePassword>");
        let wait = |app: &mut Self| app.db.settings.rdm_pending = app.db.entries.iter().take(12).map(|e| e.id).collect();
        let tools = |rdm, powershell, module| {
            let (_, check) = channel();
            Some(RdmDialog::Intro { count: 12, check, tools: Some(Tools { rdm, powershell, module }) })
        };
        let some = |from: usize, to: usize| (from..to).map(|i| format!("SRV-{i:02}")).collect::<Vec<_>>();
        self.open_migration();
        let chosen = match stage {
            "chiffre" => Some(file(&"Ab3dEf7hIj".repeat(30))),
            "etranger" => Some(file("<album><photo/></album>")),
            "coupe" => Some(file(&safe[..safe.len() / 2])),
            "fichier" => Some(file(&safe)),
            "sans" => Some(file(&export(""))),
            "clair" => Some(file(&export("<Password>factice</Password>"))),
            "etape3" => {
                let mut st = file(&safe);
                let _ = st.apply(&mut self.db, None);
                Some(st)
            }
            _ => None,
        };
        if let Some(w) = self.welcome.as_mut() {
            w.import = chosen;
        }
        if matches!(stage, "rappel" | "import" | "apercu" | "bilan" | "refus") {
            self.welcome = None;
            match stage {
                "rappel" => wait(self),
                "import" => self.start_import(),
                "refus" => self.open_tab(Tab::Import(Box::new(file("<album/>")))),
                _ => self.open_tab(Tab::Import(Box::new(file(&safe)))),
            }
            if stage == "bilan" {
                self.run_import(self.active);
            }
        }
        self.rdm = match stage {
            "pret" => tools(true, Some((7, 6)), true),
            "sans-rdm" => tools(false, Some((7, 6)), true),
            "sans-powershell" => tools(true, None, false),
            "vieux-powershell" => tools(true, Some((7, 4)), false),
            "sans-module" => tools(true, Some((7, 6)), false),
            "arret" => Some(RdmDialog::Done(Recovered {
                filled: 7,
                missing: some(8, 13),
                stopped: Some(tr!("RDM n'a pas répondu en 5 minutes").into()),
                ..Default::default()
            })),
            "fini" => Some(RdmDialog::Done(Recovered { filled: 10, missing: some(11, 12), ambiguous: some(12, 13), stopped: None })),
            _ => None,
        };
        if self.rdm.is_some() {
            wait(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{click, drawn_app, step, text_at, texts, vault};
    use hublot_core::{Database, Vault};
    use std::path::Path;
    use std::time::{Duration, Instant};
    use zeroize::Zeroizing;

    const SECRET: &str = "secret-fictif-1";

    /// Export fictif : une fiche par nom, avec `extra` dans chacune.
    fn export(names: &[&str], extra: &str) -> String {
        let one = |n: &&str| {
            format!("<Connection><ConnectionType>RDPConfigured</ConnectionType><Name>{n}</Name><Url>{n}.exemple</Url>{extra}</Connection>")
        };
        format!("<RDMExport><Connections>{}</Connections></RDMExport>", names.iter().map(one).collect::<String>())
    }

    /// Application vide, coffre ouvert, onglet d'import sur ce fichier, déjà lu.
    fn with_file(dir: &Path, text: &str) -> HublotApp {
        let mut app = drawn_app(dir);
        app.demo = false;
        app.db = Database::default();
        app.vault = Some(vault(dir));
        let file = dir.join("export.rdm");
        std::fs::write(&file, text).unwrap();
        app.open_tab(Tab::Import(Box::new(crate::import_ui::ImportState::start(&app.ctx, file))));
        until(&mut app, |app| matches!(app.tabs.last(), Some(Tab::Import(st)) if st.result.is_some() || st.error.is_some()));
        app
    }

    fn until(app: &mut HublotApp, ready: impl Fn(&HublotApp) -> bool) {
        let limit = Instant::now() + Duration::from_secs(10);
        while !ready(app) {
            assert!(Instant::now() < limit, "rien ne vient");
            std::thread::sleep(Duration::from_millis(5));
            step(app, vec![]);
        }
    }

    fn screen(app: &mut HublotApp) -> String {
        step(app, vec![]);
        texts(&step(app, vec![]))
    }

    fn no_tab(app: &mut HublotApp) {
        while !app.tabs.is_empty() {
            app.close_tab(0);
        }
    }

    fn all_tools() -> Tools {
        Tools { rdm: true, powershell: Some((7, 6)), module: true }
    }

    /// Nom, dossier vide et mot de passe fictif.
    fn found(name: &str) -> (String, String, Zeroizing<String>) {
        (name.into(), String::new(), Zeroizing::new(SECRET.into()))
    }

    fn recover(app: &mut HublotApp, read: fn(&[String]) -> Result<Found, RdmError>) {
        app.rdm_access = RdmAccess { check: all_tools, read };
        app.ask_rdm();
        until(app, |app| matches!(app.rdm, Some(RdmDialog::Intro { tools: Some(_), .. })));
        click(app, "Récupérer");
        until(app, |app| matches!(app.rdm, Some(RdmDialog::Done(_) | RdmDialog::Failed(_))));
    }

    #[test]
    fn import_puis_rappel_jusqu_au_dernier_mot_de_passe() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_file(dir.path(), &export(&["A", "B", "C"], "<SafePassword>zz</SafePassword>"));
        assert!(screen(&mut app).contains("Étape 2 sur 3"));
        click(&mut app, "Importer 3 connexions");
        let s = screen(&mut app);
        assert!(
            s.contains("3 fiches importées, 3 mots de passe à récupérer") && s.contains("Récupérer les mots de passe maintenant"),
            "{s}"
        );

        // Redémarrage : le rappel est dans la barre d'état et sur l'accueil.
        let db = Database::load(&app.db_path).unwrap();
        let mut app = drawn_app(dir.path());
        (app.demo, app.db) = (false, db);
        app.vault = Some(Vault::open(&dir.path().join("vault.bin"), "maître-fictif").unwrap());
        no_tab(&mut app);
        let s = screen(&mut app);
        assert!(s.contains("3 mots de passe à récupérer") && s.contains("3 mots de passe de RDM à récupérer"), "{s}");

        // Arrêt en route : ce qui est lu est gardé, le reste est annoncé.
        recover(&mut app, |_| Ok(Found::new(vec![found("A")], Some("source fermée".into()))));
        let s = screen(&mut app);
        assert!(s.contains("1 mot de passe ajouté") && s.contains("source fermée") && s.contains("2 fiches encore à récupérer"), "{s}");
        assert!(!s.contains(SECRET));
        assert_eq!(app.db.settings.rdm_pending.len(), 2);
        assert_eq!(Database::load(&app.db_path).unwrap().settings.rdm_pending.len(), 2, "écrit sur le disque");
        assert!(!std::fs::read_to_string(&app.db_path).unwrap().contains(SECRET));

        // Reprise : seules les fiches restantes sont demandées.
        app.rdm = None;
        recover(&mut app, |names| {
            assert_eq!(names, ["B", "C"]);
            Ok(Found::new(vec![found("B"), found("C")], None))
        });
        app.rdm = None;
        assert!(app.db.settings.rdm_pending.is_empty() && !screen(&mut app).contains("à récupérer"));
    }

    #[test]
    fn rappel_retire_par_saisie_suppression_ou_choix() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_file(dir.path(), &export(&["A", "B", "C"], "<SafePassword>zz</SafePassword>"));
        click(&mut app, "Importer 3 connexions");
        let ids: Vec<Uuid> = app.db.entries.iter().map(|e| e.id).collect();
        // Saisi à la main dans l'éditeur.
        app.edit(ids[0]);
        let i = app.active;
        let Some(Tab::Editor(ed)) = app.tabs.get_mut(i) else { panic!("éditeur attendu") };
        ed.password = SECRET.to_string().into();
        ed.password_touched = true;
        app.save_editor(i);
        assert_eq!(app.db.settings.rdm_pending, ids[1..]);
        app.delete(&crate::app::Removal { entries: vec![ids[1]], folder: None });
        assert_eq!(app.db.settings.rdm_pending, ids[2..]);
        no_tab(&mut app);
        step(&mut app, vec![]);
        click(&mut app, "Je les saisirai moi-même");
        assert!(app.db.settings.rdm_pending.is_empty());
        assert!(Database::load(&app.db_path).unwrap().settings.rdm_pending.is_empty());
    }

    #[test]
    fn import_sans_mot_de_passe_manquant_sans_rappel() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_file(dir.path(), &export(&["A", "B"], &format!("<Password>{SECRET}</Password>")));
        click(&mut app, "Importer 2 connexions");
        assert!(app.db.settings.rdm_pending.is_empty());
        let s = screen(&mut app);
        assert!(s.contains("2 fiches importées") && !s.contains("à récupérer maintenant") && !s.contains(SECRET), "{s}");
        no_tab(&mut app);
        assert!(!screen(&mut app).contains("à récupérer"));
    }

    /// Aucun fichier inutilisable ne passe pour un import réussi, et chacun a son explication.
    #[test]
    fn fichiers_refuses_expliques() {
        let good = export(&["A"], "");
        let cases = [
            ("Ab3dEf7hIj".repeat(30), "chiffré en entier", "« Chiffrer avec la clé maîtresse » décoché"),
            ("<album><photo/></album>".into(), "ne vient ni de Remote Desktop Manager", "enregistré par RDM"),
            (String::new(), "Ce fichier est vide", "Refais-le dans RDM"),
            (good[..good.len() - 30].into(), "coupé ou abîmé", "arrêté avant la fin"),
            ("<RDMExport/>".into(), "aucune connexion", "ouvre le coffre"),
        ];
        for (text, what, how) in cases {
            let dir = tempfile::tempdir().unwrap();
            let mut app = with_file(dir.path(), &text);
            let s = screen(&mut app);
            assert!(s.contains(what) && s.contains(how) && s.contains("Rien n'a été importé"), "{what} :\n{s}");
            assert!(app.db.entries.is_empty());
            text_at(&step(&mut app, vec![]), "Choisir un autre fichier");
        }
        // Sans identifiants : importable, mais dit avant et rappelé après.
        let dir = tempfile::tempdir().unwrap();
        let mut app = with_file(dir.path(), &good);
        assert!(screen(&mut app).contains("fait sans les identifiants"));
        click(&mut app, "Importer 1 connexion");
        assert!(screen(&mut app).contains("1 fiche importée, 1 mot de passe à récupérer"));
    }

    /// Les consignes viennent avant le choix du fichier, aux trois endroits.
    #[test]
    fn consignes_avant_le_fichier_partout() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        let told = |s: &str| {
            ["Exporter depuis RDM, sans chiffrer le fichier", "Ne coche pas « Chiffrer avec", "Récupérer les mots de passe"]
                .iter()
                .all(|t| s.contains(t))
        };
        app.start_import();
        assert!(told(&screen(&mut app)), "onglet d'import");
        app.settings_page = crate::settings_ui::SettingsPage::Passwords;
        app.open_tab(Tab::Settings);
        let ctx = app.ctx.clone();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 2400.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.draw(ui));
        out.textures_delta.clear();
        assert!(told(&texts(&out)), "réglages");
        app.open_migration();
        assert!(told(&screen(&mut app)), "accueil");
    }

    #[test]
    fn chaque_outil_manquant_est_nomme() {
        type Case = (fn() -> Tools, &'static str, &'static str);
        let cases: [Case; 4] = [
            (|| Tools { rdm: false, ..all_tools() }, "Remote Desktop Manager n'a pas été trouvé", "Essayer quand même"),
            (|| Tools { powershell: None, module: false, rdm: true }, "Il manque PowerShell 7", rdm::POWERSHELL_COMMAND),
            (|| Tools { powershell: Some((7, 4)), module: false, rdm: true }, "PowerShell 7.4 est trop ancien", rdm::POWERSHELL_COMMAND),
            (|| Tools { module: false, ..all_tools() }, "Il manque le module Devolutions", rdm::INSTALL_COMMAND),
        ];
        let dir = tempfile::tempdir().unwrap();
        let mut app = drawn_app(dir.path());
        app.demo = false;
        app.vault = Some(vault(dir.path()));
        for (check, what, how) in cases {
            app.rdm_access = RdmAccess { check, read: |_| unreachable!("rien n'est lu sans les outils") };
            app.ask_rdm();
            until(&mut app, |app| matches!(app.rdm, Some(RdmDialog::Intro { tools: Some(_), .. })));
            let s = screen(&mut app);
            assert!(s.contains(what) && s.contains(how), "{s}");
            // Une seule commande à la fois.
            assert!(!(s.contains(rdm::POWERSHELL_COMMAND) && s.contains(rdm::INSTALL_COMMAND)), "{s}");
        }
    }
}
