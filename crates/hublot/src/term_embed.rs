//! Terminal intégré, interprété par `alacritty_terminal` et dessiné avec egui.
//! Branché sur la session SSH de Hublot, sur une liaison Telnet ou série, ou sur un
//! programme de Windows dans une pseudo-console (ConPTY).
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb};
use alacritty_terminal::Term;
use hublot_core::ssh::{Output, SshClient, Target};
use hublot_core::telnet::Status;

use eframe::egui::{self, Color32, FontId, Key, Sense};

/// Taille de la grille en cellules.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

pub type Writer = Box<dyn Fn(Vec<u8>) + Send + Sync>;

/// Liaison d'octets sous le terminal : Telnet ou port série. Aucun appel n'attend ;
/// la lâcher la ferme.
pub trait Link {
    /// Frappe de l'utilisateur.
    fn write(&self, keys: Vec<u8>);
    /// Écriture détachée, pour les réponses automatiques du terminal.
    fn writer(&self) -> Writer;
    /// Une liaison série n'a pas de taille.
    fn resize(&self, _cols: u16, _rows: u16) {}
    fn send_break(&self) {}
    /// L'identifiant envoyé tout seul ne doit pas l'être de nouveau.
    fn login_in_doubt(&self) -> bool {
        false
    }
    fn status(&self) -> Status;
}

#[derive(Clone)]
struct Listener {
    ctx: egui::Context,
    exited: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    writer: Arc<std::sync::OnceLock<Writer>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup | Event::Title(_) | Event::Bell => self.ctx.request_repaint(),
            // Réponses du terminal (position du curseur, attributs…) renvoyées au programme.
            Event::PtyWrite(text) => {
                if let Some(w) = self.writer.get() {
                    w(text.into_bytes());
                }
            }
            Event::ChildExit(_) | Event::Exit => {
                if let Event::ChildExit(s) = event {
                    self.failed.store(!s.success(), Ordering::Relaxed);
                }
                self.exited.store(true, Ordering::Relaxed);
                self.ctx.request_repaint();
            }
            _ => {}
        }
    }
}

enum Backend {
    Pty(EventLoopSender),
    Ssh(SshClient),
    Link(Box<dyn Link>),
}

pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    backend: Backend,
    size: GridSize,
    exited: Arc<AtomicBool>,
    /// Le programme s'est arrêté sur une erreur.
    failed: Arc<AtomicBool>,
    /// Défilement en attente, en pixels : la molette arrive par petits pas.
    scroll: f32,
}

/// Caractères voisins de même couleur, dessinés d'un seul bloc.
#[derive(Default)]
struct Run {
    text: String,
    row: i32,
    /// Colonne qui suit le dernier caractère.
    end: usize,
    color: Color32,
}

/// alacritty_terminal perd la fin d'un programme arrêté avant qu'il l'écoute : l'onglet
/// resterait ouvert pour toujours. Windows, lui, la donne même après coup.
fn watch_end(pty: &tty::Pty, listener: &Listener) -> anyhow::Result<()> {
    use std::os::windows::io::{AsRawHandle, BorrowedHandle};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    // SAFETY : la poignée du programme vit autant que `pty` ; la copie est à nous.
    let process = unsafe { BorrowedHandle::borrow_raw(pty.child_watcher().raw_handle().cast()) }.try_clone_to_owned()?;
    let listener = listener.clone();
    std::thread::spawn(move || {
        let handle = HANDLE(process.as_raw_handle());
        let mut code = 0;
        // SAFETY : `process` reste ouverte jusqu'à la fin du fil.
        unsafe {
            WaitForSingleObject(handle, INFINITE);
            let _ = GetExitCodeProcess(handle, &mut code);
        }
        // Le terminal lit d'abord les dernières lignes et annonce la fin lui-même.
        std::thread::sleep(std::time::Duration::from_millis(500));
        if !listener.exited.load(Ordering::Relaxed) {
            listener.failed.store(code != 0, Ordering::Relaxed);
            listener.exited.store(true, Ordering::Relaxed);
            listener.ctx.request_repaint();
        }
    });
    Ok(())
}

