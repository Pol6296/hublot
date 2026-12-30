//! Journal technique : ce qui y entre depuis l'interface, et l'onglet qui le montre.
use eframe::egui::{self, output::OutputEvent, RichText, Role};
use hublot_core::applog::{self, Level, Line};

use crate::app::{HublotApp, Tab};
use crate::journal_ui::table_row;
use crate::theme::{self, ic, Palette};

#[derive(Clone, Copy, PartialEq, Default)]
enum Show {
    #[default]
    All,
    /// Sans les clics.
    Facts,
    Problems,
}

impl Show {
    const ALL: [Show; 3] = [Show::All, Show::Facts, Show::Problems];

    fn label(self) -> &'static str {
        match self {
            Show::All => tr!("Tout"),
            Show::Facts => tr!("Sans les clics"),
            Show::Problems => tr!("Erreurs et plantages"),
        }
    }

    fn accepts(self, l: Level) -> bool {
        match self {
            Show::All => true,
            Show::Facts => l != Level::Action,
            Show::Problems => matches!(l, Level::Warn | Level::Error | Level::Crash),
        }
    }
}

#[derive(Default)]
pub struct LogState {
    all: Vec<Line>,
    /// Position des lignes affichées, la plus récente en premier.
    shown: Vec<usize>,
    show: Show,
    query: String,
    /// Taille du fichier à la dernière lecture.
    seen: Option<u64>,
    error: Option<String>,
}

impl LogState {
    fn refresh(&mut self, path: &std::path::Path) {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if self.seen == Some(size) {
            return;
        }
        self.seen = Some(size);
        match applog::load(path) {
            Ok(all) => (self.all, self.error) = (all, None),
            Err(e) => self.error = Some(format!("{e:#}")),
        }
        self.filter();
    }

    fn filter(&mut self) {
        let q = self.query.trim().to_lowercase();
        let keep = |l: &Line| self.show.accepts(l.level) && (q.is_empty() || l.text.to_lowercase().contains(&q) || l.at.contains(&q));
        self.shown = (0..self.all.len()).rev().filter(|i| keep(&self.all[*i])).collect();
    }

    fn demo() -> Self {
        let line = |at: &str, level, text: &str| Line { at: format!("2026-12-23 {at}"), level, text: text.into() };
        let all = vec![
            line("08:58:02", Level::Info, tr!("Démarrage de Hublot, processus 4120")),
            line("08:58:09", Level::Info, "Coffre ouvert"),
            line("08:58:14", Level::Action, tr!("Clic : Se connecter")),
            line("08:58:14", Level::Info, tr!("SRV-AD01 (RDP, srv-ad01.armateur.lan) : connexion demandée")),
            line("08:58:16", Level::Info, tr!("SRV-AD01 : session connectée")),
            line("09:41:30", Level::Warn, tr!("SRV-AD01 : Connexion coupée")),
            line("09:41:32", Level::Info, tr!("SRV-AD01 : session connectée")),
            line("10:05:47", Level::Error, tr!("proxmox-01 : Serveur injoignable (délai dépassé)")),
        ];
        let mut st = Self { all, ..Default::default() };
        st.filter();
        st
    }
}

/// Clics de l'image en cours, d'après le texte des boutons. Rien de ce qui est
/// tapé ni affiché dans un champ ou un texte n'est lu.
pub fn log_clicks(ctx: &egui::Context) {
    ctx.output(|o| o.events.iter().filter_map(click_text).for_each(|t| applog::action(&t)));
}

fn click_text(e: &OutputEvent) -> Option<String> {
    let OutputEvent::Clicked(w) = e else { return None };
    if !matches!(w.role, Role::Button | Role::CheckBox | Role::RadioButton | Role::ComboBox | Role::Link) {
        return None;
    }
    // Les icônes sont des caractères privés de la police de Windows.
    let label: String = w.label.as_deref()?.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect();
    let label = label.trim();
    let state = match w.selected.filter(|_| w.role == Role::CheckBox) {
        Some(true) => " (coché)",
        Some(false) => " (décoché)",
        None => "",
    };
    (!label.is_empty()).then(|| tr!("Clic : {label}{state}", label = label, state = state))
}

impl HublotApp {
    pub fn open_log(&mut self) {
        let st = if self.demo { LogState::demo() } else { LogState::default() };
        self.open_tab(Tab::Log(Box::new(st)));
    }

