//! Design system de Hublot : polices, palettes claire/sombre, icônes, espacements.
//!
//! Identité : un hublot de navire. Anneau rouille oxydée (accent), vitre bleu
//! nuit (thème sombre « eau profonde »), écume froide (thème clair), vert-de-gris
//! pour les états sains.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Shadow, Stroke, TextStyle, Theme,
    ThemePreference,
};
use hublot_core::ThemeChoice;

pub const SPACE_M: f32 = 8.0;
pub const SPACE_L: f32 = 16.0;
pub const RADIUS: u8 = 6;

/// Couleurs sémantiques du thème courant.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const DARK: Palette = Palette {
    bg: hex(0x131D27),
    sidebar: hex(0x0F1821),
    surface: hex(0x1A2633),
    raised: hex(0x223140),
    border: hex(0x2A3B4C),
    text: hex(0xDCE4EA),
    muted: hex(0x8597A8),
    accent: hex(0xD2643A),
    accent_hover: hex(0xE27A50),
    on_accent: hex(0xFFF7F2),
    accent_soft: hex(0x3C221A),
    ok: hex(0x4FB8A3),
    warn: hex(0xE0A84A),
    danger: hex(0xE05A4F),
};

pub const LIGHT: Palette = Palette {
    bg: hex(0xEEF2F5),
    sidebar: hex(0xE3E9EE),
    surface: hex(0xFFFFFF),
    raised: hex(0xF5F8FA),
    border: hex(0xCAD5DD),
    text: hex(0x1A2631),
    muted: hex(0x5B6B7A),
    accent: hex(0xB4492A),
    accent_hover: hex(0x9C3C21),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xF6E2DA),
    ok: hex(0x2E8B78),
    warn: hex(0xA8711A),
    danger: hex(0xC0392B),
};

/// Palette du thème effectivement affiché.
pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

/// Glyphes Segoe Fluent Icons / MDL2 (zone privée Unicode).
pub mod ic {
    pub const SEARCH: &str = "\u{E721}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ADD: &str = "\u{E710}";
    pub const STAR: &str = "\u{E734}";
    pub const STAR_FILLED: &str = "\u{E735}";
    pub const RECENT: &str = "\u{E81C}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const FOLDER_OPEN: &str = "\u{E838}";
    pub const LOCK: &str = "\u{E72E}";
    pub const UNLOCK: &str = "\u{E785}";
    pub const PLAY: &str = "\u{E768}";
    pub const EDIT: &str = "\u{E70F}";
    pub const COPY: &str = "\u{E8C8}";
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const GLOBE: &str = "\u{E774}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const DESKTOP: &str = "\u{E7F4}";
    pub const TOOLS: &str = "\u{E90F}";
    pub const IMPORT: &str = "\u{E896}";
    pub const EXPORT: &str = "\u{E898}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const CHECK: &str = "\u{E73E}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const INFO: &str = "\u{E946}";
    pub const MENU: &str = "\u{E700}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const CPU: &str = "\u{EEA1}";
    pub const RAM: &str = "\u{E950}";
    pub const DISK: &str = "\u{EDA2}";
    pub const DOWN: &str = "\u{E74B}";
    pub const UP: &str = "\u{E74A}";
    pub const NETWORK: &str = "\u{E968}";
    pub const DUPLICATE: &str = "\u{E8C8}";
    pub const RENAME: &str = "\u{E8AC}";
    pub const KEY: &str = "\u{E8D7}";
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const EXTERNAL: &str = "\u{E8A7}";
}

/// Glyphe d'icône (police d'icônes) à la taille donnée.
pub fn icon(glyph: &str, size: f32) -> RichText {
    RichText::new(glyph).family(FontFamily::Name("icons".into())).size(size)
}

/// Famille de la police semi-grasse (titres, boutons principaux).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn load(defs: &mut FontDefinitions, name: &str, files: &[&str]) -> bool {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    for f in files {
        if let Ok(bytes) = std::fs::read(format!(r"{dir}\Fonts\{f}")) {
            defs.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            return true;
        }
    }
    false
}

