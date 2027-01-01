//! Passe en revue chaque écran, sans fenêtre : éléments cliquables qui se chevauchent,
//! textes superposés ou coupés, fenêtres qui sortent de l'écran.
use eframe::egui::{self, Rect, Shape};
use hublot_core::lang::{self, Lang};
use hublot_core::SidebarStyle;

use crate::app::HublotApp;
use crate::capture::Args;
use crate::settings_ui::SettingsPage;
use crate::theme::ic;

const DIALOGS: [&str; 86] = [
    "client",
    "anciens",
    "performances",
    "discret",
    "colonne",
    "openvpn",
    "maj",
    "maj-cours",
    "maj-echec",
    "maj-installee",
    "tableau",
    "panne",
    "sans-colonne",
    "diagnostic",
    "chiffrer",
    "verrouille",
    "volet-outils",
    "veeam",
    "veeam-historique",
    "veeam-depots",
    "veeam-confirmer",
    "wiki-veeam",
    "wiki-nas",
    "coffre",
    "bitwarden",
    "accueil",
    "migration",
    "rdm-chiffre",
    "rdm-etranger",
    "rdm-coupe",
    "rdm-fichier",
    "rdm-sans",
    "rdm-clair",
    "rdm-etape3",
    "rdm-rappel",
    "rdm-import",
    "rdm-apercu",
    "rdm-bilan",
    "rdm-refus",
    "rdm-pret",
    "rdm-sans-rdm",
    "rdm-sans-powershell",
    "rdm-vieux-powershell",
    "rdm-sans-module",
    "rdm-arret",
    "rdm-fini",
    "compte",
    "regrouper",
    "restaurer",
    "groupee",
    "dossier",
    "journal",
    "scans",
    "technique",
    "reconnexion",
    "vpn",
    "bilan",
    "groupe",
    "supprimer",
    "reprise",
    "copies",
    "hello",
    "telnet",
    "serie",
    "sante",
    "keepass",
    "hyperv",
    "hyperv-fiches",
    "hyperv-snapshots",
    "plusieurs",
    "plusieurs-apercu",
    "supprimer-dossier",
    "renommer",
    "hyper",
    "hyper-fiches",
    "hyper-snapshots",
    "wiki",
    "wiki-ssh",
    "wiki-web",
    "wiki-reglages",
    "versions",
    "reseau",
    "reseau-modifier",
    "reseau-confirmer",
    "reseau-supprimer",
    "reseau-resultat",
];

/// Ce qu'on clique après l'ouverture : début du texte, et bouton droit ou non.
type Clicks = Vec<(&'static str, bool)>;

/// Écrans atteints en cliquant : menus, sous-onglets, autres outils.
fn clicked_screens() -> Vec<(String, Args, Clicks)> {
    let demo = || Args { demo: true, ..Default::default() };
    let mut v: Vec<(String, Args, Clicks)> = vec![
        ("menu principal".into(), demo(), vec![(ic::MENU, false)]),
        ("menu disposition".into(), demo(), vec![(ic::MENU, false), ("Disposition", false)]),
        ("notes par le menu".into(), demo(), vec![(ic::MENU, false), ("Notes de version", false)]),
        ("menu nouvelle".into(), demo(), vec![("+  Nouvelle", false)]),
        ("menu fiche".into(), demo(), vec![("pare-feu", true)]),
        ("menu dossier".into(), demo(), vec![("Clients", true)]),
        ("menu dossier plein".into(), demo(), vec![("Infra", true)]),
        ("icônes et logos".into(), Args { edit: Some("SRV-AD01".into()), ..demo() }, vec![("Interface", false)]),
        ("menu déplacer".into(), demo(), vec![("pare-feu", true), ("Déplacer vers", false)]),
    ];
    for t in ["Ping", "Traceroute", "DNS", "Wake-on-LAN", "Sous-réseau", "Profils réseau", "Mot de passe"] {
        v.push((format!("outil {t}"), Args { tools: true, ..demo() }, vec![(t, false)]));
    }
    for t in ["Affichage", "Ressources locales", "Programmes", "Expérience", "Authentification", "RD Gateway", "Avancé"] {
        v.push((format!("options RDP {t}"), Args { edit: Some("SRV-AD01".into()), ..demo() }, vec![(t, false)]));
    }
    v
}

fn click(app: &mut HublotApp, size: egui::Vec2, text: &'static str, right: bool) {
    let text = lang::tr(text);
    let mut found = vec![];
    for s in &frame(app, size, vec![]).shapes {
        let mut v = vec![];
        texts(&s.shape, &mut v);
        // Un texte caché par le défilement laisserait le clic tomber sur ce qui est dessiné à sa place.
        found.extend(v.into_iter().filter(|(r, _)| s.clip_rect.contains(r.center())));
    }
    // Les icônes placées devant le texte ne comptent pas.
    let plain = |t: &str| t.trim_start_matches(|c: char| ('\u{e000}'..'\u{f8ff}').contains(&c) || c == ' ').to_string();
    let hit = found.iter().rev().find(|(_, t)| t.starts_with(text) || plain(t).starts_with(text));
    // Sous la ligne de défilement d'une petite fenêtre : vérifié dans la grande.
    let Some((r, _)) = hit.filter(|(r, _)| Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(*r)) else { return };
    let (pos, button) = (r.center(), if right { egui::PointerButton::Secondary } else { egui::PointerButton::Primary });
    let press = |pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
    frame(app, size, vec![egui::Event::PointerMoved(pos)]);
    frame(app, size, vec![press(true)]);
    frame(app, size, vec![press(false)]);
}

fn frame(app: &mut HublotApp, size: egui::Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
    let ctx = app.ctx.clone();
    let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
    let time = ctx.input(|i| i.time) + 0.2;
    let mut input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, focused: true, ..Default::default() };
    // `HUBLOT_TEST_SCALE=1.5` : comme Windows à 150 %.
    let scale = std::env::var("HUBLOT_TEST_SCALE").ok().and_then(|f| f.parse().ok());
    input.viewports.entry(input.viewport_id).or_default().native_pixels_per_point = scale;
    let mut out = ctx.run_ui(input, |ui| app.draw(ui));
    out.textures_delta.clear();
    out
}

