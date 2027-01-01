//! Journal des connexions : suivi des sessions ouvertes et onglet de consultation.
use std::collections::HashMap;
use std::time::Duration;

use eframe::egui::{self, Align2, FontId, RichText, Sense};
use hublot_core::journal::{self, Record};
use hublot_core::visits::{self, Period};
use uuid::Uuid;

use crate::app::{HublotApp, Tab};
use crate::theme::{self, ic, Palette};

pub const ROW_H: f32 = 28.0;

/// Sessions en cours : fiche → ligne du journal.
#[derive(Default)]
pub struct Live {
    open: HashMap<Uuid, Uuid>,
    failed: bool,
}

#[derive(Default)]
pub struct JournalState {
    all: Vec<Record>,
    /// Lignes affichées, après filtre.
    shown: Vec<usize>,
    folders: Vec<String>,
    folder: String,
    query: String,
    period: Period,
    /// Taille du fichier à la dernière lecture.
    seen: Option<u64>,
    dirty: bool,
}

/// Ligne de tableau : textes coupés à la largeur de leur colonne (en part de la ligne).
pub fn table_row(ui: &mut egui::Ui, p: &Palette, cells: &[(&str, f32, egui::Color32)], head: bool) -> egui::Response {
    let h = if head { 24.0 } else { ROW_H };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), if head { Sense::hover() } else { Sense::click() });
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    if !head && resp.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS as f32, p.raised);
    }
    let size = if head { 12.5 } else { 13.5 };
    let font = if head { FontId::new(size, theme::semibold()) } else { FontId::proportional(size) };
    let mut x = rect.left() + 8.0;
    for (text, share, color) in cells {
        let w = share * (rect.width() - 16.0);
        let clip = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2((w - 10.0).max(0.0), h));
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), *color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(clip.width());
        let galley = ui.painter().layout_job(job);
        let at = Align2::LEFT_CENTER.anchor_size(clip.left_center(), galley.size()).min;
        ui.painter().galley(at, galley, *color);
        x += w;
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, cells.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")));
    resp
}

impl JournalState {
    /// Journal fictif du mode démo.
    pub fn demo(db: &hublot_core::Database, now: u64) -> Self {
        let mut all = Vec::new();
        for (i, e) in db.entries.iter().cycle().take(26).enumerate() {
            let mut r = Record::new(&db.effective(e, false).entry, i % 7 == 6);
            r.windows_user = if i % 3 == 0 { "camille" } else { "sacha" }.into();
            r.start = now - 5_400 - i as u64 * 9_130;
            r.end = (i != 0 && i % 7 != 6).then_some(r.start + 260 + (i as u64 * 997) % 6_800);
            all.push(r);
        }
        let mut st = Self { all, dirty: true, ..Default::default() };
        st.index_folders();
        st
    }

    fn index_folders(&mut self) {
        let mut set = std::collections::BTreeSet::new();
        for r in &self.all {
            for (i, _) in r.folder.match_indices('/') {
                set.insert(r.folder[..i].to_string());
            }
            if !r.folder.is_empty() {
                set.insert(r.folder.clone());
            }
        }
        self.folders = set.into_iter().collect();
    }

    /// Relit le fichier s'il a grandi depuis la dernière image.
    fn refresh(&mut self, path: &std::path::Path) -> anyhow::Result<()> {
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.seen != Some(len) {
            self.seen = Some(len);
            self.all = journal::load(path)?;
            self.dirty = true;
            self.index_folders();
        }
        Ok(())
    }

    fn filter(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let q = self.query.trim().to_lowercase();
        let hit = |r: &Record| {
            let fields = [&r.name, &r.host, &r.account, &r.windows_user, &r.folder];
            q.is_empty() || fields.iter().any(|f| f.to_lowercase().contains(&q))
        };
        let now = crate::backup_ui::now_unix();
        let keep = |r: &Record| journal::in_folder(r, &self.folder) && self.period.holds(r.start, now) && hit(r);
        self.shown = self.all.iter().enumerate().filter(|(_, r)| keep(r)).map(|(i, _)| i).collect();
    }
}

/// Ouvre une page enregistrée dans le navigateur de l'utilisateur. Pas par `explorer.exe` : il coupe un chemin à ses virgules.
fn open_page(path: &std::path::Path) -> Result<(), std::io::Error> {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    // SAFETY : les textes vivent pendant l'appel. Au-delà de 32, c'est réussi.
    let done = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL) };
    if done.0 as usize > 32 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