/// Charge Segoe UI, Consolas et Segoe Fluent Icons depuis Windows (rien n'est
/// embarqué dans l'exe) ; sans ces polices, egui garde ses polices par défaut.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mut front = Vec::new();
    if load(&mut defs, "ui", &["segoeui.ttf"]) {
        front.push("ui".to_owned());
    }
    let has_icons = load(&mut defs, "icons", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let has_sb = load(&mut defs, "ui-semibold", &["seguisb.ttf", "segoeuib.ttf"]);
    let has_mono = load(&mut defs, "mono", &["CascadiaMono.ttf", "consola.ttf"]);

    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    for (i, f) in front.iter().enumerate() {
        prop.insert(i, f.clone());
    }
    if has_icons {
        prop.push("icons".into());
    }
    let fallback = prop.clone();

    let mut sb = Vec::new();
    if has_sb {
        sb.push("ui-semibold".to_owned());
    }
    sb.extend(fallback.iter().cloned());
    defs.families.insert(semibold(), sb);

    let mut icons = Vec::new();
    if has_icons {
        icons.push("icons".to_owned());
    }
    icons.extend(fallback.iter().cloned());
    defs.families.insert(FontFamily::Name("icons".into()), icons);

    if has_mono {
        defs.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    ctx.set_fonts(defs);

    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            s.text_styles = [
                (TextStyle::Heading, FontId::new(20.0, semibold())),
                (TextStyle::Body, FontId::proportional(14.0)),
                (TextStyle::Button, FontId::proportional(14.0)),
                (TextStyle::Small, FontId::proportional(11.5)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(SPACE_M, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.interact_size.y = 28.0;
            s.spacing.menu_margin = Margin::same(6);
            s.spacing.window_margin = Margin::same(14);
            s.spacing.indent = 14.0;
        });
        let p = if theme == Theme::Dark { DARK } else { LIGHT };
        ctx.set_visuals_of(theme, visuals(p, theme == Theme::Dark));
    }
}

fn visuals(p: Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r = CornerRadius::same(RADIUS);
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 40 }) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 30 }) };
    v.faint_bg_color = p.raised;
    v.extreme_bg_color = if dark { hex(0x0D151D) } else { hex(0xFFFFFF) };
    v.override_text_color = None;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = if dark { hex(0x5A2E1F) } else { hex(0xF2CDBE) };
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = p.raised;
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = r;

    w.hovered.bg_fill = if dark { hex(0x2A3C4E) } else { hex(0xE6ECF1) };
    w.hovered.weak_bg_fill = w.hovered.bg_fill;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.raised;
    w.open.weak_bg_fill = p.raised;
    w.open.bg_stroke = Stroke::new(1.0, p.accent);
    w.open.corner_radius = r;
    v
}

/// Applique le choix de thème de l'utilisateur.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    });
}

/// Bouton d'action principale (fond rouille).
pub fn primary_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        glyph,
        0.0,
        egui::TextFormat {
            font_id: FontId::new(13.0, FontFamily::Name("icons".into())),
            color: p.on_accent,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        label,
        8.0,
        egui::TextFormat { font_id: FontId::new(14.0, semibold()), color: p.on_accent, valign: egui::Align::Center, ..Default::default() },
    );
    let hovered_fill = p.accent_hover;
    let id = ui.next_auto_id();
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    ui.add(
        egui::Button::new(job)
            .fill(if hovered { hovered_fill } else { p.accent })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS))
            .min_size(egui::vec2(0.0, 32.0)),
    )
}

/// Bouton secondaire : icône + libellé.
pub fn icon_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        glyph,
        0.0,
        egui::TextFormat {
            font_id: FontId::new(13.0, FontFamily::Name("icons".into())),
            color: p.muted,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        label,
        7.0,
        egui::TextFormat { font_id: FontId::proportional(14.0), color: p.text, valign: egui::Align::Center, ..Default::default() },
    );
    ui.add(egui::Button::new(job).min_size(egui::vec2(0.0, 32.0)))
}

/// Petit bouton icône seul, sans cadre, avec infobulle.
pub fn ghost_icon(ui: &mut egui::Ui, glyph: &str, tip: &str) -> egui::Response {
    let p = palette(ui.ctx());
    ui.add(egui::Button::new(icon(glyph, 14.0).color(p.muted)).frame_when_inactive(false).min_size(egui::vec2(28.0, 28.0)))
        .on_hover_text(tip)
}

/// Étiquette de protocole colorée (RDP, SSH…).
pub fn protocol_color(p: &Palette, proto: hublot_core::Protocol) -> Color32 {
    use hublot_core::Protocol::*;
    match proto {
        Rdp => p.accent,
        Ssh => p.ok,
        Vnc => Color32::from_rgb(0x7B, 0x8C, 0xDE),
        Web => Color32::from_rgb(0x4A, 0x9F, 0xD8),
        PowerShell => Color32::from_rgb(0x9C, 0x7B, 0xD8),
    }
}

/// Glyphe associé à un protocole.
pub fn protocol_icon(proto: hublot_core::Protocol) -> &'static str {
    use hublot_core::Protocol::*;
    match proto {
        Rdp | Vnc => ic::DESKTOP,
        Ssh | PowerShell => ic::TERMINAL,
        Web => ic::GLOBE,
    }
}

/// Couleur du nom d'une fiche : sa couleur personnalisée, sinon le texte.
pub fn entry_color(p: &Palette, e: &hublot_core::Entry) -> Color32 {
    e.color_rgb().map_or(p.text, |[r, g, b]| Color32::from_rgb(r, g, b))
}

/// Couleur de la pastille de statut ; `None` pour un statut normal.
pub fn status_color(p: &Palette, s: hublot_core::EntryStatus) -> Option<Color32> {
    use hublot_core::EntryStatus::*;
    match s {
        Normal => None,
        Maintenance => Some(p.warn),
        OutOfService => Some(p.muted),
        Locked => Some(p.danger),
    }
}

/// Pastille de statut (point coloré + libellé), rien pour un statut normal.
pub fn status_pill(ui: &mut egui::Ui, s: hublot_core::EntryStatus) {
    let p = palette(ui.ctx());
    let Some(c) = status_color(&p, s) else { return };
    egui::Frame::new()
        .fill(c.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, c))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(s.label()).small().color(c));
        });
}
