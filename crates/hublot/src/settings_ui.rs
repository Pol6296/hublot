//! Réglages, rangés par catégories.
use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke};
use hublot_core::{Protocol, SidebarStyle, SshTerminal, ThemeChoice};

use crate::app::HublotApp;
use crate::theme::{self, ic, Palette};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    Look,
    Connections,
    Passwords,
    Backups,
    System,
    Performance,
}

impl SettingsPage {
    pub const ALL: [SettingsPage; 6] = [Self::Look, Self::Connections, Self::Passwords, Self::Backups, Self::System, Self::Performance];

    pub fn label(self) -> &'static str {
        match self {
            Self::Look => tr!("Apparence"),
            Self::Connections => tr!("Connexions"),
            Self::Passwords => tr!("Mots de passe"),
            Self::Backups => tr!("Sauvegardes"),
            Self::System => tr!("Système"),
            Self::Performance => tr!("Performances"),
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Look => ic::SUN,
            Self::Connections => ic::DESKTOP,
            Self::Passwords => ic::KEY,
            Self::Backups => ic::DISK,
            Self::System => ic::SETTINGS,
            Self::Performance => ic::CPU,
        }
    }

    fn intro(self) -> &'static str {
        match self {
            Self::Look => tr!("Le thème s'applique tout de suite, à toute la fenêtre."),
            Self::Connections => tr!("Sessions ouvertes dans Hublot, et programmes utilisés pour les ouvrir ailleurs."),
            Self::Passwords => tr!("D'où viennent les identifiants, et comment ils sont protégés."),
            Self::Backups => {
                tr!("Copie du carnet, du coffre (toujours chiffré) et des icônes : autre disque, OneDrive, Google Drive… \
                 Une sauvegarde manquée (PC éteint) est faite au démarrage suivant.")
            }
            Self::System => tr!("Comportement du PC et emplacement de tes fichiers."),
            Self::Performance => {
                tr!("Six épreuves sur des données fictives, quelques secondes. 1000 = poste de référence ; plus c'est haut, plus c'est rapide.")
            }
        }
    }

    /// Page demandée en ligne de commande (captures), par son nom affiché.
    pub fn from_label(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| hublot_core::lang::with(hublot_core::lang::Lang::Fr, || p.label()).eq_ignore_ascii_case(s))
    }
}

/// Largeur maximale du contenu d'une page.
pub const PAGE_W: f32 = 760.0;
pub const RAIL_W: f32 = 180.0;
/// Les langues aux mots longs élargissent le menu jusque-là.
pub const RAIL_MAX: f32 = 240.0;

/// Bloc de réglages : titre, explication facultative, puis les champs.
pub fn block(ui: &mut egui::Ui, p: &Palette, title: &str, hint: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(PAGE_W));
            ui.label(RichText::new(title).family(theme::semibold()));
            if !hint.is_empty() {
                ui.label(RichText::new(hint).small().color(p.muted));
            }
            ui.add_space(theme::SPACE_M);
            add(ui);
        });
    ui.add_space(theme::SPACE_ML);
}

/// Largeur commune des entrées d'un menu posé en lignes : celle du libellé le plus long.
pub fn rail_width<'a>(ui: &egui::Ui, labels: impl Iterator<Item = &'a str>) -> f32 {
    let font = FontId::new(14.0, theme::semibold());
    let text = |l: &str| ui.painter().layout_no_wrap(l.into(), font.clone(), egui::Color32::WHITE).size().x;
    labels.map(text).fold(100.0, f32::max) + 34.0 + theme::SPACE_M
}

