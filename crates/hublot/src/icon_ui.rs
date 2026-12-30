//! Icônes et couleurs des fiches et des dossiers : jeu intégré (glyphes
//! Segoe Fluent), images importées (PNG, SVG, ICO) et palette de couleurs.
use std::collections::HashMap;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, TextureHandle};
use hublot_core::{icons, EntryIcon};

use crate::logos;
use crate::theme::{self, ic, Palette};

/// Jeu intégré : (clé enregistrée, glyphe, libellé).
pub const BUILTIN: &[(&str, &str, &str)] = &[
    ("desktop", "\u{E7F4}", msg!("Poste")),
    ("laptop", "\u{E7F8}", msg!("Portable")),
    ("terminal", "\u{E756}", msg!("Terminal")),
    ("globe", "\u{E774}", msg!("Web")),
    ("network", "\u{E968}", msg!("Réseau")),
    ("wifi", "\u{E701}", msg!("Wi-Fi")),
    ("cloud", "\u{E753}", msg!("Cloud")),
    ("storage", "\u{EDA2}", msg!("Stockage")),
    ("cpu", "\u{EEA1}", msg!("Processeur")),
    ("memory", "\u{E950}", msg!("Mémoire")),
    ("printer", "\u{E749}", msg!("Imprimante")),
    ("phone", "\u{E717}", msg!("Téléphone")),
    ("camera", "\u{E722}", msg!("Caméra")),
    ("mail", "\u{E715}", msg!("Messagerie")),
    ("home", "\u{E80F}", msg!("Site")),
    ("people", "\u{E716}", msg!("Équipe")),
    ("shield", "\u{EA18}", msg!("Sécurité")),
    ("lock", "\u{E72E}", msg!("Verrou")),
    ("key", "\u{E8D7}", msg!("Clé")),
    ("settings", "\u{E713}", msg!("Réglages")),
    ("tools", "\u{E90F}", msg!("Outils")),
    ("code", "\u{E943}", msg!("Code")),
    ("document", "\u{E8A5}", msg!("Document")),
    ("power", "\u{E7E8}", msg!("Alimentation")),
    ("sync", "\u{E895}", msg!("Synchro")),
    ("flag", "\u{E7C1}", msg!("Drapeau")),
    ("star", "\u{E734}", msg!("Étoile")),
    ("heart", "\u{EB51}", msg!("Favori")),
];

/// Palette prédéfinie (12 teintes lisibles sur fond clair et sombre).
pub const COLORS: [&str; 12] =
    ["#D9534F", "#E8743B", "#E0A526", "#7CB342", "#2E8B78", "#1FA2B8", "#3B82C4", "#5C6BC0", "#8E5CC4", "#C2569B", "#8D6E63", "#78909C"];

pub fn builtin_glyph(key: &str) -> Option<&'static str> {
    BUILTIN.iter().find(|(k, _, _)| *k == key).map(|(_, g, _)| *g).or_else(|| logos::by_key(key).map(|l| l.glyph))
}

/// Glyphe d'une fiche là où une image importée ne s'affiche pas : onglets, groupes.
pub fn shown_glyph(e: &hublot_core::Entry) -> &'static str {
    match &e.icon {
        Some(EntryIcon::Builtin(key)) => builtin_glyph(key).unwrap_or_else(|| theme::entry_glyph(e)),
        _ => theme::entry_glyph(e),
    }
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// Images importées, chargées une fois en textures.
#[derive(Default)]
pub struct IconCache {
    map: HashMap<String, Option<TextureHandle>>,
}

impl IconCache {
    /// Charge les images pas encore en cache (appelé une fois par image).
    pub fn ensure<'a>(&mut self, ctx: &egui::Context, names: impl Iterator<Item = &'a str>) {
        for name in names {
            if !self.map.contains_key(name) {
                let tex = load_texture(ctx, name);
                self.map.insert(name.to_string(), tex);
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&TextureHandle> {
        self.map.get(name).and_then(Option::as_ref)
    }
}

const RASTER: u32 = 64;

fn load_texture(ctx: &egui::Context, name: &str) -> Option<TextureHandle> {
    if !icons::is_valid_name(name) {
        return None;
    }
    let bytes = std::fs::read(icons::icons_dir().ok()?.join(name)).ok()?;
    let image = if name.ends_with(".svg") { render_svg(&bytes)? } else { decode_raster(&bytes)? };
    Some(ctx.load_texture(format!("icon-{name}"), image, egui::TextureOptions::LINEAR))
}

fn render_svg(bytes: &[u8]) -> Option<egui::ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    let scale = RASTER as f32 / size.width().max(size.height()).max(1.0);
    let mut pm = tiny_skia::Pixmap::new(RASTER, RASTER)?;
    let dx = (RASTER as f32 - size.width() * scale) / 2.0;
    let dy = (RASTER as f32 - size.height() * scale) / 2.0;
    resvg::render(&tree, tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, dx, dy), &mut pm.as_mut());
    // tiny-skia stocke en prémultiplié.
    Some(egui::ColorImage::from_rgba_premultiplied([RASTER as usize, RASTER as usize], pm.data()))
}