fn screens() -> Vec<(String, Args)> {
    let demo = || Args { demo: true, ..Default::default() };
    let mut v = vec![
        ("fiche".to_string(), demo()),
        ("outils".into(), Args { tools: true, ..demo() }),
        ("multiping".into(), Args { multiping: true, ..demo() }),
        ("scanner".into(), Args { scanner: true, ..demo() }),
        ("palette".into(), Args { palette: Some("srv".into()), ..demo() }),
        ("dossier-apparence".into(), Args { look: true, ..demo() }),
    ];
    v.extend(DIALOGS.map(|d| (format!("dialogue {d}"), Args { dialog: Some(d.into()), ..demo() })));
    for style in [SidebarStyle::Compact, SidebarStyle::Confort] {
        v.push((format!("colonne {}", style.label()), Args { sidebar: Some(style), dialog: Some("colonne".into()), ..demo() }));
    }
    v.extend(SettingsPage::ALL.map(|p| (format!("réglages {}", p.label()), Args { settings: true, page: Some(p), ..demo() })));
    for name in [
        "SRV-AD01",
        "pare-feu",
        "proxmox-01",
        "SRV-EXCH",
        "poste-labo",
        "Bureau RDS",
        "VPN Chantier Naval",
        "Commutateur atelier",
        "Hyper-V Atelier",
        "Console SW-ARUBA-01",
    ] {
        v.push((format!("éditeur {name}"), Args { edit: Some(name.into()), ..demo() }));
        v.push((format!("éditeur {name} interface"), Args { edit: Some(name.into()), look: true, ..demo() }));
    }
    v
}

/// Noms bien plus longs que ceux de la démo, comme dans un vrai carnet.
fn long_names(app: &mut HublotApp) {
    for e in &mut app.db.entries {
        e.name = format!("{} - serveur de production du site principal de Dunkerque", e.name);
        if !e.host.is_empty() {
            e.host = format!("{}.sous-domaine-tres-long.exemple-de-client.lan", e.host);
        }
        e.username = format!("{}.prenom-nom-compose@exemple-de-client.lan", e.username);
        e.tags = (1..12).map(|i| format!("étiquette-{i}")).collect();
    }
}

/// Vrai si cette forme cache entièrement `zone`.
fn covers(shape: &Shape, clip: Rect, zone: Rect) -> bool {
    match shape {
        Shape::Rect(r) => r.fill.a() > 200 && r.rect.intersect(clip).contains_rect(zone),
        Shape::Vec(v) => v.iter().any(|s| covers(s, clip, zone)),
        _ => false,
    }
}

/// Lignes de texte dessinées, une par une : un paragraphe peut commencer au milieu d'une ligne.
fn texts(shape: &Shape, out: &mut Vec<(Rect, String)>) {
    match shape {
        Shape::Text(t) => {
            for row in &t.galley.rows {
                let text = row.text();
                if !text.trim().is_empty() {
                    let r = row.visuals.mesh_bounds.translate(t.pos.to_vec2() + row.pos.to_vec2());
                    out.push((r, text.chars().take(40).collect()));
                }
            }
        }
        Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
        _ => {}
    }
}

