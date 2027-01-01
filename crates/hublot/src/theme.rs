//! Design system de Hublot : polices, palettes claire/sombre, icônes, espacements.
//!
//! Identité : un hublot de navire. Anneau rouille oxydée (accent), vitre bleu
//! nuit (thème sombre « eau profonde »), écume froide (thème clair), vert-de-gris
//! pour les états sains.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Shadow, Stroke, TextStyle, Theme,
    ThemePreference,
};
use hublot_core::lang::Lang;
use hublot_core::ThemeChoice;

/// Échelle d'espacement unique : 4, 8, 12, 16, 24, 32 points.
pub const SPACE_S: f32 = 4.0;
pub const SPACE_M: f32 = 8.0;
pub const SPACE_ML: f32 = 12.0;
pub const SPACE_L: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;
pub const SPACE_XXL: f32 = 32.0;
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
    /// Fond des boutons principaux (texte `on_accent` lisible dessus).
    pub button: Color32,
    /// Fond des boutons principaux au survol.
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
    /// Fond des champs de saisie.
    pub field: Color32,
    /// Survol des boutons et des lignes.
    pub hover: Color32,
    /// Fond du texte sélectionné.
    pub selection: Color32,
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
    muted: hex(0x8A9CAD),
    accent: hex(0xD2643A),
    button: hex(0xBA532C),
    accent_hover: hex(0xA84A27),
    on_accent: hex(0xFFF7F2),
    accent_soft: hex(0x3C221A),
    ok: hex(0x4FB8A3),
    warn: hex(0xE0A84A),
    danger: hex(0xE05A4F),
    field: hex(0x0D151D),
    hover: hex(0x2A3C4E),
    selection: hex(0x5A2E1F),
};

pub const LIGHT: Palette = Palette {
    bg: hex(0xEEF2F5),
    sidebar: hex(0xE3E9EE),
    surface: hex(0xFFFFFF),
    raised: hex(0xF5F8FA),
    border: hex(0xCAD5DD),
    text: hex(0x1A2631),
    muted: hex(0x586877),
    accent: hex(0xB4492A),
    button: hex(0xB4492A),
    accent_hover: hex(0x9C3C21),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xF6E2DA),
    ok: hex(0x2E8B78),
    warn: hex(0xA8711A),
    danger: hex(0xC0392B),
    field: hex(0xFFFFFF),
    hover: hex(0xE6ECF1),
    selection: hex(0xF2CDBE),
};

/// Noir pur : les pixels éteints d'un écran OLED, l'anneau rouille en accent.
const OLED: Palette = Palette {
    bg: hex(0x000000),
    sidebar: hex(0x000000),
    surface: hex(0x0A0A0A),
    raised: hex(0x151515),
    border: hex(0x272727),
    text: hex(0xE6E6E6),
    muted: hex(0x8C8C8C),
    accent: hex(0xD2643A),
    button: hex(0xBA532C),
    accent_hover: hex(0xA84A27),
    on_accent: hex(0xFFF7F2),
    accent_soft: hex(0x2A140C),
    ok: hex(0x4FB8A3),
    warn: hex(0xE0A84A),
    danger: hex(0xE05A4F),
    field: hex(0x000000),
    hover: hex(0x1C1C1C),
    selection: hex(0x4A2414),
};

/// Eau claire des hauts-fonds, accent turquoise.
const LAGON: Palette = Palette {
    bg: hex(0xE8F3F2),
    sidebar: hex(0xDAECEA),
    surface: hex(0xFFFFFF),
    raised: hex(0xF2F9F8),
    border: hex(0xBCD8D4),
    text: hex(0x10302D),
    muted: hex(0x4D6C69),
    accent: hex(0x0B7F7A),
    button: hex(0x0B7F7A),
    accent_hover: hex(0x086864),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xCDEBE8),
    ok: hex(0x2E8B57),
    warn: hex(0x9A6510),
    danger: hex(0xBC3428),
    field: hex(0xFFFFFF),
    hover: hex(0xDDEFED),
    selection: hex(0xB3E0DB),
};

