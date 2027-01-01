//! Barre du haut, barre d'état (poste + coffre) et raccourcis clavier.
use eframe::egui::{self, Align2, CornerRadius, FontId, Key, Modifiers, RichText, Sense, Stroke};
use hublot_core::lang::percent;
use hublot_core::model::{type_label, ENTRY_TYPES};
use hublot_core::{Protocol, WebKind};

use crate::app::{HublotApp, Removal, Tab};
use crate::palette::PaletteState;
use crate::sysmon::{fmt_bytes, fmt_rate};
use crate::theme::{self, ic, Palette};
use crate::vault_ui::{Mode, VaultDialog};

impl HublotApp {
    pub fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let logo = self.logo_texture(ui.ctx());
        egui::Panel::top("top")
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 8)).stroke(Stroke::new(1.0, p.border)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(24.0, 24.0)));
                    ui.label(RichText::new("Hublot").size(17.0).family(theme::semibold()));
                    let tip =
                        if self.column_hidden.is_some() { tr!("Afficher la colonne (Ctrl+B)") } else { tr!("Masquer la colonne (Ctrl+B)") };
                    if theme::ghost_icon(ui, ic::SIDE, tip).clicked() {
                        self.toggle_column();
                    }
                    ui.add_space(theme::SPACE_S);

                    // Champ de recherche factice : ouvre la palette.
                    // La droite (Nouvelle + 5 boutons) prend environ 294 points : le champ
                    // rétrécit avant de passer dessous, et masque « Ctrl K » s'il est trop court.
                    let w = (ui.available_width() - 304.0).clamp(120.0, 520.0);
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
                    let painter = ui.painter();
                    painter.rect(
                        rect,
                        CornerRadius::same(7),
                        p.bg,
                        Stroke::new(1.0, if r.hovered() { p.accent } else { p.border }),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        egui::pos2(rect.left() + 12.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        ic::SEARCH,
                        FontId::new(12.0, egui::FontFamily::Name("icons".into())),
                        p.muted,
                    );
                    let inner = painter.with_clip_rect(rect.shrink(1.0));
                    inner.text(
                        egui::pos2(rect.left() + 34.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        if w >= 240.0 { tr!("Rechercher ou lancer…") } else { tr!("Rechercher…") },
                        FontId::proportional(13.5),
                        p.muted,
                    );
                    if w >= 300.0 {
                        inner.text(
                            egui::pos2(rect.right() - 12.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            "Ctrl K",
                            FontId::monospace(11.5),
                            p.muted,
                        );
                    }
                    if r.on_hover_cursor(egui::CursorIcon::Text).clicked() {
                        self.palette = Some(PaletteState::default());
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let menu = ui.menu_button(theme::icon(ic::MENU, 14.0), |ui| {
                            theme::menu_list(ui, |ui| {
                                if ui.button(tr!("Importer des connexions…")).clicked() {
                                    ui.close();
                                    self.start_import();
                                }
                                if ui.button(tr!("Migrer depuis RDM…")).clicked() {
                                    ui.close();
                                    self.open_migration();
                                }
                                if ui.button(tr!("Exporter le carnet (JSON)…")).clicked() {
                                    ui.close();
                                    self.export_json();
                                }
                                ui.separator();
                                if ui.button(tr!("Tableau de bord")).clicked() {
                                    ui.close();
                                    self.open_dashboard();
                                }
                                if ui.button(tr!("Multi-ping")).clicked() {
                                    ui.close();
                                    self.open_multiping();
                                }
                                if ui.button(tr!("Scanner réseau")).clicked() {
                                    ui.close();
                                    self.open_scanner();
                                }
                                ui.separator();
                                if ui.button(tr!("Journal des connexions")).clicked() {
                                    ui.close();
                                    self.open_journal();
                                }
                                if ui.button(tr!("Journal technique")).clicked() {
                                    ui.close();
                                    self.open_log();
                                }
                                if ui.button(tr!("Bilan des mots de passe")).clicked() {
                                    ui.close();
                                    self.open_report();
                                }
                                ui.separator();
                                ui.menu_button(tr!("Disposition"), |ui| {
                                    use crate::sidebar::SidePane;
                                    for (pane, label) in SidePane::ALL {
                                        let mut on = self.side_visible(pane);
                                        if ui.checkbox(&mut on, hublot_core::lang::tr(label)).clicked() {
                                            self.toggle_side(pane);
                                        }
                                    }
                                    ui.checkbox(&mut self.show_status_bar, tr!("Barre d'état"));
                                    ui.separator();
                                    if ui.button(tr!("Réinitialiser la disposition")).clicked() {
                                        ui.close();
                                        self.reset_layout();
                                    }
                                });
                                ui.separator();
                                if self.vault.is_some() && ui.button(tr!("Changer le mot de passe maître…")).clicked() {
                                    ui.close();
                                    self.vault_dialog = Some(VaultDialog::new(Mode::ChangeMaster));
                                }
                                if ui.button(tr!("Réglages")).clicked() {
                                    ui.close();
                                    self.open_tab(Tab::Settings);
                                }
                                if ui.add(egui::Button::new(tr!("Wiki")).shortcut_text("F1")).clicked() {
                                    ui.close();
                                    self.open_wiki("");
                                }
                                if ui.button(tr!("Notes de version")).clicked() {
                                    ui.close();
                                    self.open_tab(Tab::Versions);
                                }
                            })
                        });
                        theme::named(menu.response, tr!("Menu"));
                        let (lock_glyph, lock_tip) = match (&self.vault, self.vault_exists()) {
                            (Some(_), _) => (ic::UNLOCK, tr!("Coffre ouvert : cliquer pour verrouiller (Ctrl+L)")),
                            (None, true) => (ic::LOCK, tr!("Coffre verrouillé : cliquer pour l'ouvrir")),
                            (None, false) => (ic::LOCK, tr!("Créer le coffre chiffré")),
                        };
                        if theme::ghost_icon(ui, lock_glyph, lock_tip).clicked() {
                            if self.vault.is_some() {
                                self.lock();
                            } else {
                                self.ask_vault();
                            }
                        }
                        let dark = ui.ctx().theme() == egui::Theme::Dark;
                        if theme::ghost_icon(
                            ui,
                            if dark { ic::SUN } else { ic::MOON },
                            if dark { tr!("Thème clair") } else { tr!("Thème sombre") },
                        )
                        .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.toggle_theme(&ctx);
                        }
                        let hidden = self.discreet.on();
                        let eye = theme::icon(ic::HIDE, 14.0).color(if hidden { p.accent } else { p.muted });
                        let eye = egui::Button::new(eye).selected(hidden).frame_when_inactive(hidden).min_size(egui::vec2(28.0, 28.0));
                        let eye = theme::named(ui.add(eye), if hidden { tr!("Couper le mode discret") } else { tr!("Mode discret") });
                        let tip = tr!("Cache les noms de clients, de serveurs et les adresses pendant un partage d'écran. Un bureau à distance ou une page web reste visible.");
                        if eye.on_hover_text(tip).clicked() {
                            self.toggle_discreet();
                        }
                        if theme::ghost_icon(ui, ic::NETWORK, tr!("Outils réseau")).clicked() {
                            self.open_tab(Tab::Tools);
                        }
                        ui.menu_button(RichText::new(tr!("+  Nouvelle")).strong(), |ui| {
                            theme::menu_list(ui, |ui| {
                                for (proto, kind) in ENTRY_TYPES {
                                    if ui
                                        .button(format!(
                                            "{}  {}",
                                            type_label(proto, kind),
                                            match proto {
                                                Protocol::Web if matches!(kind, WebKind::Proxmox | WebKind::VCenter | WebKind::HyperV) =>
                                                    tr!("Hyperviseur"),
                                                Protocol::Web if kind == WebKind::Veeam => tr!("Sauvegardes"),
                                                Protocol::Web if matches!(kind, WebKind::Synology | WebKind::Qnap) => "NAS",
                                                Protocol::Web if kind != WebKind::Site => tr!("Carte de gestion"),
                                                Protocol::Rdp => tr!("Bureau à distance"),
                                                Protocol::Ssh => tr!("Terminal sécurisé"),
                                                Protocol::Vnc => tr!("Écran partagé"),
                                                Protocol::Web => tr!("Interface web"),
                                                Protocol::PowerShell => tr!("Session à distance"),
                                                Protocol::OpenVpn => tr!("VPN d'un client"),
                                                Protocol::Telnet => tr!("Terminal non chiffré"),
                                                Protocol::Serial => tr!("Console par câble"),
                                            }
                                        ))
                                        .clicked()
                                    {
                                        ui.close();
                                        self.new_entry(proto, kind, None);
                                    }
                                }
                            });
                        });
                    });
                });
            });
    }

    pub fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let snap = self.sysmon.latest();
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 4)).stroke(Stroke::new(1.0, p.border)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_M;
                    let small = |t: String| RichText::new(t).size(12.0).color(p.muted);
                    // Mesures du poste d'abord, à droite ; les infos de gauche prennent la
                    // place qui reste et sont coupées plutôt que de passer dessous.
                    let full = ui.available_rect_before_wrap();
                    let narrow = full.width() < 980.0;
                    let right = ui
                        .scope_builder(
                            egui::UiBuilder::new().max_rect(full).layout(egui::Layout::right_to_left(egui::Align::Center)),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = theme::SPACE_M;
                                let Some(s) = snap else {
                                    ui.label(small(tr!("Mesure du poste…").into()));
                                    return;
                                };
                                // Ordre inversé (droite → gauche) : réseau, disque, RAM, CPU.
                                if !narrow {
                                    metric(ui, &p, ic::UP, fmt_rate(s.net_tx_bps), tr!("Envoi réseau"), None);
                                    metric(ui, &p, ic::DOWN, fmt_rate(s.net_rx_bps), tr!("Réception réseau"), None);
                                    sep(ui, &p);
                                }
                                let disk_ratio = if s.disk_total > 0 { 1.0 - s.disk_free as f32 / s.disk_total as f32 } else { 0.0 };
                                let disk = if narrow { fmt_bytes(s.disk_free) } else { tr!("{} libres", fmt_bytes(s.disk_free)) };
                                metric(ui, &p, ic::DISK, disk, tr!("Disque système : espace libre"), Some(disk_ratio));
                                sep(ui, &p);
                                let ram_ratio = if s.ram_total > 0 { s.ram_used as f32 / s.ram_total as f32 } else { 0.0 };
                                let ram = if narrow {
                                    percent(f64::from(ram_ratio) * 100.0)
                                } else {
                                    format!("{} / {}", fmt_bytes(s.ram_used), fmt_bytes(s.ram_total))
                                };
                                metric(ui, &p, ic::RAM, ram, tr!("Mémoire vive"), Some(ram_ratio));
                                sep(ui, &p);
                                let temp = match (s.temp_c, s.gpu_temp_c) {
                                    (Some(t), _) => format!(" · {t:.0} °C"),
                                    (None, Some(t)) if !narrow => format!(" · GPU {t:.0} °C"),
                                    _ => String::new(),
                                };
                                let r = metric(ui, &p, ic::CPU, percent(s.cpu.into()) + &temp, tr!("Processeur"), Some(s.cpu / 100.0));
                                if s.temp_c.is_none() {
                                    r.on_hover_text(if s.gpu_temp_c.is_some() {
                                        tr!("Ce PC ne donne pas la température du processeur sans droits administrateur : voici celle de la puce graphique.")
                                    } else {
                                        tr!("Ce PC ne donne pas la température du processeur sans droits administrateur.")
                                    });
                                }
                            },
                        )
                        .response
                        .rect;
                    let left = egui::Rect::from_min_max(full.min, egui::pos2((right.min.x - 12.0).max(full.min.x), full.max.y));
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(left).layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.set_clip_rect(left.intersect(ui.clip_rect()));
                            ui.spacing_mut().item_spacing.x = theme::SPACE_M;
                            ui.label(small(format!("v{}", crate::update_ui::CURRENT))).on_hover_text(tr!("Version de Hublot"));
                            self.update_badge(ui, &p, full.width());
                            if self.demo {
                                sep(ui, &p);
                                ui.label(RichText::new(tr!("Mode démo")).size(12.0).color(p.warn));
                            }
                            // Fenêtre étroite : une mise à jour ou un rappel prend la place du compte.
                            if !(narrow && (self.updates.found.is_some() || !self.db.settings.rdm_pending.is_empty())) {
                                sep(ui, &p);
                                ui.label(small(trn!("{} connexion(s)", self.db.entries.len())));
                            }
                            sep(ui, &p);
                            let (glyph, text, color) = match &self.vault {
                                Some(v) => (ic::UNLOCK, trn!("Coffre ouvert · {} mot(s) de passe", v.len()), p.ok),
                                None if self.vault_exists() => (ic::LOCK, tr!("Coffre verrouillé").to_string(), p.muted),
                                None => (ic::LOCK, tr!("Pas de coffre").to_string(), p.muted),
                            };
                            let r = ui.add(egui::Label::new(theme::icon(glyph, 11.0).color(color)).sense(Sense::click()))
                                | ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).truncate().sense(Sense::click()));
                            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && self.vault.is_none() {
                                self.ask_vault();
                            }
                            let left = self.db.settings.rdm_pending.len();
                            if left > 0 {
                                sep(ui, &p);
                                let text = if narrow {
                                    hublot_core::tr!("{} à récupérer", left)
                                } else {
                                    hublot_core::trn!("{} mot(s) de passe à récupérer", left)
                                };
                                let r = ui.add(egui::Label::new(theme::icon(ic::KEY, 11.0).color(p.warn)).sense(Sense::click()))
                                    | ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.warn)).truncate().sense(Sense::click()));
                                let tip = hublot_core::tr!("Fiches importées de RDM : récupérer leurs mots de passe");
                                if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                                    self.ask_rdm();
                                }
                            }
                            if let Some((text, color)) = self.backup_alert(&p) {
                                sep(ui, &p);
                                let r = ui.add(egui::Label::new(theme::icon(ic::BACKUP, 11.0).color(color)).sense(Sense::click()))
                                    | ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).truncate().sense(Sense::click()));
                                if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr!("Ouvrir les réglages de sauvegarde")).clicked()
                                {
                                    self.settings_page = crate::settings_ui::SettingsPage::Backups;
                                    self.open_tab(Tab::Settings);
                                }
                            }
                        },
                    );
                });
            });
    }

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.memory(|m| m.focused().is_some());
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        let dialog = self.vault_dialog.is_some()
            || self.confirm_delete.is_some()
            || self.folder_rename.is_some()
            || self.group_editor.is_some()
            || self.folder_look.is_some()
            || self.signature_prompt.is_some()
            || self.unsaved_prompt.is_some()
            || self.closing.is_some()
            || self.bw.prompt.is_some()
            || self.rdm.is_some()
            || self.updates.open;
        // Dans un terminal ou un bureau VNC, le clavier est au serveur (Ctrl+L, Ctrl+K,
        // Ctrl+F… y servent) : seules Ctrl+Maj+K et Ctrl+Maj+B restent à Hublot.
        if !dialog && self.palette.is_none() && crate::session::keyboard_taken(ctx) {
            if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::K) {
                self.palette = Some(PaletteState::default());
            }
            if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::B) {
                self.toggle_column();
            }
            return;
        }
        if !dialog && (pressed(Modifiers::CTRL, Key::K) || pressed(Modifiers::CTRL, Key::P)) {
            self.palette = if self.palette.is_some() { None } else { Some(PaletteState::default()) };
            return;
        }
        if dialog || self.palette.is_some() {
            return;
        }
        // Raccourcis sûrs même pendant la saisie.
        if pressed(Modifiers::CTRL, Key::F) {
            self.show_column();
            self.focus_filter = true;
        }
        if pressed(Modifiers::CTRL, Key::B) {
            self.toggle_column();
        }
        if pressed(Modifiers::CTRL, Key::L) {
            self.lock();
        }
        if pressed(Modifiers::NONE, Key::F1) {
            self.open_wiki("");
        }
        if typing {
            return;
        }
        if pressed(Modifiers::CTRL, Key::N) {
            self.new_entry(Protocol::Rdp, WebKind::Site, None);
        }
        if pressed(Modifiers::CTRL, Key::Z) {
            self.undo_delete();
        }
        // Ctrl+W ne ferme pas un éditeur : on ne jette pas une saisie en cours.
        let editing = matches!(self.tabs.get(self.active), Some(Tab::Editor(_)));
        if pressed(Modifiers::CTRL, Key::W) && !self.tabs.is_empty() && !editing {
            self.request_close(self.active);
        }
        if pressed(Modifiers::CTRL, Key::Tab) && !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
            crate::session::want_keyboard(ctx);
        }
        if pressed(Modifiers::CTRL, Key::Comma) {
            self.open_tab(Tab::Settings);
        }
        if self.marks.len() > 1 && self.renaming.is_none() {
            // Menu ouvert : Échap le ferme, sans oublier le choix.
            if egui::Popup::is_any_open(ctx) {
                return;
            }
            if pressed(Modifiers::NONE, Key::Enter) {
                self.launch_all(self.marks.clone());
            }
            if pressed(Modifiers::NONE, Key::Delete) {
                self.confirm_delete = Some(Removal { entries: self.marks.clone(), folder: None });
            }
            if pressed(Modifiers::NONE, Key::Escape) {
                self.marks.clear();
            }
            if pressed(Modifiers::CTRL, Key::E) {
                self.edit_many(self.marks.clone());
                return;
            }
        }
        let Some(id) = self.selected.filter(|id| self.db.get(*id).is_some()) else { return };
        if self.filter.trim().is_empty() {
            for (k, up) in [(Key::ArrowUp, true), (Key::ArrowDown, false)] {
                if pressed(Modifiers::ALT, k) {
                    self.shift(&hublot_core::Item::Entry(id), up);
                }
            }
        }
        if pressed(Modifiers::CTRL, Key::E) {
            self.edit(id);
        }
        if pressed(Modifiers::CTRL, Key::D) {
            self.duplicate(id);
        }
        if self.renaming.is_some() {
            return;
        }
        if pressed(Modifiers::NONE, Key::Enter) {
            self.connect(id);
        }
        if pressed(Modifiers::NONE, Key::F2) {
            self.start_rename(id);
        }
        if pressed(Modifiers::NONE, Key::Delete) {
            self.confirm_delete = Some(Removal { entries: vec![id], folder: None });
        }
    }
}

fn sep(ui: &mut egui::Ui, p: &Palette) {
    ui.label(RichText::new("│").size(12.0).color(p.border));
}

/// Indicateur de la barre d'état, avec une jauge fine quand c'est un taux.
fn metric(ui: &mut egui::Ui, p: &Palette, glyph: &str, text: String, tip: &str, ratio: Option<f32>) -> egui::Response {
    let color = match ratio {
        Some(r) if r >= 0.9 => p.danger,
        Some(r) if r >= 0.75 => p.warn,
        _ => p.muted,
    };
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some(r) = ratio {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 4.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(2), p.border);
                let fill = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * r.clamp(0.0, 1.0), rect.height()));
                ui.painter().rect_filled(fill, CornerRadius::same(2), if color == p.muted { p.ok } else { color });
            }
            ui.label(RichText::new(text).size(12.0).color(if color == p.muted { p.text } else { color }));
            ui.label(theme::icon(glyph, 11.0).color(p.muted));
        })
        .response;
    r.on_hover_text(tip)
}
