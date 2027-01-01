//! Mode discret : pendant un partage d'écran, un bandeau couvre les noms de clients et de serveurs, les
//! adresses et les contacts, partout où Hublot les écrit. Un bureau RDP, VNC ou une page web ne sont pas
//! du texte de Hublot : ils restent visibles.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use eframe::egui::{self, epaint::TextShape, Color32, Rect, Shape};
use hublot_core::lang;
use hublot_core::removal::Removed;
use hublot_core::{Database, Protocol};

use crate::app::HublotApp;
use crate::theme;

/// Noms de dossiers courants, écrits aussi dans les menus : ils ne désignent personne. La liste est courte
/// exprès : un client peut s'appeler comme n'importe quel autre mot.
const COMMON: [&str; 8] = ["Clients", "Client", "Serveurs", "Serveur", "Réseau", "Connexions", "Fichiers", "Sauvegardes"];

/// Textes dont la recherche est gardée d'une image à l'autre.
const KEPT: usize = 20_000;

#[derive(Default)]
struct State {
    on: bool,
    /// Empreinte du carnet dont viennent les mots.
    stamp: u64,
    /// Par première lettre. Vrai : fin d'un nom de machine, ce qui précède est couvert aussi.
    words: HashMap<char, Vec<(Vec<char>, bool)>>,
    /// Plages à couvrir, en caractères, par empreinte de texte.
    seen: HashMap<u64, Arc<[Range<usize>]>>,
}

#[derive(Clone, Default)]
pub struct Discreet(Arc<Mutex<State>>);

/// Une lettre pour une lettre, pour que les positions restent celles du texte affiché.
fn lower(text: &str) -> Vec<char> {
    text.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

fn hash(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

/// Nom de machine contenu dans une adresse de fiche.
fn machine(host: &str) -> &str {
    let rest = host.split_once("://").map_or(host, |(_, r)| r);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let rest = rest.rsplit('@').next().unwrap_or(rest);
    match rest.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') && port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => rest,
    }
}

/// Ce qui désigne un client ou un serveur dans le carnet, et les domaines de ses machines.
/// `deleted` : une suppression encore annulable est nommée dans sa notification.
fn words(db: &Database, deleted: Option<&Removed>) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut words, mut domains) = (BTreeSet::new(), BTreeSet::new());
    let mut add = |t: &str| {
        let t = t.trim();
        if t.chars().count() > 1 {
            words.insert(t.to_string());
        }
    };
    let mut domain = |t: &str| {
        if t.contains('.') && t.parse::<Ipv4Addr>().is_err() {
            domains.insert(t.to_string());
        }
    };
    let gone = deleted.map_or(&[][..], |d| &d.entries);
    for e in db.entries.iter().chain(gone) {
        add(&e.name);
        add(&e.tab_title);
        add(&e.domain);
        if !matches!(e.protocol, Protocol::Serial) {
            let host = machine(&e.host);
            add(host);
            if host.parse::<Ipv4Addr>().is_err() {
                domain(host.split_once('.').map_or("", |(_, d)| d));
            }
        }
        // « ACME\camille » et « camille@acme.lan » nomment le client.
        if let Some((d, _)) = e.username.split_once('\\') {
            add(d);
        }
        domain(e.username.rsplit_once('@').map_or("", |(_, d)| d));
    }
    for folder in db.folder_tree().into_iter().chain(deleted.and_then(|d| d.folder.clone())) {
        add(folder.rsplit('/').next().unwrap_or(&folder));
    }
    for m in db.folders.values() {
        add(&m.defaults.domain);
        add(&m.client.contract);
        for c in &m.client.contacts {
            [&c.name, &c.phone, &c.email].into_iter().for_each(|t| add(t));
        }
    }
    for c in &db.credentials {
        add(&c.name);
        add(&c.domain);
    }
    for g in &db.groups {
        add(&g.name);
    }
    (words, domains)
}

