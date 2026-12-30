//! Scans enregistrés et comparaison de deux scans, dans l'onglet « Scanner réseau ».
use std::path::Path;

use eframe::egui::{self, RichText};
use hublot_core::multiping::{fmt_local_date, now_unix};
use hublot_core::netscan::{self, Device};
use hublot_core::scandiff::{self, Change, Kind, SavedDevice, SavedScan};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::journal_ui::table_row;
use crate::netui::save_csv;
use crate::theme::{self, ic, Palette};

const REMOVE: &str = "\u{E738}";
const TRASH: &str = "\u{E74D}";
/// Hauteur d'une ligne de `table_row`.
const ROW_H: f32 = 28.0;
const NO_CLIENT: &str = msg!("Aucun client");

/// Scan en cours d'enregistrement.
pub struct Draft {
    client: String,
    name: String,
}

#[derive(Default)]
pub struct ScansState {
    /// Du plus récent au plus ancien.
    all: Vec<SavedScan>,
    pub open: bool,
    pub draft: Option<Draft>,
    /// Client du dernier enregistrement, proposé pour le suivant.
    last_client: String,
    /// `None` : tous les clients.
    client: Option<String>,
    before: Option<Uuid>,
    after: Option<Uuid>,
    /// Comparaison affichée, refaite seulement si le choix change.
    result: Option<(Uuid, Uuid, Vec<Change>, bool)>,
    confirm: Option<Uuid>,
    error: Option<String>,
}

impl ScansState {
    /// Deux scans fictifs du même réseau, à une semaine d'écart.
    pub fn demo(devices: &[Device]) -> Self {
        let now = now_unix();
        let scan = |when, devices| SavedScan {
            id: Uuid::new_v4(),
            client: "Lab".into(),
            name: tr!("Scan du {}", fmt_local_date(when)),
            when,
            ranges: "192.168.10.0/24".into(),
            ports: netscan::default_ports().into(),
            devices,
        };
        let new: Vec<SavedDevice> = devices.iter().map(SavedDevice::from).collect();
        let mut old = new.clone();
        old.retain(|d| d.ip.octets()[3] != 6);
        for d in &mut old {
            match d.ip.octets()[3] {
                // Le serveur web a changé d'adresse, l'AD a ouvert le bureau à distance, le NAS a fermé Telnet.
                12 => d.ip = [192, 168, 10, 112].into(),
                10 => d.open_ports.retain(|p| *p != 3389),
                20 => d.open_ports.insert(0, 23),
                _ => {}
            }
        }
        let gone =
            SavedDevice { ip: [192, 168, 10, 60].into(), name: Some("ancien-nas.lab.lan".into()), mac: None, open_ports: vec![80, 445] };
        old.push(gone);
        Self { all: vec![scan(now - 3_600, new), scan(now - 7 * 86_400, old)], ..Default::default() }
    }

    /// Relit le fichier : une autre fenêtre de Hublot a pu y écrire.
    fn read(&mut self, path: &Path) -> bool {
        match scandiff::load(path) {
            Ok(mut all) => {
                all.sort_by_key(|s| std::cmp::Reverse(s.when));
                self.all = all;
                self.error = None;
            }
            Err(e) => self.error = Some(tr!("{e}. Le fichier est laissé tel quel.", e = format_args!("{e:#}"))),
        }
        self.result = None;
        self.error.is_none()
    }

    /// Relit, modifie, écrit. En démo, tout reste en mémoire.
    fn update(&mut self, path: Option<&Path>, change: impl FnOnce(&mut Vec<SavedScan>)) -> Result<(), String> {
        if let Some(path) = path {
            if !self.read(path) {
                return Err(self.error.clone().unwrap_or_default());
            }
        }
        let mut next = self.all.clone();
        change(&mut next);
        if let Some(path) = path {
            scandiff::save(path, &next).map_err(|e| format!("{e:#}"))?;
        }
        self.all = next;
        self.result = None;
        Ok(())
    }

    fn get(&self, id: Option<Uuid>) -> Option<&SavedScan> {
        self.all.iter().find(|s| Some(s.id) == id)
    }