/// Sable et corail rose.
const CORAIL: Palette = Palette {
    bg: hex(0xF7F0EC),
    sidebar: hex(0xEFE4DE),
    surface: hex(0xFFFFFF),
    raised: hex(0xFBF7F4),
    border: hex(0xE0CFC5),
    text: hex(0x2B1C17),
    muted: hex(0x76605A),
    accent: hex(0xC43E5E),
    button: hex(0xC43E5E),
    accent_hover: hex(0xA9334F),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xF7DCE2),
    ok: hex(0x2E8B78),
    warn: hex(0x9A6510),
    danger: hex(0xB3261E),
    field: hex(0xFFFFFF),
    hover: hex(0xF1E5DF),
    selection: hex(0xF2C4CF),
};

/// Fond d'algues, accent laiton des instruments de bord.
const ALGUE: Palette = Palette {
    bg: hex(0x132019),
    sidebar: hex(0x0E1914),
    surface: hex(0x1A2A21),
    raised: hex(0x22362A),
    border: hex(0x2D4636),
    text: hex(0xDCE8DF),
    muted: hex(0x88A091),
    accent: hex(0xC9A227),
    button: hex(0xC9A227),
    accent_hover: hex(0xD8B43E),
    on_accent: hex(0x1A1300),
    accent_soft: hex(0x3A3214),
    ok: hex(0x5DBB8A),
    warn: hex(0xE0A84A),
    danger: hex(0xE05A4F),
    field: hex(0x0A140F),
    hover: hex(0x263C2F),
    selection: hex(0x4A4018),
};

/// Nuit violette et vert d'aurore boréale.
const NUIT_POLAIRE: Palette = Palette {
    bg: hex(0x17152A),
    sidebar: hex(0x121024),
    surface: hex(0x1E1B36),
    raised: hex(0x272343),
    border: hex(0x363058),
    text: hex(0xE2E0F0),
    muted: hex(0x9A95BA),
    accent: hex(0x4FD1A5),
    button: hex(0x4FD1A5),
    accent_hover: hex(0x6FE0BA),
    on_accent: hex(0x0B1F18),
    accent_soft: hex(0x1C3A35),
    ok: hex(0x7FD17F),
    warn: hex(0xE8B04A),
    danger: hex(0xEF6A7A),
    field: hex(0x0F0D1E),
    hover: hex(0x2D2950),
    selection: hex(0x24504A),
};

/// Écran cathodique à phosphore ambre.
const RETRO_AMBRE: Palette = Palette {
    bg: hex(0x0D0A05),
    sidebar: hex(0x0A0804),
    surface: hex(0x15100A),
    raised: hex(0x1F180E),
    border: hex(0x4A3816),
    text: hex(0xFFB547),
    muted: hex(0xB57E2C),
    accent: hex(0xFFB000),
    button: hex(0xFFB000),
    accent_hover: hex(0xFFC640),
    on_accent: hex(0x1A1000),
    accent_soft: hex(0x3A2800),
    ok: hex(0xFFD27A),
    warn: hex(0xFF8C1A),
    danger: hex(0xFF5A36),
    field: hex(0x080603),
    hover: hex(0x2A1F0E),
    selection: hex(0x5A3F00),
};

/// Écran cathodique à phosphore vert.
const RETRO_VERT: Palette = Palette {
    bg: hex(0x050B06),
    sidebar: hex(0x040904),
    surface: hex(0x0A140B),
    raised: hex(0x102012),
    border: hex(0x1F4A26),
    text: hex(0x5CFF7A),
    muted: hex(0x34B04B),
    accent: hex(0x33FF66),
    button: hex(0x33FF66),
    accent_hover: hex(0x70FF95),
    on_accent: hex(0x001A08),
    accent_soft: hex(0x0C3A18),
    ok: hex(0x33FF66),
    warn: hex(0xD8FF4A),
    danger: hex(0xFF5A4A),
    field: hex(0x020502),
    hover: hex(0x133018),
    selection: hex(0x145A26),
};

/// Noir, blanc et jaune : lisibilité maximale.
const CONTRASTE: Palette = Palette {
    bg: hex(0x000000),
    sidebar: hex(0x000000),
    surface: hex(0x000000),
    raised: hex(0x101010),
    border: hex(0xFFFFFF),
    text: hex(0xFFFFFF),
    muted: hex(0xD6D6D6),
    accent: hex(0xFFD400),
    button: hex(0xFFD400),
    accent_hover: hex(0xFFE24D),
    on_accent: hex(0x000000),
    accent_soft: hex(0x3A3000),
    ok: hex(0x3DFF8C),
    warn: hex(0xFFD400),
    danger: hex(0xFF6B6B),
    field: hex(0x000000),
    hover: hex(0x2A2A2A),
    selection: hex(0x665500),
};

