//! Sessions affichées dans Hublot : SSH, VNC, PowerShell, web et bureau RDP (contrôle ActiveX).
use eframe::egui;
use uuid::Uuid;

use std::time::{Duration, Instant};

use crate::app::{HublotApp, Tab};
use crate::ssh_ui::SshAction;
use crate::theme::ic;
use crate::web_embed::WebAction;
use hublot_core::bitwarden::{entry_page, fill_script, nas_script, same_origin};
use hublot_core::session_end::{End, Retry, RETRY_DELAYS};
use hublot_core::{launch, CredentialMode};

pub enum SessionKind {
    Ssh(Box<crate::ssh_ui::SshHost>),
    /// PowerShell à distance, dans une pseudo-console.
    Shell(Box<crate::term_embed::Terminal>),
    /// Telnet ou port série.
    Line(Box<crate::line_ui::LineHost>),
    Vnc(Box<crate::vnc_ui::VncHost>),
    Rdp(Box<crate::rdp_embed::RdpHost>),
    Web(Box<crate::web_embed::WebHost>),
    /// Proxmox, vCenter ou ESXi : machines, consoles et interface web.
    Hyper(Box<crate::hyper_ui::HyperHost>),
    Veeam(Box<crate::veeam_ui::VeeamHost>),
}

pub struct Session {
    pub entry_id: Uuid,
    pub kind: SessionKind,
    /// Tunnel SSH par lequel passe la session (RDP et web).
    pub tunnel: Option<crate::tunnel_ui::TunnelHost>,
    /// Ligne à écrire au journal une fois connecté.
    pub record: hublot_core::journal::Record,
    retry: Retry,
    /// Prochain essai après une coupure : son numéro et son heure.
    next: Option<(usize, Instant)>,
    /// La fin de la session a déjà été traitée.
    handled: bool,
    /// Dernier état noté au journal technique.
    logged: Option<Life>,
}

/// Étape de la vie d'une session, pour le journal technique.
#[derive(Clone, Copy, PartialEq)]
enum Life {
    Connected,
    Retrying(usize),
    Ended,
}

impl Session {
    /// Note au journal technique une session connectée, coupée ou finie.
    fn log(&mut self) {
        use hublot_core::applog;
        let life = match self.next {
            Some((n, _)) => Life::Retrying(n),
            None if self.connected() => Life::Connected,
            None if self.ended() => Life::Ended,
            None => return,
        };
        if self.logged.replace(life) == Some(life) {
            return;
        }
        let name = &self.record.name;
        match (life, self.end()) {
            (Life::Connected, _) => applog::info(&format!("{name} : session connectée")),
            (Life::Retrying(n), Some(End::Network(m))) => applog::warn(&format!("{name} : {m}, essai {n} programmé")),
            (Life::Retrying(n), _) => applog::warn(&format!("{name} : session coupée, essai {n} programmé")),
            (Life::Ended, Some(End::Network(m) | End::Other(m))) => applog::error(&format!("{name} : {m}")),
            (Life::Ended, _) => applog::info(&format!("{name} : session terminée")),
        }
    }

    pub fn new(entry_id: Uuid, kind: SessionKind, record: hublot_core::journal::Record) -> Self {
        Self { entry_id, kind, tunnel: None, record, retry: Retry::default(), next: None, handled: false, logged: None }
    }

    pub fn with_tunnel(mut self, tunnel: Option<crate::tunnel_ui::TunnelHost>) -> Self {
        self.tunnel = tunnel;
        self
    }

    /// État « nouvel essai programmé », pour la démo.
    pub fn waiting(mut self) -> Self {
        self.next = Some((2, Instant::now() + Duration::from_secs(5)));
        self
    }

    /// Un nouvel essai est programmé.
    pub fn retrying(&self) -> bool {
        self.next.is_some()
    }

    /// Pourquoi la session est finie ; `None` si elle vit encore.
    fn end(&self) -> Option<End> {
        if let Some(t) = self.tunnel.as_ref().filter(|t| !t.ready() || t.restart) {
            return t.end();
        }
        match &self.kind {
            SessionKind::Ssh(h) => h.end(),
            SessionKind::Shell(t) => t.end(),
            SessionKind::Line(h) => h.end(),
            SessionKind::Rdp(r) => r.end(),
            // VNC et consoles : le protocole ne dit pas qui a fermé.
            _ => None,
        }
    }