fn decode_raster(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = img.thumbnail(RASTER, RASTER).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// Dessine l'icône centrée verticalement sur `pos` (bord gauche).
/// Renvoie le bord droit occupé.
pub fn paint(painter: &Painter, cache: &IconCache, icon: Option<&EntryIcon>, fallback: &str, pos: Pos2, size: f32, color: Color32) -> f32 {
    match icon {
        Some(EntryIcon::Custom(name)) => {
            if let Some(tex) = cache.get(name) {
                let rect = Rect::from_min_size(Pos2::new(pos.x, pos.y - size / 2.0), egui::vec2(size, size));
                painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                return rect.right();
            }
            glyph(painter, fallback, pos, size, color)
        }
        Some(EntryIcon::Builtin(key)) => glyph(painter, builtin_glyph(key).unwrap_or(fallback), pos, size, color),
        None => glyph(painter, fallback, pos, size, color),
    }
}

fn glyph(painter: &Painter, g: &str, pos: Pos2, size: f32, color: Color32) -> f32 {
    painter.text(pos, Align2::LEFT_CENTER, g, FontId::new(size, egui::FontFamily::Name("icons".into())), color).right()
}

/// Ce que le sélecteur demande à l'appelant.
pub enum PickerAction {
    None,
    /// Choisir un fichier image à importer.
    Import,
}

/// Corps du sélecteur : jeu intégré, image importée, couleur.
pub fn picker(
    ui: &mut egui::Ui,
    p: &Palette,
    cache: &IconCache,
    icon: &mut Option<EntryIcon>,
    color: &mut Option<String>,
    fallback: &str,
) -> PickerAction {
    let mut action = PickerAction::None;
    let chosen = color.as_deref().and_then(parse_hex);
    // Sans couleur choisie, un logo garde celle de sa marque.
    let tint = |glyph: Option<&str>| chosen.or_else(|| logos::by_glyph(glyph?).map(|l| l.tint(p))).unwrap_or(p.text);
    let cell = 30.0;
    let per_row = ((ui.available_width() / (cell + 4.0)).floor() as usize).max(6);
    let mut cells: Vec<(Option<EntryIcon>, String)> = vec![(None, tr!("Icône du type").into())];
    cells.extend(BUILTIN.iter().map(|(k, _, label)| (Some(EntryIcon::Builtin((*k).into())), hublot_core::lang::tr(label).into())));
    if let Some(EntryIcon::Custom(n)) = icon.as_ref() {
        cells.push((Some(EntryIcon::Custom(n.clone())), tr!("Image importée").into()));
    }
    let brands: Vec<_> = logos::ALL.iter().map(|l| (Some(EntryIcon::Builtin(l.key.into())), l.label.to_string())).collect();
    for (title, row) in std::iter::empty()
        .chain(cells.chunks(per_row).enumerate().map(|(i, r)| ((i == 0).then_some(tr!("Icône")), r)))
        .chain(brands.chunks(per_row).enumerate().map(|(i, r)| ((i == 0).then_some(tr!("Logo")), r)))
    {
        if let Some(title) = title {
            if title == tr!("Logo") {
                ui.add_space(theme::SPACE_M);
            }
            ui.label(RichText::new(title).strong());
            ui.add_space(theme::SPACE_S);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (choice, label) in row {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(cell, cell), Sense::click());
                let selected = icon == choice;
                let painter = ui.painter();
                if selected {
                    painter.rect(rect, CornerRadius::same(6), p.accent_soft, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
                } else if resp.hovered() {
                    painter.rect_filled(rect, CornerRadius::same(6), p.raised);
                }
                let glyph = match choice {
                    Some(EntryIcon::Builtin(key)) => builtin_glyph(key),
                    _ => Some(fallback),
                };
                paint(painter, cache, choice.as_ref(), fallback, Pos2::new(rect.left() + 7.0, rect.center().y), 16.0, tint(glyph));
                if resp.on_hover_text(label.as_str()).clicked() {
                    *icon = choice.clone();
                }
            }
        });
    }
    ui.add_space(theme::SPACE_M);
    if ui.button(RichText::new(tr!("Importer une image (PNG, SVG, ICO)…"))).clicked() {
        action = PickerAction::Import;
    }
    ui.add_space(theme::SPACE_M);
    ui.label(RichText::new(tr!("Couleur")).strong());
    ui.add_space(theme::SPACE_S);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
        ui.painter().rect_stroke(rect.shrink(2.0), CornerRadius::same(12), Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        ui.painter().line_segment(
            [rect.left_bottom() + egui::vec2(6.0, -6.0), rect.right_top() + egui::vec2(-6.0, 6.0)],
            Stroke::new(1.0, p.muted),
        );
        if resp.on_hover_text(tr!("Aucune couleur")).clicked() {
            *color = None;
        }
        for hex in COLORS {
            let c = parse_hex(hex).unwrap_or(p.text);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 9.0, c);
            if color.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(hex)) {
                ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(2.0, p.text));
            }
            if resp.on_hover_text(hex).clicked() {
                *color = Some(hex.to_string());
            }
        }
        let mut custom = color.as_deref().and_then(parse_hex).unwrap_or(p.accent);
        if egui::color_picker::color_edit_button_srgba(ui, &mut custom, egui::color_picker::Alpha::Opaque)
            .on_hover_text(tr!("Couleur personnalisée"))
            .changed()
        {
            *color = Some(to_hex(custom));
        }
    });
    action
}