/// Thème au-delà du simple clair/sombre.
#[derive(Clone, Copy)]
pub struct Look {
    pub palette: Palette,
    pub dark: bool,
    /// Angles droits (thèmes rétro).
    pub square: bool,
    /// Toute l'interface en police à chasse fixe (thèmes rétro).
    pub mono: bool,
}

/// Réglages d'un thème ; `None` pour Comme Windows, qui suit le système.
pub fn look(choice: ThemeChoice) -> Option<Look> {
    let l = |palette, dark| Some(Look { palette, dark, square: false, mono: false });
    let retro = |palette| Some(Look { palette, dark: true, square: true, mono: true });
    match choice {
        ThemeChoice::System => None,
        ThemeChoice::Light => l(LIGHT, false),
        ThemeChoice::Dark => l(DARK, true),
        ThemeChoice::Oled => l(OLED, true),
        ThemeChoice::Lagon => l(LAGON, false),
        ThemeChoice::Corail => l(CORAIL, false),
        ThemeChoice::Algue => l(ALGUE, true),
        ThemeChoice::NuitPolaire => l(NUIT_POLAIRE, true),
        ThemeChoice::RetroAmbre => retro(RETRO_AMBRE),
        ThemeChoice::RetroVert => retro(RETRO_VERT),
        ThemeChoice::Contraste => l(CONTRASTE, true),
    }
}

/// Change de thème en retenant celui qu'on quitte et celui qu'on prend : le bouton
/// clair / sombre revient au dernier de chaque sorte, OLED compris.
pub fn choose(ctx: &egui::Context, s: &mut hublot_core::Settings, choice: ThemeChoice) {
    for t in [s.theme, choice] {
        match look(t) {
            Some(l) if l.dark => s.dark_theme = t,
            Some(_) => s.light_theme = t,
            None => {}
        }
    }
    s.theme = choice;
    apply(ctx, choice);
}

fn palette_id() -> egui::Id {
    egui::Id::unique("hublot-palette")
}

/// Palette du thème effectivement affiché.
pub fn palette(ctx: &egui::Context) -> Palette {
    if let Some(p) = ctx.data(|d| d.get_temp::<Palette>(palette_id())) {
        return p;
    }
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
    pub const PRINT: &str = "\u{E749}";
    pub const LESS: &str = "\u{E738}";
    /// Colonne sur la gauche de la fenêtre.
    pub const SIDE: &str = "\u{E90C}";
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
    pub const BOARD: &str = "\u{E950}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const DESKTOP: &str = "\u{E7F4}";
    pub const TOOLS: &str = "\u{E90F}";
    pub const IMPORT: &str = "\u{E896}";
    pub const EXPORT: &str = "\u{E898}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const CHECK: &str = "\u{E73E}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const INFO: &str = "\u{E946}";
    pub const HELP: &str = "\u{E897}";
    pub const MENU: &str = "\u{E700}";
    pub const CHEVRON_RIGHT: &str = "\u{E76C}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    /// Tout déplier / tout replier.
    pub const EXPAND_ALL: &str = "\u{E70D}";
    pub const COLLAPSE_ALL: &str = "\u{E70E}";
    pub const CONTACT: &str = "\u{E779}";
    /// Œil barré : mode discret.
    pub const HIDE: &str = "\u{ED1A}";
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
    /// Cœur et son battement : la santé d'un serveur.
    pub const PULSE: &str = "\u{E95E}";
    /// Flèche qui revient : les sauvegardes.
    pub const BACKUP: &str = "\u{E777}";
    /// Couches empilées : un hyperviseur.
    pub const LAYERS: &str = "\u{E81E}";
}

/// Police des terminaux, à la taille choisie dans les réglages.
pub fn terminal_font(ctx: &egui::Context) -> FontId {
    FontId::monospace(ctx.data(|d| d.get_temp(egui::Id::unique("terminal"))).unwrap_or(13.0))
}