impl Terminal {
    /// Lance `program args…` dans une pseudo-console.
    pub fn spawn(ctx: &egui::Context, program: String, args: Vec<String>) -> anyhow::Result<Self> {
        let size = GridSize { cols: 100, rows: 30 };
        let exited = Arc::new(AtomicBool::new(false));
        let writer = Arc::new(std::sync::OnceLock::new());
        let failed = Arc::new(AtomicBool::new(false));
        let listener = Listener { ctx: ctx.clone(), exited: exited.clone(), failed: failed.clone(), writer: writer.clone() };
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &size, listener.clone())));
        let options = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: None,
            drain_on_exit: true,
            env: Default::default(),
            escape_args: true,
        };
        let pty = tty::new(&options, window_size(size), 0)?;
        watch_end(&pty, &listener)?;
        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let sender = event_loop.channel();
        let replies = event_loop.channel();
        let _ = writer.set(Box::new(move |b| drop(replies.send(Msg::Input(Cow::Owned(b))))));
        event_loop.spawn();
        Ok(Self { term, backend: Backend::Pty(sender), size, exited, failed, scroll: 0.0 })
    }

    /// Terminal d'une session SSH ouverte par Hublot.
    pub fn ssh(ctx: &egui::Context, target: Target) -> Self {
        Self::remote(ctx, |size, output| {
            let ctx = ctx.clone();
            let client = SshClient::connect(target, size, output, Arc::new(move || ctx.request_repaint()));
            let writer: Writer = Box::new(client.writer());
            (Backend::Ssh(client), writer)
        })
    }

    /// Terminal d'une liaison Telnet ou série : `open` reçoit la taille et la sortie du terminal.
    pub fn link(ctx: &egui::Context, open: impl FnOnce((u16, u16), Output) -> Box<dyn Link>) -> Self {
        Self::remote(ctx, |size, output| {
            let link = open(size, output);
            let writer = link.writer();
            (Backend::Link(link), writer)
        })
    }

    /// Terminal dont le texte arrive d'un fil de Hublot, sans programme de Windows.
    fn remote(ctx: &egui::Context, open: impl FnOnce((u16, u16), Output) -> (Backend, Writer)) -> Self {
        let size = GridSize { cols: 100, rows: 30 };
        let exited = Arc::new(AtomicBool::new(false));
        let writer = Arc::new(std::sync::OnceLock::new());
        let failed = Arc::new(AtomicBool::new(false));
        let listener = Listener { ctx: ctx.clone(), exited: exited.clone(), failed: failed.clone(), writer: writer.clone() };
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &size, listener)));
        let (screen, ctx) = (term.clone(), ctx.clone());
        let parser = std::sync::Mutex::new(Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new());
        let output = Arc::new(move |bytes: &[u8]| {
            parser.lock().unwrap().advance(&mut *screen.lock(), bytes);
            ctx.request_repaint();
        });
        let (backend, replies) = open((size.cols as u16, size.rows as u16), output);
        let _ = writer.set(replies);
        Self { term, backend, size, exited, failed, scroll: 0.0 }
    }

    pub fn client(&self) -> Option<&SshClient> {
        match &self.backend {
            Backend::Ssh(c) => Some(c),
            _ => None,
        }
    }

    pub fn line(&self) -> Option<&dyn Link> {
        match &self.backend {
            Backend::Link(l) => Some(&**l),
            _ => None,
        }
    }

    pub fn exited(&self) -> bool {
        self.exited.load(Ordering::Relaxed)
    }

    /// Pourquoi le programme s'est arrêté.
    pub fn end(&self) -> Option<hublot_core::session_end::End> {
        use hublot_core::session_end::End;
        self.exited().then(|| {
            if self.failed.load(Ordering::Relaxed) {
                End::Other(tr!("Programme arrêté sur une erreur").into())
            } else {
                End::ByUser
            }
        })
    }

    fn write(&self, bytes: Vec<u8>) {
        match &self.backend {
            Backend::Pty(s) => drop(s.send(Msg::Input(Cow::Owned(bytes)))),
            Backend::Ssh(c) => c.write(bytes),
            Backend::Link(l) => l.write(bytes),
        }
    }

    fn resize(&mut self, size: GridSize) {
        if size != self.size && size.cols >= 2 && size.rows >= 1 {
            self.size = size;
            self.term.lock().resize(size);
            match &self.backend {
                Backend::Pty(s) => drop(s.send(Msg::Resize(window_size(size)))),
                Backend::Ssh(c) => c.resize(size.cols as u16, size.rows as u16),
                Backend::Link(l) => l.resize(size.cols as u16, size.rows as u16),
            }
        }
    }

    /// Dessine la grille et envoie le clavier au programme quand la zone a le focus.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let font = crate::theme::terminal_font(ui.ctx());
        let (cw, ch) = ui.fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
        let avail = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        let pad = 6.0;
        let cols = ((rect.width() - 2.0 * pad) / cw).floor().max(2.0) as usize;
        let rows = ((rect.height() - 2.0 * pad) / ch).floor().max(1.0) as usize;
        self.resize(GridSize { cols, rows });

        if resp.clicked() || resp.drag_started() || crate::session::keyboard_offered(ui.ctx()) {
            resp.request_focus();
        }
        // Sélection à la souris ; Ctrl+C la copie.
        if let Some(pos) = resp.interact_pointer_pos() {
            let mut term = self.term.lock();
            if resp.clicked() {
                term.selection = None;
            } else if resp.drag_started_by(egui::PointerButton::Primary) || resp.dragged_by(egui::PointerButton::Primary) {
                let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                let offset = term.grid().display_offset() as i32;
                let at = |p: egui::Pos2| {
                    let x = ((p.x - rect.min.x - pad) / cw).clamp(0.0, cols as f32 - 0.01);
                    let y = ((p.y - rect.min.y - pad) / ch).clamp(0.0, rows as f32 - 0.01);
                    let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
                    (Point::new(Line(y as i32 - offset), Column(x as usize)), side)
                };
                if resp.drag_started() {
                    let (p, side) = at(start);
                    term.selection = Some(Selection::new(SelectionType::Simple, p, side));
                }
                let (p, side) = at(pos);
                if let Some(sel) = term.selection.as_mut() {
                    sel.update(p, side);
                }
            }
        }
        let focused = resp.has_focus();
        if focused {
            crate::session::take_keyboard(ui.ctx(), resp.id);
            // Les flèches, Tab et Échap restent dans le terminal.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    resp.id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                )
            });
            self.handle_input(ui);
        }
        if resp.hovered() {
            self.scroll += ui.input(|i| i.smooth_scroll_delta.y);
            let lines = (self.scroll / ch).trunc() as i32;
            self.scroll -= lines as f32 * ch;
            if lines != 0 {
                self.scroll_lines(lines);
            }
        }

        let painter = ui.painter_at(rect);
        let bg = Color32::from_rgb(0x14, 0x16, 0x1a);
        painter.rect_filled(rect, 0.0, bg);
        let origin = rect.min + egui::vec2(pad, pad);
        let term = self.term.lock();
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let colors = content.colors;
        let mode = content.mode;
        let mut run = Run::default();
        let flush = |run: &mut Run| {
            if !run.text.is_empty() {
                let start = run.end - run.text.len();
                let pos = origin + egui::vec2(start as f32 * cw, run.row as f32 * ch);
                painter.text(pos, egui::Align2::LEFT_TOP, std::mem::take(&mut run.text), font.clone(), run.color);
            }
        };
        for item in content.display_iter {
            let cell = item.cell;
            if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let row = item.point.line.0 + offset;
            let col = item.point.column.0;
            let pos = origin + egui::vec2(col as f32 * cw, row as f32 * ch);
            let mut fg = resolve(cell.fg, colors, true);
            let mut cbg = resolve(cell.bg, colors, false);
            let selected = content.selection.is_some_and(|s| s.contains(item.point));
            if cell.flags.contains(Flags::INVERSE) != selected {
                std::mem::swap(&mut fg, &mut cbg);
            }
            if cell.flags.contains(Flags::DIM) {
                fg = fg.gamma_multiply(0.66);
            }
            let w = if cell.flags.contains(Flags::WIDE_CHAR) { 2.0 * cw } else { cw };
            if cbg != bg {
                painter.rect_filled(egui::Rect::from_min_size(pos, egui::vec2(w, ch)), 0.0, cbg);
            }
            let follows = !run.text.is_empty() && run.row == row && run.end == col;
            if cell.c == ' ' || cell.c == '\0' {
                if follows {
                    run.text.push(' ');
                    run.end += 1;
                }
            } else if cell.c.is_ascii() {
                if !follows || run.color != fg {
                    flush(&mut run);
                    run = Run { text: String::new(), row, end: col, color: fg };
                }
                run.text.push(cell.c);
                run.end += 1;
            } else {
                // Hors ASCII, la police de secours peut avoir une autre largeur : case par case.
                painter.text(pos, egui::Align2::LEFT_TOP, cell.c, font.clone(), fg);
            }
            if cell.flags.contains(Flags::UNDERLINE) {
                painter.hline(pos.x..=pos.x + w, pos.y + ch - 1.0, egui::Stroke::new(1.0, fg));
            }
        }
        flush(&mut run);
        if offset == 0 && mode.contains(TermMode::SHOW_CURSOR) {
            let c = content.cursor.point;
            let pos = origin + egui::vec2(c.column.0 as f32 * cw, c.line.0 as f32 * ch);
            let r = egui::Rect::from_min_size(pos, egui::vec2(cw, ch));
            let col = Color32::from_rgb(0xe8, 0xa0, 0x6a);
            if focused {
                painter.rect_filled(r, 0.0, col.gamma_multiply(0.7));
            } else {
                painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, col), egui::StrokeKind::Inside);
            }
        }
        drop(term);
        if self.exited() {
            painter.text(
                rect.right_bottom() - egui::vec2(12.0, 10.0),
                egui::Align2::RIGHT_BOTTOM,
                tr!("Session terminée"),
                FontId::proportional(12.0),
                Color32::from_gray(160),
            );
        }
    }

    /// Remonte (positif) ou descend dans l'historique ; dans `less` ou `vim`, qui
    /// n'en ont pas, la molette envoie des flèches comme dans tout terminal.
    fn scroll_lines(&mut self, lines: i32) {
        let mode = *self.term.lock().mode();
        if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let key = if lines > 0 { Key::ArrowUp } else { Key::ArrowDown };
            let bytes = key_bytes(key, egui::Modifiers::NONE, mode.contains(TermMode::APP_CURSOR)).unwrap_or_default();
            self.write(bytes.repeat(lines.unsigned_abs() as usize));
        } else {
            self.term.lock().scroll_display(Scroll::Delta(lines));
        }
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        self.term.lock().renderable_content().display_iter.map(|c| c.cell.c).collect()
    }

    fn handle_input(&mut self, ui: &egui::Ui) {
        let out = self.input_bytes(ui);
        if !out.is_empty() {
            let mut term = self.term.lock();
            term.selection = None;
            term.scroll_display(Scroll::Bottom);
            drop(term);
            self.write(out);
        }
    }

    /// Octets à envoyer pour les événements de cette image.
    fn input_bytes(&mut self, ui: &egui::Ui) -> Vec<u8> {
        let app_cursor = self.term.lock().mode().contains(TermMode::APP_CURSOR);
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        let events = ui.input(|i| i.events.clone());
        let mut out: Vec<u8> = Vec::new();
        for ev in events {
            match ev {
                egui::Event::Text(t) => out.extend_from_slice(t.as_bytes()),
                // egui transforme Ctrl+C et Ctrl+X en événements : le serveur doit les recevoir.
                egui::Event::Copy => {
                    let text = self.term.lock().selection_to_string().filter(|t| !t.is_empty());
                    match text {
                        Some(t) => {
                            ui.ctx().copy_text(t);
                            self.term.lock().selection = None;
                        }
                        None => out.push(0x03),
                    }
                }
                egui::Event::Cut => out.push(0x18),
                egui::Event::Paste(t) => {
                    if bracketed {
                        out.extend_from_slice(b"\x1b[200~");
                        out.extend_from_slice(t.replace('\x1b', "").as_bytes());
                        out.extend_from_slice(b"\x1b[201~");
                    } else {
                        out.extend_from_slice(t.replace("\r\n", "\r").replace('\n', "\r").as_bytes());
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(b) = key_bytes(key, modifiers, app_cursor) {
                        out.extend_from_slice(&b);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Backend::Pty(s) = &self.backend {
            let _ = s.send(Msg::Shutdown);
        }
    }
}

fn window_size(s: GridSize) -> WindowSize {
    WindowSize { num_lines: s.rows as u16, num_cols: s.cols as u16, cell_width: 8, cell_height: 16 }
}

/// Octets envoyés pour une touche spéciale (le texte ordinaire arrive par `Event::Text`).
pub fn key_bytes(key: Key, m: egui::Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    if m.ctrl && !m.alt {
        // Ctrl+lettre → code de contrôle (Ctrl+C = 0x03…).
        let name = key.name();
        if name.len() == 1 {
            let c = name.as_bytes()[0].to_ascii_uppercase();
            if c.is_ascii_uppercase() {
                return Some(vec![c - b'A' + 1]);
            }
        }
    }
    let arrow = |c: u8| if app_cursor { vec![0x1b, b'O', c] } else { vec![0x1b, b'[', c] };
    Some(match key {
        Key::Enter => vec![b'\r'],
        Key::Backspace => vec![0x7f],
        Key::Tab if m.shift => b"\x1b[Z".to_vec(),
        Key::Tab => vec![b'\t'],
        Key::Escape => vec![0x1b],
        Key::ArrowUp => arrow(b'A'),
        Key::ArrowDown => arrow(b'B'),
        Key::ArrowRight => arrow(b'C'),
        Key::ArrowLeft => arrow(b'D'),
        Key::Home => b"\x1b[H".to_vec(),
        Key::End => b"\x1b[F".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => b"\x1b[15~".to_vec(),
        Key::F6 => b"\x1b[17~".to_vec(),
        Key::F7 => b"\x1b[18~".to_vec(),
        Key::F8 => b"\x1b[19~".to_vec(),
        Key::F9 => b"\x1b[20~".to_vec(),
        Key::F10 => b"\x1b[21~".to_vec(),
        Key::F11 => b"\x1b[23~".to_vec(),
        Key::F12 => b"\x1b[24~".to_vec(),
        _ => return None,
    })
}

const ANSI: [(u8, u8, u8); 16] = [
    (0x1d, 0x1f, 0x24),
    (0xe0, 0x6c, 0x75),
    (0x98, 0xc3, 0x79),
    (0xe5, 0xc0, 0x7b),
    (0x61, 0xaf, 0xef),
    (0xc6, 0x78, 0xdd),
    (0x56, 0xb6, 0xc2),
    (0xc8, 0xcc, 0xd4),
    (0x5c, 0x63, 0x70),
    (0xf0, 0x87, 0x8f),
    (0xb5, 0xe0, 0x95),
    (0xf2, 0xd3, 0x96),
    (0x82, 0xc4, 0xf5),
    (0xd7, 0x9b, 0xe8),
    (0x7d, 0xd4, 0xdd),
    (0xf0, 0xf2, 0xf5),
];

/// Couleur xterm-256 par défaut.
pub fn indexed(i: u8) -> Color32 {
    match i {
        0..=15 => {
            let (r, g, b) = ANSI[i as usize];
            Color32::from_rgb(r, g, b)
        }
        16..=231 => {
            let i = i - 16;
            let step = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(step(i / 36), step((i / 6) % 6), step(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Color32::from_gray(v)
        }
    }
}

fn resolve(c: Color, colors: &alacritty_terminal::term::color::Colors, fg: bool) -> Color32 {
    let rgb = |r: Rgb| Color32::from_rgb(r.r, r.g, r.b);
    match c {
        Color::Spec(r) => rgb(r),
        Color::Indexed(i) => colors[i as usize].map(rgb).unwrap_or_else(|| indexed(i)),
        Color::Named(n) => {
            if let Some(r) = colors[n as usize] {
                return rgb(r);
            }
            match n {
                NamedColor::Foreground | NamedColor::BrightForeground => Color32::from_rgb(0xd8, 0xdc, 0xe2),
                NamedColor::Background => Color32::from_rgb(0x14, 0x16, 0x1a),
                NamedColor::DimForeground => Color32::from_rgb(0x9a, 0x9e, 0xa6),
                NamedColor::Cursor => Color32::from_rgb(0xe8, 0xa0, 0x6a),
                n if (n as usize) < 16 => indexed(n as u8),
                n if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&(n as usize)) => {
                    indexed((n as usize - NamedColor::DimBlack as usize) as u8).gamma_multiply(0.7)
                }
                _ if fg => Color32::from_rgb(0xd8, 0xdc, 0xe2),
                _ => Color32::from_rgb(0x14, 0x16, 0x1a),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_lettres_et_fleches() {
        assert_eq!(key_bytes(Key::C, egui::Modifiers::CTRL, false), Some(vec![3]));
        assert_eq!(key_bytes(Key::ArrowUp, egui::Modifiers::NONE, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(Key::ArrowUp, egui::Modifiers::NONE, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(Key::Enter, egui::Modifiers::NONE, false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(Key::A, egui::Modifiers::NONE, false), None);
    }

    #[test]
    fn palette_xterm() {
        assert_eq!(indexed(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(indexed(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(indexed(232), Color32::from_gray(8));
    }

    /// Un bloc de caractères doit tomber sur les mêmes colonnes que case par case.
    #[test]
    fn bloc_aligne_sur_la_grille() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let input = egui::RawInput::default();
            ctx.set_pixels_per_point(ppp);
            ctx.run_ui(input.clone(), |_| {}).textures_delta.clear();
            let mut full = ctx.run_ui(input, |ui| {
                let font = FontId::monospace(13.0);
                let cw = ui.fonts_mut(|f| f.glyph_width(&font, 'M'));
                let g = ui.painter().layout_no_wrap("Mi.W ".repeat(40), font, Color32::WHITE);
                assert!((g.size().x - 200.0 * cw).abs() < 0.5 * cw, "échelle {ppp} : {} contre {}", g.size().x, 200.0 * cw);
            });
            full.textures_delta.clear();
        }
    }

    #[test]
    fn la_molette_lente_defile() {
        let ctx = egui::Context::default();
        let mut t = Terminal::spawn(&ctx, "cmd.exe".into(), vec!["/d".into(), "/q".into(), "/k".into()]).unwrap();
        let mut p = Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0));
        let frame = |t: &mut Terminal, events| {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| t.ui(ui));
            out.textures_delta.clear();
        };
        frame(&mut t, vec![egui::Event::PointerMoved(egui::pos2(200.0, 200.0))]);
        p.advance(&mut *t.term.lock(), "ligne\r\n".repeat(200).as_bytes());
        // Pavé tactile : 3 px par image, bien moins d'une demi-ligne.
        for _ in 0..40 {
            let ev = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 3.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            };
            frame(&mut t, vec![ev]);
        }
        let offset = t.term.lock().grid().display_offset();
        assert!(offset >= 5, "120 px demandés, {offset} lignes défilées");
    }

    #[test]
    #[ignore = "mesure, sans critère de réussite"]
    fn mesure_image_terminal() {
        let ctx = egui::Context::default();
        let mut t = Terminal::spawn(&ctx, "cmd.exe".into(), vec!["/d".into(), "/q".into(), "/k".into()]).unwrap();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let frame = |t: &mut Terminal| {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| t.ui(ui));
            out.textures_delta.clear();
            ctx.tessellate(out.shapes, 1.0);
        };
        frame(&mut t);
        let line =
            "\x1b[32mdrwxr-xr-x\x1b[0m 12 root root 4096 dec. 22 10:12 \x1b[34mun-dossier-assez-long\x1b[0m suivi de texte ordinaire "
                .repeat(2);
        let mut p = Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new();
        for _ in 0..80 {
            p.advance(&mut *t.term.lock(), format!("{line}\r\n").as_bytes());
        }
        frame(&mut t);
        let start = std::time::Instant::now();
        for _ in 0..50 {
            frame(&mut t);
        }
        println!("terminal plein : {:.2} ms par image", start.elapsed().as_secs_f64() * 20.0);
    }

    /// Ctrl+C doit interrompre le programme distant, pas seulement « copier ».
    #[test]
    fn ctrl_c_arrive_au_programme_et_copie_une_selection() {
        let ctx = egui::Context::default();
        let args = vec!["/d".into(), "/q".into(), "/k".into(), "echo pret".into()];
        let mut t = Terminal::spawn(&ctx, "cmd.exe".into(), args).unwrap();
        let sent = |t: &mut Terminal| {
            let input = egui::RawInput { events: vec![egui::Event::Copy], ..Default::default() };
            let mut out = None;
            let mut full = ctx.run_ui(input, |ui| out = Some(t.input_bytes(ui)));
            full.textures_delta.clear();
            (out.unwrap(), full.platform_output.commands.len())
        };
        assert_eq!(sent(&mut t), (vec![3], 0));
        let start = std::time::Instant::now();
        while !t.text().contains("pret") {
            assert!(start.elapsed().as_secs() < 20, "cmd.exe muet");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut sel = Selection::new(SelectionType::Simple, Point::new(Line(0), Column(0)), Side::Left);
        sel.update(Point::new(Line(0), Column(3)), Side::Right);
        t.term.lock().selection = Some(sel);
        let (bytes, copies) = sent(&mut t);
        assert_eq!((bytes, copies), (vec![], 1), "la sélection est copiée, rien n'est interrompu");
    }
}
