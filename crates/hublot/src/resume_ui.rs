//! Au démarrage : rouvrir les sessions de la dernière fois.
use eframe::egui::{self, RichText};
use hublot_core::{EntryStatus, Reopen};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic};

/// Sessions de la dernière fois, tant que l'utilisateur n'a pas répondu.
pub struct Resume {
    sessions: Vec<(Uuid, bool)>,
    /// Réponse donnée, ou réglage « Toujours » : il ne manque que le coffre.
    accepted: bool,
    /// Coffre refusé : la proposition revient quand il s'ouvre.
    parked: bool,
}

impl HublotApp {
    /// Sessions à retrouver au prochain démarrage : les ouvertes, puis celles qui attendent encore leur tour.
    pub fn sessions_to_keep(&self) -> Vec<Uuid> {
        let open = self.tabs.iter().filter_map(|t| match t {
            Tab::Session(s) if !s.ended() || s.retrying() => Some(s.entry_id),
            _ => None,
        });
        let asked = self.resume.iter().flat_map(|r| r.sessions.iter().map(|s| s.0));
        let mut all: Vec<Uuid> = Vec::new();
        for id in open.chain(asked).chain(self.launch_queue.resuming()) {
            if !all.contains(&id) {
                all.push(id);
            }
        }
        all
    }

    /// Prépare la proposition avec les sessions lues dans la disposition.
    pub fn plan_resume(&mut self, sessions: &[Uuid]) {
        let mode = self.db.settings.reopen_sessions;
        let usable = |id: &&Uuid| self.db.get(**id).is_some_and(|e| e.status != EntryStatus::Locked);
        let sessions: Vec<_> = sessions.iter().filter(usable).map(|id| (*id, true)).collect();
        self.resume =
            (mode != Reopen::Never && !sessions.is_empty()).then(|| Resume { sessions, accepted: mode == Reopen::Always, parked: false });
    }

    /// La question est à l'écran. Elle passe après le coffre et l'accueil.
    pub fn resume_asking(&self) -> bool {
        self.resume.as_ref().is_some_and(|r| !r.parked && !r.accepted) && self.vault_dialog.is_none() && self.started_up()
    }

    /// Ni carnet fermé, ni première page.
    pub fn started_up(&self) -> bool {
        self.locked_notebook.is_none() && !self.ask_language && self.welcome.is_none()
    }

    /// Le coffre vient de s'ouvrir, ou d'être refusé.
    pub fn resume_after_vault(&mut self, opened: bool) {
        if let Some(r) = &mut self.resume {
            r.parked = !opened;
            r.accepted &= opened;
        }
    }

    /// Chaque image : lance les sessions acceptées, le coffre d'abord.
    pub fn poll_resume(&mut self) {
        if !self.resume.as_ref().is_some_and(|r| r.accepted) || self.vault_dialog.is_some() || !self.started_up() {
            return;
        }
        if self.vault_exists() && self.vault.is_none() {
            return self.ask_vault();
        }
        let sessions = self.resume.take().map(|r| r.sessions).unwrap_or_default();
        self.launch_resumed(sessions.into_iter().filter(|s| s.1).map(|s| s.0).collect());
    }