    fn listed(&self) -> impl Iterator<Item = &SavedScan> {
        self.all.iter().filter(|s| self.client.as_ref().is_none_or(|c| *c == s.client))
    }

    /// Choix de départ : le scan le plus récent et celui d'avant, du même client.
    fn pick(&mut self) {
        let after = self.listed().next();
        let before = after.and_then(|a| self.listed().skip(1).find(|s| s.client == a.client));
        (self.after, self.before) = (after.map(|s| s.id), before.map(|s| s.id));
    }

    fn compare(&mut self) {
        let (Some(a), Some(b)) = (self.get(self.before), self.get(self.after)) else {
            self.result = None;
            return;
        };
        if self.result.as_ref().is_none_or(|r| (r.0, r.1) != (a.id, b.id)) {
            self.result = Some((a.id, b.id, scandiff::compare(a, b), scandiff::coverage_differs(a, b)));
        }
    }

    /// Ouvre l'enregistrement d'un scan terminé à l'instant `when`.
    pub fn start_draft(&mut self, when: u64) {
        self.draft = Some(Draft { client: self.last_client.clone(), name: tr!("Scan du {}", fmt_local_date(when)) });
    }

    /// Nom, date s'il ne la dit pas déjà, et client si la liste les mélange.
    fn label(&self, s: &SavedScan) -> String {
        let date = fmt_local_date(s.when);
        let mut out = s.name.clone();
        if !out.contains(&date) {
            out.push_str(&format!(" · {date}"));
        }
        if self.client.is_none() && !s.client.is_empty() {
            out.push_str(&format!(" · {}", s.client));
        }
        out
    }
}

fn client_label(c: &str) -> &str {
    if c.is_empty() {
        hublot_core::lang::tr(NO_CLIENT)
    } else {
        c
    }
}

/// Icône, mot et couleur d'un changement : la couleur n'est jamais seule.
fn state(p: &Palette, k: &Kind) -> (String, egui::Color32) {
    let (glyph, color) = match k {
        Kind::Appeared => (ic::ADD, p.ok),
        Kind::Disappeared => (REMOVE, p.danger),
        Kind::Changed { .. } => (ic::EDIT, p.warn),
    };
    (format!("{glyph}  {}", k.label()), color)
}

/// Liste des changements ; sur deux lignes quand la page est étroite.
fn change_list(ui: &mut egui::Ui, p: &Palette, changes: &[Change]) {
    let m = p.muted;
    let wide = ui.available_width() >= 640.0;
    let head: &[(&str, f32)] = if wide {
        &[(tr!("État"), 0.14), (tr!("Adresse"), 0.16), (tr!("Nom"), 0.24), (tr!("Détail"), 0.34), (tr!("Reconnu par"), 0.12)]
    } else {
        &[(tr!("État"), 0.26), (tr!("Adresse"), 0.3), (tr!("Nom et détail"), 0.44)]
    };
    table_row(ui, p, &head.iter().map(|(t, w)| (*t, *w, m)).collect::<Vec<_>>(), true);
    let row = if wide { ROW_H } else { 2.0 * ROW_H };
    // La page défile déjà : la liste garde sa propre hauteur pour ne dessiner que le visible.
    let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 60.0).max(240.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let area = egui::ScrollArea::vertical().id_salt("scan-changes").max_height(height).auto_shrink([false, true]);
    area.show_rows(ui, row, changes.len(), |ui, range| {
        for c in &changes[range] {
            let (label, color) = state(p, &c.kind);
            let (ip, detail) = (c.ip.to_string(), c.detail());
            let name = c.name.as_deref().unwrap_or("—");
            let tip = |r: egui::Response| {
                r.on_hover_ui(|ui| {
                    ui.label(RichText::new(format!("{name} ({ip})")).strong());
                    ui.label(&detail);
                    let mac = c.mac.as_ref().map(hublot_core::icmp::fmt_mac).unwrap_or(tr!("inconnue").into());
                    ui.label(RichText::new(tr!("MAC : {mac}", mac = mac)).color(p.muted));
                });
            };
            if wide {
                let cells = [
                    (label.as_str(), 0.14, color),
                    (&ip, 0.16, p.text),
                    (name, 0.24, p.text),
                    (&detail, 0.34, p.text),
                    (c.by.label(), 0.12, m),
                ];
                tip(table_row(ui, p, &cells, false));
            } else {
                tip(table_row(ui, p, &[(&label, 0.26, color), (&ip, 0.3, p.text), (name, 0.44, p.text)], false));
                let by = tr!("par {}", c.by.label());
                tip(table_row(ui, p, &[(&by, 0.26, m), (&detail, 0.74, m)], false));
            }
        }
    });
}

