//! VPN du dossier : établi avant la connexion, coupé après la dernière session.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use hublot_core::rdp_options::AuthLevel;
use hublot_core::vpn::{contains_secret, Tracker, Vpn};
use hublot_core::Entry;
use uuid::Uuid;

use crate::app::{HublotApp, Tab, Way};
use crate::theme::{self, Palette};
use crate::vpn_run::{self, Opening};

/// Fiches en attente du VPN, avec leur demande d'ouverture externe.
struct Waiting {
    vpn: Vpn,
    opening: Opening,
    entries: Vec<(Uuid, Way)>,
}

#[derive(Default)]
pub struct VpnState {
    tracker: Tracker,
    waiting: Option<Waiting>,
    /// VPN de chaque onglet de session, retenu à l'ouverture : le dossier peut changer ensuite.
    tabs: HashMap<Uuid, Vpn>,
    /// Programmes externes ; l'indicateur retombe quand leur fin est connue.
    externals: Vec<(Vpn, Arc<AtomicBool>)>,
    /// VPN qui vient d'être établi, pour qu'il compte même si la connexion échoue ensuite.
    fresh: Option<Vpn>,
    /// Coupures en cours, annoncées une fois leur résultat connu.
    closing: Vec<(String, JoinHandle<Result<(), String>>)>,
}

impl VpnState {
    /// Avant un nouvel essai : rétablit le VPN de Windows ouvert par Hublot, s'il est tombé.
    /// Un programme tiers se reconnecte lui-même.
    pub fn revive(&self, id: Uuid) {
        if let Some(vpn @ Vpn::Windows { .. }) = self.tabs.get(&id) {
            if self.tracker.is_ours(vpn) {
                vpn_run::revive(vpn.clone());
            }
        }
    }

    /// VPN ouvert par Hublot et toujours suivi.
    pub fn is_ours(&self, vpn: &Vpn) -> bool {
        self.tracker.is_ours(vpn)
    }

    pub fn busy(&self) -> bool {
        self.waiting.is_some()
    }
}

/// Forme d'un VPN pendant l'édition d'un dossier : changer de type ne perd rien.
#[derive(Clone, Default)]
pub struct VpnForm {
    kind: Kind,
    name: String,
    connect: String,
    disconnect: String,
    /// Connexions connues de Windows.
    known: Vec<String>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    None,
    Windows,
    Command,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::None => tr!("Aucun"),
            Kind::Windows => tr!("VPN de Windows"),
            Kind::Command => tr!("Autre programme"),
        }
    }
}

impl VpnForm {
    pub fn new(vpn: Option<Vpn>, known: Vec<String>) -> Self {
        let mut f = Self { known, ..Default::default() };
        match vpn {
            None => {}
            Some(Vpn::Windows { name }) => (f.kind, f.name) = (Kind::Windows, name),
            Some(Vpn::Command { connect, disconnect }) => (f.kind, f.connect, f.disconnect) = (Kind::Command, connect, disconnect),
        }
        f
    }

    pub fn vpn(&self) -> Option<Vpn> {
        let vpn = match self.kind {
            Kind::None => return None,
            Kind::Windows => Vpn::Windows { name: self.name.trim().into() },
            Kind::Command => Vpn::Command { connect: self.connect.trim().into(), disconnect: self.disconnect.trim().into() },
        };
        (!vpn.is_empty()).then_some(vpn)
    }