/// Adresses IP écrites dans un texte.
fn addresses(text: &[char], out: &mut Vec<Range<usize>>) {
    let part = |c: char| c.is_ascii_hexdigit() || c == '.' || c == ':';
    let mut i = 0;
    while i < text.len() {
        if !part(text[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < text.len() && part(text[i]) {
            i += 1;
        }
        let token: String = text[start..i].iter().collect();
        // « 10.0.0.1:443 » et « 10.0.0.1. » en fin de phrase.
        let v4 = token.split(':').next().unwrap_or_default().trim_end_matches('.');
        if v4.parse::<Ipv4Addr>().is_ok() {
            out.push(start..start + v4.chars().count());
        } else if token.contains("::") || token.matches(':').count() == 7 {
            let v6 = token.trim_end_matches('.');
            if v6.parse::<Ipv6Addr>().is_ok() {
                out.push(start..start + v6.chars().count());
            }
        }
    }
}

impl State {
    /// Plages à couvrir dans un texte, en caractères.
    fn find(&self, text: &str) -> Vec<Range<usize>> {
        let t = lower(text);
        let mut out = vec![];
        addresses(&t, &mut out);
        let word_char = |i: Option<usize>| i.and_then(|i| t.get(i)).is_some_and(|c| c.is_alphanumeric());
        let host_char = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '@');
        for (at, c) in t.iter().enumerate().filter(|(at, _)| !word_char(at.checked_sub(1))) {
            for (w, domain) in self.words.get(c).into_iter().flatten() {
                let end = at + w.len();
                if t[at..].starts_with(w) && !word_char(Some(end)) {
                    let before = if *domain { t[..at].iter().rev().take_while(|c| host_char(**c)).count() } else { 0 };
                    out.push(at - before..end);
                }
            }
        }
        out
    }

    fn ranges(&mut self, text: &str) -> Arc<[Range<usize>]> {
        let key = hash(text);
        if let Some(r) = self.seen.get(&key) {
            return r.clone();
        }
        if self.seen.len() >= KEPT {
            self.seen.clear();
        }
        let found: Arc<[Range<usize>]> = self.find(text).into();
        self.seen.insert(key, found.clone());
        found
    }

    /// Couvre les mots d'une forme déjà dessinée.
    fn cover(&mut self, shape: &mut Shape, color: Color32) {
        match shape {
            Shape::Vec(v) => v.iter_mut().for_each(|s| self.cover(s, color)),
            Shape::Text(t) => {
                let ranges = self.ranges(t.galley.text());
                if ranges.is_empty() {
                    return;
                }
                if t.angle != 0.0 {
                    *shape = Shape::Noop;
                    return;
                }
                let bars = bars(t, &ranges).into_iter().map(|r| Shape::rect_filled(r, 2.0, color));
                let all: Vec<Shape> = std::iter::once(Shape::Text(t.clone())).chain(bars).collect();
                *shape = Shape::Vec(all);
            }
            _ => {}
        }
    }
}

/// Rectangles qui couvrent ces caractères, un par ligne.
fn bars(t: &TextShape, ranges: &[Range<usize>]) -> Vec<Rect> {
    let mut out = vec![];
    let mut first = 0;
    for row in &t.galley.rows {
        let origin = t.pos.to_vec2() + row.pos.to_vec2();
        for r in ranges {
            let (a, b) = (r.start.max(first) - first, r.end.max(first) - first);
            let hidden = row.glyphs.get(a.min(row.glyphs.len())..b.min(row.glyphs.len())).unwrap_or_default();
            if let Some(zone) = hidden.iter().map(|g| g.font_rect()).reduce(|x, y| x.union(y)) {
                out.push(zone.translate(origin).expand(1.0));
            }
        }
        first += row.glyphs.len() + usize::from(row.ends_with_newline);
    }
    out
}

impl Discreet {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn on(&self) -> bool {
        self.lock().on
    }

    /// Même texte, sans ce que le mode discret cache : pour une notification de Windows.
    pub fn mask(&self, text: &str) -> String {
        let s = self.lock();
        if !s.on {
            return text.into();
        }
        let hidden = s.find(text);
        let mut out = String::new();
        for (i, c) in text.chars().enumerate() {
            if !hidden.iter().any(|r| r.contains(&i)) {
                out.push(c);
            } else if !out.ends_with('•') {
                out.push_str("•••");
            }
        }
        out
    }

    /// Relit les noms du carnet s'il a changé.
    fn follow(&self, db: &Database, deleted: Option<&Removed>) {
        let mut s = self.lock();
        if !s.on {
            return;
        }
        let found = words(db, deleted);
        let stamp = hash(&found);
        if stamp != s.stamp {
            let here = |t: &str| lang::current().table().get(t).map(|t| t.to_string());
            let common: HashSet<Vec<char>> =
                COMMON.iter().flat_map(|t| [Some(t.to_string()), here(t)]).flatten().map(|t| lower(&t)).collect();
            s.words.clear();
            let all = found.0.iter().map(|w| (lower(w), false)).chain(found.1.iter().map(|w| (lower(w), true)));
            for (w, domain) in all.filter(|(w, _)| !common.contains(w)) {
                s.words.entry(w[0]).or_default().push((w, domain));
            }
            s.stamp = stamp;
            s.seen.clear();
        }
    }
}

impl egui::Plugin for Discreet {
    fn debug_name(&self) -> &'static str {
        "mode discret"
    }

    fn output_hook(&mut self, ctx: &egui::Context, out: &mut egui::FullOutput) {
        let mut s = self.lock();
        if s.on {
            let color = theme::palette(ctx).muted.to_opaque();
            out.shapes.iter_mut().for_each(|c| s.cover(&mut c.shape, color));
        }
    }
}

impl HublotApp {
    pub fn toggle_discreet(&mut self) {
        let on = !self.discreet.on();
        self.ctx.add_plugin(self.discreet.clone());
        self.discreet.lock().on = on;
        self.follow_discreet();
        self.toasts.info(if on {
            tr!("Mode discret : noms de clients, de serveurs et adresses cachés")
        } else {
            tr!("Mode discret coupé")
        });
    }

