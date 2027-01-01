//! Wiki intégré : les pages de `docs/wiki/`, les mêmes que sur GitHub,
//! embarquées dans l'exe avec leurs captures. Le français est à la racine,
//! les autres langues dans un sous-dossier à leur code (`docs/wiki/de/`).
//!
//! Le Markdown reconnu se limite à ce que ces pages utilisent : titres,
//! paragraphes, listes, tableaux, notes (`>`), images, gras, code et liens.
use std::collections::HashMap;

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::fuzzy;
use hublot_core::lang;

use crate::app::{HublotApp, Tab};
use crate::settings_ui::rail_item;
use crate::theme::{self, ic, Palette};

struct Page {
    id: &'static str,
    title: &'static str,
    glyph: &'static str,
    /// Un texte par langue, dans l'ordre de `Lang::ALL`.
    texts: [&'static str; 8],
}

impl Page {
    fn text(&self) -> &'static str {
        self.texts[lang::current() as usize]
    }

    fn title(&self) -> &'static str {
        lang::tr(self.title)
    }
}

macro_rules! in_each_language {
    ($include:ident, $dir:literal, $file:expr) => {
        [
            $include!(concat!("../../../docs/wiki/", $dir, $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "en/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "de/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "es/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "pt/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "ru/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "ja/", $file)),
            $include!(concat!("../../../docs/wiki/", $dir, "zh/", $file)),
        ]
    };
}

macro_rules! page {
    ($id:literal, $title:literal, $glyph:expr) => {
        Page { id: $id, title: msg!($title), glyph: $glyph, texts: in_each_language!(include_str, "", concat!($id, ".md")) }
    };
}

/// Pages par catégorie, dans l'ordre de lecture.
const SECTIONS: [(&str, &[Page]); 6] = [
    (
        msg!("Prise en main"),
        &[
            page!("demarrer", "Premiers pas", ic::PLAY),
            page!("interface", "Interface", ic::DESKTOP),
            page!("raccourcis", "Raccourcis", ic::STAR),
            page!("fiches", "Fiches", ic::EDIT),
            page!("clients", "Clients et dossiers", ic::FOLDER),
            page!("tableau", "Tableau de bord", ic::BOARD),
        ],
    ),
    (
        msg!("Connexions"),
        &[
            page!("rdp", "Bureau à distance (RDP)", ic::DESKTOP),
            page!("ssh", "SSH et fichiers (SFTP)", ic::TERMINAL),
            page!("telnet", "Telnet et port série", ic::TERMINAL),
            page!("vnc", "VNC et PowerShell", ic::EXTERNAL),
            page!("web", "Pages web, iLO, iDRAC", ic::GLOBE),
            page!("nas", "NAS Synology et QNAP", ic::DISK),
            page!("openvpn", "OpenVPN", ic::NETWORK),
        ],
    ),
    (
        msg!("Hyperviseurs et sauvegardes"),
        &[
            page!("proxmox", "Proxmox", ic::LAYERS),
            page!("vcenter", "vCenter et ESXi", ic::LAYERS),
            page!("hyperv", "Hyper-V", ic::LAYERS),
            page!("veeam", "Veeam", ic::BACKUP),
        ],
    ),
    (
        msg!("Mots de passe"),
        &[
            page!("coffre", "Coffre et bilan", ic::LOCK),
            page!("bitwarden", "Bitwarden", ic::KEY),
            page!("import", "Venir de RDM, mRemoteNG ou KeePass", ic::IMPORT),
        ],
    ),
    (
        msg!("Réseau et suivi"),
        &[
            page!("outils", "Outils réseau", ic::TOOLS),
            page!("multiping", "Multi-ping", ic::NETWORK),
            page!("scanner", "Scanner réseau", ic::SEARCH),
            page!("journal", "Journaux", ic::RECENT),
        ],
    ),
    (
        msg!("Réglages et sécurité"),
        &[
            page!("reglages", "Réglages", ic::SETTINGS),
            page!("sauvegardes", "Sauvegardes", ic::DISK),
            page!("securite", "Fichiers et sécurité", ic::LOCK),
            page!("diagnostic", "Diagnostic", ic::SEARCH),
            page!("depannage", "Dépannage", ic::WARNING),
            page!("fiabilite", "Ce qui a été essayé", ic::CHECK),
        ],
    ),
];

/// Notes de chaque version, la plus récente en tête : un onglet à part, hors du sommaire.
const VERSIONS: Page = page!("versions", "Notes de version", ic::RECENT);

macro_rules! images {
    ($($name:literal),* $(,)?) => {
        /// Captures du mode démo, au format PNG : une par langue, dans l'ordre de `Lang::ALL`.
        const IMAGES: &[(&str, [&[u8]; 8])] = &[$((concat!($name, ".png"), in_each_language!(include_bytes, "img/", concat!($name, ".png")))),*];
    };
}
images!(
    "accueil",
    "performances",
    "client",
    "discret",
    "benchmark",
    "bienvenue",
    "bilan",
    "coffre",
    "creer-fiches",
    "dossier",
    "editeur",
    "groupe",
    "import",
    "groupee",
    "regrouper",
    "restaurer",
    "journal",
    "migration",
    "mise-a-jour",
    "multiping",
    "outils",
    "palette",
    "proxmox",
    "reconnexion",
    "logos",
    "colonnes",
    "openvpn",
    "supprimer-dossier",
    "sauvegardes",
    "scanner",
    "scans",
    "snapshots",
    "technique",
    "themes",
    "veeam",
    "volet-outils",
    "tableau",
    "diagnostic",
    "chiffrer",
    "profils-reseau",
    "plusieurs",
    "reprise",
    "copies",
    "hello",
    "telnet",
    "serie",
    "hyperv",
    "sante",
    "keepass",
    "route",
);

/// Largeur de lecture du texte ; les images peuvent aller au-delà.
const TEXT_W: f32 = 760.0;
const RAIL_W: f32 = 215.0;

fn pages() -> impl Iterator<Item = &'static Page> {
    SECTIONS.iter().flat_map(|(_, p)| p.iter())
}

#[derive(Default)]
pub struct WikiState {
    /// Page affichée ; vide = la première.
    page: &'static str,
    query: String,
    /// La page vient de changer : revenir en haut.
    top: bool,
    images: HashMap<&'static str, egui::TextureHandle>,
    /// Langue des images déjà chargées.
    images_lang: usize,
}

impl WikiState {
    fn go(&mut self, id: &str) {
        if let Some(p) = pages().find(|p| p.id == id) {
            (self.page, self.top) = (p.id, true);
            self.query.clear();
        }
    }

    fn image(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureHandle> {
        // « img/coffre.png » en français, « ../img/de/coffre.png » dans les autres langues.
        let name = name.rsplit('/').next()?;
        let lang = lang::current() as usize;
        if self.images_lang != lang {
            (self.images_lang, _) = (lang, self.images.clear());
        }
        let (key, bytes) = IMAGES.iter().find(|(n, _)| *n == name)?;
        if let Some(t) = self.images.get(key) {
            return Some(t.clone());
        }
        let img = image::load_from_memory(bytes[lang]).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        // Réduite à l'affichage : les mipmaps gardent le texte net.
        let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let t = ctx.load_texture(*key, color, options);
        self.images.insert(key, t.clone());
        Some(t)
    }
}

#[derive(Debug, PartialEq)]
enum Block<'a> {
    Title(&'a str),
    Heading(&'a str),
    Text(String),
    Note(String),
    /// Puce ou numéro, puis le texte.
    Item(&'a str, &'a str),
    Table(Vec<Vec<&'a str>>),
    Image(&'a str, &'a str),
}

/// Découpe une page en blocs.
fn blocks(text: &str) -> Vec<Block<'_>> {
    let mut out: Vec<Block> = Vec::new();
    let mut open = false;
    for line in text.lines().map(str::trim) {
        let joined = std::mem::replace(&mut open, false);
        if line.is_empty() {
            continue;
        }
        let number = line.split_once(". ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let block = if let Some(t) = line.strip_prefix("## ") {
            Block::Heading(t)
        } else if let Some(t) = line.strip_prefix("# ") {
            Block::Title(t)
        } else if let Some(t) = line.strip_prefix("> ") {
            Block::Note(t.into())
        } else if let Some(t) = line.strip_prefix("- ") {
            Block::Item("•", t)
        } else if let Some((n, t)) = number {
            Block::Item(n, t)
        } else if let Some((alt, src)) = line.strip_prefix("![").and_then(|l| l.strip_suffix(')')).and_then(|l| l.split_once("](")) {
            Block::Image(alt, src)
        } else if let Some(row) = line.strip_prefix('|') {
            let cells: Vec<&str> = row.trim_end_matches('|').split('|').map(str::trim).collect();
            open = true;
            match out.last_mut() {
                Some(Block::Table(_)) if joined && cells.iter().all(|c| c.starts_with("---")) => {}
                Some(Block::Table(rows)) if joined => rows.push(cells),
                _ => out.push(Block::Table(vec![cells])),
            }
            continue;
        } else {
            open = true;
            match out.last_mut() {
                Some(Block::Text(t)) if joined => {
                    t.push(' ');
                    t.push_str(line);
                }
                _ => out.push(Block::Text(line.into())),
            }
            continue;
        };
        out.push(block);
    }
    out
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Span<'a> {
    Plain(&'a str),
    Bold(&'a str),
    Code(&'a str),
    /// Texte, page visée.
    Link(&'a str, &'a str),
}

/// Gras, code et liens d'une ligne.
fn spans(mut s: &str) -> Vec<Span<'_>> {
    let mut out = Vec::new();
    while !s.is_empty() {
        let at = s.find(['*', '`', '[']).unwrap_or(s.len());
        let (plain, rest) = s.split_at(at);
        if !plain.is_empty() {
            out.push(Span::Plain(plain));
        }
        let pair = |open: &str, close: &str| rest.strip_prefix(open).and_then(|r| r.split_once(close));
        s = if let Some((t, r)) = pair("**", "**") {
            out.push(Span::Bold(t));
            r
        } else if let Some((t, r)) = pair("`", "`") {
            out.push(Span::Code(t));
            r
        } else if let Some((t, (page, r))) = pair("[", "](").and_then(|(t, r)| Some((t, r.split_once(')')?))) {
            out.push(Span::Link(t, page.trim_end_matches(".md")));
            r
        } else {
            let n = rest.chars().next().map_or(0, char::len_utf8);
            if n > 0 {
                out.push(Span::Plain(&rest[..n]));
            }
            &rest[n..]
        };
    }
    out
}

/// Texte mis en forme, avec retour à la ligne ; renvoie la page du lien cliqué.
fn rich(ui: &mut egui::Ui, p: &Palette, text: &str, bold: bool) -> Option<String> {
    let mut go = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 3.0);
        for s in spans(text) {
            match s {
                Span::Plain(t) if bold => ui.label(RichText::new(t).family(theme::semibold())),
                Span::Plain(t) => ui.label(t),
                Span::Bold(t) => ui.label(RichText::new(t).family(theme::semibold())),
                Span::Code(t) => ui.label(RichText::new(t).monospace().size(12.5).line_height(Some(21.0)).background_color(p.raised)),
                Span::Link(t, page) => {
                    let r = ui.link(RichText::new(t).color(p.accent).underline());
                    if r.clicked() {
                        go = Some(page.to_string());
                    }
                    r
                }
            };
        }
    });
    go
}

/// Largeur d'un texte en lettres : un signe chinois ou japonais en vaut deux.
fn text_width(t: &str) -> usize {
    t.chars().map(|c| 1 + usize::from(c >= '\u{2e80}')).sum()
}

/// Tableau dont les colonnes se partagent la largeur selon leur contenu.
fn table(ui: &mut egui::Ui, p: &Palette, rows: &[Vec<&str>]) -> Option<String> {
    let mut go = None;
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1);
    let gap = theme::SPACE_ML;
    let weight = |c: usize| rows.iter().filter_map(|r| r.get(c)).map(|t| text_width(t)).max().unwrap_or(0).clamp(9, 60) as f32;
    let total: f32 = (0..cols).map(weight).sum();
    let room = ui.available_width().min(TEXT_W) - 24.0 - gap * (cols - 1) as f32;
    egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(8)).inner_margin(12).show(
        ui,
        |ui| {
            for (i, row) in rows.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in 0..cols {
                        let w = room * weight(c) / total;
                        ui.vertical(|ui| {
                            ui.set_width(w);
                            go = rich(ui, p, row.get(c).copied().unwrap_or(""), i == 0).or(go.take());
                        });
                    }
                });
            }
        },
    );
    go
}