/// Glyphe par défaut d'un dossier.
pub fn folder_glyph(open: bool) -> &'static str {
    if open {
        ic::FOLDER_OPEN
    } else {
        ic::FOLDER
    }
}

impl crate::app::HublotApp {
    /// Charge en textures les images utilisées par les fiches, les dossiers
    /// et l'éditeur ouvert (une seule fois par image).
    pub fn load_icons(&mut self, ctx: &egui::Context) {
        let mut names: Vec<String> = Vec::new();
        let mut add = |i: Option<&EntryIcon>| {
            if let Some(EntryIcon::Custom(n)) = i {
                names.push(n.clone());
            }
        };
        self.db.entries.iter().for_each(|e| add(e.icon.as_ref()));
        self.db.folders.values().for_each(|m| add(m.icon.as_ref()));
        for t in &self.tabs {
            if let crate::app::Tab::Editor(ed) = t {
                add(ed.entry.icon.as_ref());
            }
        }
        if let Some((_, m)) = &self.folder_look {
            add(m.icon.as_ref());
        }
        self.icon_cache.ensure(ctx, names.iter().map(String::as_str));
    }

    /// Demande une image et l'importe dans `icons/` ; `None` si annulé ou en erreur.
    pub fn import_icon_file(&mut self) -> Option<EntryIcon> {
        if self.demo {
            self.toasts.info(tr!("Mode démo : import d'image désactivé"));
            return None;
        }
        let path = rfd::FileDialog::new().set_title(tr!("Image d'icône")).add_filter(tr!("Images"), &["png", "svg", "ico"]).pick_file()?;
        match icons::icons_dir().and_then(|dir| icons::import_icon(&path, &dir)) {
            Ok(name) => Some(EntryIcon::Custom(name)),
            Err(e) => {
                self.toasts.error(tr!("Image refusée : {e}", e = format_args!("{e:#}")));
                None
            }
        }
    }

    /// Couleur de l'icône d'une fiche : sa couleur perso, sinon celle du logo, sinon celle du protocole.
    pub fn entry_tint(p: &Palette, e: &hublot_core::Entry) -> Color32 {
        let brand = || logos::by_glyph(shown_glyph(e)).map(|l| l.tint(p));
        e.color.as_deref().and_then(parse_hex).or_else(brand).unwrap_or_else(|| theme::protocol_color(p, e.protocol))
    }

    /// Fenêtre « Icône et couleur » d'un dossier.
    pub fn folder_look_modal(&mut self, ctx: &egui::Context) {
        let Some((folder, mut meta)) = self.folder_look.take() else { return };
        let p = theme::palette(ctx);
        let mut done = None;
        let mut import = false;
        let resp = egui::Modal::new(egui::Id::unique("folder-look")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(tr!("Icône et couleur de « {} »", folder.rsplit('/').next().unwrap_or(&folder))).heading());
            ui.add_space(theme::SPACE_M);
            // Petite fenêtre : le choix défile, les boutons restent visibles.
            let height = (ctx.content_rect().height() - 150.0).max(120.0);
            egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
                if let PickerAction::Import = picker(ui, &p, &self.icon_cache, &mut meta.icon, &mut meta.color, ic::FOLDER) {
                    import = true;
                }
            });
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, ic::CHECK, tr!("Enregistrer")).clicked() {
                    done = Some(true);
                }
                if ui.button(tr!("Annuler")).clicked() {
                    done = Some(false);
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        if import {
            if let Some(i) = self.import_icon_file() {
                meta.icon = Some(i);
            }
        }
        match done {
            Some(true) => {
                self.db.set_folder_meta(&folder, meta);
                self.save();
            }
            Some(false) => {}
            None => self.folder_look = Some((folder, meta)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_palette_is_valid() {
        for h in COLORS {
            assert_eq!(to_hex(parse_hex(h).unwrap()), h);
        }
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("123456"), None);
    }

    #[test]
    fn builtin_keys_are_unique() {
        let mut keys: Vec<&str> = BUILTIN.iter().map(|(k, _, _)| *k).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), BUILTIN.len());
        assert_eq!(builtin_glyph("desktop"), Some("\u{E7F4}"));
    }
}