    pub fn log_ui(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        let path = applog::path_for(&self.db_path);
        let demo = self.demo;
        let Some(Tab::Log(st)) = self.tabs.get_mut(i) else { return };
        if !demo {
            st.refresh(&path);
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
        ui.label(RichText::new(tr!("Journal technique")).heading());
        ui.add_space(theme::SPACE_S);
        let hint = tr!("Actions, erreurs et plantages, pour comprendre un problème. Aucun mot de passe n'y figure, \
                    mais des noms et adresses de serveurs, si : relis-le avant de le transmettre.");
        ui.label(RichText::new(hint).color(p.muted));
        ui.add_space(theme::SPACE_L);
        let (mut save, mut folder) = (false, false);
        ui.horizontal_wrapped(|ui| {
            let before = st.show;
            egui::ComboBox::from_id_salt("log-show").selected_text(st.show.label()).width(180.0).show_ui(ui, |ui| {
                for s in Show::ALL {
                    ui.selectable_value(&mut st.show, s, s.label());
                }
            });
            let search = egui::TextEdit::singleline(&mut st.query).hint_text(tr!("Serveur, message…")).desired_width(200.0);
            if ui.add(search).changed() | (before != st.show) {
                st.filter();
            }
            save = theme::icon_button(ui, ic::EXPORT, tr!("Enregistrer une copie…")).on_hover_text(tr!("Les lignes affichées")).clicked();
            folder = theme::icon_button(ui, ic::FOLDER, tr!("Ouvrir le dossier")).on_hover_text(path.display().to_string()).clicked();
        });
        ui.add_space(theme::SPACE_M);
        if let Some(e) = &st.error {
            theme::error_text(ui, e);
        }
        let problems = st.all.iter().filter(|l| Show::Problems.accepts(l.level)).count();
        let count = trn!("{} ligne(s) affichée(s), {problems} problème(s) en tout", st.shown.len(), problems = problems);
        ui.label(RichText::new(count).small().color(p.muted));
        ui.add_space(theme::SPACE_S);
        let mut copy = None;
        if st.shown.is_empty() {
            ui.add_space(theme::SPACE_L);
            ui.label(RichText::new(tr!("Aucune ligne à montrer.")).color(p.muted));
        } else {
            let w = if ui.available_width() < 700.0 { [0.28, 0.18, 0.54] } else { [0.17, 0.11, 0.72] };
            let m = p.muted;
            table_row(ui, p, &[(tr!("Date"), w[0], m), (tr!("Type"), w[1], m), (tr!("Message"), w[2], m)], true);
            let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 60.0).max(200.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let list = egui::ScrollArea::vertical().id_salt("log").max_height(height).auto_shrink([false, true]);
            list.show_rows(ui, crate::journal_ui::ROW_H, st.shown.len(), |ui, range| {
                for i in &st.shown[range] {
                    let l = &st.all[*i];
                    let (kind, color) = match l.level {
                        Level::Action => (tr!("Action"), p.muted),
                        Level::Info => (tr!("Info"), p.muted),
                        Level::Warn => (tr!("Attention"), p.warn),
                        Level::Error => (tr!("Erreur"), p.danger),
                        Level::Crash => (tr!("Plantage"), p.danger),
                    };
                    let row = table_row(ui, p, &[(&l.at, w[0], m), (kind, w[1], color), (&l.text, w[2], p.text)], false);
                    if row.on_hover_text(tr!("{}\nClic : copier la ligne", l.text)).clicked() {
                        copy = Some(applog::to_text([l]));
                    }
                }
            });
        }
        if save {
            let text = applog::to_text(st.shown.iter().rev().map(|i| &st.all[*i]));
            if let Some(to) = rfd::FileDialog::new().set_file_name("hublot-journal.txt").save_file() {
                match std::fs::write(&to, text) {
                    Ok(()) => self.toasts.ok(tr!("Copie enregistrée : {}", to.display())),
                    Err(e) => self.toasts.error(tr!("Copie impossible : {e}", e = e)),
                }
            }
        }
        if folder && !demo {
            let mut arg = std::ffi::OsString::from("/select,");
            arg.push(&path);
            if let Err(e) = std::process::Command::new("explorer.exe").arg(arg).spawn() {
                self.toasts.error(tr!("Dossier impossible à ouvrir : {e}", e = e));
            }
        }
        if let Some(text) = copy {
            self.ctx.copy_text(text.trim_end().into());
            self.toasts.info(tr!("Ligne copiée"));
        }
    }
}

/// Avant toute fenêtre : ouvre le journal et y note les plantages.
/// Renvoie `true` si le Hublot précédent ne s'est pas arrêté normalement.
pub fn start(db_path: &std::path::Path) -> bool {
    let abrupt = applog::init(&applog::path_for(db_path), env!("CARGO_PKG_VERSION")).unwrap_or(false);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        applog::crash(&format!("fil « {} » : {info}", thread.name().unwrap_or("sans nom")));
        default(info);
    }));
    native::watch();
    crate::awake::watch_shutdown();
    abrupt
}

