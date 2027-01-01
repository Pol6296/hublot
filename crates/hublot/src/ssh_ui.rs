//! Onglet SSH : questions de connexion (clé d'hôte, mot de passe), terminal et
//! volet de fichiers SFTP sur la même connexion.
use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use hublot_core::session_end::End;
use hublot_core::ssh::{self, FileCmd, Question, RemoteFile, Status, Target};
use hublot_core::SavedCommand;
use zeroize::Zeroizing;

use crate::term_embed::Terminal;
use crate::theme::{self, ic, Palette};

const UPLOAD: &str = "\u{E898}";
const NEW_FOLDER: &str = "\u{E8F4}";

pub struct SshHost {
    target: Target,
    term: Terminal,
    answer: Zeroizing<String>,
    /// Le terminal a servi : on le garde à l'écran après la fin.
    opened: bool,
    files_open: bool,
    files_asked: bool,
    path: String,
    /// Dossier affiché à la dernière image, pour garder le champ de chemin à jour.
    shown_path: String,
    edit: Option<Edit>,
    confirm: Option<(String, Vec<FileCmd>)>,
    /// Fichiers déposés dont il reste à confirmer le dossier, et nombre de dossiers laissés de côté.
    dropped: Option<(Vec<PathBuf>, usize)>,
}

enum Edit {
    Mkdir(String),
    Rename(String, String),
}

/// Formulaire centré dans la zone de session.
pub fn centered(ui: &mut egui::Ui, rect: egui::Rect, add: impl FnOnce(&mut egui::Ui)) {
    let w = rect.width().min(460.0);
    let area = egui::Rect::from_center_size(rect.center(), egui::vec2(w, rect.height())).shrink(theme::SPACE_L);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.add_space(area.height() * 0.22);
    add(&mut child);
}

/// Champ de mot de passe ; `true` quand on valide.
pub fn secret_form(ui: &mut egui::Ui, value: &mut Zeroizing<String>, echo: bool, label: &str) -> bool {
    let r = ui.add(egui::TextEdit::singleline(&mut **value).password(!echo).desired_width(f32::INFINITY));
    // Avant de reprendre le focus : `lost_focus` regarde le focus du moment, pas celui de l'ajout.
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if ui.memory(|m| m.focused().is_none()) {
        r.request_focus();
    }
    ui.add_space(theme::SPACE_M);
    theme::primary_button(ui, ic::PLAY, label).clicked() || enter
}

pub fn human_size(n: u64) -> String {
    let text = match n {
        0..=1023 => format!("{n} {}", tr!("o")),
        1024..=1_048_575 => format!("{:.1} {}", n as f64 / 1024.0, tr!("Kio")),
        1_048_576..=1_073_741_823 => format!("{:.1} {}", n as f64 / 1_048_576.0, tr!("Mio")),
        _ => format!("{:.2} {}", n as f64 / 1_073_741_824.0, tr!("Gio")),
    };
    hublot_core::lang::decimal(text)
}