    pub fn resume_modal(&mut self, ctx: &egui::Context) {
        if !self.resume_asking() {
            return;
        }
        let p = theme::palette(ctx);
        let locked = self.vault_exists() && self.vault.is_none();
        let Some(r) = &mut self.resume else { return };
        let (mut go, mut no) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("resume")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(trn!("Rouvrir {n} session(s) de la dernière fois ?", n = r.sessions.len())).heading());
            ui.add_space(theme::SPACE_M);
            let height = (ctx.content_rect().height() - 260.0).clamp(80.0, 320.0);
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
                for (id, on) in &mut r.sessions {
                    let Some(e) = self.db.get(*id) else { continue };
                    ui.horizontal(|ui| {
                        let check = ui.checkbox(on, "");
                        check.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, &e.name));
                        ui.label(theme::icon(crate::icon_ui::shown_glyph(e), 13.0).color(HublotApp::entry_tint(&p, e)));
                        let what = format!("{}  ·  {}", e.name, e.type_label());
                        if ui.add(egui::Label::new(what).truncate().sense(egui::Sense::click())).clicked() {
                            *on = !*on;
                        }
                    });
                }
            });
            ui.add_space(theme::SPACE_M);
            if locked {
                ui.label(RichText::new(tr!("Hublot demandera d'abord ton mot de passe maître.")).color(p.muted));
            }
            ui.label(RichText::new(tr!("Pour ne plus demander : Réglages › Connexions.")).small().color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let some = r.sessions.iter().any(|s| s.1);
                go = ui.add_enabled_ui(some, |ui| theme::primary_button(ui, ic::PLAY, tr!("Rouvrir")).clicked()).inner;
                no = ui.button(tr!("Pas maintenant")).clicked();
            });
        });
        if go {
            r.accepted = true;
            r.sessions.retain(|s| s.1);
        } else if no || resp.should_close() {
            self.resume = None;
        }
    }

    /// Proposition fictive, pour la démo et les captures.
    pub fn demo_resume(&mut self) {
        let sessions = self.db.entries.iter().take(5).map(|e| (e.id, true)).collect();
        self.resume = Some(Resume { sessions, accepted: false, parked: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, step};

    fn ids(a: &HublotApp) -> Vec<Uuid> {
        a.db.entries.iter().map(|e| e.id).collect()
    }

    /// Nouvelle application sur le même dossier, comme après un redémarrage.
    fn restart(a: HublotApp) -> HublotApp {
        let (path, ctx) = (a.db_path.clone(), a.ctx.clone());
        a.db.save(&path).unwrap();
        let mut b = HublotApp::open(&ctx, hublot_core::Database::load(&path).unwrap(), path, None, a.vault_path.clone());
        b.load_layout();
        b
    }

    fn asked(a: &HublotApp) -> Vec<Uuid> {
        a.resume.iter().flat_map(|r| r.sessions.iter().map(|s| s.0)).collect()
    }

    /// Sessions sans réseau : une fiche web, jamais chargée sans fenêtre.
    fn open_sessions(a: &mut HublotApp, names: &[&str]) -> Vec<Uuid> {
        names
            .iter()
            .map(|n| {
                let mut e = hublot_core::Entry::new(*n, hublot_core::Protocol::Web);
                e.host = "https://192.0.2.1".into();
                let id = e.id;
                a.db.upsert(e.clone());
                let kind = crate::session::SessionKind::Web(Box::new(crate::web_embed::WebHost::new(String::new())));
                let record = hublot_core::journal::Record::new(&e, false);
                a.open_tab(Tab::Session(Box::new(crate::session::Session::new(id, kind, record))));
                id
            })
            .collect()
    }

    #[test]
    fn arret_brutal_ordre_garde() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let open = open_sessions(&mut a, &["c", "a", "b"]);
        // Aucune attente : l'ouverture d'une session s'écrit tout de suite, sans fermeture propre.
        a.persist_layout();
        let mut b = restart(a);
        assert_eq!(asked(&b), open, "ordre des onglets");
        assert!(b.resume_asking() && b.overlay_open(), "les sessions natives s'effacent derrière la question");
        // Fermée sans réponse : la proposition revient la fois suivante.
        b.write_layout();
        let mut c = restart(b);
        assert_eq!(asked(&c), open);
        c.resume = None;
        c.write_layout();
        assert!(asked(&restart(c)).is_empty(), "refusée : oubliée");
    }

    #[test]
    fn session_fermee_oubliee() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let open = open_sessions(&mut a, &["a", "b"]);
        a.persist_layout();
        a.close_tab(0);
        a.persist_layout();
        assert_eq!(asked(&restart(a)), [open[1]]);
    }

    #[test]
    fn fiches_supprimees_ou_verrouillees_ignorees() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let known = ids(&a);
        a.db.entries[0].status = EntryStatus::Locked;
        a.plan_resume(&[Uuid::from_u128(9), known[0], known[1]]);
        assert_eq!(asked(&a), [known[1]]);
        a.plan_resume(&[Uuid::from_u128(9)]);
        assert!(a.resume.is_none());
    }

    #[test]
    fn reglage_jamais_ou_toujours() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let known = ids(&a);
        a.db.settings.reopen_sessions = Reopen::Never;
        a.plan_resume(&known);
        assert!(a.resume.is_none());
        a.db.settings.reopen_sessions = Reopen::Always;
        a.plan_resume(&known);
        assert!(!a.resume_asking());
        a.poll_resume();
        assert!(a.resume.is_none());
        assert_eq!(a.sessions_to_keep(), known, "la file reste retenue jusqu'à l'ouverture");
    }

    /// Un groupe lancé pendant la reprise passe devant, sans faire perdre les sessions qui attendent.
    #[test]
    fn un_groupe_lance_pendant_la_reprise_ne_perd_rien() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        let known = ids(&a);
        a.launch_resumed(known.clone());
        a.launch_all(vec![known[1]]);
        assert_eq!(a.sessions_to_keep(), [known[1], known[0]]);
    }

    #[test]
    fn coffre_refuse_la_proposition_attend() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        hublot_core::Vault::create(&a.vault_path, "essai fictif").unwrap();
        a.db.settings.reopen_sessions = Reopen::Always;
        let known = ids(&a);
        a.plan_resume(&known);
        a.poll_resume();
        assert!(a.vault_dialog.is_some() && !a.launch_queue.busy(), "le coffre d'abord");
        a.vault_dialog = None;
        a.resume_after_vault(false);
        a.poll_resume();
        assert!(a.vault_dialog.is_none() && !a.resume_asking(), "ni question ni coffre en boucle");
        assert_eq!(a.sessions_to_keep(), known);
        a.vault = Some(hublot_core::Vault::open(&a.vault_path, "essai fictif").unwrap());
        a.resume_after_vault(true);
        assert!(a.resume_asking());
    }

    #[test]
    fn demo_jamais_enregistree() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        a.demo = true;
        open_sessions(&mut a, &["a"]);
        a.persist_layout();
        a.write_layout();
        assert!(!crate::layout::path_for(&a.db_path).exists());
    }

    #[test]
    fn la_question_se_dessine() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = app(dir.path());
        a.demo_resume();
        step(&mut a, vec![]);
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
        assert!(a.resume.is_none(), "Échap vaut « Pas maintenant »");
    }
}
