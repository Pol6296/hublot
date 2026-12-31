//! Confirmation avant de fermer une session connectée, ou Hublot avec des sessions ouvertes.
use eframe::egui::{self, RichText};

use crate::app::{HublotApp, Tab};
use crate::session::SessionKind;
use crate::theme::{self, ic};

/// Ce que l'utilisateur veut fermer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Closing {
    /// Un onglet, par sa clé : sa place peut changer pendant la question.
    Tab(u64),
    Window,
}

impl HublotApp {
    /// Session distante connectée dans cet onglet ? Une page web ou une liste de VM se rouvre sans rien perdre.
    fn live(tab: &Tab) -> bool {
        use SessionKind::*;
        matches!(tab, Tab::Session(s) if matches!(s.kind, Ssh(_) | Line(_) | Shell(_) | Vnc(_) | Rdp(_)) && s.connected())
    }

    /// Ferme l'onglet à la demande de l'utilisateur, après confirmation si une session y est connectée.
    pub fn request_close(&mut self, i: usize) {
        match self.tabs.get(i) {
            Some(Tab::Editor(ed)) if ed.unsaved() => self.unsaved_prompt = Some(ed.entry.id),
            Some(t) if self.db.settings.confirm_close && Self::live(t) => self.closing = self.tab_key(i).map(Closing::Tab),
            _ => self.close_tab(i),
        }
    }

    /// Croix de la fenêtre : retenue tant que des sessions sont connectées.
    pub fn guard_window(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.leaving || !self.db.settings.confirm_close {
            return;
        }
        if self.tabs.iter().any(Self::live) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = Some(Closing::Window);
        }
    }

    pub fn closing_modal(&mut self, ctx: &egui::Context) {
        let Some(what) = self.closing else { return };
        let live: Vec<(usize, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| Self::live(t) && (what == Closing::Window || self.tab_key(*i).map(Closing::Tab) == Some(what)))
            .map(|(i, t)| (i, t.entry_id().and_then(|id| self.db.get(id)).map_or_else(|| tr!("Session").into(), |e| e.name.clone())))
            .collect();
        if live.is_empty() {
            // La session s'est terminée pendant la question : plus rien à perdre.
            self.closing = None;
            return;
        }
        let p = theme::palette(ctx);
        let (title, verb) = match what {
            Closing::Tab(_) => (tr!("Fermer la session de « {} » ?", live[0].1), tr!("Fermer la session")),
            Closing::Window => (trn!("Fermer Hublot et {} session(s) ?", live.len()), tr!("Fermer Hublot")),
        };
        let (mut go, mut stay, mut never) = (false, false, false);
        let resp = egui::Modal::new(egui::Id::unique("fermer-session")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.add(egui::Label::new(RichText::new(title).heading()).wrap());
            ui.add_space(theme::SPACE_M);
            if what == Closing::Window {
                let names: Vec<&str> = live.iter().take(6).map(|(_, n)| n.as_str()).collect();
                let more = if live.len() > 6 { "…" } else { "" };
                ui.add(egui::Label::new(format!("{}{more}", names.join(", "))).wrap());
                ui.add_space(theme::SPACE_S);
            }
            let text = tr!(
                "Une session Bureau à distance reste ouverte sur le serveur. Une commande en cours en SSH ou PowerShell peut s'arrêter."
            );
            ui.add(egui::Label::new(RichText::new(text).color(p.muted)).wrap());
            ui.add_space(theme::SPACE_M);
            ui.checkbox(&mut self.closing_never, tr!("Ne plus demander"))
                .on_hover_text(tr!("Réglages › Connexions › Sessions, pour revenir dessus"));
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                stay = theme::primary_button(ui, ic::BACK, tr!("Garder ouvert")).clicked();
                go = ui.button(RichText::new(verb).color(p.danger)).clicked();
            });
        });
        stay |= resp.should_close();
        if !go && !stay {
            return;
        }
        self.closing = None;
        never |= std::mem::take(&mut self.closing_never);
        if stay {
            return;
        }
        if never {
            self.db.settings.confirm_close = false;
            self.save();
        }
        match what {
            Closing::Tab(_) => self.close_tab(live[0].0),
            Closing::Window => {
                self.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use hublot_core::journal::Record;

    fn shell(app: &HublotApp, i: usize) -> Tab {
        let args = vec!["/q".into(), "/k".into(), "prompt $g".into()];
        let term = crate::term_embed::Terminal::spawn(&app.ctx, "cmd.exe".into(), args).unwrap();
        let record = Record::new(&app.db.entries[i], false);
        Tab::Session(Box::new(Session::new(app.db.entries[i].id, SessionKind::Shell(Box::new(term)), record)))
    }

    #[test]
    fn une_session_connectee_demande_avant_de_se_fermer() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::drawn_app(dir.path());
        let tab = shell(&app, 0);
        app.open_tab(tab);
        app.open_tab(Tab::Settings);
        crate::app::tests::step(&mut app, vec![]);
        app.request_close(1);
        assert!(app.closing.is_none() && app.tabs.len() == 1, "les réglages se ferment sans rien demander");
        app.request_close(0);
        assert_eq!(app.closing, Some(Closing::Tab(app.tab_key(0).unwrap())));
        assert_eq!(app.tabs.len(), 1, "la session vit encore");
        assert!(app.overlay_open(), "la question passe devant une session Bureau à distance");

        app.closing = None;
        app.db.settings.confirm_close = false;
        app.request_close(0);
        assert!(app.tabs.is_empty(), "réglage coupé : fermée tout de suite");
    }

    #[test]
    fn la_fenetre_attend_la_reponse() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = crate::app::tests::app(dir.path());
        let ctx = app.ctx.clone();
        let close = |app: &mut HublotApp| {
            let mut input = egui::RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            let mut out = ctx.run_ui(input, |ui| app.guard_window(ui.ctx()));
            out.textures_delta.clear();
            out.viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::CancelClose)
        };
        assert!(!close(&mut app), "aucune session : rien à demander");
        let tab = shell(&app, 0);
        app.open_tab(tab);
        assert!(close(&mut app));
        assert_eq!(app.closing, Some(Closing::Window));
        app.leaving = true;
        assert!(!close(&mut app), "départ accepté");
    }
}
