//! Zone centrale : barre d'onglets, fiche de connexion, état vide, réglages.
use eframe::egui::{self, Align2, CornerRadius, FontId, RichText, Sense, Stroke};
use hublot_core::{CredentialMode, EntryStatus, ExtTool, Protocol, SshTerminal, ThemeChoice};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::icon_ui;
use crate::theme::{self, ic, Palette};

fn tab_title(app: &HublotApp, t: &Tab) -> (&'static str, String) {
    match t {
        Tab::Entry(id) => (
            app.db.get(*id).map(|e| theme::protocol_icon(e.protocol)).unwrap_or(ic::DESKTOP),
            app.db.get(*id).map(|e| e.title().to_string()).unwrap_or_else(|| "(supprimée)".into()),
        ),
        Tab::Editor(ed) => (ic::EDIT, if ed.is_new { "Nouvelle connexion".into() } else { format!("Modifier {}", ed.entry.name) }),
        Tab::Tools => (ic::TOOLS, "Outils réseau".into()),
        Tab::Settings => (ic::SETTINGS, "Réglages".into()),
        Tab::Import(st) => (ic::IMPORT, format!("Import {}", st.file_name())),
        Tab::MultiPing(_) => (ic::NETWORK, "Multi-ping".into()),
        Tab::Scanner(_) => (ic::SEARCH, "Scanner réseau".into()),
    }
}

/// Raccourci clavier affiché comme une touche.
pub fn keycap(ui: &mut egui::Ui, p: &Palette, key: &str) {
    egui::Frame::new()
        .fill(p.raised)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(key).monospace().size(12.0).color(p.text));
        });
}

