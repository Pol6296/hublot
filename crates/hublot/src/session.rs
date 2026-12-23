//! Sessions affichées dans Hublot : SSH, VNC, PowerShell, web et bureau RDP (contrôle ActiveX).
use eframe::egui;
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::ic;
use crate::web_embed::WebAction;
use hublot_core::bitwarden::{entry_page, fill_script, same_origin};
use hublot_core::{launch, CredentialMode};

pub enum SessionKind {
    Ssh(Box<crate::ssh_ui::SshHost>),
    /// PowerShell à distance, dans une pseudo-console.
    Shell(Box<crate::term_embed::Terminal>),
    Vnc(Box<crate::vnc_ui::VncHost>),
    Rdp(Box<crate::rdp_embed::RdpHost>),
    Web(Box<crate::web_embed::WebHost>),
    /// Proxmox, vCenter ou ESXi : machines, consoles et interface web.
    Hyper(Box<crate::hyper_ui::HyperHost>),
}

pub struct Session {
    pub entry_id: Uuid,
    pub kind: SessionKind,
    /// Ligne à écrire au journal une fois connecté.
    pub record: hublot_core::journal::Record,
}

impl Session {
    pub fn glyph(&self) -> &'static str {
        match self.kind {
            SessionKind::Ssh(_) | SessionKind::Shell(_) => ic::TERMINAL,
            SessionKind::Rdp(_) | SessionKind::Vnc(_) => ic::DESKTOP,
            SessionKind::Web(_) => ic::GLOBE,
            SessionKind::Hyper(_) => ic::LAYERS,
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
        match &self.kind {
            SessionKind::Rdp(r) => r.launched(),
            SessionKind::Web(w) => w.launched(),
            _ => true,
        }
    }

    /// Réellement connectée : ni en cours de connexion, ni refusée, ni finie.
    pub fn connected(&self) -> bool {
        match &self.kind {
            SessionKind::Ssh(h) => h.ready(),
            SessionKind::Shell(t) => !t.exited(),
            SessionKind::Vnc(v) => !v.connecting() && !v.ended(),
            SessionKind::Rdp(r) => !r.connecting() && !r.ended(),
            SessionKind::Web(w) => w.open(),
            SessionKind::Hyper(h) => h.ready(),
        }
    }

    /// Session finie : l'onglet peut reprendre la fiche ou se reconnecter.
    pub fn ended(&self) -> bool {
        match &self.kind {
            SessionKind::Ssh(h) => h.ended(),
            SessionKind::Shell(t) => t.exited(),
            SessionKind::Vnc(v) => v.ended(),
            SessionKind::Rdp(r) => r.ended(),
            SessionKind::Web(_) => false,
            SessionKind::Hyper(h) => h.ended(),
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

impl HublotApp {
    /// Contenu d'un onglet de session, sans marge.
    pub fn session_ui(&mut self, ui: &mut egui::Ui, i: usize) {
        let blocked = self.overlay_open();
        let parent = self.hwnd;
        if self.web_context.is_none() && matches!(self.tabs.get(i), Some(Tab::Session(s)) if matches!(s.kind, SessionKind::Web(_))) {
            let dir = self.db_path.with_file_name("webview");
            self.web_context = Some(wry::WebContext::new(Some(dir)));
        }
        let can_fill = self.web_can_fill(i);
        let Some(Tab::Session(s)) = self.tabs.get_mut(i) else { return };
        let mut manage_commands = false;
        let mut hyper = Vec::new();
        let actions = match &mut s.kind {
            SessionKind::Ssh(h) => {
                manage_commands = h.ui(ui, &self.db.settings.ssh_commands);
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
            SessionKind::Hyper(h) => {
                let profile = self.db_path.with_file_name("webview").join(format!("hyper-{}", s.entry_id));
                self.drawn_hypers.push(s.entry_id);
                hyper = h.ui(ui, &self.db, parent, blocked, can_fill, profile);
                Vec::new()
            }
        };
        let actions: Vec<WebAction> = actions.into_iter().chain(hyper.into_iter().filter_map(|a| self.hyper_action(i, a))).collect();
        if manage_commands {
            self.settings_page = crate::settings_ui::SettingsPage::Connections;
            self.open_tab(Tab::Settings);
        }
        for a in actions {
            match a {
                WebAction::Loaded(url) => self.web_fill(i, &url, true),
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
                        self.toasts.error(format!("Ouverture impossible : {e:#}"));
                    }
                }
            }
        }
    }

    /// Demande d'un onglet d'hyperviseur ; rend celles de sa page web.
    fn hyper_action(&mut self, i: usize, a: crate::hyper_ui::HyperAction) -> Option<WebAction> {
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
                self.toasts.ok(if n > 1 { format!("{n} fiches créées") } else { "Fiche créée".into() });
            }
            A::Trust(sha) => {
                let ctx = self.ctx.clone();
                let Some(Tab::Session(s)) = self.tabs.get_mut(i) else { return None };
                if let SessionKind::Hyper(h) = &mut s.kind {
                    h.trust(&ctx, &sha);
                }
                let id = s.entry_id;
                if let Some(e) = self.db.entries.iter_mut().find(|e| e.id == id) {
                    e.cert_sha256 = Some(sha);
                    self.save();
                }
            }
            A::Copy(text) => {
                self.ctx.copy_text(text.clone());
                self.toasts.ok(format!("{text} copié"));
            }
            A::Ok(m) => self.toasts.ok(m),
            A::Error(m) => self.toasts.error(m),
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
        let js = if let Some(item_id) = e.bitwarden_item.clone() {
            if !self.bw.vault.is_unlocked() {
                if !auto {
                    self.ask_bitwarden(crate::bw_ui::BwPending::Nothing);
                }
                return;
            }
            match self.bw.vault.get(&item_id) {
                Some(it) if it.uris.iter().any(|u| same_origin(u, url)) => fill_script(&it.username, &it.password, auto),
                Some(_) => {
                    if !auto {
                        self.toasts.warn("L'adresse de la page ne correspond à aucune URI de l'élément : remplissage refusé");
                    }
                    return;
                }
                None => {
                    if !auto {
                        self.toasts.error("Élément Bitwarden lié introuvable");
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
                Some(pw) => fill_script(&e.full_username(), pw, auto),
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