impl HublotApp {
    /// Demande où enregistrer une page HTML, l'écrit, puis l'ouvre dans le navigateur.
    pub fn save_page(&mut self, name: &str, page: String, done: impl FnOnce(&std::path::Path) -> String) {
        let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
        let Some(to) = rfd::FileDialog::new().set_file_name(name).add_filter("HTML", &["html"]).save_file() else { return };
        match std::fs::write(&to, page) {
            Ok(()) => {
                self.toasts.ok(done(&to));
                if let Err(e) = open_page(&to) {
                    self.toasts.error(tr!("Ouverture impossible : {e}", e = e));
                }
            }
            Err(e) => self.toasts.error(tr!("Export impossible : {e}", e = e)),
        }
    }

    pub fn open_journal(&mut self) {
        let st = if self.demo { JournalState::demo(&self.db, crate::backup_ui::now_unix()) } else { JournalState::default() };
        self.open_tab(Tab::Journal(Box::new(st)));
    }

    /// Note le début et la fin des sessions intégrées, d'après leur état.
    pub fn poll_journal(&mut self, ctx: &egui::Context) {
        if self.demo {
            return;
        }
        let mut now = Vec::new();
        for t in &mut self.tabs {
            let Tab::Session(s) = t else { continue };
            if let crate::session::SessionKind::Rdp(r) = &mut s.kind {
                r.poll_hidden();
                // Un bureau masqué ne redessine rien : sa fin serait vue trop tard.
                ctx.request_repaint_after(Duration::from_secs(5));
            }
            if s.connected() {
                now.push((s.entry_id, s.record.clone()));
            }
        }
        let path = journal::path_for(&self.db_path);
        let mut result = Ok(());
        let ended: Vec<Uuid> = self.live.open.keys().copied().filter(|id| !now.iter().any(|(e, _)| e == id)).collect();
        for id in ended {
            if let Some(record) = self.live.open.remove(&id) {
                result = result.and(journal::end(&path, record));
            }
        }
        for (id, r) in now {
            if let std::collections::hash_map::Entry::Vacant(slot) = self.live.open.entry(id) {
                let r = Record { id: Uuid::new_v4(), start: crate::backup_ui::now_unix(), ..r };
                slot.insert(r.id);
                result = result.and(journal::begin(&path, &r));
            }
        }
        self.journal_result(result);
    }

    /// Fermeture de Hublot : les sessions encore ouvertes se terminent.
    pub fn close_journal(&mut self) {
        let path = journal::path_for(&self.db_path);
        for (_, id) in self.live.open.drain() {
            let _ = journal::end(&path, id);
        }
    }

    /// Un journal impossible à écrire n'empêche pas de se connecter : on le dit une fois.
    fn journal_result(&mut self, r: anyhow::Result<()>) {
        if let Err(e) = r {
            if !std::mem::replace(&mut self.live.failed, true) {
                self.toasts.error(tr!("Journal des connexions : {e}", e = format_args!("{e:#}")));
            }
        }
    }

