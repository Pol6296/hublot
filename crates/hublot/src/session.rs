//! Sessions affichées dans Hublot : SSH, VNC, PowerShell, web et bureau RDP (contrôle ActiveX).
use eframe::egui;
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::ic;
use crate::web_embed::WebAction;
use hublot_core::bitwarden::{fill_script, same_origin};

pub enum SessionKind {
    Ssh(Box<crate::ssh_ui::SshHost>),
    /// PowerShell à distance, dans une pseudo-console.
    Shell(Box<crate::term_embed::Terminal>),
    Vnc(Box<crate::vnc_ui::VncHost>),
    Rdp(Box<crate::rdp_embed::RdpHost>),
    Web(Box<crate::web_embed::WebHost>),
}

pub struct Session {
    pub entry_id: Uuid,
    pub kind: SessionKind,
}

impl Session {
    pub fn glyph(&self) -> &'static str {
        match self.kind {
            SessionKind::Ssh(_) | SessionKind::Shell(_) => ic::TERMINAL,
            SessionKind::Rdp(_) | SessionKind::Vnc(_) => ic::DESKTOP,
            SessionKind::Web(_) => ic::GLOBE,
        }
    }
}

impl Session {
    /// Session finie : l'onglet peut reprendre la fiche ou se reconnecter.
    pub fn ended(&self) -> bool {
        match &self.kind {
            SessionKind::Ssh(h) => h.ended(),
            SessionKind::Shell(t) => t.exited(),
            SessionKind::Vnc(v) => v.ended(),
            SessionKind::Rdp(r) => r.ended(),
            SessionKind::Web(_) => false,
        }
    }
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
        let actions = match &mut s.kind {
            SessionKind::Ssh(h) => {
                h.ui(ui);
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
        };
        for a in actions {
            match a {
                WebAction::Loaded(url) => self.web_fill(i, &url, true),
                WebAction::Fill => {
                    let url = match self.tabs.get(i) {
                        Some(Tab::Session(s)) => match &s.kind {
                            SessionKind::Web(w) => w.url.clone(),
                            _ => continue,
                        },
                        _ => continue,
                    };
                    self.web_fill(i, &url, false);
                }
                WebAction::OpenExternal(url) => {
                    if hublot_core::bitwarden::origin(&url).is_some() {
                        let _ = std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &url]).spawn();
                    }
                }
            }
        }
    }

    /// Élément Bitwarden lié, coffre ouvert et origine de la page correspondante.
    fn web_can_fill(&self, i: usize) -> bool {
        let Some(Tab::Session(s)) = self.tabs.get(i) else { return false };
        let SessionKind::Web(w) = &s.kind else { return false };
        let Some(item_id) = self.db.get(s.entry_id).and_then(|e| e.bitwarden_item.as_deref()) else { return false };
        self.bw.vault.items().iter().any(|it| it.id == item_id && it.uris.iter().any(|u| same_origin(u, &w.url)))
    }

    /// Remplit la page avec l'élément lié, seulement si son origine correspond exactement.
    fn web_fill(&mut self, i: usize, url: &str, auto: bool) {
        let Some(Tab::Session(s)) = self.tabs.get(i) else { return };
        let Some(item_id) = self.db.get(s.entry_id).and_then(|e| e.bitwarden_item.clone()) else {
            if !auto {
                self.toasts.info("Aucun élément Bitwarden lié à cette fiche");
            }
            return;
        };
        if !self.bw.vault.is_unlocked() {
            if !auto {
                self.ask_bitwarden(crate::bw_ui::BwPending::Nothing);
            }
            return;
        }
        let js = match self.bw.vault.get(&item_id) {
            Some(it) if it.uris.iter().any(|u| same_origin(u, url)) => fill_script(&it.username, &it.password),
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
        };
        if let Some(Tab::Session(s)) = self.tabs.get(i) {
            if let SessionKind::Web(w) = &s.kind {
                w.run_script_on(url, &js);
            }
        }
    }
}