/// Entrée d'un menu de catégories.
pub fn rail_item(ui: &mut egui::Ui, p: &Palette, glyph: &str, label: &str, selected: bool, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS), p.accent_soft);
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS), p.raised);
    }
    let icon = FontId::new(14.0, egui::FontFamily::Name("icons".into()));
    let (tint, font) = if selected { (p.accent, FontId::new(14.0, theme::semibold())) } else { (p.muted, FontId::proportional(14.0)) };
    let y = rect.center().y;
    painter.text(egui::pos2(rect.left() + 10.0, y), egui::Align2::LEFT_CENTER, glyph, icon, tint);
    let mut job = egui::text::LayoutJob::simple_singleline(label.into(), font, p.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width - 34.0 - theme::SPACE_S);
    let text = painter.layout_job(job);
    let elided = text.elided;
    painter.galley(egui::pos2(rect.left() + 34.0, y - text.size().y / 2.0), text, p.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let resp = if elided { resp.on_hover_text(label) } else { resp };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Délais permis avant de redemander le mot de passe maître, en minutes.
const LOCK_MINUTES: std::ops::RangeInclusive<u32> = 5..=480;

/// « 45 min », « 3 h », « 2 h 30 ».
pub fn lock_delay(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => tr!("{} min", m),
        (h, 0) => tr!("{} h", h),
        (h, m) => tr!("{h} h {m}", h = h, m = format_args!("{m:02}")),
    }
}

/// Durée tapée à la main : « 90 », « 90 min », « 3 h », « 2 h 30 », « 1,5 h ».
fn parse_delay(text: &str) -> Option<f64> {
    let text = text.replace(',', ".");
    let numbers: Vec<f64> = text.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|t| t.parse().ok()).collect();
    let hours = text.chars().any(|c| matches!(c, 'h' | 'H' | 'ч' | '時' | '时' | ':'));
    match (numbers.as_slice(), hours) {
        ([h], true) => Some(h * 60.0),
        ([h, m], true) => Some(h * 60.0 + m),
        ([m], false) => Some(*m),
        _ => None,
    }
}

/// Colonne centrée dans la page, large de `width` au plus.
pub fn centered<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let page = ui.available_rect_before_wrap();
    let width = page.width().min(width);
    let left = (page.center().x - width / 2.0).round();
    let column = egui::Rect::from_min_size(egui::pos2(left, page.top()), egui::vec2(width, page.height()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(column), add).inner
}

/// Un bloc et ses marges, à droite d'un menu large de `rail`.
pub fn page_with_rail(ui: &egui::Ui, rail: f32) -> f32 {
    PAGE_W + 34.0 + rail + theme::SPACE_L + ui.spacing().item_spacing.x
}

/// Nombre réglé par deux boutons ; `back` : valeur de départ, rendue par un troisième.
fn stepper(ui: &mut egui::Ui, value: &mut u16, range: std::ops::RangeInclusive<u16>, step: u16, back: u16, unit: &str) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        let less = ui.add_enabled_ui(*value > *range.start(), |ui| theme::ghost_icon(ui, ic::LESS, tr!("Réduire")).clicked()).inner;
        ui.add_sized([56.0, 20.0], egui::Label::new(RichText::new(format!("{value}{unit}")).strong()));
        let more = ui.add_enabled_ui(*value < *range.end(), |ui| theme::ghost_icon(ui, ic::ADD, tr!("Agrandir")).clicked()).inner;
        if less {
            *value = value.saturating_sub(step);
        }
        if more {
            *value = value.saturating_add(step);
        }
        *value = (*value).clamp(*range.start(), *range.end());
        if *value != back && ui.button(tr!("Taille normale")).clicked() {
            *value = back;
        }
    });
    *value != before
}

