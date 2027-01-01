//! Onglet d'édition d'une connexion.
use eframe::egui::{self, RichText};
use hublot_core::model::valid_date;
use hublot_core::model::{type_label, ENTRY_TYPES};
use hublot_core::{pwcheck, rdpfile, Browser, CredentialMode, Entry, EntryStatus, OpenMode, Protocol, WebKind};
use zeroize::Zeroizing;

use crate::app::{HublotApp, Tab};
use crate::editor_rdp::{self, Page};
use crate::icon_ui;
use crate::theme::{self, ic};

pub struct Editor {
    pub entry: Entry,
    pub tags: String,
    pub password: Zeroizing<String>,
    pub password_touched: bool,
    pub is_new: bool,
    focus_done: bool,
    /// Sous-onglet affiché sous la fiche.
    page: Page,
    /// Fiche telle qu'à l'ouverture de l'éditeur.
    base: Entry,
    /// Date d'expiration en cours de saisie (`AAAA-MM-JJ`, vide = aucune).
    expires: String,
    /// Dernier mot de passe analysé et son résultat ; refait seulement quand il change.
    pw_check: Option<(Zeroizing<String>, Option<pwcheck::Analysis>)>,
    /// Fichier .ovpn refusé, et pourquoi.
    vpn_error: Option<String>,
    /// L'utilisateur a accepté de perdre la signature du `.rdp` d'origine.
    pub signature_ok: bool,
    /// Recherche dans le choix de l'élément Bitwarden.
    bw_query: String,
}

impl Editor {
    pub fn new(entry: Entry, is_new: bool) -> Self {
        Self {
            tags: entry.tags.join(", "),
            page: if entry.protocol == Protocol::Rdp { Page::General } else { Page::Description },
            expires: entry.expires.clone().unwrap_or_default(),
            base: entry.clone(),
            entry,
            password: Zeroizing::new(String::new()),
            password_touched: false,
            is_new,
            focus_done: false,
            pw_check: None,
            vpn_error: None,
            signature_ok: false,
            bw_query: String::new(),
        }
    }
}

impl Editor {
    /// Une saisie serait perdue si l'onglet se fermait.
    pub fn unsaved(&self) -> bool {
        self.password_touched
            || self.entry != self.base
            || self.tags != self.base.tags.join(", ")
            || self.expires != self.base.expires.clone().unwrap_or_default()
    }

    /// Le compte partagé `id` n'existe plus.
    pub fn forget_account(&mut self, id: uuid::Uuid) {
        for e in [&mut self.entry, &mut self.base] {
            e.credential = e.credential.filter(|c| *c != id);
        }
    }

    /// Ouvre directement le sous-onglet Interface (captures de la démo).
    pub fn show_interface_page(&mut self) {
        self.page = Page::Interface;
    }
}

enum Done {
    Save,
    Cancel,
}

impl HublotApp {
    /// « Afficher » dans l'éditeur ; pendant la saisie, le délai repart.
    fn editor_secret(&mut self, tab_index: usize, toggle: bool) {
        let Some(Tab::Editor(ed)) = self.tabs.get(tab_index) else { return };
        let (id, free) = (ed.entry.id, ed.is_new || ed.password_touched);
        let shown = self.shows_secret(id);
        if !toggle || (free && !shown) {
            if toggle || shown {
                self.shown_secret = Some((id, std::time::Instant::now()));
            }
        } else if !shown && self.vault.as_ref().is_some_and(|v| v.get(id).is_none()) {
            self.toasts.info(tr!("Cette fiche n'a pas de mot de passe à elle dans le coffre"));
        } else {
            self.toggle_secret(id);
        }
    }