    /// Lignes de la grille des réglages du dossier.
    pub fn rows(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label("VPN").on_hover_text(tr!("Établi avant d'ouvrir une fiche du dossier, coupé après la dernière si Hublot l'a ouvert"));
        egui::ComboBox::from_id_salt("folder-vpn").selected_text(self.kind.label()).width(300.0).show_ui(ui, |ui| {
            for k in [Kind::None, Kind::Windows, Kind::Command] {
                ui.selectable_value(&mut self.kind, k, k.label());
            }
        });
        ui.end_row();
        match self.kind {
            Kind::None => {}
            Kind::Windows => {
                ui.label(tr!("Nom du VPN"));
                ui.vertical(|ui| {
                    if !self.known.is_empty() {
                        let shown = if self.name.is_empty() { tr!("Choisir…") } else { &self.name }.to_string();
                        egui::ComboBox::from_id_salt("folder-vpn-name").selected_text(shown).width(300.0).show_ui(ui, |ui| {
                            for n in &self.known {
                                ui.selectable_value(&mut self.name, n.clone(), n);
                            }
                        });
                    } else {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.name)
                                .desired_width(300.0)
                                .hint_text(tr!("Nom dans les réglages de Windows")),
                        );
                    }
                    let help = tr!("Le mot de passe est celui que Windows a enregistré pour ce VPN.");
                    ui.label(RichText::new(help).small().color(p.muted));
                });
                ui.end_row();
            }
            Kind::Command => {
                let field = |ui: &mut egui::Ui, v: &mut String, hint: &str| {
                    ui.add(egui::TextEdit::singleline(v).font(egui::TextStyle::Monospace).desired_width(300.0).hint_text(hint));
                };
                ui.label(tr!("Connexion"));
                field(ui, &mut self.connect, "openvpn-gui.exe --command connect client");
                ui.end_row();
                ui.label(tr!("Déconnexion"));
                ui.vertical(|ui| {
                    field(ui, &mut self.disconnect, "openvpn-gui.exe --command disconnect client");
                    let help = tr!("Sans mot de passe dans la commande. Sans commande de déconnexion, le VPN reste ouvert.");
                    ui.label(RichText::new(help).small().color(p.muted));
                });
                ui.end_row();
            }
        }
    }
}

impl HublotApp {
    /// La commande contient-elle un mot de passe du coffre ouvert ?
    fn vpn_leaks(&self, vpn: &Vpn) -> bool {
        let (Vpn::Command { connect, disconnect }, Some(vault)) = (vpn, &self.vault) else { return false };
        let ids = || self.db.entries.iter().map(|e| e.id).chain(self.db.credentials.iter().map(|c| c.id));
        [connect, disconnect].into_iter().any(|cmd| contains_secret(cmd, ids().filter_map(|id| vault.get(id))))
    }

    /// Le VPN d'un dossier peut-il être enregistré ? Une commande est d'abord comparée au coffre.
    pub fn vpn_accepted(&mut self, vpn: Option<&Vpn>) -> bool {
        let Some(vpn @ Vpn::Command { connect, disconnect }) = vpn else { return true };
        // La déconnexion est facultative, mais jamais mal écrite : le VPN ne serait pas coupé.
        let off = if disconnect.trim().is_empty() { Ok(()) } else { hublot_core::vpn::split_command(disconnect).map(|_| ()) };
        let wrong = match (hublot_core::vpn::split_command(connect), off) {
            (Err(e), _) => Some(tr!("VPN, connexion : {e}", e = format_args!("{e:#}"))),
            (_, Err(e)) => Some(tr!("VPN, déconnexion : {e}", e = format_args!("{e:#}"))),
            _ => None,
        };
        if let Some(why) = wrong {
            self.toasts.error(why);
            return false;
        }
        if self.vault.is_none() && self.vault_exists() {
            self.toasts.info(tr!("Ouvre le coffre, puis enregistre : Hublot vérifie que la commande ne contient aucun mot de passe"));
            self.ask_vault();
            return false;
        }
        if self.vpn_leaks(vpn) {
            self.toasts
                .error(tr!("Cette commande contient un mot de passe du coffre : retire-le, il serait visible par les autres programmes"));
            return false;
        }
        true
    }

    /// Le VPN de ce dossier sert-il déjà à une session ? Vrai si le dossier n'en a pas.
    pub fn vpn_in_use(&self, folder: &str) -> bool {
        let vpn = self.db.vpn_of(folder).map(|(_, v)| v).filter(|v| !v.is_empty());
        vpn.is_none_or(|vpn| self.vpn.tabs.values().any(|v| v == vpn))
    }