/// Le premier et le dernier onglet d'une barre qui défile sont coupés, c'est voulu.
fn tab_bar(clip: Rect) -> bool {
    clip.height() <= 26.0
}

/// Les barres de défilement flottent au-dessus du contenu, c'est voulu.
fn scroll_bar(w: &egui::WidgetRect) -> bool {
    w.sense.senses_drag() && w.rect.width().min(w.rect.height()) <= 12.0
}

fn check(app: &mut HublotApp, size: egui::Vec2) -> Vec<String> {
    let ctx = app.ctx.clone();
    let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
    let mut out = frame(app, size, vec![]);
    for _ in 0..4 {
        out = frame(app, size, vec![]);
    }
    let mut found = vec![];
    // Textes : (ordre de dessin, zone visible, texte entier, contenu).
    let mut shown: Vec<(usize, Rect, Rect, String)> = vec![];
    for (i, s) in out.shapes.iter().enumerate() {
        let mut v = vec![];
        texts(&s.shape, &mut v);
        for (full, text) in v {
            let clip = s.clip_rect.intersect(screen);
            let seen = full.intersect(clip);
            if !seen.is_positive() {
                continue;
            }
            if !tab_bar(clip) && (full.right() > clip.right() + 2.0 || full.left() < clip.left() - 2.0) {
                found.push(format!("coupé : « {text} » {full:?} dans {clip:?}"));
            }
            shown.push((i, seen, full, text));
        }
    }
    for (a, (i, ra, _, ta)) in shown.iter().enumerate() {
        for (j, rb, _, tb) in &shown[a + 1..] {
            let both = ra.shrink(1.5).intersect(rb.shrink(1.5));
            if !both.is_positive() || both.area() < 6.0 {
                continue;
            }
            let hidden = out.shapes[*i..*j].iter().any(|s| covers(&s.shape, s.clip_rect, both));
            if !hidden {
                found.push(format!("superposés : « {ta} » et « {tb} » en {both:?}"));
            }
        }
    }
    ctx.viewport(|v| {
        for (layer, widgets) in v.prev_pass.widgets.layers() {
            // Le fond d'un menu ou d'une fenêtre capte les clics sans être un bouton.
            let button =
                |w: &egui::WidgetRect| w.sense.senses_click() && (w.sense.is_focusable() || layer.order == egui::Order::Background);
            let click: Vec<_> =
                widgets.iter().filter(|w| w.enabled && button(w) && w.interact_rect.is_positive() && !scroll_bar(w)).collect();
            for (a, x) in click.iter().enumerate() {
                for y in &click[a + 1..] {
                    let (rx, ry) = (x.interact_rect, y.interact_rect);
                    let both = rx.intersect(ry);
                    let nested = rx.expand(1.0).contains_rect(ry) || ry.expand(1.0).contains_rect(rx);
                    if both.width() > 2.0 && both.height() > 2.0 && !nested {
                        found.push(format!("cliquables : {rx:?} et {ry:?} ({:?})", layer.order));
                    }
                }
            }
        }
    });
    ctx.memory(|m| {
        for layer in m.areas().visible_layer_ids() {
            if let Some(r) = m.area_rect(layer.id).filter(|r| r.is_positive() && !screen.expand(1.0).contains_rect(*r)) {
                found.push(format!("sort de l'écran : {r:?} ({:?})", layer.order));
            }
        }
    });
    found
}

fn audit(size: egui::Vec2, long: bool) -> Vec<String> {
    let mut report = vec![];
    let plain = screens().into_iter().map(|(n, a)| (n, a, vec![]));
    let tabs = ("vingt onglets".to_string(), Args { demo: true, ..Default::default() }, vec![]);
    for (name, args, clicks) in plain.chain(clicked_screens()).chain([tabs]) {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = HublotApp::load(&ctx, args);
        // Sans attendre les vraies mesures : la barre du bas est déjà pleine.
        app.sysmon = crate::sysmon::SysMon::fixed();
        // Une notification à moitié apparue laisserait voir le texte dessous.
        app.db.settings.perf.no_animations = true;
        if long {
            long_names(&mut app);
        }
        if name == "vingt onglets" {
            for id in app.db.entries.iter().map(|e| e.id).collect::<Vec<_>>() {
                app.open_tab(crate::app::Tab::Entry(id));
            }
        }
        for (text, right) in clicks {
            click(&mut app, size, text, right);
        }
        let mode = if long { " noms longs" } else { "" };
        // Le tableau du scanner défile de côté : ce qui dépasse à droite s'atteint.
        let slides = |f: &String| name == "scanner" && f.starts_with("coupé");
        report
            .extend(check(&mut app, size).into_iter().filter(|f| !slides(f)).map(|f| format!("{}x{}{mode} {name} : {f}", size.x, size.y)));
    }
    report
}