    pub fn editor_ui(&mut self, ui: &mut egui::Ui, tab_index: usize) {
        let folders = self.db.folder_tree();
        let p = theme::palette(ui.ctx());
        let Some(Tab::Editor(ed)) = self.tabs.get_mut(tab_index) else { return };
        let mut done = None;
        let mut import_icon = false;
        let mut unlock_bw = false;
        let mut new_account = false;
        // Ce que la fiche reçoit de son compte partagé et de ses dossiers.
        let own = ed.password_touched || self.vault.as_ref().is_some_and(|v| v.get(ed.entry.id).is_some());
        let given = self.db.effective(&ed.entry, own);
        let linked = ed.entry.credentials == CredentialMode::Stored && ed.entry.credential.is_some_and(|c| self.db.credential(c).is_some());
        // Rebonds possibles : les fiches SSH qui ne repassent pas par celle-ci.
        let mut jumps: Vec<(uuid::Uuid, String)> = Vec::new();
        if ed.entry.can_jump() {
            let id = ed.entry.id;
            let free = |j: &&hublot_core::Entry| {
                j.protocol == Protocol::Ssh && j.id != id && self.db.jumps(j).is_ok_and(|c| c.iter().all(|x| x.id != id))
            };
            let label = |j: &hublot_core::Entry| if j.folder.is_empty() { j.name.clone() } else { format!("{} ({})", j.name, j.folder) };
            jumps = self.db.entries.iter().filter(free).map(|j| (j.id, label(j))).collect();
            jumps.sort_by_cached_key(|(_, n)| n.to_lowercase());
        }
        // Affiché : le champ porte le mot de passe du coffre, sans le croire modifié.
        let clear = match self.tabs.get(tab_index) {
            Some(Tab::Editor(ed)) => self.shows_secret(ed.entry.id),
            _ => return,
        };
        let Some(Tab::Editor(ed)) = self.tabs.get_mut(tab_index) else { return };
        let (mut toggle_secret, mut typing) = (false, false);
        if !ed.password_touched {
            let stored = self.vault.as_ref().and_then(|v| v.get(ed.entry.id)).filter(|_| clear).unwrap_or_default();
            if ed.password.as_str() != stored {
                ed.password = Zeroizing::new(stored.to_string());
            }
        }
        // Mot de passe à analyser : celui saisi, sinon celui du coffre (s'il est ouvert).
        let current: Option<Zeroizing<String>> = if ed.password_touched {
            Some(ed.password.clone())
        } else {
            self.vault.as_ref().and_then(|v| v.get(ed.entry.id)).map(|s| Zeroizing::new(s.to_string()))
        };
        let stale = match (&ed.pw_check, &current) {
            (Some((old, _)), Some(cur)) => old.as_str() != cur.as_str(),
            (None, Some(_)) => true,
            (Some(_), None) => true,
            (None, None) => false,
        };
        if stale {
            ed.pw_check = current.map(|pw| {
                let e = &ed.entry;
                let analysis = pwcheck::analyze(&pw, &[&e.name, &e.host, &e.username]);
                (pw, analysis)
            });
        }
        ui.label(RichText::new(if ed.is_new { tr!("Nouvelle connexion") } else { tr!("Modifier la connexion") }).heading());
        ui.add_space(theme::SPACE_L);
        let card = ui.available_width();
        egui::Grid::new("editor").num_columns(2).spacing([16.0, 8.0]).min_col_width(110.0).show(ui, |ui| {
            let e = &mut ed.entry;
            ui.label(tr!("Nom"));
            let r = ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(320.0));
            if !ed.focus_done {
                ed.focus_done = true;
                if ed.is_new {
                    r.request_focus();
                }
            }
            ui.end_row();

            ui.label(tr!("Type"));
            let before = e.protocol;
            theme::wrapped(ui, |ui| {
                for (proto, kind) in ENTRY_TYPES {
                    let on = e.protocol == proto && (proto != Protocol::Web || e.web_kind == kind);
                    if ui.selectable_label(on, type_label(proto, kind)).clicked() {
                        e.protocol = proto;
                        e.web_kind = kind;
                    }
                }
            });
            if before != e.protocol && e.port == before.default_port() {
                e.port = e.protocol.default_port();
            }
            ui.end_row();

            if e.only_here() {
                // Rien à choisir : aucun programme de Windows ne prend le relais.
            } else if e.protocol == Protocol::Web {
                ui.label(tr!("Navigateur"));
                theme::wrapped(ui, |ui| {
                    ui.selectable_value(&mut e.open_mode, OpenMode::Integrated, "Hublot").on_hover_text(if e.is_hypervisor() {
                        tr!("Machines, consoles et interface web dans un onglet")
                    } else if e.is_veeam() {
                        tr!("Travaux, historique et dépôts dans un onglet")
                    } else {
                        tr!("Dans un onglet, identifiants remplis automatiquement")
                    });
                    for b in Browser::ALL {
                        let on = e.open_mode == OpenMode::External && e.browser == b;
                        if ui.selectable_label(on, b.label()).on_hover_text(tr!("Mot de passe copié 30 s, à coller dans la page")).clicked() {
                            e.open_mode = OpenMode::External;
                            e.browser = b;
                        }
                    }
                });
                ui.end_row();
                if e.open_mode == OpenMode::Integrated && !e.is_native() {
                    ui.label(tr!("Certificat"));
                    theme::wrapped(ui, |ui| {
                        ui.checkbox(&mut e.accept_cert, tr!("Ouvrir sans l'avertissement « Votre connexion n'est pas privée »")).on_hover_text(
                            tr!("Pour un certificat auto-signé, courant sur les iLO, iDRAC, box et imprimantes.\nSeul le certificat de ce site est accepté, sans vérifier son identité : à réserver à un réseau de confiance."),
                        );
                    });
                    ui.end_row();
                }
            } else {
                ui.label(tr!("Ouverture"));
                theme::wrapped(ui, |ui| {
                    ui.selectable_value(&mut e.open_mode, OpenMode::Integrated, OpenMode::Integrated.label())
                        .on_hover_text(tr!("Dans un onglet de Hublot, à côté de tes autres sessions"));
                    ui.selectable_value(&mut e.open_mode, OpenMode::External, OpenMode::External.label())
                        .on_hover_text(tr!("Dans le client de Windows : mstsc, terminal, navigateur…"));
                    if e.protocol == Protocol::Rdp && e.open_mode == OpenMode::Integrated {
                        if let Some(why) = crate::rdp_embed::external_only(e) {
                            ui.label(RichText::new(format!("({why})")).small().color(p.muted));
                        }
                    }
                });
                ui.end_row();
            }

            if e.rdp_file.is_some() && e.protocol == Protocol::Rdp {
                ui.label(tr!("Fichier .rdp"));
                let broken = rdpfile::broken_signature(e);
                let signed = rdpfile::is_signed(e);
                theme::wrapped(ui, |ui| {
                    if !broken.is_empty() {
                        ui.label(theme::icon(ic::WARNING, 12.0).color(p.danger));
                        ui.label(
                            RichText::new(tr!("Signature perdue à l'enregistrement : {} modifié.", broken.join(", "))).color(p.danger),
                        );
                    } else if signed {
                        ui.label(theme::icon(ic::LOCK, 12.0).color(p.ok));
                        ui.label(RichText::new(tr!("Importé, signé : le fichier d'origine est utilisé tel quel.")).color(p.muted));
                    } else {
                        ui.label(RichText::new(tr!("Importé : les clés inconnues et l'ordre du fichier sont gardés.")).color(p.muted));
                    }
                });
                ui.end_row();
            }

            let vpn = e.protocol == Protocol::OpenVpn;
            let serial = e.protocol == Protocol::Serial;
            if serial {
                crate::line_ui::serial_fields(ui, e);
            } else {
            ui.label(if e.protocol == Protocol::Web && !e.is_hyperv() {
                "URL"
            } else if vpn {
                tr!("Profil")
            } else {
                tr!("Hôte")
            });
            if vpn {
                crate::openvpn_ui::profile_field(ui, &p, &mut self.openvpn, &mut e.host, &mut ed.vpn_error);
            } else {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut e.host).font(egui::TextStyle::Monospace).desired_width(260.0).hint_text(
                    match (e.protocol, e.web_kind) {
                        (Protocol::Web, WebKind::Site) => "https://intranet.domaine.lan",
                        (Protocol::Web, WebKind::Proxmox) => tr!("10.0.0.5 (port 8006) ou https://pve.domaine.lan:8006"),
                        (Protocol::Web, WebKind::VCenter) => tr!("vcenter.domaine.lan, ou l'adresse d'un ESXi"),
                        (Protocol::Web, WebKind::Veeam) => tr!("10.0.0.5 (port 9419), le serveur Veeam"),
                        (Protocol::Web, WebKind::Synology) => tr!("10.0.0.5 (port 5001) ou http://nas.lan:5000"),
                        (Protocol::Web, WebKind::Qnap) => tr!("10.0.0.5 (port 443) ou http://nas.lan:8080"),
                        (Protocol::Web, WebKind::HyperV) => tr!("srv-hv01.domaine.lan, l'hôte Hyper-V"),
                        (Protocol::Web, _) => tr!("10.0.0.5 ou https://ilo-srv01.domaine.lan"),
                        _ => tr!("srv01.domaine.lan ou 10.0.0.5"),
                    },
                ));
                if e.protocol != Protocol::Web {
                    ui.label(tr!("Port"));
                    ui.add(egui::DragValue::new(&mut e.port).range(1..=65535));
                }
            });
            }
            ui.end_row();
            }

            if e.can_jump() && (e.via.is_some() || !jumps.is_empty()) {
                ui.label(tr!("Passer par"));
                ui.vertical(|ui| {
                    let name = |id| jumps.iter().find(|(j, _)| *j == id).map(|(_, n)| n.clone());
                    let shown = match e.via {
                        None => tr!("Connexion directe").into(),
                        Some(id) => name(id).unwrap_or_else(|| tr!("Serveur de rebond introuvable").into()),
                    };
                    let list = egui::ComboBox::from_id_salt("via").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut e.via, None, tr!("Connexion directe"));
                        for (id, name) in &jumps {
                            ui.selectable_value(&mut e.via, Some(*id), name);
                        }
                    });
                    list.response.on_hover_text(
                        tr!("Pour un serveur joignable seulement depuis un autre : Hublot se connecte d'abord à cette fiche SSH, puis passe par elle."),
                    );
                    if e.via.is_some() && e.uses_gateway() {
                        let text = tr!("Retire la passerelle Bureau à distance : elle ne va pas avec un rebond SSH.");
                        ui.label(RichText::new(text).small().color(p.danger));
                    }
                });
                ui.end_row();
            }

            ui.label(tr!("Dossier"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut e.folder).desired_width(260.0).hint_text(tr!("Clients/Exemple")));
                egui::ComboBox::from_id_salt("folders").selected_text(tr!("Choisir")).width(90.0).show_ui(ui, |ui| {
                    if ui.selectable_label(false, tr!("(racine)")).clicked() {
                        e.folder.clear();
                    }
                    for f in &folders {
                        if ui.selectable_label(e.folder == *f, f).clicked() {
                            e.folder = f.clone();
                        }
                    }
                });
            });
            ui.end_row();

            // OpenVPN GUI demande lui-même l'identifiant ; une liaison série n'en a pas.
            if vpn || serial {
                return;
            }
            ui.label(tr!("Utilisateur"));
            let from_folder = given.account_folder.as_ref().map(|f| tr!("{} (dossier {f})", given.entry.full_username(), f = f));
            let user_hint = match (e.protocol, e.web_kind) {
                _ if from_folder.is_some() => from_folder.as_deref().unwrap_or_default(),
                (Protocol::Web, WebKind::Ilo) => "Administrator",
                (Protocol::Web, WebKind::Idrac) => "root",
                (Protocol::Web, WebKind::Proxmox) => tr!("root@pam, ou un jeton : hublot@pve!jeton"),
                (Protocol::Web, WebKind::VCenter) => "administrator@vsphere.local",
                (Protocol::Web, WebKind::Veeam | WebKind::HyperV) => "SERVEUR\\administrateur",
                (Protocol::Web, WebKind::Synology | WebKind::Qnap) => "admin",
                _ => "",
            };
            if linked {
                ui.label(RichText::new(given.entry.full_username()).monospace());
            } else {
                ui.add(egui::TextEdit::singleline(&mut e.username).hint_text(user_hint).desired_width(320.0));
            }
            ui.end_row();

            if !linked {
                ui.label(tr!("Domaine"));
                ui.add(egui::TextEdit::singleline(&mut e.domain).hint_text(&given.entry.domain).desired_width(320.0));
                ui.end_row();
            }

            if e.protocol == Protocol::Telnet {
                ui.label("");
                ui.vertical(|ui| {
                    ui.checkbox(&mut e.telnet_login, tr!("Envoyer l'utilisateur et le mot de passe à la connexion"));
                    let text = tr!("Telnet ne chiffre rien : le mot de passe passe en clair sur le réseau.");
                    ui.label(RichText::new(text).small().color(p.warn));
                });
                ui.end_row();
            }

            ui.label(tr!("Identifiants"));
            let account = |id: uuid::Uuid| self.db.credential(id).map(|c| tr!("Compte partagé : {}", c.name));
            let shown = e.credential.filter(|_| linked).and_then(account).unwrap_or_else(|| e.credentials.label().into());
            egui::ComboBox::from_id_salt("credentials").selected_text(shown).width(320.0).show_ui(ui, |ui| {
                for c in CredentialMode::ALL {
                    if ui.selectable_label(!linked && e.credentials == c, c.label()).clicked() {
                        e.credentials = c;
                        e.credential = None;
                    }
                }
                ui.separator();
                for c in &self.db.credentials {
                    let label = tr!("Compte partagé : {}", c.name);
                    if ui.selectable_label(linked && e.credential == Some(c.id), label).on_hover_text(c.full_username()).clicked() {
                        e.credentials = CredentialMode::Stored;
                        e.credential = Some(c.id);
                    }
                }
                new_account = ui.selectable_label(false, tr!("Nouveau compte partagé…")).clicked();
            });
            ui.end_row();

            if e.rdp_file.is_none() && !e.folder.is_empty() {
                ui.label("");
                ui.checkbox(&mut e.inherit, tr!("Compléter avec les réglages du dossier"))
                    .on_hover_text(tr!("Compte, domaine et options RDP du dossier, pour ce que la fiche ne précise pas"));
                ui.end_row();
            }

            if !linked {
                ui.label(tr!("Mot de passe"));
                // Champ, bouton et cadenas gardent leur place en fenêtre étroite.
                let wide = card >= 640.0;
                ui.add_enabled_ui(e.credentials == CredentialMode::Stored, |ui| {
                    ui.horizontal(|ui| {
                        let hint = if ed.is_new { "" } else { tr!("inchangé") };
                        if ui
                            .add(egui::TextEdit::singleline(&mut *ed.password).password(!clear).hint_text(hint).desired_width(260.0))
                            .changed()
                        {
                            ed.password_touched = true;
                            typing = true;
                        }
                        let (text, tip) = match clear {
                            true => (tr!("Masquer"), tr!("Masquer le mot de passe")),
                            false => (tr!("Afficher"), tr!("Afficher le mot de passe pendant 30 secondes")),
                        };
                        toggle_secret = ui.button(text).on_hover_text(tip).clicked();
                        ui.label(theme::icon(ic::LOCK, 12.0).color(p.muted)).on_hover_text(tr!("Chiffré dans le coffre"));
                        if wide {
                            ui.label(RichText::new(tr!("chiffré dans le coffre")).small().color(p.muted));
                        }
                    })
                });
                ui.end_row();
            }

            if e.credentials == CredentialMode::Stored && !linked {
                // Libellé en haut de la ligne, au niveau de la jauge, pas au milieu des conseils.
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.add_space(2.0);
                    ui.label(tr!("Score"));
                });
                match &ed.pw_check {
                    Some((_, Some(a))) => strength_ui(ui, &p, a),
                    _ if !ed.password_touched && !ed.is_new && self.vault.is_none() => {
                        ui.label(RichText::new(tr!("Ouvre le coffre pour analyser le mot de passe enregistré.")).small().color(p.muted));
                    }
                    _ => {
                        ui.label(RichText::new(tr!("Saisis un mot de passe pour l'analyser (hors ligne).")).small().color(p.muted));
                    }
                }
                ui.end_row();
            }

            ui.label("Bitwarden");
            crate::bw_ui::item_picker(ui, &p, &self.bw.vault, &mut e.bitwarden_item, &mut ed.bw_query, &mut unlock_bw);
            ui.end_row();
            if e.bitwarden_item.is_some() {
                ui.label("");
                let what = match e.protocol {
                    Protocol::Web if e.is_hypervisor() => tr!("fournit l'utilisateur et le mot de passe de l'hyperviseur"),
                    Protocol::Web if e.is_veeam() => tr!("fournit l'utilisateur et le mot de passe du serveur Veeam"),
                    Protocol::Web => tr!("remplit la page quand son adresse correspond à une URI de l'élément"),
                    Protocol::Ssh => tr!("fournit l'utilisateur ; le mot de passe est mis au presse-papiers 30 s"),
                    _ => tr!("fournit l'utilisateur et le mot de passe à la connexion (prioritaire sur le coffre)"),
                };
                ui.label(RichText::new(what).small().color(p.muted));
                ui.end_row();
            }

            ui.label(tr!("Favori"));
            ui.checkbox(&mut e.favorite, tr!("Afficher dans les favoris"));
            ui.end_row();
        });

        // Sous-onglets : options RDP (comme RDM), puis sections communes.
        let is_rdp = ed.entry.protocol == Protocol::Rdp;
        if ed.page.is_rdp() && !is_rdp {
            ed.page = Page::Description;
        }
        ui.add_space(theme::SPACE_L);
        ui.horizontal_wrapped(|ui| {
            if is_rdp {
                for pg in Page::RDP {
                    ui.selectable_value(&mut ed.page, pg, pg.label());
                }
            }
            for pg in Page::COMMON {
                ui.selectable_value(&mut ed.page, pg, pg.label());
            }
        });
        ui.separator();
        ui.add_space(theme::SPACE_M);
        let e = &mut ed.entry;
        match ed.page {
            Page::Description => {
                ui.add(
                    egui::TextEdit::multiline(&mut e.notes)
                        .hint_text(tr!("Description, notes…"))
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
            }
            Page::Tags => editor_rdp::grid(ui, "common-tags", |ui| {
                ui.label(tr!("Étiquettes"));
                ui.add(egui::TextEdit::singleline(&mut ed.tags).hint_text(tr!("prod, client…")).desired_width(320.0));
                ui.end_row();
                ui.label(tr!("Favori"));
                ui.checkbox(&mut e.favorite, tr!("Afficher dans les favoris"));
                ui.end_row();
            }),
            Page::Status => {
                editor_rdp::grid(ui, "common-status", |ui| {
                    ui.label(tr!("Statut"));
                    egui::ComboBox::from_id_salt("status").selected_text(e.status.label()).width(320.0).show_ui(ui, |ui| {
                        for st in EntryStatus::ALL {
                            ui.selectable_value(&mut e.status, st, st.label());
                        }
                    });
                    ui.end_row();
                    ui.label(tr!("Message"));
                    ui.add(egui::TextEdit::singleline(&mut e.status_message).desired_width(320.0));
                    ui.end_row();
                });
                ui.label(RichText::new(tr!("« Verrouillé » empêche la connexion.")).small().color(p.muted));
            }
            Page::Expiry => {
                editor_rdp::grid(ui, "common-expiry", |ui| {
                    ui.label(tr!("Date d'expiration"));
                    ui.add(egui::TextEdit::singleline(&mut ed.expires).hint_text("AAAA-MM-JJ").desired_width(120.0));
                    ui.end_row();
                    ui.label(tr!("Message"));
                    ui.add(egui::TextEdit::singleline(&mut e.expire_message).desired_width(320.0));
                    ui.end_row();
                });
                ui.label(RichText::new(tr!("Une fiche expirée affiche un avertissement avant la connexion.")).small().color(p.muted));
            }
            Page::Interface => {
                ui.scope(|ui| {
                    ui.set_max_width(460.0);
                    let fallback = theme::entry_glyph(e);
                    if let icon_ui::PickerAction::Import = icon_ui::picker(ui, &p, &self.icon_cache, &mut e.icon, &mut e.color, fallback) {
                        import_icon = true;
                    }
                });
                ui.add_space(theme::SPACE_M);
                editor_rdp::grid(ui, "common-ui", |ui| {
                    ui.label(tr!("Priorité"));
                    ui.add(egui::DragValue::new(&mut e.priority).range(-1000..=1000))
                        .on_hover_text(tr!("Les plus grandes en premier dans leur dossier, tant qu'il n'est pas rangé à la main"));
                    ui.end_row();
                    ui.label(tr!("Titre de l'onglet"));
                    ui.add(egui::TextEdit::singleline(&mut e.tab_title).hint_text(e.name.clone()).desired_width(320.0));
                    ui.end_row();
                });
            }
            page => editor_rdp::page_ui(ui, page, e),
        }

        ui.add_space(theme::SPACE_L);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, ic::CHECK, tr!("Enregistrer")).clicked()
                || ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S))
            {
                done = Some(Done::Save);
            }
            if ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked() {
                done = Some(Done::Cancel);
            }
            ui.label(RichText::new(tr!("Ctrl+S pour enregistrer")).small().color(p.muted));
        });

        if toggle_secret || typing {
            self.editor_secret(tab_index, toggle_secret);
        }
        if unlock_bw {
            self.ask_bitwarden(crate::bw_ui::BwPending::Nothing);
        }
        if new_account {
            self.new_account_from(tab_index);
        }
        if import_icon {
            if let Some(icon) = self.import_icon_file() {
                if let Some(Tab::Editor(ed)) = self.tabs.get_mut(tab_index) {
                    ed.entry.icon = Some(icon);
                }
            }
        }
        match done {
            Some(Done::Cancel) => self.close_tab(tab_index),
            Some(Done::Save) => self.save_editor(tab_index),
            None => {}
        }
    }

    pub(crate) fn save_editor(&mut self, tab_index: usize) {
        let Some(Tab::Editor(ed)) = self.tabs.get(tab_index) else { return };
        if ed.entry.name.trim().is_empty() {
            self.toasts.error(tr!("Donne un nom à la connexion"));
            return;
        }
        // Un mot de passe saisi exige un coffre ouvert : on garde l'onglet.
        let expires = ed.expires.trim().to_string();
        if !expires.is_empty() && !valid_date(&expires) {
            self.toasts.error(tr!("Date d'expiration invalide : format AAAA-MM-JJ"));
            return;
        }
        let linked = ed.entry.credential.is_some();
        if ed.password_touched && !linked && self.vault.is_none() {
            self.toasts.info(tr!("Ouvre ou crée le coffre pour enregistrer le mot de passe"));
            self.ask_vault();
            return;
        }
        // Champ signé modifié : on prévient avant d'enregistrer.
        let broken = rdpfile::broken_signature(&ed.entry);
        if !broken.is_empty() && !ed.signature_ok {
            self.signature_prompt = Some((ed.entry.id, broken));
            return;
        }
        let Tab::Editor(mut ed) = self.take_tab(tab_index) else { unreachable!() };
        ed.entry.name = ed.entry.name.trim().to_string();
        ed.entry.tags = ed.tags.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        ed.entry.folder = hublot_core::store::normalize_folder(&ed.entry.folder);
        ed.entry.expires = (!expires.is_empty()).then_some(expires);
        ed.entry.tab_title = ed.entry.tab_title.trim().to_string();
        if ed.signature_ok {
            if let Err(err) = rdpfile::drop_signature(&mut ed.entry) {
                self.toasts.error(tr!("Fichier .rdp : {err}", err = format_args!("{err:#}")));
            }
        }
        let id = ed.entry.id;
        let name = ed.entry.name.clone();
        // Ce que l'éditeur ne gère pas reste celui de la base (connexion récente…).
        if let Some(cur) = self.db.get(id) {
            ed.entry.last_used = cur.last_used;
            // Changé dans l'arbre pendant l'édition, et pas ici : l'arbre a raison.
            ed.entry.position = cur.position;
            if ed.entry.folder == ed.base.folder {
                ed.entry.folder = cur.folder.clone();
            } else {
                ed.entry.position = None;
            }
            if ed.entry.favorite == ed.base.favorite {
                ed.entry.favorite = cur.favorite;
            }
            if ed.entry.name == ed.base.name {
                ed.entry.name = cur.name.clone();
            }
        }
        let mut vault_err = None;
        if ed.password_touched && !linked {
            if let Some(v) = self.vault.as_mut() {
                match v.set(id, &ed.password) {
                    Ok(()) => ed.entry.password_since = Some(crate::backup_ui::now_unix()),
                    Err(err) => vault_err = Some(format!("{err:#}")),
                }
            }
        }
        self.db.upsert(ed.entry);
        self.save();
        self.show_entry(id);
        match vault_err {
            None => self.toasts.ok(tr!("{name} enregistrée", name = name)),
            Some(e) => self.toasts.error(tr!("{name} enregistrée, mais le coffre a refusé le mot de passe : {e}", name = name, e = e)),
        }
    }
}

