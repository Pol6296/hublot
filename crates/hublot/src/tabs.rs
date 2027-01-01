//! Zone centrale : barre d'onglets, fiche de connexion, état vide, réglages.
use eframe::egui::{self, CornerRadius, RichText, Sense, Stroke};
use hublot_core::{CredentialMode, Entry, EntryStatus, Protocol};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::icon_ui;
use crate::settings_ui::{centered, PAGE_W};
use crate::theme::{self, ic, Palette};

pub fn tab_title(app: &HublotApp, t: &Tab) -> (&'static str, String) {
    match t {
        Tab::Entry(id) => (
            app.db.get(*id).map(icon_ui::shown_glyph).unwrap_or(ic::DESKTOP),
            app.db.get(*id).map(|e| e.title().to_string()).unwrap_or_else(|| tr!("(supprimée)").into()),
        ),
        Tab::Editor(ed) => (ic::EDIT, if ed.is_new { tr!("Nouvelle connexion").into() } else { tr!("Modifier {}", ed.entry.name) }),
        Tab::Tools => (ic::TOOLS, tr!("Outils réseau").into()),
        Tab::Settings => (ic::SETTINGS, tr!("Réglages").into()),
        Tab::Import(st) if st.path.is_none() => (ic::IMPORT, tr!("Importer des connexions").into()),
        Tab::Import(st) => (ic::IMPORT, tr!("Import {}", st.file_name())),
        Tab::MultiPing(_) => (ic::NETWORK, tr!("Multi-ping").into()),
        Tab::Scanner(_) => (ic::SEARCH, tr!("Scanner réseau").into()),
        Tab::Journal(_) => (ic::RECENT, tr!("Journal des connexions").into()),
        Tab::Log(_) => (ic::WARNING, tr!("Journal technique").into()),
        Tab::Dashboard => (ic::BOARD, tr!("Tableau de bord").into()),
        Tab::Client(c) => (ic::CONTACT, c.folder.rsplit('/').next().unwrap_or_default().to_string()),
        Tab::Wiki => (ic::HELP, tr!("Wiki").into()),
        Tab::Versions => (ic::RECENT, tr!("Notes de version").into()),
        Tab::Report(_) => (ic::KEY, tr!("Bilan des mots de passe").into()),
        Tab::Health(h) => (ic::PULSE, tr!("Santé de {}", app.db.get(h.entry_id()).map_or("", |e| e.name.as_str()))),
        Tab::Session(sess) => match app.db.get(sess.entry_id) {
            Some(e) => (icon_ui::shown_glyph(e), e.title().to_string()),
            None => (sess.glyph(), tr!("Session").into()),
        },
    }
}

/// Raccourci clavier affiché comme une touche.
pub fn keycap(ui: &mut egui::Ui, p: &Palette, key: &str) {
    egui::Frame::new()
        .fill(p.raised)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(key).monospace().size(12.0).color(p.text));
        });
}