    /// Établit le VPN de la fiche s'il en faut un. `true` : la connexion peut s'ouvrir maintenant.
    pub fn vpn_ready(&mut self, id: Uuid, way: Way) -> bool {
        let Some(e) = self.db.get(id) else { return false };
        let Some(vpn) = self.db.vpn_of(&e.folder).map(|(_, v)| v.clone()).filter(|v| !v.is_empty()) else {
            self.vpn.tabs.remove(&id);
            return true;
        };
        if self.vpn.fresh.as_ref() == Some(&vpn) || (matches!(vpn, Vpn::Command { .. }) && self.vpn.tracker.is_ours(&vpn)) {
            return true;
        }
        if let Some(w) = &mut self.vpn.waiting {
            if w.vpn == vpn {
                if !w.entries.iter().any(|(e, _)| *e == id) {
                    w.entries.push((id, way));
                }
            } else {
                self.toasts.info(tr!("Un autre VPN est en cours d'ouverture : réessaie ensuite"));
            }
            return false;
        }
        // Derrière un rebond SSH, c'est lui qui doit répondre une fois le VPN ouvert.
        let first_hop = self.db.jumps(e).ok().and_then(|j| j.last().and_then(|j| j.probe()));
        let probe = first_hop.or_else(|| self.effective(e).entry.probe());
        if self.vpn_leaks(&vpn) {
            self.toasts.error(tr!("VPN non lancé : sa commande contient un mot de passe du coffre"));
            self.cancel_launch();
            return false;
        }
        let opening = Opening::start(&self.ctx, vpn.clone(), probe);
        self.vpn.waiting = Some(Waiting { vpn, opening, entries: vec![(id, way)] });
        false
    }

    /// Derrière un VPN, une autre machine du réseau local peut porter l'adresse du serveur :
    /// sauf choix contraire dans la fiche, Windows avertit s'il ne peut pas vérifier son identité.
    pub fn check_identity(&self, e: &mut Entry) {
        if e.rdp.auth_level == AuthLevel::Default && self.db.vpn_of(&e.folder).is_some_and(|(_, v)| !v.is_empty()) {
            e.rdp.auth_level = AuthLevel::Warn;
        }
    }

    /// Retient le VPN dont dépend la connexion qui s'ouvre. Rend l'indicateur de vie d'un programme externe.
    pub fn vpn_used(&mut self, id: Uuid, external: bool) -> Option<Arc<AtomicBool>> {
        let vpn = self.db.get(id).and_then(|e| self.db.vpn_of(&e.folder)).map(|(_, v)| v.clone()).filter(|v| !v.is_empty())?;
        if external {
            let alive = Arc::new(AtomicBool::new(true));
            self.vpn.externals.push((vpn, alive.clone()));
            return Some(alive);
        }
        self.vpn.tabs.insert(id, vpn);
        None
    }