    pub fn journal_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let path = journal::path_for(&self.db_path);
        let demo = self.demo;
        let Some(Tab::Journal(st)) = self.tabs.get_mut(i) else { return };
        let read = if demo { Ok(()) } else { st.refresh(&path) };
        ui.label(RichText::new(tr!("Journal des connexions")).heading());
        ui.add_space(theme::SPACE_S);
        ui.label(RichText::new(tr!("Qui s'est connecté, quand et combien de temps. Aucun mot de passe n'y figure.")).color(p.muted));
        ui.add_space(theme::SPACE_L);
        let (mut export, mut report) = (false, false);
        ui.horizontal_wrapped(|ui| {
            let shown = if st.folder.is_empty() { tr!("Tous les dossiers") } else { &st.folder };
            let before = st.folder.clone();
            egui::ComboBox::from_id_salt("journal-folder").selected_text(shown.to_string()).width(240.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.folder, String::new(), tr!("Tous les dossiers"));
                for f in &st.folders {
                    ui.selectable_value(&mut st.folder, f.clone(), f);
                }
            });
            let period = st.period;
            egui::ComboBox::from_id_salt("journal-period").selected_text(st.period.label()).show_ui(ui, |ui| {
                for p in Period::ALL {
                    ui.selectable_value(&mut st.period, p, p.label());
                }
            });
            st.dirty |= st.period != period;
            let search = egui::TextEdit::singleline(&mut st.query).hint_text(tr!("Nom, adresse, compte…")).desired_width(220.0);
            st.dirty |= ui.add(search).changed() | (before != st.folder);
            export = theme::icon_button(ui, ic::EXPORT, tr!("Exporter (CSV)")).on_hover_text(tr!("Les connexions affichées")).clicked();
            // Sans dossier choisi, un client lirait les connexions des autres.
            let client = !st.folder.is_empty() && !st.shown.is_empty();
            report = theme::icon_button_if(ui, client, ic::PRINT, tr!("Rapport d'intervention"))
                .on_hover_text(tr!("Une page à envoyer au client ou à imprimer : dates, durées et serveurs, sans adresse ni compte"))
                .on_disabled_hover_text(tr!("Choisis d'abord le dossier d'un client"))
                .clicked();
        });
        st.filter();
        ui.add_space(theme::SPACE_M);
        if let Err(e) = read {
            theme::error_text(ui, format!("{e:#}"));
        }
        let total: u64 = st.shown.iter().filter_map(|i| st.all[*i].seconds()).sum();
        ui.label(RichText::new(trn!("{} connexion(s), {} au total", st.shown.len(), journal::duration(total))).small().color(p.muted));
        ui.add_space(theme::SPACE_S);
        let mut open = None;
        if st.shown.is_empty() {
            ui.add_space(theme::SPACE_L);
            let empty = if st.all.is_empty() {
                tr!("Les prochaines connexions apparaîtront ici.")
            } else {
                tr!("Aucune connexion ne correspond.")
            };
            ui.label(RichText::new(empty).color(p.muted));
        } else {
            let m = p.muted;
            // Volet étroit : la date reste entière, l'utilisateur Windows passe dans l'infobulle.
            let w: [f32; 6] =
                if ui.available_width() < 700.0 { [0.24, 0.14, 0.22, 0.2, 0.2, 0.0] } else { [0.15, 0.1, 0.2, 0.2, 0.2, 0.15] };
            let shown = if w[5] > 0.0 { 6 } else { 5 };
            let head = [
                (tr!("Début"), w[0]),
                (tr!("Durée"), w[1]),
                (tr!("Connexion"), w[2]),
                (tr!("Dossier"), w[3]),
                (tr!("Compte"), w[4]),
                (tr!("Utilisateur Windows"), w[5]),
            ];
            table_row(ui, p, &head.map(|(t, w)| (t, w, m))[..shown], true);
            // La page défile déjà : le tableau garde sa propre hauteur pour ne dessiner que le visible.
            let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 60.0).max(240.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical().id_salt("journal").max_height(height).auto_shrink([false, true]).show_rows(
                ui,
                ROW_H,
                st.shown.len(),
                |ui, range| {
                    for i in &st.shown[range] {
                        let r = &st.all[*i];
                        let live = self.live.open.get(&r.entry) == Some(&r.id);
                        let (time, color) = match r.seconds() {
                            Some(s) => (journal::duration(s), p.text),
                            None if live => (tr!("en cours").into(), p.ok),
                            None => (tr!("inconnue").into(), p.muted),
                        };
                        let start = hublot_core::multiping::fmt_local_date(r.start);
                        let cells = [
                            (start.as_str(), w[0], p.text),
                            (&time, w[1], color),
                            (&r.name, w[2], p.text),
                            (&r.folder, w[3], m),
                            (&r.account, w[4], m),
                            (&r.windows_user, w[5], m),
                        ];
                        let external = if r.external { tr!(" · ouverte hors de Hublot") } else { "" };
                        let resp = table_row(ui, p, &cells[..shown], false).on_hover_text(tr!(
                            "{} {}{external}\nUtilisateur Windows : {}",
                            r.kind,
                            r.host,
                            r.windows_user,
                            external = external
                        ));
                        if resp.clicked() {
                            open = Some(r.entry);
                        }
                    }
                },
            );
        }
        if export {
            let name = if st.folder.is_empty() { "journal.csv".into() } else { format!("journal-{}.csv", st.folder.replace('/', "-")) };
            let name: String = name.chars().filter(|c| !"\\:*?\"<>|".contains(*c)).collect();
            match crate::netui::save_csv(&name, journal::to_csv(st.shown.iter().map(|i| &st.all[*i]))) {
                Some(Ok(m)) => self.toasts.ok(m),
                Some(Err(m)) => self.toasts.error(m),
                None => {}
            }
        }
        if report {
            let client = st.folder.rsplit('/').next().unwrap_or_default();
            let live = |r: &Record| self.live.open.get(&r.entry) == Some(&r.id);
            let rows: Vec<&Record> = st.shown.iter().map(|i| &st.all[*i]).collect();
            let page = visits::html(client, &rows, &live, crate::backup_ui::now_unix());
            let name = tr!("rapport-{client}.html", client = client);
            self.save_page(&name, page, |to| tr!("Rapport enregistré : {}", to.display()));
        }
        if let Some(id) = open {
            if self.db.get(id).is_some() {
                self.show_entry(id);
            } else {
                self.toasts.info(tr!("Cette fiche n'existe plus"));
            }
        }
    }
}