impl HublotApp {
    /// Contenu d'un onglet de document (hors sessions intégrées).
    pub fn doc_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        if matches!(self.tabs[i], Tab::Wiki | Tab::Versions | Tab::Log(_) | Tab::Tools | Tab::Scanner(_)) {
            ui.style_mut().interaction.selectable_labels = true;
        }
        match &self.tabs[i] {
            Tab::Entry(id) => {
                let id = *id;
                self.card(ui, p, id);
            }
            Tab::Editor(_) => self.editor_ui(ui, i),
            Tab::Tools => {
                let menu = !self.tools_in_front;
                centered(ui, crate::tools_ui::page_width(ui, menu), |ui| {
                    ui.label(RichText::new(tr!("Outils réseau")).heading());
                    ui.add_space(theme::SPACE_L);
                    if menu {
                        self.net_tool_cards(ui, p);
                    }
                    if self.tools.ui(ui, p, &mut self.db.settings, self.demo, menu) {
                        self.save();
                    }
                });
            }
            Tab::Settings => self.settings_ui(ui, p),
            Tab::Import(st) => {
                // La liste des fiches à importer garde toute la largeur.
                let width = if st.choosing() { f32::INFINITY } else { PAGE_W };
                centered(ui, width, |ui| self.import_ui(ui, p, i));
            }
            Tab::MultiPing(_) => {
                let before = self.db.settings.ping_alerts;
                self.multiping_ui(ui, p, i);
                if self.db.settings.ping_alerts != before {
                    self.save();
                }
            }
            Tab::Scanner(_) => self.scanner_ui(ui, p, i),
            Tab::Journal(_) => self.journal_ui(ui, p, i),
            Tab::Log(_) => self.log_ui(ui, p, i),
            Tab::Report(_) => self.report_ui(ui, p, i),
            Tab::Dashboard => centered(ui, crate::dashboard_ui::WIDTH, |ui| self.dashboard_ui(ui, p)),
            Tab::Client(_) => centered(ui, PAGE_W, |ui| self.client_ui(ui, p, i)),
            Tab::Wiki => self.wiki_ui(ui, p),
            Tab::Versions => self.versions_ui(ui, p),
            Tab::Health(_) => {
                let Some(Tab::Health(h)) = self.tabs.get_mut(i) else { return };
                for a in centered(ui, PAGE_W, |ui| h.ui(ui, p)) {
                    self.hyper_action(i, a);
                }
            }
            Tab::Session(_) => {}
        }
    }

    pub fn empty_state(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let logo = self.logo_texture(ui.ctx());
        ui.add_space((ui.available_height() * 0.18).max(30.0));
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(96.0, 96.0)));
            ui.add_space(theme::SPACE_L);
            if self.db.entries.is_empty() {
                ui.label(RichText::new(tr!("Bienvenue dans Hublot")).size(24.0).family(theme::semibold()));
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(tr!("Ajoute ta première connexion ou reprends celles de Remote Desktop Manager.")).color(p.muted));
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    let w = 380.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    if theme::primary_button(ui, ic::ADD, tr!("Nouvelle connexion")).clicked() {
                        self.new_entry(hublot_core::Protocol::Rdp, hublot_core::WebKind::Site, None);
                    }
                    if theme::icon_button(ui, ic::IMPORT, tr!("Importer des connexions")).clicked() {
                        self.start_import();
                    }
                });
            } else {
                ui.label(RichText::new(tr!("Où veux-tu aller ?")).size(24.0).family(theme::semibold()));
                ui.add_space(theme::SPACE_M);
                ui.label(RichText::new(trn!("{} connexion(s) dans ton carnet.", self.db.entries.len())).color(p.muted));
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    let w = 330.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    if theme::icon_button(ui, ic::EXPAND_ALL, tr!("Tout déplier l'arbre")).clicked() {
                        self.expand_all();
                    }
                    if theme::icon_button(ui, ic::COLLAPSE_ALL, tr!("Tout replier l'arbre")).clicked() {
                        self.collapse_all();
                    }
                });
            }
            if !self.db.settings.rdm_pending.is_empty() {
                ui.add_space(theme::SPACE_XL);
                self.rdm_reminder(ui, p);
            }
            ui.add_space(theme::SPACE_XL);
            for (keys, what) in [
                ("Ctrl K", tr!("chercher et lancer n'importe quoi")),
                ("Ctrl N", tr!("nouvelle connexion")),
                ("Ctrl F", tr!("filtrer l'arbre des connexions")),
                (tr!("Double-clic"), tr!("se connecter depuis l'arbre")),
                ("F2", tr!("renommer la connexion sélectionnée")),
                ("F1", tr!("wiki : chaque fonction expliquée")),
            ] {
                ui.horizontal(|ui| {
                    let w = 360.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    ui.allocate_ui(egui::vec2(110.0, 22.0), |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| keycap(ui, p, keys))
                    });
                    ui.label(RichText::new(what).color(p.muted));
                });
            }
        });
    }

    pub fn logo_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.logo
            .get_or_insert_with(|| {
                let img = image::load_from_memory(include_bytes!("../../../assets/icon-256.png")).expect("logo PNG").to_rgba8();
                let (w, h) = img.dimensions();
                let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                ctx.load_texture("logo", color, egui::TextureOptions::LINEAR)
            })
            .clone()
    }

    fn card_actions(&mut self, ui: &mut egui::Ui, e: &Entry) {
        ui.horizontal_wrapped(|ui| {
            if theme::primary_button(ui, ic::PLAY, tr!("Se connecter")).on_hover_text(tr!("Entrée")).clicked() {
                self.connect(e.id);
            }
            if e.is_board()
                && theme::icon_button(ui, ic::PULSE, tr!("Santé"))
                    .on_hover_text(tr!("Alimentations, ventilateurs, températures, disques et mémoire"))
                    .clicked()
            {
                self.open_health(e.id);
            }
            if theme::icon_button(ui, ic::EDIT, tr!("Modifier")).on_hover_text("Ctrl+E").clicked() {
                self.edit(e.id);
            }
            if theme::icon_button(ui, ic::COPY, tr!("Copier l'hôte")).clicked() {
                ui.ctx().copy_text(e.host.clone());
                self.toasts.ok(tr!("Hôte copié"));
            }
            // Un port série n'a ni compte ni réseau.
            if e.protocol == Protocol::Serial {
                return;
            }
            if theme::icon_button(ui, ic::KEY, tr!("Copier le mot de passe")).clicked() {
                self.copy_password(e.id);
            }
            if theme::icon_button(ui, ic::HELP, tr!("Diagnostiquer"))
                .on_hover_text(tr!("Nom, réseau, port, certificat ou clé, identifiants : trouver ce qui bloque"))
                .clicked()
            {
                self.diagnose(e.id);
            }
            let host = crate::trace_ui::target(e);
            if !host.is_empty() && theme::icon_button(ui, ic::FORWARD, tr!("Tracer la route")).clicked() {
                self.tools.trace_to(&host);
                self.open_tab(Tab::Tools);
            }
        });
    }

    fn card(&mut self, ui: &mut egui::Ui, p: &Palette, id: Uuid) {
        let Some(eff) = self.db.get(id).map(|e| self.effective(e)) else {
            ui.label(tr!("Cette connexion n'existe plus."));
            return;
        };
        let secret = eff.secret_id();
        let e = eff.entry.clone();
        let color = HublotApp::entry_tint(p, &e);
        // En-tête : pastille du protocole, nom, adresse.
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 26.0, color.gamma_multiply(0.18));
            ui.painter().circle_stroke(rect.center(), 25.0, Stroke::new(1.5, color));
            icon_ui::paint(
                ui.painter(),
                &self.icon_cache,
                e.icon.as_ref(),
                theme::entry_glyph(&e),
                egui::pos2(rect.center().x - 11.0, rect.center().y),
                22.0,
                color,
            );
            ui.add_space(theme::SPACE_M);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    // Place gardée pour l'étoile et l'état.
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - 130.0).max(80.0));
                        let name = RichText::new(&e.name).size(24.0).family(theme::semibold()).color(theme::entry_color(p, &e));
                        ui.add(egui::Label::new(name).truncate());
                    });
                    theme::status_pill(ui, e.status);
                    let star = if e.favorite { ic::STAR_FILLED } else { ic::STAR };
                    let look = theme::icon(star, 15.0).color(if e.favorite { p.warn } else { p.muted });
                    let tip = if e.favorite { tr!("Retirer des favoris") } else { tr!("Ajouter aux favoris") };
                    if theme::named(ui.add(egui::Button::new(look).frame_when_inactive(false)), tip).clicked() {
                        self.toggle_favorite(id);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(e.type_label()).color(color).strong());
                    ui.label(RichText::new(e.target_label()).monospace().color(p.muted));
                    if !e.folder.is_empty() {
                        ui.label(theme::icon(ic::FOLDER, 11.0).color(p.muted));
                        ui.label(RichText::new(e.folder.replace('/', " › ")).color(p.muted));
                    }
                });
            });
        });
        ui.add_space(theme::SPACE_L + 4.0);

        // Actions.
        let vpn = e.protocol == Protocol::OpenVpn;
        if vpn {
            self.openvpn_card(ui, p, &e);
        } else {
            self.card_actions(ui, &e);
        }
        ui.add_space(theme::SPACE_L + 4.0);
        self.vitals_ui(ui, p, &eff);
        // Détails.
        let shown = self.shows_secret(id);
        let (mut toggle, mut former, mut client) = (false, false, false);
        let client_folder = self.client_of(&e);
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(720.0));
                egui::Grid::new("card-details").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                    let line = |ui: &mut egui::Ui, k: &str, v: String, mono: bool| {
                        ui.label(RichText::new(k).color(p.muted));
                        let filled = !v.is_empty();
                        let t = if v.is_empty() {
                            RichText::new("—").color(p.muted)
                        } else if mono {
                            RichText::new(v).monospace()
                        } else {
                            RichText::new(v)
                        };
                        ui.add(egui::Label::new(t).wrap().selectable(filled));
                        ui.end_row();
                    };
                    if vpn {
                        line(ui, tr!("Profil"), e.host.clone(), true);
                        line(ui, tr!("Fichier"), self.openvpn_file(&e), true);
                    } else {
                        line(ui, tr!("Utilisateur"), e.full_username(), true);
                    }
                    if let Some(c) = eff.account.and_then(|a| self.db.credential(a)) {
                        let from = eff.account_folder.as_ref().map(|f| tr!(", défini par le dossier {}", f.replace('/', " › ")));
                        line(ui, tr!("Compte partagé"), format!("{}{}", c.name, from.unwrap_or_default()), false);
                    }
                    let clear = self.vault.as_ref().and_then(|v| v.get(secret)).filter(|_| shown);
                    let pw = match &self.vault {
                        Some(v) if v.get(secret).is_some() => tr!("••••••••  (dans le coffre)").to_string(),
                        Some(_) if e.credentials == CredentialMode::Stored => {
                            tr!("aucun dans le coffre : demandé à la connexion").to_string()
                        }
                        Some(_) => String::new(),
                        None if self.vault_exists() => tr!("coffre verrouillé").to_string(),
                        None => String::new(),
                    };
                    if let Some(f) = &client_folder {
                        ui.label(RichText::new(tr!("Client")).color(p.muted));
                        client = ui.link(f.rsplit('/').next().unwrap_or(f)).on_hover_text(tr!("Contacts, contrat et consignes")).clicked();
                        ui.end_row();
                    }
                    if !vpn {
                        let stored = match &self.vault {
                            Some(v) => v.get(secret).is_some(),
                            None => self.vault_exists(),
                        };
                        ui.label(RichText::new(tr!("Mot de passe")).color(p.muted));
                        ui.horizontal_wrapped(|ui| {
                            match clear {
                                // Non sélectionnable : une copie à la main irait dans l'historique de Windows.
                                Some(s) => ui.add(egui::Label::new(RichText::new(s).monospace()).wrap().selectable(false)),
                                None if pw.is_empty() => ui.label(RichText::new("—").color(p.muted)),
                                None => ui.label(pw),
                            };
                            let (text, tip) = match shown {
                                true => (tr!("Masquer"), tr!("Masquer le mot de passe")),
                                false => (tr!("Afficher"), tr!("Afficher le mot de passe pendant 30 secondes")),
                            };
                            toggle = stored && ui.small_button(text).on_hover_text(tip).clicked();
                            let old = self.former_count(secret);
                            former = old > 0
                                && ui
                                    .small_button(trn!("{} ancien(s)", old))
                                    .on_hover_text(tr!("Mots de passe d'avant, avec leur date"))
                                    .clicked();
                        });
                        ui.end_row();
                    }
                    if e.protocol == hublot_core::Protocol::Web {
                        let nav = if e.open_mode == hublot_core::OpenMode::Integrated { tr!("Hublot (onglet)") } else { e.browser.label() };
                        line(ui, tr!("Navigateur"), nav.to_string(), false);
                    }
                    if let Some(c) = self.cert_of(&e) {
                        use hublot_core::overview::{cert_text, CertState};
                        let now = crate::backup_ui::now_unix();
                        let color = match c.state(now) {
                            CertState::Good => p.text,
                            CertState::Soon => p.warn,
                            CertState::Expired => p.danger,
                        };
                        ui.label(RichText::new(tr!("Certificat")).color(p.muted));
                        ui.add(egui::Label::new(RichText::new(cert_text(c, now)).color(color)).wrap());
                        ui.end_row();
                    }
                    line(ui, tr!("Tags"), e.tags.join(", "), false);
                    line(ui, tr!("Dernière connexion"), e.last_used.map(fmt_when).unwrap_or_default(), false);
                    if e.status != EntryStatus::Normal {
                        line(
                            ui,
                            tr!("Statut"),
                            format!(
                                "{}{}",
                                e.status.label(),
                                if e.status_message.is_empty() { String::new() } else { format!(" — {}", e.status_message) }
                            ),
                            false,
                        );
                    }
                    if let Some(d) = &e.expires {
                        let expired = e.is_expired(&hublot_core::model::today());
                        let msg = if e.expire_message.is_empty() { String::new() } else { format!(" — {}", e.expire_message) };
                        line(ui, tr!("Expiration"), format!("{d}{}{msg}", if expired { tr!(" (expirée)") } else { "" }), false);
                    }
                    if e.credentials != CredentialMode::Stored && !vpn {
                        line(ui, tr!("Identifiants"), e.credentials.label().to_string(), false);
                    }
                    if e.protocol == hublot_core::Protocol::Rdp {
                        let mut opts = Vec::new();
                        if e.rdp.fullscreen {
                            opts.push(tr!("plein écran"));
                        }
                        if e.rdp.multimon {
                            opts.push(tr!("multi-écran"));
                        }
                        if e.rdp.admin_session {
                            opts.push(tr!("session admin"));
                        }
                        if e.rdp.redirect_clipboard {
                            opts.push(tr!("presse-papiers"));
                        }
                        if e.rdp.redirect_drives {
                            opts.push(tr!("lecteurs"));
                        }
                        if e.rdp.rdp_type == hublot_core::rdp_options::RdpType::HyperV {
                            opts.push(tr!("console Hyper-V"));
                        }
                        if e.rdp.remote_app {
                            opts.push("RemoteApp");
                        }
                        if !e.rdp.gateway_host.is_empty() {
                            opts.push(tr!("passerelle RD"));
                        }
                        let gateway = e.rdp.gateway_host.clone();
                        if e.rdp.jiggler {
                            opts.push(tr!("agitateur de souris"));
                        }
                        line(ui, tr!("Options"), opts.join(", "), false);
                        if !gateway.is_empty() {
                            line(ui, tr!("Passerelle"), gateway, true);
                        }
                    }
                });
            });

        if toggle {
            self.toggle_secret(id);
        }
        if former {
            self.open_former(secret, &e.name);
        }
        if let Some(f) = client_folder.filter(|_| client) {
            self.open_client(&f);
        }

        if !e.notes.is_empty() {
            ui.add_space(theme::SPACE_L);
            ui.label(RichText::new(tr!("Notes")).strong());
            ui.add_space(theme::SPACE_S);
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().min(720.0));
                    ui.add(egui::Label::new(&e.notes).selectable(true));
                });
        }

        // Ni un profil OpenVPN ni un port série n'est un hôte.
        if matches!(e.protocol, Protocol::OpenVpn | Protocol::Serial) {
            return;
        }
        ui.add_space(theme::SPACE_L + 4.0);
        ui.label(RichText::new(tr!("Outils sur cet hôte")).strong());
        ui.add_space(theme::SPACE_S);
        ui.horizontal_wrapped(|ui| {
            if theme::icon_button(ui, ic::NETWORK, tr!("Ping et ports")).clicked() {
                self.tools.prefill_host(&e.host);
                self.open_tab(Tab::Tools);
            }
            if theme::icon_button(ui, ic::NETWORK, tr!("Multi-ping")).on_hover_text(tr!("Ajouter cet hôte au multi-ping")).clicked() {
                self.add_to_multiping(vec![hublot_core::multiping::ping_target(&e.host)], true);
            }
            if theme::icon_button(ui, ic::SEARCH, tr!("Scanner les ports"))
                .on_hover_text(tr!("Chercher tous les ports ouverts de cet hôte"))
                .clicked()
            {
                self.scan_host_ports(&e.host);
            }
            if e.protocol == Protocol::Ssh && theme::icon_button(ui, ic::FOLDER, tr!("Fichiers (SFTP)")).clicked() {
                self.connect(id);
                if let Some(Tab::Session(s)) = self.tabs.get_mut(self.active) {
                    if let crate::session::SessionKind::Ssh(h) = &mut s.kind {
                        h.show_files();
                    }
                }
            }
        });
    }
}

/// « il y a 5 min », « il y a 3 h », « il y a 2 j ».
pub fn fmt_when(ts: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(ts);
    let d = now.saturating_sub(ts);
    match d {
        0..=59 => tr!("à l'instant").into(),
        60..=3599 => tr!("il y a {} min", d / 60),
        3600..=86_399 => tr!("il y a {} h", d / 3600),
        _ => tr!("il y a {} j", d / 86_400),
    }
}