/// Pages qui contiennent tous les mots cherchés, titre d'abord, avec un extrait.
fn search(query: &str) -> Vec<(&'static Page, String)> {
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<_> =
        pages().filter(|p| words.iter().all(|w| fuzzy::contains(w, p.text()) || fuzzy::contains(w, p.title()))).collect();
    found.sort_by_key(|p| !words.iter().any(|w| fuzzy::contains(w, p.title())));
    let excerpt = |p: &Page| {
        let lines = || p.text().lines().filter(|l| !l.starts_with(['#', '!']) && !l.is_empty());
        let hits = |l: &str| words.iter().filter(|w| fuzzy::contains(w, l)).count();
        let best = lines().rev().max_by_key(|l| hits(l)).unwrap_or("");
        let text: String = spans(best.trim_start_matches(['-', '>', '|', ' ']))
            .into_iter()
            .map(|s| match s {
                Span::Plain(t) | Span::Bold(t) | Span::Code(t) | Span::Link(t, _) => t,
            })
            .collect();
        text.trim_end_matches(['|', ' ']).replace(" | ", " : ")
    };
    found.into_iter().map(|p| (p, excerpt(p))).collect()
}

impl HublotApp {
    /// Ouvre le wiki, à la page `id` si elle existe.
    pub fn open_wiki(&mut self, id: &str) {
        self.wiki.go(id);
        self.open_tab(Tab::Wiki);
    }