    /// Avant le premier texte de chaque image : un nom tout juste saisi est caché aussi.
    pub fn follow_discreet(&self) {
        self.discreet.follow(&self.db, self.deleted.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::Entry;

    fn state() -> State {
        let mut db = Database::default();
        for (name, folder, host) in [
            ("SRV-AD01", "Clients/Menuiserie Dupont", "srv-ad01.dupont.lan"),
            ("IT", "Clients/Menuiserie Dupont", "https://admin:x@10.0.0.1:8006/#v1"),
            ("Écran", "Clients/Été", "10.9.8.7"),
            ("Accueil", "Clients/Terminal", "10.9.8.6"),
        ] {
            db.upsert(Entry { folder: folder.into(), host: host.into(), ..Entry::new(name, Protocol::Web) });
        }
        let d = Discreet::default();
        d.lock().on = true;
        d.follow(&db, None);
        let s = std::mem::take(&mut *d.lock());
        s
    }

    fn hidden(text: &str) -> String {
        let d = Discreet(Arc::new(Mutex::new(state())));
        d.mask(text)
    }

    #[test]
    fn noms_et_adresses_caches() {
        for (text, want) in [
            ("srv-ad01 ne répond pas", "••• ne répond pas"),
            ("Clients › Menuiserie Dupont", "Clients › •••"),
            ("pc-12.dupont.lan (192.168.1.20)", "••• (•••)"),
            ("ssh://10.9.8.7:22", "ssh://•••:22"),
            ("ÉCRAN et été", "••• et •••"),
            ("camille@dupont.lan", "•••"),
            // Un client peut porter un mot que Hublot écrit ailleurs.
            ("Terminal › Accueil", "••• › •••"),
            ("2001:db8::1 et fe80::1", "••• et •••"),
            // Un mot ne cache pas ceux qui le contiennent, ni une heure, ni une version.
            ("édition, WIT, 12:30:45, 0.21.0, 100 %", "édition, WIT, 12:30:45, 0.21.0, 100 %"),
            ("", ""),
        ] {
            assert_eq!(hidden(text), want);
        }
    }

    /// Chaque nom dessiné est entièrement sous un bandeau, même coupé en deux lignes ou par « … ».
    #[test]
    fn bandeaux_sur_le_texte_dessine() {
        let ctx = egui::Context::default();
        let mut s = state();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_max_width(90.0);
            ui.label("le serveur Menuiserie Dupont\net SRV-AD01");
            ui.add(egui::Label::new("Menuiserie Dupont et fils").truncate());
            ui.label("rien à cacher");
        });
        let (mut covered, mut free) = (0, 0);
        for c in &mut out.shapes {
            let Shape::Text(t) = &c.shape else { continue };
            let t = t.clone();
            s.cover(&mut c.shape, Color32::RED);
            let bars: Vec<Rect> = match &c.shape {
                Shape::Vec(v) => v.iter().filter_map(|s| if let Shape::Rect(r) = s { Some(r.rect) } else { None }).collect(),
                _ => vec![],
            };
            for row in &t.galley.rows {
                let text: String = row.glyphs.iter().map(|g| g.chr).collect();
                for (word, want) in [("Menuiserie", true), ("SRV-AD01", true), ("serveur", false), ("cacher", false)] {
                    let Some(at) = text.find(word).map(|b| text[..b].chars().count()) else { continue };
                    for g in &row.glyphs[at..at + word.len()] {
                        let r = g.logical_rect().translate(t.pos.to_vec2() + row.pos.to_vec2());
                        assert_eq!(bars.iter().any(|b| b.contains_rect(r.shrink(0.5))), want, "{word}");
                    }
                    *if want { &mut covered } else { &mut free } += 1;
                }
            }
        }
        out.textures_delta.clear();
        assert!(covered == 3 && free >= 1, "{covered} {free}");
    }

    /// La notification « … supprimée » nomme ce qui vient de quitter le carnet.
    #[test]
    fn nom_supprime_encore_cache() {
        let mut db = Database::default();
        db.upsert(Entry { folder: "Clients/Dupont".into(), ..Entry::new("SRV-AD01", Protocol::Rdp) });
        let gone = db.take_folder("Clients/Dupont");
        let d = Discreet::default();
        d.lock().on = true;
        d.follow(&db, Some(&gone));
        assert_eq!(d.mask("Dossier « Clients/Dupont » supprimé : SRV-AD01"), "Dossier « Clients/••• » supprimé : •••");
    }

    /// Carnet de 2 000 fiches : une nouvelle image ne coûte presque rien.
    #[test]
    fn recherche_gardee_d_une_image_a_l_autre() {
        let mut s = state();
        let a = s.ranges("SRV-AD01 ne répond pas");
        assert!(Arc::ptr_eq(&a, &s.ranges("SRV-AD01 ne répond pas")));
    }
}