    /// Dernier échec affiché dans l'onglet ; `None` si la session vit.
    pub fn failure(&self) -> Option<String> {
        match (&self.kind, self.end()) {
            (_, Some(End::Network(m) | End::Other(m))) => Some(m),
            (SessionKind::Hyper(h), _) => h.failure(),
            (SessionKind::Veeam(h), _) => h.failure(),
            (SessionKind::Vnc(v), _) => v.failure(),
            _ => None,
        }
    }

    /// Suit la vie de la session et la relance après une coupure.
    /// `true` : l'utilisateur s'est déconnecté, l'onglet peut se fermer.
    fn step(&mut self, ctx: &egui::Context, now: Instant) -> bool {
        if let Some(t) = self.tunnel.as_mut().filter(|t| t.ready()) {
            let restart = std::mem::take(&mut t.restart);
            match &mut self.kind {
                SessionKind::Rdp(r) if restart => r.restart(ctx),
                SessionKind::Web(w) => {
                    w.read_cert(ctx);
                    if restart {
                        w.reload();
                    }
                }
                _ => {}
            }
        }
        if self.connected() {
            self.retry.connected();
            self.next = None;
        }
        let Some(end) = self.end() else {
            self.handled = false;
            return false;
        };
        if let Some((_, at)) = self.next {
            if now < at {
                ctx.request_repaint_after((at - now).min(Duration::from_secs(1)));
                return false;
            }
            self.next = None;
            self.handled = false;
            if let Some(t) = &mut self.tunnel {
                t.reconnect(ctx);
                return false;
            }
            match &mut self.kind {
                SessionKind::Ssh(h) => h.reconnect(ctx),
                SessionKind::Line(h) => h.reconnect(ctx),
                SessionKind::Rdp(r) => r.restart(ctx),
                _ => {}
            }
            return false;
        }
        if std::mem::replace(&mut self.handled, true) {
            return false;
        }
        let (busy, may_retry) = match &self.kind {
            SessionKind::Ssh(h) => (h.busy(), true),
            SessionKind::Rdp(r) => (false, r.may_retry()),
            SessionKind::Line(_) => (false, true),
            // Seul son tunnel peut être coupé.
            SessionKind::Web(_) => (false, true),
            _ => (false, false),
        };
        if may_retry {
            self.next = self.retry.next(&end).map(|(n, wait)| (n, now + wait));
            ctx.request_repaint();
        }
        end == End::ByUser && !busy
    }

    /// Attente avant le prochain essai.
    fn retry_ui(&mut self, ui: &mut egui::Ui) {
        let Some((n, at)) = self.next else { return };
        let why = match self.end() {
            Some(End::Network(m)) => m,
            _ => String::new(),
        };
        let p = crate::theme::palette(ui.ctx());
        let rect = ui.available_rect_before_wrap();
        let secs = at.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64;
        crate::ssh_ui::centered(ui, rect, |ui| {
            ui.label(egui::RichText::new(tr!("Connexion coupée")).heading());
            ui.add_space(crate::theme::SPACE_M);
            if !why.is_empty() && why != tr!("Connexion coupée") {
                ui.label(egui::RichText::new(why).color(p.muted));
                ui.add_space(crate::theme::SPACE_S);
            }
            ui.label(egui::RichText::new(tr!("Essai {n} sur {} dans {secs} s", RETRY_DELAYS.len(), n = n, secs = secs)).strong());
            ui.add_space(crate::theme::SPACE_L);
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, ic::REFRESH, tr!("Réessayer maintenant")).clicked() {
                    self.next = Some((n, Instant::now()));
                }
                if ui.button(tr!("Annuler")).clicked() {
                    self.next = None;
                }
            });
        });
        ui.allocate_rect(rect, egui::Sense::hover());
    }

    pub fn glyph(&self) -> &'static str {
        match self.kind {
            SessionKind::Ssh(_) | SessionKind::Shell(_) | SessionKind::Line(_) => ic::TERMINAL,
            SessionKind::Rdp(_) | SessionKind::Vnc(_) => ic::DESKTOP,
            SessionKind::Web(_) => ic::GLOBE,
            SessionKind::Hyper(_) => ic::LAYERS,
            SessionKind::Veeam(_) => ic::BACKUP,
        }
    }

    /// Une fenêtre de l'onglet est ouverte : les sessions voisines passent dessous.
    pub fn modal(&self) -> bool {
        match &self.kind {
            SessionKind::Hyper(h) => h.modal(),
            SessionKind::Veeam(h) => h.modal(),
            _ => false,
        }
    }

    /// Page web affichée par la session.
    pub fn web(&self) -> Option<&crate::web_embed::WebHost> {
        match &self.kind {
            SessionKind::Web(w) => Some(w),
            SessionKind::Hyper(h) => h.web(),
            _ => None,
        }
    }
}