/// Question d'une connexion SSH ; rend `Some(true)` quand on répond, `Some(false)` quand on annule.
pub fn question_form(ui: &mut egui::Ui, rect: egui::Rect, p: &Palette, q: &Question, answer: &mut Zeroizing<String>) -> Option<bool> {
    let (mut ok, mut cancel) = (false, false);
    centered(ui, rect, |ui| match q {
        Question::HostKey { host, algorithm, fingerprint, other_known } => {
            ui.label(RichText::new(tr!("Première connexion à ce serveur")).heading());
            ui.add_space(theme::SPACE_M);
            ui.label(tr!("{host} présente cette empreinte ({algorithm}) :", host = host, algorithm = algorithm));
            ui.add_space(theme::SPACE_S);
            ui.add(egui::Label::new(RichText::new(fingerprint).monospace()).wrap());
            ui.add_space(theme::SPACE_S);
            if *other_known {
                ui.label(
                    RichText::new(tr!("Attention : une clé d'un autre type est déjà connue pour ce serveur. Vérifie avant d'accepter."))
                        .color(p.warn),
                );
            }
            ui.label(
                RichText::new(tr!("Compare-la à celle du serveur si tu peux. Ton mot de passe n'a pas encore été envoyé.")).color(p.muted),
            );
            ui.add_space(theme::SPACE_L);
            ui.horizontal(|ui| {
                ok = theme::primary_button(ui, ic::CHECK, tr!("Faire confiance et continuer")).clicked();
                cancel = ui.button(tr!("Annuler")).clicked();
            });
        }
        Question::User { host } => {
            ui.label(RichText::new(tr!("Utilisateur sur {}", host)).heading());
            ui.add_space(theme::SPACE_M);
            ok = secret_form(ui, answer, true, tr!("Continuer"));
            cancel = ui.button(tr!("Annuler")).clicked();
        }
        Question::Secret { host, prompt, echo, retry } => {
            // Texte choisi par le serveur : on rappelle qui le demande.
            ui.label(RichText::new(prompt.trim().trim_end_matches(':')).heading());
            ui.label(RichText::new(tr!("Demandé par {}", host)).color(p.muted));
            ui.add_space(theme::SPACE_M);
            if *retry {
                ui.label(RichText::new(tr!("Refusé par le serveur. Réessaie.")).color(p.danger));
                ui.add_space(theme::SPACE_S);
            }
            ok = secret_form(ui, answer, *echo, tr!("Se connecter"));
            cancel = ui.button(tr!("Annuler")).clicked();
        }
    });
    (ok || cancel).then_some(ok)
}

/// Demandé depuis la barre du terminal.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SshAction {
    /// Régler les commandes enregistrées.
    Commands,
    /// Envoyer une commande à plusieurs serveurs.
    Broadcast,
}

impl SshHost {
    pub fn new(ctx: &egui::Context, target: Target) -> Self {
        Self {
            term: Terminal::ssh(ctx, target.clone()),
            target,
            answer: Default::default(),
            opened: false,
            files_open: false,
            files_asked: false,
            path: String::new(),
            shown_path: String::new(),
            edit: None,
            confirm: None,
            dropped: None,
        }
    }

    fn client(&self) -> &ssh::SshClient {
        self.term.client().expect("terminal SSH")
    }

    pub fn ended(&self) -> bool {
        self.end().is_some()
    }

    /// Pourquoi la session est finie.
    pub fn end(&self) -> Option<End> {
        match self.client().status() {
            Status::Connecting | Status::Ready => None,
            Status::Closed => Some(End::ByUser),
            Status::Lost(m) => Some(End::Network(m)),
            Status::Ended(m) | Status::Failed(m) => Some(End::Other(m)),
        }
    }

    /// Un transfert ou une opération SFTP était en cours.
    pub fn busy(&self) -> bool {
        self.client().files().busy
    }

    /// La capture d'écran attend la fin de la connexion (ou une question).
    pub fn connecting(&self) -> bool {
        self.client().status() == Status::Connecting && self.client().question().is_none()
    }

    pub fn show_files(&mut self) {
        self.files_open = true;
    }

    /// Connectée, terminal ouvert.
    pub fn ready(&self) -> bool {
        self.client().status() == Status::Ready
    }

    pub fn reconnect(&mut self, ctx: &egui::Context) {
        let open = self.files_open;
        *self = Self::new(ctx, self.target.clone());
        self.files_open = open;
    }

    /// `user@hôte`, pour nommer la session.
    pub fn who(&self) -> String {
        let who = if self.target.user.is_empty() { String::new() } else { format!("{}@", self.target.user) };
        format!("{who}{}", self.target.host)
    }

    pub fn write(&self, keys: Vec<u8>) {
        self.client().write(keys);
    }