impl HublotApp {
    pub fn settings_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let rail = rail_width(ui, SettingsPage::ALL.iter().map(|page| page.label())).clamp(RAIL_W, RAIL_MAX);
        centered(ui, page_with_rail(ui, rail), |ui| self.settings_body(ui, p));
    }

    fn settings_body(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(RichText::new(tr!("Réglages")).heading());
        ui.add_space(theme::SPACE_L);
        let width = rail_width(ui, SettingsPage::ALL.iter().map(|page| page.label()));
        if ui.available_width() >= 620.0 {
            ui.horizontal_top(|ui| {
                let width = width.clamp(RAIL_W, RAIL_MAX);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    self.settings_rail(ui, p, width);
                });
                ui.add_space(theme::SPACE_L);
                ui.vertical(|ui| self.settings_page_ui(ui, p));
            });
        } else {
            // Fenêtre étroite : les catégories passent au-dessus.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_S, theme::SPACE_S);
                self.settings_rail(ui, p, width);
            });
            ui.add_space(theme::SPACE_L);
            self.settings_page_ui(ui, p);
        }
    }

    fn settings_rail(&mut self, ui: &mut egui::Ui, p: &Palette, width: f32) {
        for page in SettingsPage::ALL {
            if rail_item(ui, p, page.glyph(), page.label(), self.settings_page == page, width) {
                self.settings_page = page;
            }
        }
    }

    fn settings_page_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let page = self.settings_page;
        ui.label(RichText::new(page.label()).size(17.0).family(theme::semibold()));
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(PAGE_W));
            ui.label(RichText::new(page.intro()).color(p.muted));
        });
        ui.add_space(theme::SPACE_ML);
        let changed = match page {
            SettingsPage::Look => self.look_page(ui, p),
            SettingsPage::Connections => self.connections_page(ui, p),
            SettingsPage::Passwords => self.passwords_page(ui, p),
            SettingsPage::Backups => self.backup_settings_ui(ui, p),
            SettingsPage::System => self.system_page(ui, p),
            SettingsPage::Performance => {
                self.bench_section(ui, p);
                ui.add_space(theme::SPACE_L);
                self.perf_tweaks_ui(ui, p)
            }
        };
        if changed {
            self.save();
        }
    }

    fn look_page(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        self.language_block(ui, p);
        let s = &mut self.db.settings;
        block(ui, p, tr!("Thème"), "", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_ML, theme::SPACE_M);
                for c in ThemeChoice::ALL {
                    if theme_card(ui, p, c, s.theme == c).clicked() && s.theme != c {
                        theme::choose(ui.ctx(), s, c);
                        changed = true;
                    }
                }
            });
        });
        let hint = tr!("Ctrl et + agrandissent l'interface, Ctrl et - la réduisent, Ctrl et 0 la remettent à 100 %.");
        block(ui, p, tr!("Taille du texte"), hint, |ui| {
            egui::Grid::new("text-size").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(tr!("Toute l'interface"));
                changed |= stepper(ui, &mut s.text_scale, hublot_core::store::TEXT_SCALE, 10, 100, " %");
                ui.end_row();
                ui.label(tr!("Terminal"));
                changed |= stepper(ui, &mut s.terminal_size, hublot_core::store::TERMINAL_SIZE, 1, 13, "");
                ui.end_row();
            });
            let sample = RichText::new("root@srv-web-01:~# df -h").font(egui::FontId::monospace(s.terminal_size.into()));
            ui.add(egui::Label::new(sample.color(p.muted)).truncate());
        });
        let hint = tr!("S'applique tout de suite. Favoris, dossiers, recherche et raccourcis restent les mêmes.");
        block(ui, p, tr!("Colonne de gauche"), hint, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_ML, theme::SPACE_M);
                for style in SidebarStyle::ALL {
                    if crate::side_rows::preview(ui, p, style, s.sidebar == style).clicked() && s.sidebar != style {
                        s.sidebar = style;
                        changed = true;
                    }
                }
            });
            let what = match s.sidebar {
                SidebarStyle::Classique => tr!("Une ligne par fiche. Chaque client ressort, des traits relient ses sous-dossiers."),
                SidebarStyle::Compact => tr!("Le plus de fiches à l'écran : lignes serrées, dossiers sans icône."),
                SidebarStyle::Confort => tr!("Deux lignes par fiche, avec son adresse et un bouton pour se connecter."),
            };
            ui.label(RichText::new(what).color(p.muted));
        });
        changed
    }

    fn connections_page(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        let s = &mut self.db.settings;
        let hint = tr!("Une coupure réseau ou un refus garde toujours l'onglet ouvert, avec la cause.");
        block(ui, p, tr!("Sessions"), hint, |ui| {
            changed |= ui.checkbox(&mut s.close_on_disconnect, tr!("Fermer l'onglet quand je me déconnecte")).changed();
            changed |= ui.checkbox(&mut s.confirm_close, tr!("Demander avant de fermer une session connectée")).changed();
            changed |= ui
                .checkbox(&mut s.server_vitals, tr!("Lire les performances d'un serveur quand j'affiche sa fiche"))
                .on_hover_text(tr!(
                    "Hublot s'y connecte avec le compte de la fiche, tant qu'elle est à l'écran. Décoché : seulement sur un clic."
                ))
                .changed();
            ui.add_space(theme::SPACE_S);
            ui.horizontal_wrapped(|ui| {
                let label = ui.label(tr!("Au démarrage, rouvrir les sessions de la dernière fois"));
                egui::ComboBox::from_id_salt("reopen-sessions")
                    .selected_text(s.reopen_sessions.label())
                    .show_ui(ui, |ui| {
                        for r in hublot_core::Reopen::ALL {
                            changed |= ui.selectable_value(&mut s.reopen_sessions, r, r.label()).changed();
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
        });
        let hint =
            tr!("Les fiches OpenVPN passent par OpenVPN GUI, installé sur ce PC. OpenVPN Connect ne permet pas d'ouvrir un profil précis.");
        block(ui, p, "OpenVPN", hint, |ui| changed |= self.openvpn_settings_ui(ui, p));
        let s = &mut self.db.settings;
        block(ui, p, tr!("Terminal"), "", |ui| {
            ui.horizontal(|ui| {
                ui.label(tr!("SSH externe"));
                egui::ComboBox::from_id_salt("ssh-terminal").selected_text(s.ssh_terminal.label()).width(200.0).show_ui(ui, |ui| {
                    for t in SshTerminal::ALL {
                        changed |= ui.selectable_value(&mut s.ssh_terminal, t, t.label()).changed();
                    }
                });
            });
            changed |= ui.checkbox(&mut s.use_windows_terminal, tr!("Ouvrir PowerShell dans Windows Terminal")).changed();
        });
        let hint = tr!("Programme et arguments, avec {host}, {port} et {user}. Lancé sans shell ; vide = ouverture habituelle.");
        block(ui, p, tr!("Commandes d'ouverture externe"), hint, |ui| {
            egui::Grid::new("command-templates").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                for (proto, hint) in [
                    (Protocol::Vnc, "\"C:\\Program Files\\RealVNC\\vncviewer.exe\" {host}:{port}"),
                    (Protocol::Web, "\"C:\\Program Files\\Mozilla Firefox\\firefox.exe\" -new-tab {host}"),
                    (Protocol::PowerShell, "pwsh.exe -NoExit -Command Enter-PSSession {host}"),
                ] {
                    ui.label(proto.label());
                    let t = s.command_templates.entry(proto).or_default();
                    let width = (ui.available_width() - theme::SPACE_M).clamp(160.0, 560.0);
                    let field = egui::TextEdit::singleline(t).font(egui::TextStyle::Monospace).desired_width(width).hint_text(hint);
                    changed |= ui.add(field).changed();
                    ui.end_row();
                }
            });
        });
        s.command_templates.retain(|_, t| !t.trim().is_empty());
        let hint = tr!("Un bouton par commande au-dessus du terminal SSH : un clic l'exécute aussitôt. \
                    N'y mets pas de mot de passe : ces commandes ne vont pas dans le coffre.");
        block(ui, p, tr!("Commandes SSH"), hint, |ui| {
            let mut remove = None;
            for (i, c) in s.ssh_commands.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_top(|ui| {
                        changed |=
                            ui.add(egui::TextEdit::singleline(&mut c.name).hint_text(tr!("Espace disque")).desired_width(150.0)).changed();
                        let width = (ui.available_width() - 44.0).clamp(120.0, 460.0);
                        let rows = c.command.lines().count().max(1);
                        let field = egui::TextEdit::multiline(&mut c.command)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(rows)
                            .desired_width(width)
                            .hint_text("df -h");
                        changed |= ui.add(field).changed();
                        if theme::ghost_icon(ui, ic::CLOSE, tr!("Supprimer cette commande")).clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                s.ssh_commands.remove(i);
                changed = true;
            }
            ui.add_space(theme::SPACE_S);
            if theme::icon_button(ui, ic::ADD, tr!("Ajouter une commande")).clicked() {
                s.ssh_commands.push(Default::default());
            }
        });
        changed
    }

    fn passwords_page(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        let hint = tr!("Un compte utilisé par plusieurs fiches, par exemple l'administrateur d'un client. \
                    Choisis-le dans une fiche, ou pour tout un dossier par un clic droit › Réglages du dossier.");
        block(ui, p, tr!("Comptes partagés"), hint, |ui| self.accounts_settings_ui(ui, p));
        let s = &mut self.db.settings;
        block(ui, p, tr!("Verrouillage du coffre"), tr!("Une session ouverte continue quand le coffre se verrouille. Hublot redemande le mot de passe maître pour en ouvrir une autre, ou la rétablir."), |ui| {
            let mut once = s.vault_lock_minutes == 0;
            if ui.checkbox(&mut once, tr!("Demander le mot de passe maître seulement au lancement")).changed() {
                s.vault_lock_minutes = if once { 0 } else { hublot_core::store::VAULT_LOCK_MINUTES };
                changed = true;
            }
            ui.add_enabled_ui(!once, |ui| {
                ui.label(tr!("Sinon, le redemander après ce temps sans activité"));
                // Le réglage reste à zéro tant que la case est cochée : la jauge montre alors le délai par défaut.
                let mut minutes = if once { hublot_core::store::VAULT_LOCK_MINUTES } else { s.vault_lock_minutes };
                ui.spacing_mut().slider_width = (ui.available_width() - 110.0).clamp(120.0, 320.0);
                let gauge = egui::Slider::new(&mut minutes, LOCK_MINUTES).step_by(5.0).custom_formatter(|m, _| lock_delay(m as u32));
                if ui.add(gauge.custom_parser(parse_delay)).changed() && !once {
                    s.vault_lock_minutes = minutes;
                    changed = true;
                }
            });
            if once {
                let risk = tr!("Le coffre reste ouvert tant que Hublot l'est, même quand Windows est verrouillé. \
                            Qui utilise ce PC peut se servir de tes mots de passe : verrouille-le avec Ctrl+L si tu le laisses.");
                ui.label(RichText::new(risk).small().color(p.muted));
            } else {
                changed |= ui.checkbox(&mut s.lock_with_windows, tr!("Verrouiller aussi quand je verrouille Windows")).changed();
            }
        });
        let hint = tr!("Facultatif, et coupé par défaut : ton empreinte, ton visage ou ton code PIN Windows ouvre le coffre à la place du mot de passe maître.");
        block(ui, p, "Windows Hello", hint, |ui| self.hello_ui(ui, p));
        block(ui, p, tr!("Bilan"), tr!("Le score de chaque mot de passe, et ceux inchangés depuis plus d'un an."), |ui| {
            if theme::icon_button(ui, ic::KEY, tr!("Faire le bilan")).clicked() {
                self.open_report();
            }
        });
        let hint = tr!("Identifiants fournis par la CLI officielle bw : remplissage des pages web et identifiants des fiches liées. \
                    Rien n'est écrit sur le disque ; un compte doit être connecté une fois avec « bw login ».");
        block(ui, p, "Bitwarden", hint, |ui| changed |= self.bitwarden_settings_ui(ui, p));
        let mut act = None;
        block(ui, p, tr!("Remote Desktop Manager"), "", |ui| act = crate::rdm_steps::steps_ui(ui, p, None, self.rdm_progress()));
        if let Some(act) = act {
            self.rdm_step(act);
        }
        let hint = tr!("Facultatif : personne ne lit la liste de tes serveurs dans data.json sans ton mot de passe maître.");
        block(ui, p, tr!("Protection du carnet"), hint, |ui| self.protection_ui(ui, p));
        changed
    }

    fn system_page(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let mut changed = false;
        let hint = tr!("L'écran reste allumé, et le capot et les boutons n'endorment plus le PC, même sur batterie. \
                    Tout revient à la fermeture de Hublot. Ferme-le avant de ranger le PC dans un sac : il chaufferait.");
        let mut awake = false;
        let s = &mut self.db.settings;
        block(ui, p, tr!("Veille"), hint, |ui| {
            if ui.checkbox(&mut s.keep_awake, tr!("Empêcher la mise en veille du PC tant que Hublot est ouvert")).changed() {
                awake = true;
            }
        });
        if awake {
            self.apply_awake();
            changed = true;
        }
        block(ui, p, tr!("Fichiers"), tr!("À copier ensemble pour emporter Hublot ailleurs."), |ui| {
            egui::Grid::new("files").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                for (label, path) in [
                    (tr!("Carnet"), &self.db_path),
                    (tr!("Coffre"), &self.vault_path),
                    (tr!("Journal des connexions"), &hublot_core::journal::path_for(&self.db_path)),
                    (tr!("Journal technique"), &hublot_core::applog::path_for(&self.db_path)),
                ] {
                    ui.label(label);
                    ui.add(egui::Label::new(RichText::new(path.display().to_string()).monospace().size(12.0).color(p.muted)).wrap());
                    ui.end_row();
                }
            });
        });
        changed
    }
}

/// Vignette d'un thème : fond, volet latéral, carte et accent, nom dessous.
fn theme_card(ui: &mut egui::Ui, p: &Palette, choice: ThemeChoice, selected: bool) -> egui::Response {
    let size = egui::vec2(132.0, 92.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let preview = egui::Rect::from_min_size(rect.min, egui::vec2(size.x, 64.0));
        let (a, b) = theme::preview(choice);
        let mini = |r: egui::Rect, t: &Palette| {
            painter.rect_filled(r, egui::CornerRadius::ZERO, t.bg);
            let side = egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + (r.width() * 0.26).max(14.0), r.max.y));
            painter.rect_filled(side, egui::CornerRadius::ZERO, t.sidebar);
            for i in 0..3 {
                let y = r.min.y + 12.0 + i as f32 * 10.0;
                painter.line_segment([egui::pos2(side.min.x + 6.0, y), egui::pos2(side.max.x - 6.0, y)], egui::Stroke::new(2.0, t.muted));
            }
            let gap = if r.width() < 100.0 { 5.0 } else { 8.0 };
            let card = egui::Rect::from_min_max(egui::pos2(side.max.x + gap, r.min.y + 10.0), egui::pos2(r.max.x - gap, r.max.y - 10.0));
            if card.width() > 8.0 {
                painter.rect(card, egui::CornerRadius::same(3), t.surface, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                painter.line_segment(
                    [
                        egui::pos2(card.min.x + 6.0, card.min.y + 10.0),
                        egui::pos2((card.max.x - 14.0).max(card.min.x + 10.0), card.min.y + 10.0),
                    ],
                    egui::Stroke::new(2.0, t.text),
                );
                let pill = egui::Rect::from_min_size(
                    egui::pos2(card.min.x + 6.0, card.max.y - 14.0),
                    egui::vec2((card.width() - 12.0).min(28.0), 8.0),
                );
                painter.rect_filled(pill, egui::CornerRadius::same(4), t.accent);
            }
        };
        match b {
            None => mini(preview, &a),
            Some(dark) => {
                let half = preview.width() / 2.0;
                mini(egui::Rect::from_min_size(preview.min, egui::vec2(half, preview.height())), &a);
                mini(egui::Rect::from_min_max(egui::pos2(preview.min.x + half, preview.min.y), preview.max), &dark);
            }
        }
        let frame = if selected {
            egui::Stroke::new(2.0, p.accent)
        } else if resp.hovered() {
            egui::Stroke::new(1.0, p.text)
        } else {
            egui::Stroke::new(1.0, p.border)
        };
        painter.rect_stroke(preview, egui::CornerRadius::same(6), frame, egui::StrokeKind::Outside);
        let text = if selected { p.text } else { p.muted };
        painter.text(
            egui::pos2(rect.min.x + 2.0, preview.max.y + 14.0),
            egui::Align2::LEFT_CENTER,
            choice.label(),
            egui::FontId::proportional(13.0),
            text,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delai_du_coffre_lu_et_ecrit() {
        for (m, text) in [(5, "5 min"), (45, "45 min"), (60, "1 h"), (180, "3 h"), (155, "2 h 35"), (365, "6 h 05"), (480, "8 h")] {
            assert_eq!(lock_delay(m), text);
            assert_eq!(parse_delay(text), Some(f64::from(m)), "{text}");
        }
        for (text, m) in [("90", 90.0), ("1,5 h", 90.0), ("1.5 h", 90.0), ("2:30", 150.0), ("2 時間 30 分", 150.0)] {
            assert_eq!(parse_delay(text), Some(m), "{text}");
        }
        assert_eq!(parse_delay("jamais"), None);
    }
}