impl Session {
    /// Connexion lancée. Un bureau RDP ou une page web attend que son onglet soit dessiné.
    pub fn started(&self) -> bool {
        if let Some(t) = self.tunnel.as_ref().filter(|t| !t.ready()) {
            return t.asking() || t.end().is_some();
        }
        match &self.kind {
            SessionKind::Rdp(r) => r.launched(),
            SessionKind::Web(w) => w.launched(),
            _ => true,
        }
    }

    /// Réellement connectée : ni en cours de connexion, ni refusée, ni finie.
    pub fn connected(&self) -> bool {
        if self.tunnel.as_ref().is_some_and(|t| !t.ready() || t.restart) {
            return false;
        }
        match &self.kind {
            SessionKind::Ssh(h) => h.ready(),
            SessionKind::Shell(t) => !t.exited(),
            SessionKind::Line(h) => h.ready(),
            SessionKind::Vnc(v) => !v.connecting() && !v.ended(),
            SessionKind::Rdp(r) => !r.connecting() && !r.ended(),
            SessionKind::Web(w) => w.open(),
            SessionKind::Hyper(h) => h.ready(),
            SessionKind::Veeam(h) => h.ready(),
        }
    }

    /// Session finie : l'onglet peut reprendre la fiche ou se reconnecter.
    pub fn ended(&self) -> bool {
        if let Some(t) = self.tunnel.as_ref().filter(|t| !t.ready() || t.restart) {
            return t.end().is_some();
        }
        match &self.kind {
            SessionKind::Ssh(h) => h.ended(),
            SessionKind::Shell(t) => t.exited(),
            SessionKind::Line(h) => h.ended(),
            SessionKind::Vnc(v) => v.ended(),
            SessionKind::Rdp(r) => r.ended(),
            SessionKind::Web(_) => false,
            SessionKind::Hyper(h) => h.ended(),
            SessionKind::Veeam(h) => h.ended(),
        }
    }
}

/// À appeler par une session qui a le focus : ses touches ne sont pas des raccourcis.
pub fn take_keyboard(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("session-keyboard"), id));
}

/// Le focus est-il dans une session (terminal, VNC) ?
pub fn keyboard_taken(ctx: &egui::Context) -> bool {
    let session = ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::unique("session-keyboard")));
    session.is_some() && ctx.memory(|m| m.focused()) == session
}

/// Le clavier doit revenir à la session de l'onglet actif, sans clic dedans : elle vient de
/// s'ouvrir, ou son onglet vient d'être choisi. Un simple clic dans l'arbre ne le demande pas :
/// F2 et Suppr y portent sur la fiche.
pub fn want_keyboard(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(wanted(), ()));
}

pub fn forget_keyboard(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<()>(wanted()));
}

fn wanted() -> egui::Id {
    egui::Id::unique("session-keyboard-wanted")
}

fn offered() -> egui::Id {
    egui::Id::unique("session-keyboard-offered")
}

/// La session dessinée doit-elle prendre le clavier maintenant ?
pub fn keyboard_offered(ctx: &egui::Context) -> bool {
    let yes = ctx.data_mut(|d| d.remove_temp::<()>(offered())).is_some();
    if yes {
        forget_keyboard(ctx);
    }
    yes
}

impl HublotApp {
    /// Reconnecte après une coupure et ferme l'onglet d'une session que l'utilisateur a quittée.
    pub fn poll_sessions(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let mut done = Vec::new();
        for t in &mut self.tabs {
            let Tab::Session(s) = t else { continue };
            let waiting = s.retrying();
            if s.step(ctx, now) {
                done.push(s.entry_id);
            }
            s.log();
            if s.retrying() && !waiting {
                self.vpn.revive(s.entry_id);
            }
        }
        if !self.db.settings.close_on_disconnect {
            return;
        }
        for id in done {
            if let Some(i) = self.entry_tab(id) {
                self.close_tab(i);
                let name = self.db.get(id).map_or_else(|| tr!("Session").into(), |e| e.name.clone());
                self.toasts.info(tr!("{name} : session fermée", name = name));
            }
        }
    }