    /// `commands` : commandes enregistrées, un clic les exécute.
    pub fn ui(&mut self, ui: &mut egui::Ui, commands: &[SavedCommand]) -> Option<SshAction> {
        let mut action = None;
        let p = theme::palette(ui.ctx());
        let status = self.client().status();
        self.opened |= status == Status::Ready;
        let mut reconnect = false;
        egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(12, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut who = format!("{}:{}", self.who(), self.target.port);
                if let Some(v) = &self.target.via {
                    who += &tr!(" par {}", v.host);
                }
                ui.label(RichText::new(who).monospace().size(12.0).color(p.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let b = egui::Button::selectable(self.files_open, tr!("Fichiers"));
                    if ui
                        .add_enabled(status == Status::Ready, b)
                        .on_hover_text(tr!("Parcourir et transférer des fichiers (SFTP)"))
                        .clicked()
                    {
                        self.files_open = !self.files_open;
                    }
                    if let (true, Some(end)) = (self.opened, self.end()) {
                        reconnect = ui.button(tr!("Reconnecter")).clicked();
                        let (why, color) = match end {
                            End::ByUser => (tr!("Session terminée").into(), p.muted),
                            End::Network(m) | End::Other(m) => (m, p.warn),
                        };
                        ui.add(egui::Label::new(RichText::new(&why).color(color)).truncate()).on_hover_text(why);
                    }
                    action = saved_commands(ui, status == Status::Ready, commands, |keys| self.client().write(keys)).or(action.take());
                });
            });
        });
        let rect = ui.available_rect_before_wrap();
        if let Some(q) = self.client().question() {
            if let Some(ok) = question_form(ui, rect, &p, &q, &mut self.answer) {
                let answer = std::mem::take(&mut self.answer);
                if let (Some(ask), true) = (self.client().take_ask(), ok) {
                    ask.answer(answer);
                }
            }
        } else {
            match &status {
                Status::Connecting => centered(ui, rect, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(tr!("Connexion à {}…", self.target.host)).color(p.muted));
                    });
                }),
                Status::Lost(e) | Status::Failed(e) if !self.opened => centered(ui, rect, |ui| {
                    ui.label(RichText::new(tr!("Connexion impossible")).heading());
                    ui.add_space(theme::SPACE_M);
                    theme::error_text(ui, e);
                    ui.add_space(theme::SPACE_L);
                    reconnect |= theme::primary_button(ui, ic::REFRESH, tr!("Reconnecter")).clicked();
                }),
                _ => {
                    let split = self.files_open && status == Status::Ready;
                    let files_w = if split { (rect.width() * 0.45).clamp(280.0_f32.min(rect.width()), 620.0) } else { 0.0 };
                    let term_rect = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x - files_w, rect.max.y));
                    if term_rect.width() > 40.0 {
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(term_rect));
                        self.term.ui(&mut child);
                    }
                    if status == Status::Ready {
                        let files = egui::Rect::from_min_max(egui::pos2(term_rect.max.x, rect.min.y), rect.max);
                        self.take_drop(ui, rect, split.then_some(files));
                    }
                    if split {
                        let area = egui::Rect::from_min_max(egui::pos2(term_rect.max.x, rect.min.y), rect.max);
                        ui.painter().rect_filled(area, 0.0, p.bg);
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(theme::SPACE_ML)));
                        child.set_clip_rect(area.intersect(ui.clip_rect()));
                        self.files_ui(&mut child, &p);
                    }
                }
            }
        }
        ui.allocate_rect(rect, egui::Sense::hover());
        if reconnect {
            let ctx = ui.ctx().clone();
            self.reconnect(&ctx);
        }
        action
    }

    fn files_ui(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if !self.files_asked {
            self.files_asked = true;
            self.client().file(FileCmd::List(String::new()));
        }
        let f = self.client().files();
        if f.path != self.shown_path {
            self.shown_path = f.path.clone();
            self.path = f.path.clone();
        }
        let mut cmds: Vec<FileCmd> = Vec::new();
        ui.horizontal(|ui| {
            if theme::ghost_icon(ui, ic::UP, tr!("Dossier parent")).clicked() {
                cmds.push(FileCmd::List(ssh::parent(&f.path)));
            }
            if theme::ghost_icon(ui, ic::REFRESH, tr!("Actualiser")).clicked() {
                cmds.push(FileCmd::List(f.path.clone()));
            }
            if theme::ghost_icon(ui, NEW_FOLDER, tr!("Nouveau dossier")).clicked() {
                self.edit = Some(Edit::Mkdir(String::new()));
            }
            if theme::ghost_icon(ui, UPLOAD, tr!("Envoyer des fichiers…")).clicked() {
                self.pick_upload(&f, &mut cmds);
            }
            let r = ui.add(egui::TextEdit::singleline(&mut self.path).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                cmds.push(FileCmd::List(self.path.clone()));
            }
        });
        self.edit_ui(ui, &f.path, &mut cmds);
        self.drop_ui(ui, p, &f, &mut cmds);
        if let Some((text, _)) = &self.confirm {
            ui.label(RichText::new(text).color(p.warn));
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr!("Confirmer")).color(p.danger)).clicked() {
                    cmds.extend(self.confirm.take().map(|(_, c)| c).unwrap_or_default());
                } else if ui.button(tr!("Annuler")).clicked() {
                    self.confirm = None;
                }
            });
        }
        if let Some(t) = &f.transfer {
            let frac = if t.total == 0 { 1.0 } else { t.done as f32 / t.total as f32 };
            ui.horizontal(|ui| {
                if theme::ghost_icon(ui, ic::CLOSE, tr!("Annuler le transfert")).clicked() {
                    self.client().cancel_transfer();
                }
                let verb = if t.upload { tr!("Envoi") } else { tr!("Réception") };
                ui.add(egui::ProgressBar::new(frac).text(tr!("{verb} de {} · {}", t.name, human_size(t.done), verb = verb)));
            });
        } else if let Some(e) = &f.error {
            theme::error_text(ui, e);
        } else if let Some(i) = &f.info {
            ui.label(RichText::new(i).color(p.muted));
        } else if f.busy {
            ui.label(RichText::new(tr!("Lecture…")).color(p.muted));
        }
        ui.add_space(theme::SPACE_S);
        if f.entries.is_empty() && !f.busy && f.error.is_none() {
            ui.label(RichText::new(tr!("Dossier vide.")).color(p.muted));
        }
        let row_h = 26.0;
        egui::ScrollArea::vertical().id_salt("sftp").auto_shrink([false, false]).show_rows(ui, row_h, f.entries.len(), |ui, range| {
            for e in &f.entries[range] {
                self.row(ui, p, &f.path, e, row_h, &mut cmds);
            }
        });
        for c in cmds {
            self.client().file(c);
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, p: &Palette, dir: &str, e: &RemoteFile, h: f32, cmds: &mut Vec<FileCmd>) {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h - ui.spacing().item_spacing.y), egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect(rect, CornerRadius::same(4), p.raised, Stroke::NONE, egui::StrokeKind::Inside);
        }
        let mid = rect.center().y;
        let font = egui::FontId::proportional(13.5);
        let (glyph, color) = if e.dir { (ic::FOLDER, p.accent) } else { ("\u{E8A5}", p.muted) };
        ui.painter().text(
            egui::pos2(rect.min.x + 6.0, mid),
            egui::Align2::LEFT_CENTER,
            glyph,
            egui::FontId::new(13.0, egui::FontFamily::Name("icons".into())),
            color,
        );
        let when = e.modified.map(hublot_core::multiping::fmt_local_date).unwrap_or_default();
        let info = if e.dir { when } else { format!("{}   {when}", human_size(e.size)) };
        let right = ui.painter().text(
            egui::pos2(rect.max.x - 6.0, mid),
            egui::Align2::RIGHT_CENTER,
            info,
            egui::FontId::proportional(12.0),
            p.muted,
        );
        let name = if e.link { tr!("{} (lien)", e.name) } else { e.name.clone() };
        let clip = egui::Rect::from_min_max(rect.min, egui::pos2(right.min.x - 8.0, rect.max.y)).intersect(ui.clip_rect());
        ui.painter().with_clip_rect(clip).text(egui::pos2(rect.min.x + 28.0, mid), egui::Align2::LEFT_CENTER, name, font, p.text);
        let path = ssh::join(dir, &e.name);
        if resp.double_clicked() {
            if e.dir {
                cmds.push(FileCmd::List(path.clone()));
            } else {
                download(&path, &e.name, cmds);
            }
        }
        resp.context_menu(|ui| {
            if e.dir {
                if ui.button(tr!("Ouvrir")).clicked() {
                    cmds.push(FileCmd::List(path.clone()));
                    ui.close();
                }
            } else if ui.button(tr!("Télécharger…")).clicked() {
                download(&path, &e.name, cmds);
                ui.close();
            }
            if ui.button(tr!("Renommer")).clicked() {
                self.edit = Some(Edit::Rename(e.name.clone(), e.name.clone()));
                ui.close();
            }
            if ui.button(tr!("Copier le chemin")).clicked() {
                ui.ctx().copy_text(path.clone());
                ui.close();
            }
            ui.separator();
            if ui.button(RichText::new(tr!("Supprimer…")).color(p.danger)).clicked() {
                // Un lien se supprime comme un fichier, jamais sa cible.
                let cmd = FileCmd::Delete { path: path.clone(), dir: e.dir && !e.link };
                self.confirm = Some((tr!("Supprimer définitivement « {} » du serveur ?", e.name), vec![cmd]));
                ui.close();
            }
        });
    }

    fn edit_ui(&mut self, ui: &mut egui::Ui, dir: &str, cmds: &mut Vec<FileCmd>) {
        let Some(edit) = self.edit.as_mut() else { return };
        let (label, value) = match edit {
            Edit::Mkdir(v) => (tr!("Nouveau dossier"), v),
            Edit::Rename(_, v) => (tr!("Nouveau nom"), v),
        };
        let (mut ok, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.label(label);
            let r = ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
            ok = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ok |= ui.button("OK").clicked();
            cancel = ui.button(tr!("Annuler")).clicked();
        });
        let valid = !value.trim().is_empty() && !value.contains('/');
        if ok && valid {
            cmds.push(match self.edit.take() {
                Some(Edit::Rename(from, to)) => FileCmd::Rename { from: ssh::join(dir, &from), to: ssh::join(dir, to.trim()) },
                Some(Edit::Mkdir(n)) => FileCmd::Mkdir(ssh::join(dir, n.trim())),
                None => return,
            });
        } else if cancel {
            self.edit = None;
        }
    }

    fn pick_upload(&mut self, f: &ssh::Files, cmds: &mut Vec<FileCmd>) {
        if let Some(paths) = rfd::FileDialog::new().set_title(tr!("Envoyer vers le serveur")).pick_files() {
            self.upload(paths, f, cmds);
        }
    }

    /// Fichiers glissés depuis l'Explorateur. Sur le volet des fichiers, ils partent dans le dossier affiché ;
    /// sur le terminal, le volet s'ouvre et demande où les envoyer.
    fn take_drop(&mut self, ui: &egui::Ui, rect: egui::Rect, files: Option<egui::Rect>) {
        let (over, arrived) = ui.input(|i| (!i.raw.hovered_files.is_empty(), !i.raw.dropped_files.is_empty()));
        if !over && !arrived {
            return;
        }
        // Windows ne donne pas la souris à egui pendant ce glissement.
        let Some(at) = crate::cursor::position(ui.ctx()).filter(|at| rect.contains(*at)) else { return };
        if arrived {
            let paths = ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files)).iter().map(|f| f.path().to_path_buf()).collect();
            self.receive(paths, files.is_some_and(|f| f.contains(at)));
            return;
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        let p = theme::palette(ui.ctx());
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with("depot")));
        let zone = files.filter(|f| f.contains(at)).unwrap_or(rect).shrink(4.0);
        painter.rect(zone, CornerRadius::same(8), p.accent.gamma_multiply(0.15), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
        let text = tr!("Déposer pour envoyer vers {}", self.target.host);
        let galley = painter.layout(text, egui::FontId::proportional(16.0), p.text, (zone.width() - 48.0).max(40.0));
        let bubble = egui::Rect::from_center_size(zone.center(), galley.size() + egui::vec2(24.0, 16.0));
        painter.rect(bubble, CornerRadius::same(8), p.surface, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        painter.galley(bubble.shrink2(egui::vec2(12.0, 8.0)).min, galley, p.text);
    }

    fn receive(&mut self, paths: Vec<PathBuf>, in_files: bool) {
        let (dirs, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.is_dir());
        let f = self.client().files();
        if in_files && dirs.is_empty() && !f.path.is_empty() && !f.busy && f.error.is_none() && self.confirm.is_none() {
            let mut cmds = vec![];
            self.upload(files, &f, &mut cmds);
            cmds.into_iter().for_each(|c| self.client().file(c));
        } else if !files.is_empty() || !dirs.is_empty() {
            self.files_open = true;
            self.dropped = Some((files, dirs.len()));
        }
    }

    /// Demande où envoyer les fichiers déposés : le dossier affiché, que l'on peut changer avant de répondre.
    fn drop_ui(&mut self, ui: &mut egui::Ui, p: &Palette, f: &ssh::Files, cmds: &mut Vec<FileCmd>) {
        let Some((files, dirs)) = &self.dropped else { return };
        if *dirs > 0 {
            ui.label(RichText::new(trn!("{} dossier(s) laissé(s) de côté : seuls les fichiers s'envoient.", *dirs)).color(p.warn));
        }
        let (mut send, mut cancel) = (false, false);
        if !files.is_empty() {
            ui.label(tr!("Envoyer {} dans {} ?", trn!("{} fichier(s)", files.len()), if f.path.is_empty() { "…" } else { &f.path }));
        }
        ui.horizontal(|ui| {
            if files.is_empty() {
                cancel = ui.button("OK").clicked();
                return;
            }
            let ready = !f.busy && f.error.is_none() && !f.path.is_empty() && self.confirm.is_none();
            send = ui.add_enabled(ready, egui::Button::new(tr!("Envoyer ici"))).clicked();
            cancel = ui.button(tr!("Annuler")).clicked();
        });
        if send || cancel {
            let files = self.dropped.take().map(|(files, _)| files).unwrap_or_default();
            if send {
                self.upload(files, f, cmds);
            }
        }
    }

    fn upload(&mut self, paths: Vec<PathBuf>, f: &ssh::Files, cmds: &mut Vec<FileCmd>) {
        let mut replaced = Vec::new();
        let mut up = Vec::new();
        for local in paths {
            let Some(name) = local.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if f.entries.iter().any(|e| e.name == name) {
                replaced.push(name.clone());
            }
            up.push(FileCmd::Upload { local, remote: ssh::join(&f.path, &name) });
        }
        if replaced.is_empty() {
            cmds.extend(up);
        } else {
            self.confirm = Some((tr!("Remplacer sur le serveur : {} ?", replaced.join(", ")), up));
        }
    }
}

