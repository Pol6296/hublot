//! Réglages › Supervision : serveurs Zabbix et Grafana, jeton gardé dans le coffre.
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{self, RichText};
use hublot_core::supervision::{parse_base, Config, Failure, Server, ServerKind, Token, TvContent};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::state::{read, Data, Resume};
use super::{duration, now};
use crate::app::HublotApp;
use crate::settings_ui::block;
use crate::theme::{self, ic, Palette};

const CLEAR_TOKEN: &str = "Le jeton circule en clair : utilise https:// dès que possible.";
const BAD_CERT: &str = "N'accepte que si tu connais ce serveur : une machine qui se fait passer pour lui pourrait lire le jeton.";
const GRAFANA_CERT: &str =
    "Ce choix vaut pour la liste des dashboards. Leurs pages, dans un onglet ou sur la TV, demandent un certificat reconnu par Windows.";

#[derive(Default)]
pub struct SettingsState {
    pub form: Option<Form>,
    /// Serveur dont la suppression attend une confirmation.
    pub confirm: Option<Uuid>,
}

#[derive(Default)]
enum Test {
    #[default]
    None,
    Running(Receiver<Result<Data, Failure>>),
    Done(Result<String, String>),
}

#[derive(Default, PartialEq, Debug)]
struct Errors {
    name: Option<&'static str>,
    url: Option<&'static str>,
    token: Option<&'static str>,
}

/// Serveur en cours de saisie.
pub struct Form {
    /// `None` : nouveau serveur.
    id: Option<Uuid>,
    kind: ServerKind,
    name: String,
    url: String,
    folder: String,
    accept: bool,
    /// Vide pour un serveur existant : son jeton est gardé.
    token: Zeroizing<String>,
    errors: Errors,
    test: Test,
}

impl Form {
    fn new(server: Option<&Server>) -> Self {
        let s = server.cloned();
        Self {
            id: s.as_ref().map(|s| s.id),
            kind: s.as_ref().map_or(ServerKind::Zabbix, |s| s.kind),
            accept: s.as_ref().is_some_and(|s| s.accept_invalid_cert),
            name: s.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
            url: s.as_ref().map(|s| s.url.clone()).unwrap_or_default(),
            folder: s.map(|s| s.folder).unwrap_or_default(),
            token: Zeroizing::default(),
            errors: Errors::default(),
            test: Test::None,
        }
    }

    /// Serveur et jeton saisis. Le dossier ne sert qu'à Zabbix.
    fn check(&self) -> Result<(Server, Option<Token>), Errors> {
        let mut e = Errors::default();
        let name = self.name.trim();
        if name.is_empty() {
            e.name = Some("Donne un nom à ce serveur.");
        }
        let url = parse_base(&self.url);
        if url.is_none() {
            e.url = Some("Adresse attendue : https://serveur ou https://serveur/chemin, sans identifiant ni « ? ».");
        }
        let token = Token::new(&self.token);
        if token.is_none() && !self.token.trim().is_empty() {
            e.token = Some("Ce jeton contient un caractère impossible : recopie-le.");
        } else if token.is_none() && self.id.is_none() {
            e.token = Some("Colle le jeton créé dans le serveur.");
        }
        match url {
            Some(url) if e == Errors::default() => {
                let folder = if self.kind == ServerKind::Zabbix { self.folder.clone() } else { String::new() };
                let id = self.id.unwrap_or_else(Uuid::new_v4);
                Ok((Server { id, kind: self.kind, name: name.into(), url, folder, accept_invalid_cert: self.accept }, token))
            }
            _ => Err(e),
        }
    }
}

/// Configuration avec ce serveur ajouté ou modifié ; les pages TV suivent sa nouvelle adresse.
fn with_server(config: &Config, server: &Server) -> Config {
    let mut c = config.clone();
    match c.servers.iter_mut().find(|s| s.id == server.id) {
        Some(s) => {
            let old = std::mem::replace(s, server.clone());
            for p in &mut c.tv {
                if let TvContent::Dashboard { server: id, url, .. } = &mut p.content {
                    if let Some(rest) = url.strip_prefix(&old.url).filter(|_| *id == server.id) {
                        *url = format!("{}{rest}", server.url);
                    }
                }
            }
        }
        None => c.servers.push(server.clone()),
    }
    c
}