    pub fn wiki_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        self.wiki.ui(ui, p);
    }

    pub fn versions_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if let Some(page) = self.wiki.blocks_ui(ui, p, &VERSIONS) {
            self.open_wiki(&page);
        }
    }
}

impl WikiState {
    fn ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let st = self;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("Wiki")).heading());
            ui.add_space(theme::SPACE_L);
            ui.add(egui::TextEdit::singleline(&mut st.query).hint_text(tr!("Chercher dans le wiki")).desired_width(260.0));
        });
        ui.add_space(theme::SPACE_L);
        let current = pages().find(|q| q.id == st.page).or_else(|| pages().next()).expect("le wiki a des pages");
        let mut go = None;
        if ui.available_width() >= 660.0 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(RAIL_W + theme::SPACE_ML);
                    egui::ScrollArea::vertical().id_salt("wiki-rail").auto_shrink([true, false]).show(ui, |ui| {
                        ui.set_width(RAIL_W);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (i, (section, list)) in SECTIONS.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(theme::SPACE_M);
                            }
                            ui.label(RichText::new(lang::tr(section)).small().color(p.muted));
                            for q in *list {
                                if rail_item(ui, p, q.glyph, q.title(), q.id == current.id && st.query.is_empty(), RAIL_W) {
                                    go = Some(q.id.to_string());
                                }
                            }
                        }
                    });
                });
                ui.add_space(theme::SPACE_L);
                ui.vertical(|ui| go = st.body(ui, p, current).or(go.take()));
            });
        } else {
            egui::ComboBox::from_id_salt("wiki-page").selected_text(current.title()).width(260.0).height(420.0).show_ui(ui, |ui| {
                for q in pages() {
                    if ui.selectable_label(q.id == current.id, q.title()).clicked() {
                        go = Some(q.id.to_string());
                    }
                }
            });
            ui.add_space(theme::SPACE_L);
            go = st.body(ui, p, current).or(go);
        }
        if let Some(id) = go {
            st.go(&id);
            ui.ctx().request_repaint();
        }
    }
}