/// Score du mot de passe (faible / moyen / fort), temps de cassage et conseils.
fn strength_ui(ui: &mut egui::Ui, p: &theme::Palette, a: &pwcheck::Analysis) {
    let color = match a.level {
        pwcheck::Level::Faible => p.danger,
        pwcheck::Level::Moyen => p.warn,
        pwcheck::Level::Fort => p.ok,
    };
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(200.0, 8.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, egui::CornerRadius::same(4), p.raised);
            let filled = rect.width() * f32::from(a.score + 1) / 5.0;
            painter.rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(filled, rect.height())), egui::CornerRadius::same(4), color);
            ui.label(RichText::new(format!("{} · {}/4", a.level.label(), a.score)).strong().color(color))
                .on_hover_text(hublot_core::lang::tr(pwcheck::CRITERIA));
            ui.label(RichText::new(tr!("cassé en {}", a.crack_time)).small().color(p.muted))
                .on_hover_text(tr!("Estimation hors ligne : attaque sur une base volée, hachage lent"));
        });
        for advice in a.advice.iter().take(4) {
            ui.label(RichText::new(format!("• {advice}")).small().color(p.muted));
        }
    });
}

impl HublotApp {
    /// Onglet d'éditeur fermé avec une saisie en cours : confirmation.
    pub fn unsaved_modal(&mut self, ctx: &egui::Context) {
        let Some(id) = self.unsaved_prompt else { return };
        let found = self.tabs.iter().position(|t| matches!(t, Tab::Editor(ed) if ed.entry.id == id));
        let (Some(i), Some(Tab::Editor(ed))) = (found, found.and_then(|i| self.tabs.get(i))) else {
            self.unsaved_prompt = None;
            return;
        };
        let p = theme::palette(ctx);
        let name = ed.entry.name.clone();
        let mut done = None;
        let resp = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(RichText::new(tr!("Fermer sans enregistrer ?")).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("Tes modifications de « {name} » seront perdues.", name = name));
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, ic::CHECK, tr!("Enregistrer")).clicked() {
                    done = Some(Some(true));
                }
                if ui.button(RichText::new(tr!("Fermer sans enregistrer")).color(p.danger)).clicked() {
                    done = Some(Some(false));
                }
                if ui.button(tr!("Revenir à l'éditeur")).clicked() {
                    done = Some(None);
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(None);
        }
        let Some(choice) = done else { return };
        self.unsaved_prompt = None;
        match choice {
            Some(true) => self.save_editor(i),
            Some(false) => self.close_tab(i),
            None => {}
        }
    }

    /// « La signature sera perdue » : confirmation avant d'enregistrer.
    pub fn signature_modal(&mut self, ctx: &egui::Context) {
        let Some((id, keys)) = self.signature_prompt.clone() else { return };
        let p = theme::palette(ctx);
        let mut done = None;
        let resp = egui::Modal::new(egui::Id::unique("rdp-signature")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(tr!("La signature du fichier .rdp sera perdue")).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("Ces champs sont couverts par la signature et ont été modifiés : {}.", keys.join(", ")));
            ui.add_space(theme::SPACE_S);
            ui.label(
                RichText::new(tr!(
                    "Sans signature, mstsc affiche un avertissement d'éditeur inconnu et un broker RDS peut refuser la connexion."
                ))
                .small()
                .color(p.muted),
            );
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(tr!("Enregistrer sans signature")).color(p.on_accent)).fill(p.danger)).clicked() {
                    done = Some(true);
                }
                if ui.button(tr!("Revenir à l'éditeur")).clicked() {
                    done = Some(false);
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        match done {
            Some(true) => {
                self.signature_prompt = None;
                let found = self.tabs.iter_mut().position(|t| matches!(t, Tab::Editor(ed) if ed.entry.id == id));
                if let Some(i) = found {
                    if let Tab::Editor(ed) = &mut self.tabs[i] {
                        ed.signature_ok = true;
                    }
                    self.save_editor(i);
                }
            }
            Some(false) => self.signature_prompt = None,
            None => {}
        }
    }
}