fn kind_label(kind: ServerKind) -> &'static str {
    match kind {
        ServerKind::Zabbix => "Zabbix",
        ServerKind::Grafana => "Grafana",
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n > 1 { "s" } else { "" })
}

fn success(data: &Data) -> String {
    match data {
        Data::Zabbix(s) => {
            format!(
                "Connexion réussie : Zabbix {}, {}, {}.",
                s.version,
                plural(s.hosts.len(), "hôte"),
                plural(s.problems.len(), "problème")
            )
        }
        Data::Grafana(d) => format!("Connexion réussie : {}.", plural(d.len(), "dashboard")),
    }
}

/// Message sous un champ : icône colorée, texte lisible dans tous les thèmes.
pub fn note(ui: &mut egui::Ui, p: &Palette, glyph: &str, color: egui::Color32, text: &str) {
    ui.horizontal_top(|ui| {
        // Icône à la hauteur de la première ligne du texte.
        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 20.0), egui::Sense::hover());
        let font = egui::FontId::new(13.0, egui::FontFamily::Name("icons".into()));
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, font, color);
        ui.add(egui::Label::new(RichText::new(text).size(13.0).color(p.text)).wrap());
    });
}

/// Bloc de réglages dont l'explication reste lisible (13 points).
pub fn panel(ui: &mut egui::Ui, p: &Palette, title: &str, hint: &str, add: impl FnOnce(&mut egui::Ui)) {
    block(ui, p, title, "", |ui| {
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(13.0).color(p.muted));
            ui.add_space(theme::SPACE_M);
        }
        add(ui);
    });
}

/// Champ avec son libellé au-dessus et son erreur dessous. `true` : modifié.
fn field(ui: &mut egui::Ui, p: &Palette, label: &str, error: Option<&str>, edit: egui::TextEdit) -> bool {
    let l = ui.label(label);
    let r = ui.add(edit.desired_width(ui.available_width().min(460.0))).labelled_by(l.id);
    if let Some(e) = error {
        note(ui, p, ic::WARNING, p.danger, e);
    }
    ui.add_space(theme::SPACE_M);
    r.changed()
}