impl HublotApp {
    pub fn center(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::ZERO)).show(ui, |ui| {
            if !self.tabs.is_empty() {
                self.tab_bar(ui, &p);
            }
            egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 22)).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.tabs.is_empty() {
                        self.empty_state(ui, &p);
                        return;
                    }
                    let i = self.active.min(self.tabs.len() - 1);
                    match &self.tabs[i] {
                        Tab::Entry(id) => {
                            let id = *id;
                            self.card(ui, &p, id);
                        }
                        Tab::Editor(_) => self.editor_ui(ui, i),
                        Tab::Tools => {
                            self.net_tool_cards(ui);
                            self.tools.ui(ui);
                        }
                        Tab::Settings => self.settings_ui(ui, &p),
                        Tab::Import(_) => self.import_ui(ui, &p, i),
                        Tab::MultiPing(_) => self.multiping_ui(ui, &p, i),
                        Tab::Scanner(_) => self.scanner_ui(ui, &p, i),
                    }
                });
            });
        });
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut close = None;
        let mut activate = None;
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin { left: 8, right: 8, top: 6, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (i, t) in self.tabs.iter().enumerate() {
                        let (glyph, title) = tab_title(self, t);
                        let active = i == self.active;
                        let title: String =
                            if title.chars().count() > 26 { title.chars().take(25).collect::<String>() + "…" } else { title };
                        let font = FontId::proportional(13.5);
                        // Couleur personnalisée de la fiche, atténuée si l'onglet est inactif.
                        let custom = match t {
                            Tab::Entry(id) => self.db.get(*id).filter(|e| e.color_rgb().is_some()).map(|e| theme::entry_color(p, e)),
                            _ => None,
                        };
                        let text_color = match (custom, active) {
                            (Some(c), true) => c,
                            (Some(c), false) => c.gamma_multiply(0.75),
                            (None, true) => p.text,
                            (None, false) => p.muted,
                        };
                        let galley = ui.painter().layout_no_wrap(title, font, text_color);
                        let w = galley.size().x + 64.0;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), Sense::click());
                        let painter = ui.painter();
                        if active {
                            painter.rect_filled(rect, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, p.bg);
                            painter.rect_filled(
                                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)),
                                CornerRadius::ZERO,
                                p.accent,
                            );
                        } else if resp.hovered() {
                            painter.rect_filled(rect, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, p.raised);
                        }
                        let icons = egui::FontFamily::Name("icons".into());
                        let tab_pos = egui::pos2(rect.left() + 12.0, rect.center().y);
                        let tab_tint = if active { p.accent } else { p.muted };
                        match t {
                            // Icône et couleur de la fiche, comme dans l'arbre.
                            Tab::Entry(id) if self.db.get(*id).is_some() => {
                                let e = self.db.get(*id).unwrap();
                                let tint = if e.color.is_some() { HublotApp::entry_tint(p, e) } else { tab_tint };
                                icon_ui::paint(painter, &self.icon_cache, e.icon.as_ref(), glyph, tab_pos, 13.0, tint);
                            }
                            _ => {
                                painter.text(tab_pos, Align2::LEFT_CENTER, glyph, FontId::new(12.0, icons.clone()), tab_tint);
                            }
                        }
                        painter.galley(egui::pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
                        let close_rect =
                            egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(20.0, 20.0));
                        let close_resp = ui.interact(close_rect, ui.scope_id().with(("tab-close", i)), Sense::click());
                        if close_resp.hovered() {
                            ui.painter().rect_filled(close_rect, CornerRadius::same(4), p.raised);
                        }
                        if active || resp.hovered() || close_resp.hovered() {
                            ui.painter().text(close_rect.center(), Align2::CENTER_CENTER, ic::CLOSE, FontId::new(9.0, icons), p.muted);
                        }
                        if close_resp.clicked() || resp.middle_clicked() {
                            close = Some(i);
                        } else if resp.clicked() {
                            activate = Some(i);
                        }
                    }
                });
            });
        });
        if let Some(i) = activate {
            self.active = i;
            if let Some(Tab::Entry(id)) = self.tabs.get(i) {
                self.selected = Some(*id);
            }
        }
        if let Some(i) = close {
            self.close_tab(i);
        }
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let logo = self.logo_texture(ui.ctx());
        ui.add_space((ui.available_height() * 0.18).max(30.0));
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(96.0, 96.0)));
            ui.add_space(theme::SPACE_L);
            if self.db.entries.is_empty() {
                ui.label(RichText::new("Bienvenue dans Hublot").size(24.0).family(theme::semibold()));
                ui.add_space(6.0);
                ui.label(RichText::new("Ajoute ta première connexion ou reprends celles de Remote Desktop Manager.").color(p.muted));
                ui.add_space(theme::SPACE_L);
                ui.horizontal(|ui| {
                    let w = 380.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    if theme::primary_button(ui, ic::ADD, "Nouvelle connexion").clicked() {
                        self.new_entry(hublot_core::Protocol::Rdp, None);
                    }
                    if theme::icon_button(ui, ic::IMPORT, "Importer des connexions").clicked() {
                        self.start_import();
                    }
                });
            } else {
                ui.label(RichText::new("Où veux-tu aller ?").size(24.0).family(theme::semibold()));
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{} connexions dans ton carnet.", self.db.entries.len())).color(p.muted));
            }
            ui.add_space(28.0);
            for (keys, what) in [
                ("Ctrl K", "chercher et lancer n'importe quoi"),
                ("Ctrl N", "nouvelle connexion"),
                ("Double-clic", "se connecter depuis l'arbre"),
                ("F2", "renommer la connexion sélectionnée"),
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

    fn card(&mut self, ui: &mut egui::Ui, p: &Palette, id: Uuid) {
        let Some(e) = self.db.get(id).cloned() else {
            ui.label("Cette connexion n'existe plus.");
            return;
        };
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
                theme::protocol_icon(e.protocol),
                egui::pos2(rect.center().x - 11.0, rect.center().y),
                22.0,
                color,
            );
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&e.name).size(24.0).family(theme::semibold()).color(theme::entry_color(p, &e)));
                    theme::status_pill(ui, e.status);
                    let star = if e.favorite { ic::STAR_FILLED } else { ic::STAR };
                    if ui
                        .add(
                            egui::Button::new(theme::icon(star, 15.0).color(if e.favorite { p.warn } else { p.muted }))
                                .frame_when_inactive(false),
                        )
                        .on_hover_text(if e.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" })
                        .clicked()
                    {
                        self.toggle_favorite(id);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(e.protocol.label()).color(color).strong());
                    let addr = if e.protocol == hublot_core::Protocol::Web { e.host.clone() } else { format!("{}:{}", e.host, e.port) };
                    ui.label(RichText::new(addr).monospace().color(p.muted));
                    if !e.folder.is_empty() {
                        ui.label(theme::icon(ic::FOLDER, 11.0).color(p.muted));
                        ui.label(RichText::new(e.folder.replace('/', " › ")).color(p.muted));
                    }
                });
            });
        });
        ui.add_space(theme::SPACE_L + 4.0);

        // Actions.
        ui.horizontal_wrapped(|ui| {
            if theme::primary_button(ui, ic::PLAY, "Se connecter").on_hover_text("Entrée").clicked() {
                self.connect(id);
            }
            if theme::icon_button(ui, ic::EDIT, "Modifier").on_hover_text("Ctrl+E").clicked() {
                self.edit(id);
            }
            if theme::icon_button(ui, ic::COPY, "Copier l'hôte").clicked() {
                ui.ctx().copy_text(e.host.clone());
                self.toasts.ok("Hôte copié");
            }
            if theme::icon_button(ui, ic::KEY, "Copier le mot de passe").clicked() {
                let ctx = ui.ctx().clone();
                self.copy_password(&ctx, id);
            }
        });
        ui.add_space(theme::SPACE_L + 4.0);

        // Détails.
        egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().min(720.0));
                egui::Grid::new("card-details").num_columns(2).spacing([28.0, 10.0]).show(ui, |ui| {
                    let line = |ui: &mut egui::Ui, k: &str, v: String, mono: bool| {
                        ui.label(RichText::new(k).color(p.muted));
                        let t = if v.is_empty() {
                            RichText::new("—").color(p.muted)
                        } else if mono {
                            RichText::new(v).monospace()
                        } else {
                            RichText::new(v)
                        };
                        ui.label(t);
                        ui.end_row();
                    };
                    line(ui, "Utilisateur", e.full_username(), true);
                    let pw = match &self.vault {
                        Some(v) if v.get(id).is_some() => "••••••••  (dans le coffre)".to_string(),
                        Some(_) => String::new(),
                        None if self.vault_exists() => "coffre verrouillé".to_string(),
                        None => String::new(),
                    };
                    line(ui, "Mot de passe", pw, false);
                    line(ui, "Tags", e.tags.join(", "), false);
                    line(ui, "Dernière connexion", e.last_used.map(fmt_when).unwrap_or_default(), false);
                    if e.status != EntryStatus::Normal {
                        line(
                            ui,
                            "Statut",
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
                        line(ui, "Expiration", format!("{d}{}{msg}", if expired { " (expirée)" } else { "" }), false);
                    }
                    if e.credentials != CredentialMode::Stored {
                        line(ui, "Identifiants", e.credentials.label().to_string(), false);
                    }
                    if e.protocol == hublot_core::Protocol::Rdp {
                        let mut opts = Vec::new();
                        if e.rdp.fullscreen {
                            opts.push("plein écran");
                        }
                        if e.rdp.multimon {
                            opts.push("multi-écran");
                        }
                        if e.rdp.admin_session {
                            opts.push("session admin");
                        }
                        if e.rdp.redirect_clipboard {
                            opts.push("presse-papiers");
                        }
                        if e.rdp.redirect_drives {
                            opts.push("lecteurs");
                        }
                        if e.rdp.rdp_type == hublot_core::rdp_options::RdpType::HyperV {
                            opts.push("console Hyper-V");
                        }
                        if e.rdp.remote_app {
                            opts.push("RemoteApp");
                        }
                        if !e.rdp.gateway_host.is_empty() {
                            opts.push("passerelle RD");
                        }
                        if e.rdp.jiggler {
                            opts.push("agitateur de souris");
                        }
                        line(ui, "Options", opts.join(", "), false);
                    }
                });
            });

        if !e.notes.is_empty() {
            ui.add_space(theme::SPACE_L);
            ui.label(RichText::new("Notes").strong());
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().min(720.0));
                    ui.label(&e.notes);
                });
        }

        // Outils sur cet hôte.
        ui.add_space(theme::SPACE_L + 4.0);
        ui.label(RichText::new("Outils sur cet hôte").strong());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if theme::icon_button(ui, ic::NETWORK, "Ping et ports").clicked() {
                self.tools.prefill_host(&e.host);
                self.open_tab(Tab::Tools);
            }
            if theme::icon_button(ui, ic::NETWORK, "Multi-ping").on_hover_text("Ajouter cet hôte au multi-ping").clicked() {
                self.add_to_multiping(vec![hublot_core::multiping::ping_target(&e.host)], true);
            }
            for t in ExtTool::ALL.into_iter().filter(|t| t.per_entry() && t.applies_to(e.protocol)) {
                if self.tool_path(t).is_some() && theme::icon_button(ui, ic::TOOLS, t.label()).clicked() {
                    self.launch_tool(t, Some(id));
                }
            }
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut changed = false;
        ui.label(RichText::new("Réglages").heading());
        ui.add_space(theme::SPACE_L);
        let s = &mut self.db.settings;
        ui.label(RichText::new("Apparence").strong());
        ui.horizontal(|ui| {
            for (c, label) in [(ThemeChoice::System, "Comme Windows"), (ThemeChoice::Light, "Clair"), (ThemeChoice::Dark, "Sombre")] {
                if ui.selectable_value(&mut s.theme, c, label).changed() {
                    theme::apply(ui.ctx(), c);
                    changed = true;
                }
            }
        });
        ui.add_space(theme::SPACE_L);
        changed |= self.backup_settings_ui(ui, p);
        let s = &mut self.db.settings;
        ui.add_space(theme::SPACE_L);
        ui.label(RichText::new("Connexions").strong());
        ui.horizontal(|ui| {
            ui.label("Terminal SSH");
            egui::ComboBox::from_id_salt("ssh-terminal").selected_text(s.ssh_terminal.label()).width(200.0).show_ui(ui, |ui| {
                for t in SshTerminal::ALL {
                    changed |= ui.selectable_value(&mut s.ssh_terminal, t, t.label()).changed();
                }
            });
        });
        changed |= ui.checkbox(&mut s.use_windows_terminal, "Ouvrir PowerShell dans Windows Terminal").changed();
        ui.horizontal(|ui| {
            ui.label("Client VNC");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut s.vnc_viewer).desired_width(360.0).hint_text("C:\\Program Files\\…\\vncviewer.exe"))
                .changed();
            if ui.button("Parcourir…").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("Programme", &["exe"]).pick_file() {
                    s.vnc_viewer = path.display().to_string();
                    changed = true;
                }
            }
        });
        ui.add_space(theme::SPACE_L);
        ui.label(RichText::new("Commandes d'ouverture externe").strong());
        ui.label(
            RichText::new("Programme et arguments, avec {host}, {port} et {user}. Lancé sans shell ; vide = ouverture habituelle.")
                .small()
                .color(p.muted),
        );
        ui.add_space(4.0);
        egui::Grid::new("command-templates").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            for (proto, hint) in [
                (Protocol::Vnc, "\"C:\\Program Files\\RealVNC\\vncviewer.exe\" {host}:{port}"),
                (Protocol::Web, "\"C:\\Program Files\\Mozilla Firefox\\firefox.exe\" -new-tab {host}"),
                (Protocol::PowerShell, "pwsh.exe -NoExit -Command Enter-PSSession {host}"),
            ] {
                ui.label(proto.label());
                let t = s.command_templates.entry(proto).or_default();
                changed |=
                    ui.add(egui::TextEdit::singleline(t).font(egui::TextStyle::Monospace).desired_width(460.0).hint_text(hint)).changed();
                ui.end_row();
            }
        });
        s.command_templates.retain(|_, t| !t.trim().is_empty());
        ui.add_space(theme::SPACE_L);
        ui.label(RichText::new("Outils externes").strong());
        ui.label(RichText::new("Détectés automatiquement ; indique un chemin pour forcer un autre emplacement.").small().color(p.muted));
        ui.add_space(4.0);
        egui::Grid::new("tools-paths").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            for t in ExtTool::ALL {
                ui.label(t.label());
                let found = self.tool_paths.iter().find(|(x, _)| *x == t).and_then(|(_, p)| p.clone());
                let entry = s.tool_paths.entry(t.key().to_string()).or_default();
                let hint = found.as_ref().map(|f| f.display().to_string()).unwrap_or_else(|| "introuvable".into());
                changed |= ui.add(egui::TextEdit::singleline(entry).desired_width(380.0).hint_text(hint)).changed();
                if found.is_some() {
                    ui.label(theme::icon(ic::CHECK, 12.0).color(p.ok));
                } else {
                    ui.label(theme::icon(ic::WARNING, 12.0).color(p.muted));
                }
                ui.end_row();
            }
        });
        s.tool_paths.retain(|_, v| !v.trim().is_empty());
        ui.add_space(theme::SPACE_L);
        ui.label(RichText::new("Fichiers").strong());
        ui.label(RichText::new(format!("Carnet : {}", self.db_path.display())).monospace().size(12.0).color(p.muted));
        ui.label(RichText::new(format!("Coffre : {}", self.vault_path.display())).monospace().size(12.0).color(p.muted));
        ui.add_space(theme::SPACE_L);
        self.bench_section(ui, p);
        if changed {
            self.save();
            self.refresh_tools();
        }
    }
}

/// « il y a 5 min », « il y a 3 h », « il y a 2 j ».
pub fn fmt_when(ts: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(ts);
    let d = now.saturating_sub(ts);
    match d {
        0..=59 => "à l'instant".into(),
        60..=3599 => format!("il y a {} min", d / 60),
        3600..=86_399 => format!("il y a {} h", d / 3600),
        _ => format!("il y a {} j", d / 86_400),
    }
}