    /// Contenu d'un onglet de session, sans marge.
    pub fn session_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let blocked = self.overlay_open();
        let parent = self.hwnd;
        if self.web_context.is_none() && matches!(self.tabs.get(i), Some(Tab::Session(s)) if matches!(s.kind, SessionKind::Web(_))) {
            let dir = self.db_path.with_file_name("webview");
            self.web_context = Some(wry::WebContext::new(Some(dir)));
        }
        let can_fill = self.web_can_fill(i);
        let failed = match self.tabs.get(i) {
            Some(Tab::Session(s)) => s.failure().is_some().then_some(s.entry_id),
            _ => None,
        };
        // Le diagnostic parcourt le réseau : il n'a rien à dire d'un port série.
        let failed = failed.filter(|id| self.db.get(*id).is_none_or(|e| e.protocol != hublot_core::Protocol::Serial));
        if let Some(id) = failed {
            let p = crate::theme::palette(ui.ctx());
            egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(tr!("Un problème de connexion ?")).color(p.muted));
                    if crate::theme::icon_button(ui, ic::HELP, tr!("Chercher la cause")).clicked() {
                        self.diagnose(id);
                    }
                });
            });
        }
        let active = i == self.active;
        let Some(Tab::Session(s)) = self.tabs.get_mut(i) else { return };
        if s.retrying() {
            if active {
                want_keyboard(ui.ctx());
            }
            return s.retry_ui(ui);
        }
        if let Some(t) = s.tunnel.as_mut().filter(|t| !t.ready() || t.restart) {
            return t.ui(ui);
        }
        if active {
            let keys = matches!(s.kind, SessionKind::Ssh(_) | SessionKind::Vnc(_) | SessionKind::Shell(_) | SessionKind::Line(_));
            let free = !blocked && ui.memory(|m| m.focused().is_none());
            if !keys {
                forget_keyboard(ui.ctx());
            } else if free && ui.data(|d| d.get_temp::<()>(wanted())).is_some() {
                ui.data_mut(|d| d.insert_temp(offered(), ()));
            }
        }
        let mut asked = None;
        let mut hyper = Vec::new();
        let actions = match &mut s.kind {
            SessionKind::Ssh(h) => {
                asked = h.ui(ui, &self.db.settings.ssh_commands);
                Vec::new()
            }
            SessionKind::Line(h) => {
                asked = h.ui(ui, &self.db.settings.ssh_commands);
                Vec::new()
            }
            SessionKind::Vnc(v) => {
                v.ui(ui);
                Vec::new()
            }
            SessionKind::Shell(t) => {
                t.ui(ui);
                Vec::new()
            }
            SessionKind::Rdp(r) => {
                r.ui(ui, parent, blocked);
                Vec::new()
            }
            SessionKind::Web(w) => {
                w.can_fill = can_fill;
                w.ui(ui, parent, blocked, &mut self.web_context)
            }
            SessionKind::Veeam(h) => {
                self.drawn_hypers.push(s.entry_id);
                hyper = h.ui(ui);
                Vec::new()
            }
            SessionKind::Hyper(h) => {
                let profile = self.db_path.with_file_name("webview").join(format!("hyper-{}", s.entry_id));
                self.drawn_hypers.push(s.entry_id);
                hyper = h.ui(ui, &self.db, parent, blocked, can_fill, profile);
                Vec::new()
            }
        };
        // Pas encore d'écran à l'intérieur : la demande attend.
        ui.data_mut(|d| d.remove_temp::<()>(offered()));
        let actions: Vec<WebAction> = actions.into_iter().chain(hyper.into_iter().filter_map(|a| self.hyper_action(i, a))).collect();
        match asked {
            Some(SshAction::Commands) => {
                self.settings_page = crate::settings_ui::SettingsPage::Connections;
                self.open_tab(Tab::Settings);
            }
            Some(SshAction::Broadcast) => {
                if let Some(id) = self.tabs.get(i).and_then(Tab::entry_id) {
                    self.open_broadcast(id);
                }
            }
            None => {}
        }
        for a in actions {
            match a {
                WebAction::Loaded(url) => {
                    if let Some(id) = self.tabs.get(i).and_then(Tab::entry_id) {
                        self.cert_of_page(id, &url);
                    }
                    self.web_fill(i, &url, true);
                }
                WebAction::Fill => {
                    let url = match self.tabs.get(i) {
                        Some(Tab::Session(s)) => match s.web() {
                            Some(w) => w.url.clone(),
                            None => continue,
                        },
                        _ => continue,
                    };
                    self.web_fill(i, &url, false);
                }
                WebAction::OpenExternal(url) => {
                    let entry = self.tabs.get(i).and_then(Tab::entry_id).and_then(|id| self.db.get(id));
                    if let Err(e) = launch::open_url(&url, entry.map(|e| e.browser).unwrap_or_default()) {
                        self.toasts.error(tr!("Ouverture impossible : {e}", e = format_args!("{e:#}")));
                    }
                }
            }
        }
    }

    /// Demande d'un onglet d'hyperviseur ou de santé ; rend celles de sa page web.
    pub fn hyper_action(&mut self, i: usize, a: crate::hyper_ui::HyperAction) -> Option<WebAction> {
        use crate::hyper_ui::HyperAction as A;
        match a {
            A::Web(w) => return Some(w),
            A::Open(id) => self.connect(id),
            A::Create(list) => {
                let n = list.len();
                if let Some(folder) = list.first().map(|e| e.folder.clone()) {
                    self.reveal(&folder);
                }
                list.into_iter().for_each(|e| self.db.upsert(e));
                self.save();
                self.toasts.ok(if n > 1 { tr!("{n} fiches créées", n = n) } else { tr!("Fiche créée").into() });
            }
            A::Trust(sha) => {
                let ctx = self.ctx.clone();
                let tab = self.tabs.get_mut(i)?;
                match tab {
                    Tab::Health(h) => h.trust(&ctx, &sha),
                    Tab::Session(s) => match &mut s.kind {
                        SessionKind::Hyper(h) => h.trust(&ctx, &sha),
                        SessionKind::Veeam(h) => h.trust(&ctx, &sha),
                        _ => {}
                    },
                    _ => {}
                }
                let id = tab.server();
                if let Some(e) = self.db.entries.iter_mut().find(|e| Some(e.id) == id) {
                    e.cert_sha256 = Some(sha);
                    self.save();
                }
            }
            A::Copy(text) => {
                self.ctx.copy_text(text.clone());
                self.toasts.ok(tr!("{text} copié", text = text));
            }
            A::Ok(m) => self.toasts.ok(m),
            A::Error(m) => self.toasts.error(m),
            A::Reading(r) => {
                if let Some(id) = self.tabs.get(i).and_then(Tab::server) {
                    self.record_reading(id, r);
                }
            }
        }
        None
    }

    /// Identifiants disponibles et page à la bonne adresse (coffre verrouillé : le bouton le demande).
    fn web_can_fill(&self, i: usize) -> bool {
        let Some(Tab::Session(s)) = self.tabs.get(i) else { return false };
        let Some(w) = s.web() else { return false };
        let Some(e) = self.db.get(s.entry_id).map(|e| self.effective(e)) else { return false };
        let (secret, e) = (e.secret_id(), &e.entry);
        match e.bitwarden_item.as_deref() {
            Some(item_id) => self.bw.vault.items().iter().any(|it| it.id == item_id && it.uris.iter().any(|u| same_origin(u, &w.url))),
            None => {
                let stored = match &self.vault {
                    Some(v) => v.get(secret).is_some(),
                    None => self.vault_exists(),
                };
                e.credentials == CredentialMode::Stored && stored && entry_page(&launch::web_url(e), &w.url)
            }
        }
    }

    /// Remplit la page avec l'élément Bitwarden lié, sinon avec le mot de passe
    /// du coffre, seulement si son origine correspond.
    fn web_fill(&mut self, i: usize, url: &str, auto: bool) {
        let Some(Tab::Session(s)) = self.tabs.get(i) else { return };
        let Some(e) = self.db.get(s.entry_id).map(|e| self.effective(e)) else { return };
        let (secret, e) = (e.secret_id(), &e.entry);
        let nas = matches!(e.web_kind, hublot_core::WebKind::Synology | hublot_core::WebKind::Qnap);
        let script = if nas { nas_script } else { fill_script };
        let js = if let Some(item_id) = e.bitwarden_item.clone() {
            if !self.bw.vault.is_unlocked() {
                if !auto {
                    self.ask_bitwarden(crate::bw_ui::BwPending::Nothing);
                }
                return;
            }
            match self.bw.vault.get(&item_id) {
                Some(it) if it.uris.iter().any(|u| same_origin(u, url)) => script(&it.username, &it.password, auto),
                Some(_) => {
                    if !auto {
                        self.toasts.warn(tr!("L'adresse de la page ne correspond à aucune URI de l'élément : remplissage refusé"));
                    }
                    return;
                }
                None => {
                    if !auto {
                        self.toasts.error(tr!("Élément Bitwarden lié introuvable"));
                    }
                    return;
                }
            }
        } else {
            if e.credentials != CredentialMode::Stored || !entry_page(&launch::web_url(e), url) {
                return;
            }
            let Some(vault) = &self.vault else {
                if !auto && self.vault_exists() {
                    self.ask_vault();
                }
                return;
            };
            match vault.get(secret) {
                Some(pw) => script(&e.full_username(), pw, auto),
                None => return,
            }
        };
        if let Some(Tab::Session(s)) = self.tabs.get(i) {
            if let Some(w) = s.web() {
                w.run_script_on(url, &js);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(kind: SessionKind) -> Session {
        let e = hublot_core::Entry::new("essai", hublot_core::Protocol::PowerShell);
        Session::new(e.id, kind, hublot_core::journal::Record::new(&e, false))
    }

    /// Programme réel dans une pseudo-console, suivi jusqu'à sa fin.
    fn shell(ctx: &egui::Context, code: &str) -> Session {
        let args = vec!["/c".into(), format!("exit {code}")];
        let s = session(SessionKind::Shell(Box::new(crate::term_embed::Terminal::spawn(ctx, "cmd.exe".into(), args).unwrap())));
        let start = Instant::now();
        while !s.ended() {
            assert!(start.elapsed() < Duration::from_secs(20), "le programme ne se termine pas");
            std::thread::sleep(Duration::from_millis(5));
        }
        s
    }

    #[test]
    fn onglet_ferme_apres_une_fin_voulue_seulement() {
        let ctx = egui::Context::default();
        let mut s = shell(&ctx, "0");
        assert!(s.step(&ctx, Instant::now()), "fin voulue : l'onglet se ferme");
        assert!(!s.step(&ctx, Instant::now()), "une fin n'est traitée qu'une fois");
        assert!(!shell(&ctx, "3").step(&ctx, Instant::now()), "erreur : l'onglet reste");
    }

    /// SSH vers un port fermé : seule une session déjà ouverte est relancée, cinq fois au plus.
    #[test]
    fn cinq_reconnexions_apres_une_coupure() {
        let ctx = egui::Context::default();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let target = hublot_core::ssh::Target::new("127.0.0.1", port, "essai", None);
        let mut s = session(SessionKind::Ssh(Box::new(crate::ssh_ui::SshHost::new(&ctx, target))));
        let wait_end = |s: &Session| {
            let start = Instant::now();
            while s.end().is_none() {
                assert!(start.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait_end(&s);
        assert!(matches!(s.end(), Some(End::Network(_))), "{:?}", s.end());
        assert!(!s.step(&ctx, Instant::now()) && !s.retrying(), "jamais ouverte : aucun nouvel essai");

        // Comme si la session avait été ouverte, puis coupée.
        s.retry.connected();
        s.handled = false;
        let mut now = Instant::now();
        for n in 1..=5 {
            assert!(!s.step(&ctx, now));
            let (tried, at) = s.next.expect("essai programmé");
            assert_eq!(tried, n);
            assert!(!s.step(&ctx, at - Duration::from_millis(1)) && s.retrying(), "pas avant l'heure");
            assert!(!s.step(&ctx, at) && !s.retrying(), "essai lancé");
            now = at;
            wait_end(&s);
        }
        assert!(!s.step(&ctx, now) && !s.retrying(), "arrêt après cinq essais");
    }
}