/// Plantages hors de Rust : composants Windows, pilote graphique, WebView2.
mod native {
    use std::ffi::c_void;

    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *const Record,
        address: *const c_void,
    }

    #[repr(C)]
    struct Pointers {
        record: *const Record,
        context: *const c_void,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<unsafe extern "system" fn(*const Pointers) -> i32>) -> *mut c_void;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }

    pub fn watch() {
        unsafe { SetUnhandledExceptionFilter(Some(on_crash)) };
    }

    unsafe extern "system" fn on_crash(p: *const Pointers) -> i32 {
        const FROM_ADDRESS_NO_COUNT: u32 = 0x4 | 0x2;
        if let Some(r) = unsafe { p.as_ref().and_then(|p| p.record.as_ref()) } {
            let mut module = std::ptr::null_mut();
            let mut name = [0u16; 260];
            let n = unsafe {
                GetModuleHandleExW(FROM_ADDRESS_NO_COUNT, r.address, &mut module);
                GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32)
            };
            let file = String::from_utf16_lossy(&name[..n as usize]);
            // Sans module, Windows donnerait à tort le nom de l'exe.
            let file = if module.is_null() { "une zone sans DLL (déchargée ?)" } else { file.rsplit('\\').next().unwrap_or_default() };
            let offset = (r.address as usize).wrapping_sub(module as usize);
            hublot_core::applog::crash(&format!("erreur Windows 0x{:08X} dans {file}+0x{offset:X}", r.code));
        }
        // Windows poursuit : fenêtre d'erreur et rapport habituels.
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seul_le_texte_des_boutons_est_lu() {
        let clicked = |w| click_text(&OutputEvent::Clicked(w));
        let icon = format!("{}Se connecter", ic::PLAY);
        assert_eq!(clicked(egui::WidgetInfo::labeled(Role::Button, true, icon)).as_deref(), Some("Clic : Se connecter"));
        let check = egui::WidgetInfo::selected(Role::CheckBox, true, true, "Allumées");
        assert_eq!(clicked(check).as_deref(), Some("Clic : Allumées (coché)"));
        // Un champ de mot de passe, ou un texte affiché comme le mot de passe généré.
        assert_eq!(clicked(egui::WidgetInfo::text_edit(true, "a", "S3cret!", "")), None);
        assert_eq!(clicked(egui::WidgetInfo::labeled(Role::Label, true, "S3cret!")), None);
        assert_eq!(clicked(egui::WidgetInfo::labeled(Role::Button, true, ic::PLAY)), None);
    }

    /// Lancé dans un autre processus par `plantages_notes` : ouvre le journal puis plante.
    #[test]
    #[ignore = "plante exprès"]
    fn enfant_qui_plante() {
        let Ok(dir) = std::env::var("HUBLOT_TEST_CRASH") else { return };
        start(&std::path::Path::new(&dir).join("data.json"));
        let _ = std::thread::Builder::new().name("essai".into()).spawn(|| panic!("panique token=S3cret!")).unwrap().join();
        if std::env::var_os("HUBLOT_TEST_UNLOADED").is_some() {
            // SAFETY : aucune, le plantage est voulu : rien n'est jamais chargé à cette adresse.
            unsafe { std::mem::transmute::<usize, extern "C" fn()>(0x1000)() };
        }
        unsafe { std::ptr::null_mut::<u8>().write_volatile(1) };
    }

    /// Le fil d'un pilote retiré de la mémoire ne doit pas passer pour une faute de `hublot.exe`.
    #[test]
    fn plantage_hors_de_toute_dll() {
        let dir = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "log_ui::tests::enfant_qui_plante"])
            .env("HUBLOT_TEST_CRASH", dir.path())
            .env("HUBLOT_TEST_UNLOADED", "1")
            .output()
            .unwrap();
        assert!(!child.status.success());
        let last = applog::load(&applog::path_for(&dir.path().join("data.json"))).unwrap().pop().unwrap();
        assert_eq!(
            (last.level, last.text.as_str()),
            (Level::Crash, "erreur Windows 0xC0000005 dans une zone sans DLL (déchargée ?)+0x1000")
        );
    }

    #[test]
    fn plantages_notes() {
        let dir = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "log_ui::tests::enfant_qui_plante"])
            .env("HUBLOT_TEST_CRASH", dir.path())
            .output()
            .unwrap();
        assert!(!child.status.success());
        let path = applog::path_for(&dir.path().join("data.json"));
        let crashes: Vec<_> = applog::load(&path).unwrap().into_iter().filter(|l| l.level == Level::Crash).map(|l| l.text).collect();
        assert_eq!(crashes.len(), 2, "{crashes:?}");
        assert!(
            crashes[0].contains("fil « essai »") && crashes[0].contains("log_ui.rs") && crashes[0].contains("panique token=***"),
            "{crashes:?}"
        );
        assert!(crashes[1].starts_with("erreur Windows 0xC0000005 dans hublot-"), "{crashes:?}");
    }
}