    /// Suit l'ouverture en cours et coupe les VPN devenus inutiles. Un onglet de
    /// session ouvert garde son VPN, même pendant une reconnexion.
    pub fn poll_vpn(&mut self) {
        let result = self.vpn.waiting.as_ref().and_then(|w| w.opening.poll());
        if let Some(result) = result {
            let Some(w) = self.vpn.waiting.take() else { return };
            match result {
                Ok(by_us) => {
                    self.vpn.tracker.opened(&w.vpn, by_us);
                    if by_us {
                        self.toasts.ok(tr!("VPN {} établi", w.vpn.label()));
                    } else if matches!(w.vpn, Vpn::Command { .. }) {
                        self.toasts.info(tr!("Le serveur répond déjà : VPN {} non lancé", w.vpn.label()));
                    }
                    self.vpn.fresh = Some(w.vpn);
                    for (id, way) in w.entries {
                        self.connect_with(id, way);
                    }
                }
                Err(e) => {
                    self.toasts.error(e);
                    self.cancel_launch();
                }
            }
        }
        let open: Vec<Uuid> = self.tabs.iter().filter_map(Tab::server).collect();
        self.vpn.tabs.retain(|id, _| open.contains(id));
        self.vpn.externals.retain(|(_, alive)| alive.load(Ordering::Relaxed));
        let mut used: Vec<Vpn> = self.vpn.tabs.values().cloned().chain(self.vpn.externals.iter().map(|(v, _)| v.clone())).collect();
        used.extend(self.vpn.fresh.take());
        used.extend(self.vpn.waiting.as_ref().map(|w| w.vpn.clone()));
        // Connexion en attente du coffre, juste après l'ouverture du VPN.
        used.extend(self.pending_connect.and_then(|(id, _)| self.db.vpn_of(&self.db.get(id)?.folder)).map(|(_, v)| v.clone()));
        for vpn in self.vpn.tracker.sync(&used, Instant::now()) {
            self.vpn.closing.push((vpn.label(), vpn_run::close(vpn)));
        }
        let (done, closing): (Vec<_>, Vec<_>) = std::mem::take(&mut self.vpn.closing).into_iter().partition(|(_, t)| t.is_finished());
        self.vpn.closing = closing;
        for (name, t) in done {
            match t.join().unwrap_or_else(|_| Err(tr!("erreur interne").into())) {
                Ok(()) => self.toasts.info(tr!("VPN {name} coupé", name = name)),
                Err(e) => self.toasts.warn(tr!("VPN {name} peut-être encore ouvert : {e}", name = name, e = e)),
            }
        }
        if !self.vpn.closing.is_empty() {
            self.ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.vpn.tracker.any_idle() {
            self.ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    /// Fermeture de Hublot : coupe ses VPN, sauf ceux dont un programme externe se sert encore.
    pub fn close_vpns(&mut self) {
        if let Some(w) = self.vpn.waiting.take() {
            w.opening.cancel();
        }
        let used: Vec<Vpn> = self.vpn.externals.iter().filter(|(_, a)| a.load(Ordering::Relaxed)).map(|(v, _)| v.clone()).collect();
        let closing: Vec<_> = self.vpn.tracker.finish(&used).into_iter().map(vpn_run::close).collect();
        for t in closing.into_iter().chain(self.vpn.closing.drain(..).map(|(_, t)| t)) {
            let _ = t.join();
        }
    }

    /// Fenêtre d'attente fictive : `ping` tient lieu de programme, sans rien établir.
    pub fn demo_vpn(&mut self) {
        let Some(id) = self.db.entries.first().map(|e| e.id) else { return };
        let vpn = Vpn::Command { connect: "ping.exe -n 20 127.0.0.1".into(), disconnect: String::new() };
        let opening = Opening::start(&self.ctx, vpn.clone(), None);
        self.vpn.waiting = Some(Waiting { vpn, opening, entries: vec![(id, Way::Usual)] });
    }

    pub fn vpn_window(&mut self, ctx: &egui::Context) {
        let Some(w) = &self.vpn.waiting else { return };
        let p = theme::palette(ctx);
        let name = w.entries.first().and_then(|(id, _)| self.db.get(*id)).map_or("", |e| e.name.as_str());
        let mut cancel = false;
        let resp = egui::Modal::new(egui::Id::unique("vpn")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(tr!("Ouverture du VPN {}…", w.opening.label())).heading());
            });
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("{name} s'ouvrira ensuite.", name = name)).color(p.muted));
            ui.add_space(theme::SPACE_L);
            cancel = ui.button(tr!("Annuler")).clicked();
        });
        if cancel || resp.should_close() {
            w.opening.cancel();
            self.vpn.waiting = None;
            self.cancel_launch();
            self.toasts.info(tr!("Connexion annulée"));
        }
    }
}