impl HublotApp {
    /// Fichier des scans ; `None` en démo, où rien n'est écrit.
    fn scans_path(&self) -> Option<std::path::PathBuf> {
        (!self.demo).then(|| scandiff::path_for(&self.db_path))
    }

    /// Ouvre la comparaison des scans enregistrés.
    pub fn open_scans(&mut self) {
        self.open_scanner();
        let path = self.scans_path();
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(self.active) else { return };
        let s = &mut st.scans;
        if let Some(path) = path {
            s.read(&path);
        }
        s.open = true;
        s.client = None;
        s.pick();
    }

    /// Fenêtre « Enregistrer ce scan ».
    pub fn scan_save_modal(&mut self, ctx: &egui::Context, p: &Palette, i: usize) {
        let path = self.scans_path();
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(i) else { return };
        let Some(mut d) = st.scans.draft.take() else { return };
        // Un scan relancé entre-temps : il n'y a plus rien à enregistrer.
        let Some((ranges, ports)) = st.coverage.clone() else { return };
        let mut done = None;
        let resp = egui::Modal::new(egui::Id::unique("scan-save")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(tr!("Enregistrer ce scan")).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(trn!("{} équipement(s), à comparer plus tard avec un autre scan.", st.devices.len())).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.label(tr!("Client"));
            egui::ComboBox::from_id_salt("scan-client").selected_text(client_label(&d.client)).width(360.0).truncate().show_ui(ui, |ui| {
                ui.selectable_value(&mut d.client, String::new(), hublot_core::lang::tr(NO_CLIENT));
                for f in self.db.folder_tree() {
                    ui.selectable_value(&mut d.client, f.clone(), f);
                }
            });
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("Nom"));
            let r = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::SPACE_ML);
            let ready = !d.name.trim().is_empty();
            ui.horizontal(|ui| {
                let save = ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, ic::CHECK, tr!("Enregistrer"))).inner;
                if save.clicked() || (enter && ready) {
                    done = Some(true);
                }
                if ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked() {
                    done = Some(false);
                }
            });
        });
        if resp.should_close() {
            done.get_or_insert(false);
        }
        match done {
            None => st.scans.draft = Some(d),
            Some(false) => {}
            Some(true) => {
                let scan = SavedScan {
                    id: Uuid::new_v4(),
                    client: d.client.clone(),
                    name: d.name.trim().into(),
                    when: st.finished_at,
                    ranges,
                    ports,
                    devices: st.devices.iter().map(SavedDevice::from).collect(),
                };
                let msg = tr!("« {} » enregistré", scan.name);
                let add = |all: &mut Vec<SavedScan>| {
                    all.push(scan);
                    all.sort_by_key(|s| std::cmp::Reverse(s.when));
                };
                match st.scans.update(path.as_deref(), add) {
                    Ok(()) => {
                        st.scans.last_client = d.client;
                        self.toasts.ok(msg);
                    }
                    Err(e) => {
                        self.toasts.error(tr!("Scan non enregistré : {e}", e = e));
                        st.scans.draft = Some(d);
                    }
                }
            }
        }
    }

    /// Comparaison de deux scans, à la place du scanner.
    pub fn scans_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let path = self.scans_path();
        let Some(Tab::Scanner(st)) = self.tabs.get_mut(i) else { return };
        let s = &mut st.scans;
        ui.horizontal(|ui| {
            if theme::ghost_icon(ui, ic::BACK, tr!("Retour au scanner")).clicked() {
                s.open = false;
            }
            ui.label(RichText::new(tr!("Comparer deux scans")).heading());
        });
        ui.label(RichText::new(tr!("Ce qui est apparu, a disparu ou a changé sur un réseau entre deux scans enregistrés.")).color(p.muted));
        ui.add_space(theme::SPACE_L);
        if let Some(e) = &s.error {
            theme::error_text(ui, e);
            return;
        }
        if s.all.is_empty() {
            ui.label(RichText::new(tr!("Aucun scan enregistré. Lance un scan, puis « Enregistrer ce scan ».")).color(p.muted));
            return;
        }

        let width = (ui.available_width() - 120.0).clamp(160.0, 420.0);
        egui::Grid::new("scan-choice").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label(tr!("Client"));
            let clients: std::collections::BTreeSet<String> = s.all.iter().map(|x| x.client.clone()).collect();
            let chosen = s.client.clone();
            let shown = chosen.as_deref().map_or(tr!("Tous les clients"), client_label);
            egui::ComboBox::from_id_salt("scans-client").selected_text(shown).width(width).truncate().show_ui(ui, |ui| {
                ui.selectable_value(&mut s.client, None, tr!("Tous les clients"));
                for c in clients {
                    ui.selectable_value(&mut s.client, Some(c.clone()), client_label(&c));
                }
            });
            if s.client != chosen {
                s.pick();
            }
            ui.end_row();
            for (label, is_after) in [(tr!("Avant"), false), (tr!("Après"), true)] {
                ui.label(label);
                let mut id = if is_after { s.after } else { s.before };
                let shown = s.get(id).map_or(tr!("Choisis un scan").into(), |x| s.label(x));
                egui::ComboBox::from_id_salt(label).selected_text(shown).width(width).truncate().show_ui(ui, |ui| {
                    for x in s.listed() {
                        let tip = trn!("{} équipement(s)\n{}\nPorts : {}", x.devices.len(), x.ranges, x.ports);
                        ui.selectable_value(&mut id, Some(x.id), s.label(x)).on_hover_text(tip);
                    }
                });
                if ui.add_enabled_ui(id.is_some(), |ui| theme::ghost_icon(ui, TRASH, tr!("Supprimer ce scan"))).inner.clicked() {
                    s.confirm = id;
                }
                *(if is_after { &mut s.after } else { &mut s.before }) = id;
                ui.end_row();
            }
        });
        ui.add_space(theme::SPACE_L);

        s.compare();
        match &s.result {
            None => {
                let few = s.listed().nth(1).is_none();
                let hint = if few {
                    tr!("Il faut deux scans enregistrés pour comparer.")
                } else {
                    tr!("Choisis un scan avant et un scan après.")
                };
                ui.label(RichText::new(hint).color(p.muted));
            }
            Some((a, b, ..)) if a == b => {
                ui.label(RichText::new(tr!("C'est deux fois le même scan : choisis-en un autre.")).color(p.muted));
            }
            Some((_, _, changes, differs)) => {
                if *differs {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::icon(ic::WARNING, 14.0).color(p.warn));
                        ui.label(tr!(
                            "Ces scans n'ont pas couvert les mêmes adresses ou les mêmes ports : seule leur partie commune est comparée."
                        ));
                    });
                    ui.add_space(theme::SPACE_M);
                }
                if changes.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(ic::CHECK, 14.0).color(p.ok));
                        ui.label(tr!("Aucun changement"));
                    });
                } else {
                    let count = |f: fn(&Kind) -> bool| changes.iter().filter(|c| f(&c.kind)).count();
                    let (on, off) = (count(|k| *k == Kind::Appeared), count(|k| *k == Kind::Disappeared));
                    ui.horizontal_wrapped(|ui| {
                        if theme::icon_button(ui, ic::EXPORT, tr!("Exporter en CSV")).clicked() {
                            match save_csv("comparaison-scans.csv", scandiff::changes_csv(changes)) {
                                Some(Ok(m)) => self.toasts.ok(m),
                                Some(Err(m)) => self.toasts.error(m),
                                None => {}
                            }
                        }
                        let text = trn!("{on} apparu(s) · {off} disparu(s) · {} modifié(s)", changes.len() - on - off, on = on, off = off);
                        ui.label(RichText::new(text).color(p.muted));
                    });
                    ui.add_space(theme::SPACE_M);
                    change_list(ui, p, changes);
                }
            }
        }

        let Some(id) = s.confirm else { return };
        let Some(name) = s.get(Some(id)).map(|x| x.name.clone()) else {
            s.confirm = None;
            return;
        };
        let mut decision = None;
        let resp = egui::Modal::new(egui::Id::unique("scan-delete")).show(ui.ctx(), |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(tr!("Supprimer «\u{a0}{name}\u{a0}»\u{a0}?", name = name)).heading());
            ui.add_space(theme::SPACE_S);
            ui.label(RichText::new(tr!("Ce scan enregistré sera effacé. Cette action est définitive.")).color(p.muted));
            ui.add_space(theme::SPACE_ML);
            ui.horizontal(|ui| {
                let del =
                    egui::Button::new(RichText::new(tr!("Supprimer")).color(p.on_accent)).fill(p.danger).min_size(egui::vec2(0.0, 32.0));
                if ui.add(del).clicked() {
                    decision = Some(true);
                }
                if ui.add(egui::Button::new(tr!("Annuler")).min_size(egui::vec2(0.0, 32.0))).clicked() {
                    decision = Some(false);
                }
            });
        });
        if resp.should_close() {
            decision.get_or_insert(false);
        }
        if decision.is_some() {
            s.confirm = None;
        }
        if decision == Some(true) {
            match s.update(path.as_deref(), |all| all.retain(|x| x.id != id)) {
                Ok(()) => {
                    // Le dernier scan de ce client : le filtre n'a plus de sens.
                    if s.listed().next().is_none() {
                        s.client = None;
                    }
                    if s.before == Some(id) || s.after == Some(id) {
                        s.pick();
                    }
                    self.toasts.ok(tr!("« {name} » supprimé", name = name));
                }
                Err(e) => self.toasts.error(tr!("Scan non supprimé : {e}", e = e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(name: &str, client: &str, when: u64) -> SavedScan {
        SavedScan {
            id: Uuid::new_v4(),
            client: client.into(),
            name: name.into(),
            when,
            ranges: "10.0.0.0/24".into(),
            ports: "22".into(),
            devices: vec![],
        }
    }

    #[test]
    fn choix_de_depart_du_meme_client() {
        let mut s = ScansState { all: vec![scan("c", "A", 3), scan("b", "B", 2), scan("a", "A", 1)], ..Default::default() };
        s.pick();
        assert_eq!((s.get(s.before).unwrap().name.as_str(), s.get(s.after).unwrap().name.as_str()), ("a", "c"));
        s.client = Some("B".into());
        s.pick();
        assert_eq!((s.before, s.get(s.after).unwrap().name.as_str()), (None, "b"));
        s.compare();
        assert!(s.result.is_none());
    }

    #[test]
    fn enregistre_supprime_et_respecte_un_fichier_abime() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(scandiff::FILE);
        let (mut a, mut b) = (ScansState::default(), ScansState::default());
        a.update(Some(&path), |all| all.push(scan("a", "", 1))).unwrap();
        // Une seconde fenêtre n'efface pas le scan de la première.
        b.update(Some(&path), |all| all.push(scan("b", "", 2))).unwrap();
        assert_eq!(scandiff::load(&path).unwrap().len(), 2);
        let id = b.all.iter().find(|s| s.name == "a").unwrap().id;
        b.update(Some(&path), |all| all.retain(|s| s.id != id)).unwrap();
        assert_eq!(scandiff::load(&path).unwrap()[0].name, "b");
        std::fs::write(&path, "abîmé").unwrap();
        assert!(a.update(Some(&path), |all| all.clear()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "abîmé");
    }
}