impl HublotApp {
    /// Page des Réglages. L'enregistrement se fait ici, pas dans `data.json`.
    pub fn supervision_settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.supervision.unreadable {
            block(ui, p, "Configuration illisible", "", |ui| {
                let path = self.db_path.with_file_name("supervision.json");
                let text =
                    format!("{} ne peut pas être lu. Hublot n'y touche pas : corrige-le ou renomme-le, puis relance.", path.display());
                note(ui, p, ic::WARNING, p.danger, &text);
            });
            return;
        }
        // La saisie prend la place de la liste : ses boutons restent à l'écran.
        if self.supervision.settings.form.is_some() {
            self.server_form(ui, p);
        } else {
            self.server_list(ui, p);
        }
    }

    fn server_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (mut edit, mut add) = (None, false);
        panel(ui, p, "Serveurs", "Lecture seule : rien n'est modifié dans Zabbix ni dans Grafana.", |ui| {
            let sup = &mut self.supervision;
            if sup.config.servers.is_empty() {
                ui.label(RichText::new("Aucun serveur. Ajoute un Zabbix pour voir l'état de tes fiches.").color(p.muted));
            }
            for s in &sup.config.servers {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&s.name).family(theme::semibold()));
                    ui.label(RichText::new(kind_label(s.kind)).size(13.0).color(p.muted));
                });
                let scope = match s.kind {
                    ServerKind::Zabbix if s.folder.is_empty() => " · toutes les fiches".to_string(),
                    ServerKind::Zabbix => format!(" · {}", s.folder.replace('/', " › ")),
                    ServerKind::Grafana => String::new(),
                };
                ui.add(egui::Label::new(RichText::new(format!("{}{scope}", s.url)).size(13.0).color(p.muted)).truncate());
                let poll = sup.polls.get(&s.id);
                let failure = poll.and_then(|p| p.failure.clone());
                match (failure, poll.and_then(|p| p.last_ok)) {
                    (Some(f), _) => note(ui, p, ic::WARNING, p.danger, &f),
                    _ if self.vault.is_none() => note(ui, p, ic::LOCK, p.muted, "Ouvre le coffre pour lire ce serveur."),
                    (None, Some(at)) => note(ui, p, ic::CHECK, p.ok, &format!("Lu il y a {}", duration(now() - at))),
                    (None, None) => note(ui, p, ic::REFRESH, p.muted, "Premier relevé en cours"),
                }
                ui.horizontal(|ui| {
                    let name = |r: egui::Response, verb: &str| {
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verb} {}", s.name)));
                        r.clicked()
                    };
                    if name(theme::icon_button(ui, ic::EDIT, "Modifier"), "Modifier") {
                        edit = Some(Form::new(Some(s)));
                    }
                    if name(theme::icon_button(ui, ic::CLOSE, "Supprimer…"), "Supprimer") {
                        sup.settings.confirm = Some(s.id);
                    }
                });
                ui.add_space(theme::SPACE_ML);
            }
            add = theme::primary_button(ui, ic::ADD, "Ajouter un serveur").clicked();
        });
        if add {
            edit = Some(Form::new(None));
        }
        if edit.is_some() {
            self.supervision.settings.form = edit;
        }
    }

    fn server_form(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let folders = self.db.folder_tree();
        let Some(f) = self.supervision.settings.form.as_mut() else { return };
        if let Test::Running(rx) = &f.test {
            match rx.try_recv() {
                Ok(r) => f.test = Test::Done(r.map(|d| success(&d)).map_err(|e| format!("Échec : {e}."))),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => f.test = Test::None,
                Err(_) => {}
            }
        }
        let (mut save, mut test, mut cancel) = (false, false, false);
        let title = if f.id.is_some() { "Modifier le serveur" } else { "Nouveau serveur" };
        block(ui, p, title, "", |ui| {
            let mut changed = false;
            ui.label("Type");
            ui.horizontal(|ui| {
                for k in [ServerKind::Zabbix, ServerKind::Grafana] {
                    changed |= ui.radio_value(&mut f.kind, k, kind_label(k)).changed();
                }
            });
            ui.add_space(theme::SPACE_M);
            changed |= field(ui, p, "Nom", f.errors.name, egui::TextEdit::singleline(&mut f.name).hint_text("Zabbix Acme"));
            changed |= field(ui, p, "Adresse", f.errors.url, egui::TextEdit::singleline(&mut f.url).hint_text("https://zabbix.acme.test"));
            if f.url.trim().to_ascii_lowercase().starts_with("http://") {
                note(ui, p, ic::WARNING, p.warn, CLEAR_TOKEN);
                ui.add_space(theme::SPACE_M);
            }
            let hint = if f.id.is_some() { "Laisse vide pour garder le jeton enregistré" } else { "Gardé dans le coffre" };
            let edit = egui::TextEdit::singleline(&mut *f.token).password(true).hint_text(hint);
            changed |= field(ui, p, "Jeton", f.errors.token, edit);
            if f.kind == ServerKind::Zabbix {
                let l = ui.label("Dossier du client");
                let shown = |s: &str| if s.is_empty() { "Toutes les fiches".to_string() } else { s.replace('/', " › ") };
                egui::ComboBox::from_id_salt("supervision-folder")
                    .selected_text(shown(&f.folder))
                    .width(ui.available_width().min(460.0))
                    .show_ui(ui, |ui| {
                        for choice in std::iter::once(String::new()).chain(folders) {
                            let label = shown(&choice);
                            changed |= ui.selectable_value(&mut f.folder, choice, label).changed();
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.label(RichText::new("Deux clients peuvent avoir les mêmes adresses IP.").size(12.0).color(p.muted));
                ui.add_space(theme::SPACE_M);
            }
            changed |= ui.checkbox(&mut f.accept, "Accepter un certificat non reconnu").changed();
            note(ui, p, ic::WARNING, p.warn, BAD_CERT);
            if f.kind == ServerKind::Grafana {
                note(ui, p, ic::INFO, p.muted, GRAFANA_CERT);
            }
            ui.add_space(theme::SPACE_ML);
            if changed {
                // L'essai portait sur l'ancienne saisie.
                f.test = Test::None;
                f.errors = Errors::default();
            }
            match &f.test {
                Test::None => {}
                Test::Running(_) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Connexion en cours…");
                    });
                }
                Test::Done(Ok(t)) => note(ui, p, ic::CHECK, p.ok, t),
                Test::Done(Err(t)) => note(ui, p, ic::WARNING, p.danger, t),
            }
            ui.horizontal_wrapped(|ui| {
                save = theme::primary_button(ui, ic::CHECK, "Enregistrer").clicked();
                let idle = !matches!(f.test, Test::Running(_));
                test = ui.add_enabled_ui(idle, |ui| theme::icon_button(ui, ic::NETWORK, "Tester la connexion").clicked()).inner;
                cancel = ui.add(egui::Button::new("Annuler").min_size(egui::vec2(0.0, 32.0))).clicked();
            });
        });
        if save {
            self.save_server();
        } else if test {
            self.test_server();
        } else if cancel {
            self.supervision.settings.form = None;
        }
    }

    /// Enregistre la saisie. Coffre fermé : il est demandé, et la saisie reste.
    pub fn save_server(&mut self) {
        let Some(f) = self.supervision.settings.form.as_mut() else { return };
        let (server, token) = match f.check() {
            Ok(v) => v,
            Err(e) => {
                f.errors = e;
                return;
            }
        };
        let Some(vault) = self.vault.as_mut() else {
            self.ask_vault();
            self.supervision.resume = Some(Resume::SaveServer);
            return;
        };
        let old = vault.get(server.id).map(|t| Zeroizing::new(t.to_string()));
        match &token {
            None if old.is_none() => {
                f.errors.token = Some("Ce serveur n'a pas encore de jeton : colle-le ici.");
                return;
            }
            None => {}
            Some(t) => {
                if let Err(e) = vault.set(server.id, t.expose()) {
                    self.toasts.error(format!("Jeton non enregistré : {e:#}"));
                    return;
                }
            }
        }
        if !self.commit_supervision(with_server(&self.supervision.config, &server)) {
            // Configuration refusée : le coffre revient comme avant.
            if let (Some(v), Some(_)) = (self.vault.as_mut(), &token) {
                let _ = match &old {
                    Some(t) => v.set(server.id, t),
                    None => v.remove(server.id),
                };
            }
            return;
        }
        self.supervision.reset(server.id);
        self.supervision.settings.form = None;
        if let (Some(v), true) = (&self.vault, self.supervision.tv.is_some()) {
            self.supervision.keep_tokens(v);
        }
        self.toasts.ok(format!("{} enregistré", server.name));
    }

    fn test_server(&mut self) {
        let Some(f) = self.supervision.settings.form.as_mut() else { return };
        let (server, token) = match f.check() {
            Ok(v) => v,
            Err(e) => {
                f.errors = e;
                return;
            }
        };
        if self.demo || cfg!(test) {
            self.toasts.info("Mode démo : aucune connexion");
            return;
        }
        let Some(token) = token.or_else(|| self.vault.as_ref()?.get(server.id).and_then(Token::new)) else {
            if self.vault.is_some() {
                f.errors.token = Some("Ce serveur n'a pas encore de jeton : colle-le ici.");
            } else {
                self.ask_vault();
            }
            return;
        };
        let (tx, rx) = channel();
        f.test = Test::Running(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&super::http::WinHttp, &server, &token));
            ctx.request_repaint();
        });
    }

    pub fn delete_server(&mut self, id: Uuid) {
        let mut config = self.supervision.config.clone();
        config.remove_server(id);
        if !self.commit_supervision(config) {
            return;
        }
        // Coffre fermé : le jeton orphelin sera purgé à sa prochaine ouverture.
        if let Some(v) = self.vault.as_mut() {
            let _ = v.remove(id);
        }
        self.supervision.forget(id);
        if self.supervision.settings.form.as_ref().is_some_and(|f| f.id == Some(id)) {
            self.supervision.settings.form = None;
        }
        self.toasts.ok("Serveur supprimé");
    }

    /// Confirmation de suppression, au-dessus de tout.
    pub fn supervision_modal(&mut self, ctx: &egui::Context) {
        self.supervision_next();
        let Some(id) = self.supervision.settings.confirm else { return };
        let Some(name) = self.supervision.config.server(id).map(|s| s.name.clone()) else {
            self.supervision.settings.confirm = None;
            return;
        };
        let p = theme::palette(ctx);
        let (mut delete, mut cancel) = (false, false);
        let resp = egui::Modal::new(egui::Id::unique("supervision-delete")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(format!("Supprimer « {name} » ?")).heading());
            ui.add_space(theme::SPACE_S);
            let text = "Son jeton, les hôtes choisis à la main et ses pages TV seront effacés. Rien ne change sur le serveur.";
            ui.label(RichText::new(text).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                // Texte courant sur fond neutre : blanc sur rouge serait trop peu contrasté.
                let button = egui::Button::new("Supprimer le serveur").stroke(egui::Stroke::new(1.5, p.danger));
                delete = ui.add(button.min_size(egui::vec2(0.0, 32.0))).clicked();
                cancel = ui.add(egui::Button::new("Annuler").min_size(egui::vec2(0.0, 32.0))).clicked();
            });
        });
        if delete || cancel || resp.should_close() {
            self.supervision.settings.confirm = None;
        }
        if delete {
            self.delete_server(id);
        }
    }

    /// Ouvre la page des Réglages sur un nouveau serveur, sans perdre une saisie en cours.
    pub fn open_supervision_settings(&mut self) {
        self.settings_page = crate::settings_ui::SettingsPage::Supervision;
        self.open_tab(crate::app::Tab::Settings);
        if self.supervision.settings.form.is_none() && !self.supervision.unreadable {
            self.supervision.settings.form = Some(Form::new(None));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use hublot_core::supervision::TvPage;

    use super::super::state::tests::{server, JETON};
    use super::*;

    impl Form {
        pub fn filled(name: &str, url: &str, token: &str) -> Self {
            Self { name: name.into(), url: url.into(), token: Zeroizing::new(token.into()), ..Self::new(None) }
        }
    }

    #[test]
    fn saisie_controlee_champ_par_champ() {
        let e = Form::filled(" ", "zabbix", "").check().unwrap_err();
        assert!(e.name.is_some() && e.url.is_some() && e.token.is_some());
        let e = Form::filled("Z", "https://z.exemple.test?token=x", "a b").check().unwrap_err();
        assert!(e.name.is_none() && e.url.is_some() && e.token.is_some());
        let (s, t) = Form::filled(" Z ", "https://z.exemple.test/", JETON).check().unwrap();
        assert_eq!((s.name.as_str(), s.url.as_str(), t.unwrap().expose()), ("Z", "https://z.exemple.test", JETON));
        let known = server("a", "Clients/Acme");
        let (s, t) = Form::new(Some(&known)).check().unwrap();
        assert!(s == known && t.is_none(), "jeton vide : l'ancien est gardé");
        let mut g = Form::new(Some(&known));
        g.kind = ServerKind::Grafana;
        assert_eq!(g.check().unwrap().0.folder, "");
    }

    #[test]
    fn pages_tv_suivent_l_adresse() {
        let mut g = server("g", "");
        let dash = |s: &Server| TvPage {
            content: TvContent::Dashboard { server: s.id, title: "R".into(), url: format!("{}/d/a", s.url) },
            seconds: 30,
        };
        let c = Config { tv: vec![dash(&g)], servers: vec![g.clone()], ..Config::default() };
        g.url = "https://neuf.exemple.test/grafana".into();
        let c = with_server(&c, &g);
        assert_eq!((c.servers.len(), &c.tv[0]), (1, &dash(&g)));
    }
}