#[test]
fn aucun_chevauchement() {
    // Les fenêtres très hautes montrent aussi ce qui demande de défiler.
    let sizes = [(760.0, 440.0), (760.0, 2400.0), (1180.0, 740.0), (1180.0, 2400.0), (1900.0, 1000.0)].map(|(w, h)| egui::vec2(w, h));
    let report: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = sizes.iter().flat_map(|&size| [false, true].map(|long| s.spawn(move || audit(size, long)))).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(report.is_empty(), "{} défauts\n{}", report.len(), report.join("\n"));
}

/// Les langues traduites, ou celle de `HUBLOT_TEST_LANG` seulement, pour aller vite pendant une traduction.
fn others() -> impl Iterator<Item = Lang> {
    let only = std::env::var("HUBLOT_TEST_LANG").ok().and_then(|c| Lang::from_code(&c));
    Lang::ALL.into_iter().filter(move |l| *l != Lang::Fr && only.is_none_or(|o| o == *l))
}

/// Textes affichés en français alors qu'une autre langue est choisie. Les noms du carnet de démonstration ne comptent pas.
fn french_left(l: Lang) -> Vec<String> {
    const COMMON: [&str; 24] = [
        "le", "la", "les", "des", "du", "une", "est", "sont", "pour", "avec", "sans", "dans", "sur", "ton", "tes", "ce", "cette", "aucun",
        "aucune", "fiche", "fiches", "coffre", "dossier", "presse",
    ];
    let demo: std::collections::HashSet<&str> = include_str!("demo.rs").split(|c: char| !c.is_alphanumeric()).collect();
    let db = crate::demo::database();
    let names: std::collections::HashSet<&str> = db
        .entries
        .iter()
        .flat_map(|e| e.folder.split('/').chain([e.name.as_str()]))
        .chain(db.settings.ssh_commands.iter().map(|c| c.name.as_str()))
        .collect();
    // « Programme » est aussi un mot allemand : une traduction n'est pas un reste.
    let written: std::collections::HashSet<&str> = l.table().values().copied().collect();
    let latin = !matches!(l, Lang::Ru | Lang::Ja | Lang::Zh);
    // Mots français qui existent aussi dans la langue choisie.
    let also: &[&str] = match l {
        Lang::Es => &["la", "les", "una", "tes", "sobre", "sur", "sin"],
        Lang::Pt => &["la", "tes", "sur"],
        Lang::De => &["des", "la"],
        _ => &["la", "sur"],
    };
    let mut found = std::collections::BTreeSet::new();
    for (name, args, clicks) in screens().into_iter().map(|(n, a)| (n, a, vec![])).chain(clicked_screens()) {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut app = HublotApp::load(&ctx, args);
        app.sysmon = crate::sysmon::SysMon::fixed();
        let size = egui::vec2(1180.0, 2400.0);
        clicks.into_iter().for_each(|(text, right)| click(&mut app, size, text, right));
        frame(&mut app, size, vec![]);
        let mut shown = vec![];
        frame(&mut app, size, vec![]).shapes.iter().for_each(|s| whole_texts(&s.shape, &mut shown));
        for t in shown {
            let words = || t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !demo.contains(w));
            let table = lang::tr(&t) != t && !names.contains(t.as_str()) && !written.contains(t.as_str());
            let accent = |w: &str| w.contains(['à', 'è', 'ê', 'ù', 'œ']) && (latin && l != Lang::Pt || !latin);
            let common = |w: &str| COMMON.contains(&w) && !also.contains(&w);
            // Le journal technique reste en français.
            let log = name == "dialogue technique" && t == "Coffre ouvert";
            if !log && table || words().any(|w| accent(w) || common(w)) {
                found.insert(format!("{} {name} : « {t} »", l.code()));
            }
        }
    }
    found.into_iter().collect()
}

fn whole_texts(shape: &Shape, out: &mut Vec<String>) {
    match shape {
        Shape::Text(t) => out.push(t.galley.text().to_string()),
        Shape::Vec(v) => v.iter().for_each(|s| whole_texts(s, out)),
        _ => {}
    }
}

#[test]
fn rien_ne_reste_en_francais() {
    let left: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = others().map(|l| s.spawn(move || lang::with(l, || french_left(l)))).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(left.is_empty(), "{} textes\n{}", left.len(), left.join("\n"));
}