pub fn set_terminal_size(ctx: &egui::Context, size: u16) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("terminal"), f32::from(size)));
}

/// Contenu d'un long menu : défile quand la fenêtre est trop basse pour lui.
pub fn menu_list<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let room = (ui.ctx().content_rect().height() - 2.0 * SPACE_L).max(100.0);
    egui::ScrollArea::vertical().max_height(room).show(ui, add).inner
}

/// Fondu d'une page qui vient d'apparaître : première image, ou retour après avoir été masquée.
/// La page répond aux clics dès le début.
pub fn fade_in(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug) {
    let time = ui.style().animation_time;
    let (id, frame, now) = (egui::Id::unique(("fondu", id)), ui.ctx().cumulative_frame_nr(), ui.input(|i| i.time));
    let start = ui.data_mut(|d| {
        let (seen, start) = d.get_temp::<(u64, f64)>(id).filter(|(seen, _)| seen + 1 >= frame).unwrap_or((frame, now));
        d.insert_temp(id, (frame.max(seen), start));
        start
    });
    let age = (now - start) as f32;
    if age < time {
        ui.set_opacity(egui::emath::easing::quadratic_out(age / time).max(0.05));
        ui.ctx().request_repaint();
    }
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
            let mut data = FontData::from_owned(bytes);
            if *f == "consola.ttf" {
                // Consolas garde un grand vide sous ses lettres : sans décalage, le texte est trop haut.
                data.tweak.y_offset_factor = 0.28;
            }
            defs.font_data.insert(name.to_owned(), Arc::new(data));
            return true;
        }
    }
    false
}

/// Polices de Windows pour une écriture que Segoe UI ne connaît pas : fichier et rang dans la collection.
fn script_files(l: Lang) -> &'static [(&'static str, u32)] {
    match l {
        Lang::Ja => &[("YuGothM.ttc", 1), ("meiryo.ttc", 2), ("msgothic.ttc", 1)],
        Lang::Zh => &[("msyh.ttc", 1), ("simsun.ttc", 1)],
        _ => &[],
    }
}

fn load_script(defs: &mut FontDefinitions, l: Lang) -> bool {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let found = script_files(l).iter().find_map(|(f, i)| Some((std::fs::read(format!(r"{dir}\Fonts\{f}")).ok()?, *i)));
    let Some((bytes, index)) = found else { return false };
    defs.font_data.insert(l.code().into(), Arc::new(FontData { index, ..FontData::from_owned(bytes) }));
    true
}

/// Ce Windows a-t-il de quoi écrire cette langue ?
pub fn has_script(l: Lang) -> bool {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let files = script_files(l);
    files.is_empty() || files.iter().any(|(f, _)| std::path::Path::new(&format!(r"{dir}\Fonts\{f}")).is_file())
}

/// Les noms des langues sont à l'écran : 日本語 et 简体中文 compris. La police chinoise, lourde, attend ce moment.
static EVERY_SCRIPT: AtomicBool = AtomicBool::new(false);

pub fn need_every_script(ctx: &egui::Context) {
    if !EVERY_SCRIPT.swap(true, Ordering::Relaxed) {
        reload_fonts(ctx);
    }
}

/// Après un changement de langue.
pub fn reload_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_defs(ctx.data(|d| d.get_temp::<bool>(mono_id())).unwrap_or(false)));
}

fn mono_id() -> egui::Id {
    egui::Id::unique("hublot-mono")
}

/// Case de grille qui passe à la ligne : la grille centre une ligne sur sa hauteur
/// précédente et ne coupe aucun texte, d'où ce bloc posé en haut.
pub fn wrapped(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        ui.horizontal_wrapped(add);
    });
}

/// Les messages du cœur s'enchaînent après « : » et commencent en minuscule ; seuls à l'écran, non.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().into_iter().flat_map(char::to_uppercase).chain(chars).collect()
}

/// Message d'erreur dans une page, noté au journal technique à son apparition.
pub fn error_text(ui: &mut egui::Ui, text: impl Into<String>) {
    let text = text.into();
    let (id, frame) = (egui::Id::unique(("erreur", &text)), ui.ctx().cumulative_frame_nr());
    let last = ui.data_mut(|d| d.get_temp::<u64>(id));
    if last.is_none_or(|n| n + 1 < frame) {
        hublot_core::applog::error(&text);
    }
    ui.data_mut(|d| d.insert_temp(id, frame));
    let danger = palette(ui.ctx()).danger;
    ui.add(egui::Label::new(egui::RichText::new(sentence(&text)).color(danger)).selectable(true));
}