fn download(remote: &str, name: &str, cmds: &mut Vec<FileCmd>) {
    if let Some(local) = rfd::FileDialog::new().set_title(tr!("Enregistrer sous")).set_file_name(ssh::local_name(name)).save_file() {
        cmds.push(FileCmd::Download { remote: remote.to_string(), local });
    }
}

/// Droite de la barre d'un terminal : envoi groupé et commandes enregistrées, un clic en exécute une.
pub fn saved_commands(ui: &mut egui::Ui, ready: bool, commands: &[SavedCommand], send: impl Fn(Vec<u8>)) -> Option<SshAction> {
    let mut action = None;
    let group = ui.add_enabled_ui(ready, |ui| theme::ghost_icon(ui, ic::LAYERS, tr!("Envoyer une commande à plusieurs serveurs")));
    if group.inner.clicked() {
        action = Some(SshAction::Broadcast);
    }
    if theme::ghost_icon(ui, ic::ADD, tr!("Ajouter ou modifier les commandes enregistrées")).clicked() {
        action = Some(SshAction::Commands);
    }
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add_space(theme::SPACE_M);
        egui::ScrollArea::horizontal().id_salt("ssh-commands").show(ui, |ui| {
            for (i, c) in commands.iter().enumerate().filter(|(_, c)| !c.keys().is_empty()) {
                let label = if c.name.trim().is_empty() { &c.command } else { &c.name };
                let label: String = label.trim().chars().take(24).collect();
                let b = ui.push_id(i, |ui| ui.add_enabled(ready, egui::Button::new(label))).inner;
                if b.on_hover_text(&c.command).clicked() {
                    // Sans nom, le bouton montre la commande : elle n'entre pas au journal technique.
                    ui.output_mut(|o| o.events.clear());
                    crate::session::want_keyboard(ui.ctx());
                    let name = if c.name.trim().is_empty() { tr!("sans nom") } else { c.name.trim() };
                    hublot_core::applog::action(&format!("Commande enregistrée : {name}"));
                    send(c.keys());
                }
            }
        });
    });
    action
}