impl WikiState {
    fn body(&mut self, ui: &mut egui::Ui, p: &Palette, page: &Page) -> Option<String> {
        let mut area = egui::ScrollArea::vertical().id_salt("wiki-text").auto_shrink([false, false]);
        if std::mem::take(&mut self.top) {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show(ui, |ui| {
            // La barre de défilement ne touche pas le texte.
            ui.set_max_width(ui.available_width() - theme::SPACE_ML);
            self.page_ui(ui, p, page)
        })
        .inner
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, p: &Palette, page: &Page) -> Option<String> {
        let mut go = None;
        if !self.query.trim().is_empty() {
            let found = search(&self.query);
            if found.is_empty() {
                ui.label(RichText::new(tr!("Aucune page ne contient tous ces mots.")).color(p.muted));
            }
            for (q, excerpt) in found {
                if ui.link(RichText::new(q.title()).size(16.0).family(theme::semibold()).color(p.accent)).clicked() {
                    go = Some(q.id.to_string());
                }
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width().min(TEXT_W));
                    ui.label(RichText::new(excerpt).color(p.muted));
                });
                ui.add_space(theme::SPACE_ML);
            }
            return go;
        }
        let mut go = self.blocks_ui(ui, p, page);
        // Lecture à la suite.
        let at = pages().position(|q| q.id == page.id).unwrap_or(0);
        ui.separator();
        ui.horizontal(|ui| {
            for (q, arrow) in
                [(at.checked_sub(1).and_then(|i| pages().nth(i)), tr!("Page précédente")), (pages().nth(at + 1), tr!("Page suivante"))]
            {
                if let Some(q) = q {
                    if ui.button(q.title()).on_hover_text(arrow).clicked() {
                        go = Some(q.id.to_string());
                    }
                }
            }
        });
        go
    }

    /// Les blocs d'une page, à la suite ; renvoie la page du lien cliqué.
    fn blocks_ui(&mut self, ui: &mut egui::Ui, p: &Palette, page: &Page) -> Option<String> {
        let mut go = None;
        let list = blocks(page.text());
        for (i, b) in list.iter().enumerate() {
            let gap = match (b, list.get(i + 1)) {
                (Block::Item(..), Some(Block::Item(..))) => theme::SPACE_S,
                (Block::Title(_) | Block::Heading(_), _) => theme::SPACE_M,
                _ => theme::SPACE_ML,
            };
            if let Block::Image(alt, src) = b {
                if let Some(t) = self.image(ui.ctx(), src) {
                    let size = t.resolution_vec2();
                    let w = ui.available_width().min(size.x);
                    let image = egui::Image::new(&t).fit_to_exact_size(egui::vec2(w, w * size.y / size.x)).corner_radius(8).alt_text(*alt);
                    let r = ui.add(image);
                    ui.painter().rect_stroke(r.rect, 8, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                    ui.label(RichText::new(*alt).small().color(p.muted));
                }
                ui.add_space(gap);
                continue;
            }
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width().min(TEXT_W));
                let clicked = match b {
                    Block::Title(t) => {
                        ui.label(RichText::new(*t).size(22.0).family(theme::semibold()));
                        None
                    }
                    Block::Heading(t) => {
                        ui.add_space(theme::SPACE_M);
                        ui.label(RichText::new(*t).size(17.0).family(theme::semibold()));
                        None
                    }
                    Block::Text(t) => rich(ui, p, t, false),
                    Block::Note(t) => {
                        egui::Frame::new()
                            .fill(p.accent_soft)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(12)
                            .show(ui, |ui| rich(ui, p, t, false))
                            .inner
                    }
                    Block::Item(mark, t) => {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 26.0), egui::Sense::hover());
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *mark, egui::FontId::proportional(14.0), p.accent);
                            ui.vertical(|ui| rich(ui, p, t, false)).inner
                        })
                        .inner
                    }
                    Block::Table(rows) => table(ui, p, rows),
                    Block::Image(..) => None,
                };
                go = clicked.or(go.take());
            });
            ui.add_space(gap);
        }
        go
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_ui::SettingsPage;

    /// Tout ce que `docs/wiki/` contient : le sommaire, puis les notes de version.
    fn all_pages() -> impl Iterator<Item = &'static Page> {
        pages().chain(std::iter::once(&VERSIONS))
    }

    /// Publier une version sans ses notes se voit ici.
    #[test]
    fn notes_de_la_version_courante() {
        for text in VERSIONS.texts {
            let first = blocks(text).into_iter().find_map(|b| if let Block::Heading(h) = b { Some(h) } else { None });
            let version = first.and_then(|h| h.split_whitespace().next());
            assert_eq!(version, Some(env!("CARGO_PKG_VERSION")));
        }
    }

    #[test]
    fn markdown_lu() {
        let b = blocks("# T\n\nun\ndeux\n\n- a **b**\n1. c\n\n| x | y |\n|---|---|\n| 1 | `2` |\n\n> n\n\n![alt](img/a.png)\n");
        let table = Block::Table(vec![vec!["x", "y"], vec!["1", "`2`"]]);
        let want = [
            Block::Title("T"),
            Block::Text("un deux".into()),
            Block::Item("•", "a **b**"),
            Block::Item("1", "c"),
            table,
            Block::Note("n".into()),
            Block::Image("alt", "img/a.png"),
        ];
        assert_eq!(b, want);
        let s = spans("a **b** `c*` [d](e.md) 2*3 é");
        assert_eq!(
            s[..6],
            [Span::Plain("a "), Span::Bold("b"), Span::Plain(" "), Span::Code("c*"), Span::Plain(" "), Span::Link("d", "e")]
        );
        assert_eq!(s[6..], [Span::Plain(" 2"), Span::Plain("*"), Span::Plain("3 é")]);
    }

    /// Un lien mort, une image manquante ou une syntaxe non gérée se voit ici, dans chaque langue.
    #[test]
    fn pages_completes() {
        for l in lang::Lang::ALL {
            lang::with(l, || {
                let dir = if l == lang::Lang::Fr { "img/".to_string() } else { format!("../img/{}/", l.code()) };
                let mut used = std::collections::HashSet::new();
                for p in all_pages() {
                    let id = format!("{} ({})", p.id, l.code());
                    assert!(matches!(blocks(p.text()).first(), Some(Block::Title(_))), "{id} : sans titre");
                    for b in blocks(p.text()) {
                        let texts: Vec<&str> = match &b {
                            Block::Image(alt, src) => {
                                let name = src.strip_prefix(dir.as_str()).unwrap_or_else(|| panic!("{id} : image {src}"));
                                assert!(!alt.is_empty() && IMAGES.iter().any(|(n, _)| *n == name), "{id} : image {src}");
                                used.insert(name.to_string());
                                vec![]
                            }
                            Block::Table(rows) => {
                                assert!(rows.iter().all(|r| r.len() == rows[0].len()), "{id} : tableau inégal {rows:?}");
                                rows.concat()
                            }
                            Block::Text(t) | Block::Note(t) => vec![t],
                            Block::Title(t) | Block::Heading(t) | Block::Item(_, t) => vec![t],
                        };
                        for s in texts.into_iter().flat_map(spans) {
                            match s {
                                Span::Link(_, to) => assert!(pages().any(|q| q.id == to), "{id} : lien vers {to}"),
                                Span::Plain(t) => assert!(!t.contains(['*', '`', '#']), "{id} : « {t} »"),
                                _ => {}
                            }
                        }
                    }
                }
                assert_eq!(used.len(), IMAGES.len(), "une image embarquée ne sert à aucune page");
                let good = |b: &[u8]| image::load_from_memory(b).is_ok_and(|i| i.width() > 600);
                assert!(IMAGES.iter().all(|(n, b)| good(b[l as usize]) || panic!("{n}")));
                let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/wiki");
                let dir = if l == lang::Lang::Fr { dir } else { dir.join(l.code()) };
                let files = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path());
                let md = files.filter(|f| f.extension().is_some_and(|e| e == "md") && !f.ends_with("README.md"));
                assert_eq!(md.count(), all_pages().count(), "une page écrite manque au sommaire");
            });
        }
    }

    /// Une page traduite garde le plan, les liens et les commandes de la page française.
    #[test]
    fn pages_fideles() {
        type Shape = (Vec<(usize, usize)>, Vec<String>, Vec<String>);
        let shape = |text: &str| -> Shape {
            let list = blocks(text);
            let kind = |b: &Block| match b {
                Block::Title(_) => (0, 0),
                Block::Heading(_) => (1, 0),
                Block::Text(_) => (2, 0),
                Block::Note(_) => (3, 0),
                Block::Item(..) => (4, 0),
                Block::Table(r) => (5, r.len() * 100 + r[0].len()),
                Block::Image(..) => (6, 0),
            };
            let (mut links, mut code) = (vec![], vec![]);
            for line in text.lines() {
                for s in spans(line) {
                    match s {
                        Span::Link(_, to) => links.push(to.rsplit('/').next().unwrap().to_string()),
                        // Chemins, fichiers et options : jamais traduits.
                        // Sauf un filtre de recherche, « hote:10.0 », et la forme d'une date, « AAAA-MM-JJ »
                        Span::Code(c)
                            if !c.contains(":10.")
                                && !(c.chars().count() == 10 && c.chars().nth(4) == Some('-'))
                                && c.contains(['.', '/', '\\', '-', '_']) =>
                        {
                            // Seule la forme de date change de langue en langue.
                            code.push(c.replace("AAAAMMJJ", "YYYYMMDD"))
                        }
                        _ => {}
                    }
                }
            }
            links.sort();
            code.sort();
            (list.iter().map(kind).collect(), links, code)
        };
        for p in all_pages() {
            let want = shape(p.texts[0]);
            for l in lang::Lang::ALL {
                let got = shape(p.texts[l as usize]);
                assert_eq!(got.0, want.0, "{} ({}) : plan", p.id, l.code());
                assert_eq!(got.1, want.1, "{} ({}) : liens", p.id, l.code());
                assert_eq!(got.2, want.2, "{} ({}) : commandes", p.id, l.code());
            }
        }
    }

    /// Une fonction ajoutée à Hublot doit entrer au wiki.
    #[test]
    fn tout_est_explique() {
        for l in lang::Lang::ALL {
            lang::with(l, || explained(l));
        }
    }

    fn explained(l: lang::Lang) {
        let all: String = pages().map(|p| p.text()).collect();
        let types = hublot_core::model::ENTRY_TYPES.iter().map(|&(p, k)| hublot_core::model::type_label(p, k));
        let settings = SettingsPage::ALL.iter().map(|s| s.label());
        let status = hublot_core::EntryStatus::ALL.iter().map(|s| s.label());
        let bench = hublot_core::bench::STAGES.iter().map(|s| lang::tr(s.1));
        for label in types.chain(settings).chain(status).chain(bench).chain(crate::perf_ui::titles().map(lang::tr)) {
            let label = label.split(['(', '（']).next().unwrap().trim_end();
            assert!(all.contains(label), "« {label} » n'est pas dans le wiki ({})", l.code());
        }
    }

    /// Chaque page se dessine en large et en étroit, sans identifiant en double.
    #[test]
    fn dessin() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, hublot_core::ThemeChoice::Dark);
        let p = theme::palette(&ctx);
        let mut st = WikiState::default();
        for width in [380.0, 900.0] {
            for page in pages() {
                st.go(page.id);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 600.0));
                let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| st.ui(ui, &p));
                out.textures_delta.clear();
                let drawn = format!("{:?}", out.shapes);
                assert!(!drawn.contains("use of"), "{} : identifiant en double", page.id);
                st.query = "certificat".into();
                let mut found = ctx.run_ui(egui::RawInput::default(), |ui| st.ui(ui, &p));
                found.textures_delta.clear();
                assert!(drawn.contains(page.title.split(' ').next().unwrap()), "{} : page vide", page.id);
            }
        }
    }

    #[test]
    fn recherche() {
        let ids = |q: &str| search(q).iter().map(|(p, _)| p.id).collect::<Vec<_>>();
        assert_eq!(ids("proxmox")[0], "proxmox");
        assert!(ids("empreinte sha").contains(&"proxmox"));
        assert!(ids("resolu a nouveau").contains(&"multiping"), "sans accents");
        assert!(ids("motinexistant").is_empty());
    }
}