/// Texte sur une ligne, coupé par « … » au-delà de `width`.
pub fn text_elided(painter: &egui::Painter, at: egui::Pos2, align: egui::Align2, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    painter.galley(align.anchor_size(at, galley.size()).min, galley, color);
}

/// Charge Segoe UI, Consolas et Segoe Fluent Icons depuis Windows (seuls
/// les logos sont embarqués dans l'exe) ; sans ces polices, egui garde ses polices par défaut.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_defs(false));
    style_and_visuals(ctx);
}

/// `mono` : les thèmes rétro mettent la police à chasse fixe partout.
fn font_defs(mono: bool) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut front = Vec::new();
    // Consolas d'abord : présente sur tous les Windows, donc mêmes largeurs et même alignement partout.
    let has_mono = load(&mut defs, "mono", &["consola.ttf", "CascadiaMono.ttf"]);
    if mono && has_mono {
        front.push("mono".to_owned());
    }
    if load(&mut defs, "ui", &["segoeui.ttf"]) {
        front.push("ui".to_owned());
    }
    // La langue choisie d'abord : le japonais et le chinois partagent des signes, dessinés autrement.
    let now = hublot_core::lang::current();
    let mut scripts = Vec::new();
    for l in [now, Lang::Zh] {
        let wanted = l == now || EVERY_SCRIPT.load(Ordering::Relaxed);
        if wanted && !scripts.contains(&l.code().to_owned()) && load_script(&mut defs, l) {
            scripts.push(l.code().to_owned());
        }
    }
    front.extend(scripts.iter().cloned());
    let has_icons = load(&mut defs, "icons", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let has_sb = load(&mut defs, "ui-semibold", &["seguisb.ttf", "segoeuib.ttf"]) && !(mono && has_mono);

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
    defs.font_data.insert("logos".into(), Arc::new(FontData::from_static(include_bytes!("../../../assets/logos.ttf"))));
    icons.push("logos".to_owned());
    icons.extend(fallback.iter().cloned());
    defs.families.insert(FontFamily::Name("icons".into()), icons);

    if has_mono {
        defs.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    }
    defs.families.entry(FontFamily::Monospace).or_default().extend(scripts);
    defs
}

fn style_and_visuals(ctx: &egui::Context) {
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
            s.spacing.item_spacing = egui::vec2(SPACE_M, SPACE_S);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.interact_size.y = 28.0;
            s.spacing.menu_margin = Margin::same(8);
            s.spacing.window_margin = Margin::same(16);
            s.spacing.indent = 14.0;
            // Sinon le curseur « texte » apparaît sur chaque libellé. Les pages dont on copie le
            // contenu le rétablissent.
            s.interaction.selectable_labels = false;
        });
        let p = if theme == Theme::Dark { DARK } else { LIGHT };
        ctx.set_visuals_of(theme, visuals(p, theme == Theme::Dark, false));
    }
}

fn visuals(p: Palette, dark: bool, square: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r = CornerRadius::same(if square { 0 } else { RADIUS });
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(if square { 0 } else { 10 });
    v.menu_corner_radius = CornerRadius::same(if square { 0 } else { 8 });
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 40 }) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 30 }) };
    v.faint_bg_color = p.raised;
    v.extreme_bg_color = p.field;
    v.override_text_color = None;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.selection;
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

    w.hovered.bg_fill = p.hover;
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
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, true, false));
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, false, false));
    let l = look(choice);
    match l {
        Some(l) => {
            let theme = if l.dark { Theme::Dark } else { Theme::Light };
            ctx.set_visuals_of(theme, visuals(l.palette, l.dark, l.square));
            ctx.data_mut(|d| d.insert_temp(palette_id(), l.palette));
            ctx.set_theme(if l.dark { ThemePreference::Dark } else { ThemePreference::Light });
        }
        None => {
            ctx.data_mut(|d| d.remove::<Palette>(palette_id()));
            ctx.set_theme(ThemePreference::System);
        }
    }
    // Les polices ne se rechargent que si on entre dans un thème rétro ou qu'on en sort.
    let mono = l.is_some_and(|l| l.mono);
    if ctx.data(|d| d.get_temp::<bool>(mono_id())).unwrap_or(false) != mono {
        ctx.set_fonts(font_defs(mono));
        ctx.data_mut(|d| d.insert_temp(mono_id(), mono));
    }
}