#[cfg(test)]
mod tests {
    #[test]
    fn tailles_lisibles() {
        assert_eq!(super::human_size(512), "512 o");
        assert_eq!(super::human_size(1536), "1,5 Kio");
        assert_eq!(super::human_size(5 * 1024 * 1024), "5,0 Mio");
    }

    /// Des fichiers déposés ne remplacent rien et ne partent nulle part sans réponse.
    #[test]
    fn fichiers_deposes_sur_le_terminal() {
        use hublot_core::ssh::{FileCmd, Files, RemoteFile, Target};
        let dir = tempfile::tempdir().unwrap();
        let (new, old) = (dir.path().join("neuf.txt"), dir.path().join("present.txt"));
        [&new, &old].into_iter().for_each(|f| std::fs::write(f, "x").unwrap());
        let known_hosts = dir.path().join("known_hosts");
        let target = Target { known_hosts, keys: vec![], ..Target::new("127.77.21.1", 9, "essai", None) };
        let mut host = super::SshHost::new(&eframe::egui::Context::default(), target);
        host.receive(vec![], true);
        assert!(!host.files_open && host.dropped.is_none());
        // Dossier distant pas encore lu : la question est posée, même lâchés sur le volet.
        host.receive(vec![new.clone(), dir.path().to_path_buf()], true);
        assert_eq!(host.dropped, Some((vec![new.clone()], 1)));
        assert!(host.files_open && host.confirm.is_none());
        let there = RemoteFile { name: "present.txt".into(), dir: false, link: false, size: 1, modified: None };
        let files = Files { path: "/srv".into(), entries: vec![there].into(), ..Default::default() };
        let mut cmds = vec![];
        host.upload(vec![new.clone()], &files, &mut cmds);
        assert!(matches!(&cmds[..], [FileCmd::Upload { local, remote }] if *local == new && remote == "/srv/neuf.txt"));
        cmds.clear();
        host.upload(vec![new, old], &files, &mut cmds);
        let (question, waiting) = host.confirm.take().unwrap();
        assert!(cmds.is_empty() && waiting.len() == 2 && question.contains("present.txt") && !question.contains("neuf.txt"), "{question}");
    }

    /// Entrée valide la réponse, et le champ reste prêt pour la suivante après un refus.
    #[test]
    fn entree_valide_le_mot_de_passe() {
        use eframe::egui::{self, Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let mut typed = zeroize::Zeroizing::new(String::new());
        let mut frame = |events: Vec<Event>| {
            let mut ok = false;
            let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                ok = super::secret_form(ui, &mut typed, false, "Se connecter");
            });
            out.textures_delta.clear();
            ok
        };
        let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        for _ in 0..2 {
            assert!(!frame(vec![]));
            assert!(!frame(vec![Event::Text("bon".into())]));
            assert!(frame(vec![enter(true)]), "Entrée valide");
            assert!(!frame(vec![enter(false)]));
        }
        assert_eq!(typed.as_str(), "bonbon");
    }
}