/// Les textes plus longs de l'allemand ou du russe, et les signes du japonais, tiennent aussi.
#[test]
fn aucun_chevauchement_traduit() {
    let sizes = [egui::vec2(760.0, 440.0), egui::vec2(1180.0, 2400.0)];
    let report: Vec<String> = std::thread::scope(|s| {
        let langs = others();
        let run = |l: Lang, size| {
            move || lang::with(l, || audit(size, false)).into_iter().map(|f| format!("{} {f}", l.code())).collect::<Vec<_>>()
        };
        let runs: Vec<_> = langs.flat_map(|l| sizes.map(|size| s.spawn(run(l, size)))).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    assert!(report.is_empty(), "{} défauts\n{}", report.len(), report.join("\n"));
}

/// Un lecteur d'écran doit pouvoir nommer chaque bouton : une icône seule n'est pas un nom.
#[test]
fn boutons_nommes() {
    use egui::accesskit::Role;
    let size = egui::vec2(1180.0, 2400.0);
    let all: Vec<_> = screens().into_iter().map(|(n, a)| (n, a, vec![])).chain(clicked_screens()).collect();
    let mut found: Vec<String> = std::thread::scope(|s| {
        let look = |(name, args, clicks): (String, Args, Clicks)| {
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            ctx.enable_accesskit();
            let mut app = HublotApp::load(&ctx, args);
            app.sysmon = crate::sysmon::SysMon::fixed();
            clicks.iter().for_each(|(text, right)| click(&mut app, size, text, *right));
            frame(&mut app, size, vec![]);
            let tree = frame(&mut app, size, vec![]).platform_output.accesskit_update.expect("arbre d'accessibilité");
            let nodes = tree.nodes.iter().map(|(_, n)| n);
            let buttons = nodes.filter(|n| matches!(n.role(), Role::Button | Role::CheckBox | Role::RadioButton | Role::Link));
            let mute = buttons.filter(|n| !n.label().is_some_and(|l| l.chars().any(char::is_alphanumeric)));
            mute.map(|n| format!("{name} : {:?} « {} » en {:?}", n.role(), n.label().unwrap_or_default().escape_unicode(), n.bounds()))
                .collect::<Vec<_>>()
        };
        let parts: Vec<Vec<_>> =
            all.chunks(all.len().div_ceil(6)).map(|c| c.iter().map(|(n, a, k)| (n.clone(), a.clone(), k.clone())).collect()).collect();
        let runs: Vec<_> = parts.into_iter().map(|part| s.spawn(move || part.into_iter().flat_map(look).collect::<Vec<_>>())).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    found.dedup();
    assert!(found.is_empty(), "{} boutons sans nom\n{}", found.len(), found.join("\n"));
}

/// Barre d'onglets pleine : l'onglet qui vient de s'ouvrir doit être visible en entier.
#[test]
fn onglet_ouvert_visible() {
    let size = egui::vec2(760.0, 440.0);
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let mut app = HublotApp::load(&ctx, Args { demo: true, ..Default::default() });
    let ids: Vec<_> = app.db.entries.iter().map(|e| e.id).collect();
    for id in ids.iter().chain(&ids[..2]) {
        app.show_entry(*id);
        for _ in 0..4 {
            frame(&mut app, size, vec![]);
        }
        let name: String = app.db.get(*id).unwrap().name.chars().take(12).collect();
        let seen = frame(&mut app, size, vec![]).shapes.iter().any(|s| {
            let mut v = vec![];
            texts(&s.shape, &mut v);
            tab_bar(s.clip_rect)
                && s.clip_rect.left() > 100.0
                && v.iter().any(|(r, t)| t.contains(&name) && s.clip_rect.expand(1.0).contains_rect(*r))
        });
        assert!(seen, "onglet « {name} » hors de l'écran");
    }
}

/// Un texte à chasse fixe (hôte, IP) doit être à la même hauteur que le texte voisin.
#[test]
fn chasse_fixe_alignee() {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let middle = |font: egui::FontId| {
        let g = ctx.fonts_mut(|f| f.layout_no_wrap("H".into(), font, egui::Color32::WHITE));
        g.rows[0].visuals.mesh_bounds.center().y - g.size().y / 2.0
    };
    let mut out = ctx.run_ui(Default::default(), |_| {});
    out.textures_delta.clear();
    let (ui, mono) = (middle(egui::FontId::proportional(14.0)), middle(egui::FontId::monospace(13.0)));
    assert!((ui - mono).abs() <= 0.6, "texte {ui}, chasse fixe {mono}");
}