/// Aperçu d'un thème : sa palette, et la palette sombre en plus pour Comme Windows.
pub fn preview(choice: ThemeChoice) -> (Palette, Option<Palette>) {
    match look(choice) {
        Some(l) => (l.palette, None),
        None => (LIGHT, Some(DARK)),
    }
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
            .fill(if hovered { hovered_fill } else { p.button })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS))
            .min_size(egui::vec2(0.0, 32.0)),
    )
}

/// Bouton secondaire : icône + libellé.
pub fn icon_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    icon_button_if(ui, true, glyph, label)
}

/// Le même, grisé si `enabled` est faux. Il passe à la ligne entier, sans plier son texte.
pub fn icon_button_if(ui: &mut egui::Ui, enabled: bool, glyph: &str, label: &str) -> egui::Response {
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
    ui.add_enabled(enabled, egui::Button::new(job).min_size(egui::vec2(0.0, 32.0)))
}

/// Petit bouton icône seul, sans cadre, avec infobulle.
pub fn ghost_icon(ui: &mut egui::Ui, glyph: &str, tip: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let r = ui.add(egui::Button::new(icon(glyph, 14.0).color(p.muted)).frame_when_inactive(false).min_size(egui::vec2(28.0, 28.0)));
    named(r, tip)
}

/// Bouton sans texte : son nom, en infobulle et pour les lecteurs d'écran.
pub fn named(r: egui::Response, name: &str) -> egui::Response {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.enabled(), name));
    r.on_hover_text(name)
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
        OpenVpn => Color32::from_rgb(0xEA, 0x7E, 0x20),
        Telnet => p.warn,
        Serial => Color32::from_rgb(0x4F, 0xA8, 0xA0),
    }
}

/// Glyphe associé à un protocole.
pub fn protocol_icon(proto: hublot_core::Protocol) -> &'static str {
    use hublot_core::Protocol::*;
    match proto {
        Rdp | Vnc => ic::DESKTOP,
        Ssh | PowerShell | Telnet | Serial => ic::TERMINAL,
        Web => ic::GLOBE,
        OpenVpn => ic::NETWORK,
    }
}

/// Icône d'une fiche sans icône choisie : logo de son type, sinon protocole.
pub fn entry_glyph(e: &hublot_core::Entry) -> &'static str {
    crate::logos::of(e).map_or_else(|| protocol_icon(e.protocol), |l| l.glyph)
}

fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let x = v as f32 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Contraste WCAG entre deux couleurs, de 1 à 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2.1 AA : 4,5 pour le texte courant, 3 pour les éléments graphiques
    /// (icônes d'état, accents). Le texte principal vise 7 (AAA).
    #[test]
    fn contrastes_de_tous_les_themes() {
        let mut fails = Vec::new();
        for choice in ThemeChoice::ALL {
            let (a, b) = preview(choice);
            for p in std::iter::once(a).chain(b) {
                for (bg_name, bg) in [("bg", p.bg), ("surface", p.surface), ("sidebar", p.sidebar), ("raised", p.raised)] {
                    for (fg_name, fg, need) in [
                        ("text", p.text, 7.0),
                        ("muted", p.muted, 4.5),
                        ("accent", p.accent, 3.0),
                        ("ok", p.ok, 3.0),
                        ("warn", p.warn, 3.0),
                        ("danger", p.danger, 3.0),
                    ] {
                        let r = contrast(fg, bg);
                        if r < need {
                            fails.push(format!("{} : {fg_name} sur {bg_name} = {r:.2} < {need}", choice.label()));
                        }
                    }
                }
                for (name, fill) in [("bouton", p.button), ("bouton survolé", p.accent_hover)] {
                    let r = contrast(p.on_accent, fill);
                    if r < 4.5 {
                        fails.push(format!("{} : texte du {name} = {r:.2} < 4.5", choice.label()));
                    }
                }
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }
}
