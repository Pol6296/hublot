//! Protocole Telnet : options, octets protégés et négociation.
//!
//! Telnet ne chiffre rien : le mot de passe et les commandes passent en clair.
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zeroize::Zeroizing;

use crate::session_end::End;
use crate::ssh::{Notify, Output};

const SE: u8 = 240;
const NOP: u8 = 241;
const SB: u8 = 250;
const WILL: u8 = 251;
const WONT: u8 = 252;
const DO: u8 = 253;
const DONT: u8 = 254;
const IAC: u8 = 255;

const ECHO: u8 = 1;
const SGA: u8 = 3;
const TERMINAL_TYPE: u8 = 24;
const NAWS: u8 = 31;

/// Options acceptées : `WILL`, mises en service par le serveur ; `DO`, par Hublot. Toute autre est refusée.
const ACCEPTED: [(u8, u8); 5] = [(WILL, ECHO), (WILL, SGA), (DO, SGA), (DO, NAWS), (DO, TERMINAL_TYPE)];
/// Le même nom que pour SSH.
const TERMINAL: &[u8] = b"xterm-256color";
/// Un serveur demande le nom jusqu'à ce qu'il se répète ; au-delà, il ne cherche plus un nom.
const MAX_NAMES: u8 = 4;
/// Les sous-négociations lues ici tiennent en deux octets.
const MAX_SUB: usize = 64;

#[derive(Clone, Copy)]
enum State {
    Data,
    Command,
    Verb(u8),
    Sub,
    SubCommand,
}

/// Lecture du flux d'un serveur, octet par octet : un paquet peut s'arrêter n'importe où.
pub struct Telnet {
    state: State,
    /// Le dernier octet affiché est un retour chariot : le zéro qui le suit n'est pas du texte.
    cr: bool,
    sub: Vec<u8>,
    on: BTreeSet<(u8, u8)>,
    refused: BTreeSet<(u8, u8)>,
    names: u8,
    size: (u16, u16),
    /// Le serveur a envoyé au moins une commande Telnet.
    spoken: bool,
}

impl Telnet {
    /// `size` : colonnes et lignes du terminal.
    pub fn new(size: (u16, u16)) -> Self {
        Self {
            state: State::Data,
            cr: false,
            sub: Vec::new(),
            on: BTreeSet::new(),
            refused: BTreeSet::new(),
            names: 0,
            size,
            spoken: false,
        }
    }

    /// Rend le texte à afficher et les octets à répondre.
    pub fn receive(&mut self, bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (mut text, mut reply) = (Vec::with_capacity(bytes.len()), Vec::new());
        for &b in bytes {
            self.state = match self.state {
                State::Data if b == IAC => State::Command,
                State::Data => self.data(b, &mut text),
                State::Command => self.command(b, &mut text),
                State::Verb(verb) => {
                    self.option(verb, b, &mut reply);
                    State::Data
                }
                State::Sub if b == IAC => State::SubCommand,
                State::Sub => self.sub_data(b),
                State::SubCommand => match b {
                    IAC => self.sub_data(b),
                    SE => {
                        self.sub_end(&mut reply);
                        State::Data
                    }
                    // Sous-négociation jamais fermée : la commande suivante compte quand même.
                    _ => self.command(b, &mut text),
                },
            };
        }
        (text, reply)
    }

    fn data(&mut self, b: u8, text: &mut Vec<u8>) -> State {
        if !(self.cr && b == 0) {
            text.push(b);
        }
        self.cr = b == b'\r';
        State::Data
    }

    fn command(&mut self, b: u8, text: &mut Vec<u8>) -> State {
        if b == IAC {
            return self.data(b, text);
        }
        self.spoken = true;
        match b {
            WILL | WONT | DO | DONT => State::Verb(b),
            SB => {
                self.sub.clear();
                State::Sub
            }
            _ => State::Data,
        }
    }

    fn sub_data(&mut self, b: u8) -> State {
        // Un octet de trop suffit à rendre la sous-négociation illisible : le reste est jeté.
        if self.sub.len() < MAX_SUB {
            self.sub.push(b);
        }
        State::Sub
    }

    /// Ne répond qu'à un changement : c'est ce qui empêche deux programmes de se répondre sans fin.
    fn option(&mut self, verb: u8, option: u8, reply: &mut Vec<u8>) {
        let (side, yes, no) = if matches!(verb, WILL | WONT) { (WILL, DO, DONT) } else { (DO, WILL, WONT) };
        let key = (side, option);
        if verb != side {
            if self.on.remove(&key) {
                reply.extend([IAC, no, option]);
            }
        } else if !ACCEPTED.contains(&key) {
            if self.refused.insert(key) {
                reply.extend([IAC, no, option]);
            }
        } else if self.on.insert(key) {
            reply.extend([IAC, yes, option]);
            if key == (DO, NAWS) {
                reply.extend(self.size_report());
            }
        }
    }

    fn sub_end(&mut self, reply: &mut Vec<u8>) {
        const SEND: u8 = 1;
        if self.sub == [TERMINAL_TYPE, SEND] && self.on.contains(&(DO, TERMINAL_TYPE)) && self.names < MAX_NAMES {
            self.names += 1;
            reply.extend([IAC, SB, TERMINAL_TYPE, 0]);
            reply.extend(TERMINAL);
            reply.extend([IAC, SE]);
        }
    }

    fn size_report(&self) -> Vec<u8> {
        let mut out = vec![IAC, SB, NAWS];
        for b in [self.size.0.to_be_bytes(), self.size.1.to_be_bytes()].concat() {
            out.push(b);
            if b == IAC {
                out.push(b);
            }
        }
        out.extend([IAC, SE]);
        out
    }

    /// Nouvelle taille du terminal ; rend ce qu'il faut en dire au serveur, s'il l'a demandée.
    pub fn resize(&mut self, size: (u16, u16)) -> Vec<u8> {
        if std::mem::replace(&mut self.size, size) != size && self.on.contains(&(DO, NAWS)) {
            return self.size_report();
        }
        Vec::new()
    }
}

/// Texte du clavier prêt à partir : octet 255 doublé, retour chariot seul suivi d'un zéro.
pub fn encode(keys: &[u8]) -> Zeroizing<Vec<u8>> {
    // Place réservée d'avance : un agrandissement laisserait une copie du mot de passe en mémoire.
    let mut out = Zeroizing::new(Vec::with_capacity(keys.len() * 2));
    for (i, &b) in keys.iter().enumerate() {
        out.push(b);
        match b {
            IAC => out.push(IAC),
            b'\r' if keys.get(i + 1) != Some(&b'\n') => out.push(0),
            _ => {}
        }
    }
    out
}

const USER_PROMPTS: [&str; 7] = ["login", "username", "user name", "user", "utilisateur", "nom d'utilisateur", "identifiant"];
const PASSWORD_PROMPTS: [&str; 5] = ["password", "passwd", "enter password", "user password", "mot de passe"];
/// Une invite tient sur une ligne courte.
const MAX_LINE: usize = 160;

#[derive(PartialEq, Debug)]
enum Prompt {
    User,
    Password,
}

/// Reconnaît une ligne qui n'est qu'une invite. Dans le doute, `None` : l'utilisateur tape lui-même.
fn prompt(line: &str) -> Option<Prompt> {
    let line = line.trim().strip_suffix(':')?.trim_end().to_lowercase();
    if USER_PROMPTS.contains(&line.as_str()) {
        return Some(Prompt::User);
    }
    if PASSWORD_PROMPTS.contains(&line.as_str()) || line.starts_with("password for ") {
        return Some(Prompt::Password);
    }
    // « switch-01 login: », mais pas « Last login: ».
    let mut words = line.split_whitespace();
    let named = matches!((words.next(), words.next(), words.next()), (Some(host), Some("login"), None) if host != "last");
    named.then_some(Prompt::User)
}

/// Envoi automatique de l'identifiant, une seule fois chacun. Un refus ou une frappe y met fin.
pub struct Login {
    user: Option<String>,
    password: Option<Zeroizing<String>>,
    /// Ligne en cours, sans ses séquences d'affichage.
    line: Vec<u8>,
    escape: Escape,
    over: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Escape {
    None,
    Start,
    Sequence,
}

impl Login {
    pub fn new(user: &str, password: Option<Zeroizing<String>>) -> Self {
        Self {
            user: Some(user.trim().to_string()).filter(|u| !u.is_empty()),
            password: password.filter(|p| !p.is_empty()),
            line: Vec::new(),
            escape: Escape::None,
            over: false,
        }
    }

    /// Lit ce que le serveur affiche ; rend ce qu'il faut taper s'il attend une réponse connue.
    pub fn seen(&mut self, text: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        if self.over {
            return None;
        }
        for &b in text {
            self.push(b);
        }
        let asked = prompt(&String::from_utf8_lossy(&self.line))?;
        self.line.clear();
        let answer = match asked {
            Prompt::User => self.user.take().map(Zeroizing::new),
            // Le serveur ne demande qu'un mot de passe : l'utilisateur ne servira plus.
            Prompt::Password => {
                self.user = None;
                self.password.take()
            }
        };
        // Rien à répondre, ou question déjà posée : refus.
        self.over = answer.is_none();
        if self.over {
            self.password = None;
        }
        let answer = answer?;
        let mut keys = Zeroizing::new(Vec::with_capacity(answer.len() + 1));
        keys.extend_from_slice(answer.as_bytes());
        keys.push(b'\r');
        Some(keys)
    }

    fn push(&mut self, b: u8) {
        self.escape = match (self.escape, b) {
            (_, 0x1b) => Escape::Start,
            (Escape::Start, b'[') => Escape::Sequence,
            (Escape::Start, _) => Escape::None,
            (Escape::Sequence, 0x40..=0x7e) => Escape::None,
            (Escape::Sequence, _) => Escape::Sequence,
            (Escape::None, _) => {
                match b {
                    b'\r' | b'\n' => self.line.clear(),
                    8 => _ = self.line.pop(),
                    // Une ligne trop longue n'est plus reconnue, sans grossir.
                    _ if self.line.len() < MAX_LINE => self.line.push(b),
                    _ => {}
                }
                Escape::None
            }
        };
    }
}

/// État d'une liaison Telnet ou série.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Ready,
    Ended(End),
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Un serveur qui ne lit plus rien est tenu pour perdu.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// Fermer la prise ne réveille pas une lecture en cours sous Windows : elle regarde elle-même s'il faut finir.
const READ_WAIT: Duration = Duration::from_millis(500);
/// Sans rien envoyer, un câble débranché passerait inaperçu.
const KEEPALIVE: Duration = Duration::from_secs(30);

enum Cmd {
    Keys(Vec<u8>),
    Size(u16, u16),
    Stop,
}

struct Shared {
    status: Mutex<Status>,
    /// Aussi le tour de parole : on n'écrit au serveur qu'en le tenant.
    telnet: Mutex<Telnet>,
    login: Mutex<Option<Login>>,
    /// Identifiant envoyé tout seul, et rien ne prouve encore qu'il a été accepté.
    doubt: AtomicBool,
    socket: Mutex<Option<Arc<TcpStream>>>,
    stop: AtomicBool,
    notify: Notify,
}

impl Shared {
    fn set(&self, s: Status) {
        *self.status.lock().unwrap() = s;
        (self.notify)();
    }
}

/// Connexion Telnet vivante ; la lâcher la ferme.
pub struct TelnetClient {
    shared: Arc<Shared>,
    tx: Sender<Cmd>,
}

impl Drop for TelnetClient {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(s) = self.shared.socket.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl TelnetClient {
    /// `login` : identifiant à envoyer quand le serveur le demande ; `None` : l'utilisateur le tape.
    pub fn connect(host: &str, port: u16, login: Option<Login>, size: (u16, u16), output: Output, notify: Notify) -> Self {
        let shared = Arc::new(Shared {
            status: Mutex::new(Status::Connecting),
            telnet: Mutex::new(Telnet::new(size)),
            login: Mutex::new(login),
            doubt: AtomicBool::new(false),
            socket: Mutex::default(),
            stop: AtomicBool::new(false),
            notify,
        });
        let (tx, rx) = channel();
        let host = host.trim().trim_start_matches('[').trim_end_matches(']').to_string();
        let (s, stop) = (shared.clone(), tx.clone());
        std::thread::spawn(move || {
            let end = run(&host, port, &s, rx, &output);
            let _ = stop.send(Cmd::Stop);
            s.login.lock().unwrap().take();
            s.socket.lock().unwrap().take();
            s.set(Status::Ended(end));
        });
        Self { shared, tx }
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    /// Frappe de l'utilisateur : l'envoi automatique s'arrête, un « Password: » ultérieur n'est pas pour lui.
    pub fn write(&self, keys: Vec<u8>) {
        // Toujours en place : le serveur n'a pas reposé sa question, l'identifiant a servi.
        if self.shared.login.lock().unwrap().take().is_some() {
            self.shared.doubt.store(false, Ordering::SeqCst);
        }
        let _ = self.tx.send(Cmd::Keys(keys));
    }

    /// L'identifiant envoyé tout seul a été refusé, ou la liaison a fini avant qu'on le sache :
    /// le renvoyer à chaque reconnexion verrouillerait le compte.
    pub fn login_in_doubt(&self) -> bool {
        self.shared.doubt.load(Ordering::SeqCst)
    }

    /// Écriture détachée du client, pour les réponses automatiques du terminal.
    pub fn writer(&self) -> impl Fn(Vec<u8>) + Send + Sync + 'static {
        let tx = self.tx.clone();
        move |b| drop(tx.send(Cmd::Keys(b)))
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.tx.send(Cmd::Size(cols, rows));
    }
}

fn dial(host: &str, port: u16, shared: &Shared) -> Result<TcpStream, End> {
    let addrs = (host, port).to_socket_addrs().map_err(|_| End::Network(tr!("Serveur introuvable").into()))?;
    let mut refused = false;
    for a in addrs {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        match TcpStream::connect_timeout(&a, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => refused |= e.kind() == ErrorKind::ConnectionRefused,
        }
    }
    Err(End::Network(if refused {
        tr!("Connexion refusée sur le port {port} : vérifie que Telnet y est activé", port = port)
    } else {
        tr!("Le serveur ne répond pas").into()
    }))
}

/// Tient la connexion jusqu'à sa fin et en rend la cause.
fn run(host: &str, port: u16, shared: &Arc<Shared>, rx: Receiver<Cmd>, output: &Output) -> End {
    let socket = match dial(host, port, shared) {
        Ok(s) => Arc::new(s),
        Err(end) => return end,
    };
    let cut = || End::Network(tr!("Connexion coupée").into());
    let _ = socket.set_nodelay(true);
    let _ = socket.set_write_timeout(Some(WRITE_TIMEOUT));
    let _ = socket.set_read_timeout(Some(READ_WAIT));
    *shared.socket.lock().unwrap() = Some(socket.clone());
    // Lâchée pendant la connexion : `drop` n'a pas trouvé de prise à fermer.
    if shared.stop.load(Ordering::SeqCst) {
        return cut();
    }
    shared.set(Status::Ready);
    let lost = Arc::new(AtomicBool::new(false));
    {
        let (shared, socket, lost) = (shared.clone(), socket.clone(), lost.clone());
        std::thread::spawn(move || {
            if send_all(&shared, &socket, rx).is_err() {
                lost.store(true, Ordering::SeqCst);
                let _ = socket.shutdown(Shutdown::Both);
            }
        });
    }
    let mut buf = vec![0; 16 * 1024];
    loop {
        // L'attente se fait sans rien retirer : un délai qui tombe pendant l'arrivée d'octets n'en perd aucun.
        let got = socket.peek(&mut [0]).and_then(|_| (&*socket).read(&mut buf));
        if lost.load(Ordering::SeqCst) || shared.stop.load(Ordering::SeqCst) {
            return cut();
        }
        let n = match got {
            Ok(0) => return End::Other(tr!("Session fermée par le serveur").into()),
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::TimedOut | ErrorKind::WouldBlock) => continue,
            Err(_) => return cut(),
        };
        let mut telnet = shared.telnet.lock().unwrap();
        let (text, reply) = telnet.receive(&buf[..n]);
        if (&*socket).write_all(&reply).is_err() {
            return cut();
        }
        drop(telnet);
        if text.is_empty() {
            continue;
        }
        output(&text);
        let keys = {
            let mut login = shared.login.lock().unwrap();
            let keys = login.as_mut().and_then(|l| l.seen(&text));
            if keys.is_some() {
                shared.doubt.store(true, Ordering::SeqCst);
            }
            login.take_if(|l| l.over);
            keys
        };
        if let Some(keys) = keys {
            let _turn = shared.telnet.lock().unwrap();
            if (&*socket).write_all(&encode(&keys)).is_err() {
                return cut();
            }
        }
    }
}

/// Clavier et taille du terminal : un fil à part, l'interface n'attend jamais le réseau.
fn send_all(shared: &Shared, mut socket: &TcpStream, rx: Receiver<Cmd>) -> std::io::Result<()> {
    loop {
        let cmd = rx.recv_timeout(KEEPALIVE);
        let mut telnet = shared.telnet.lock().unwrap();
        match cmd {
            Ok(Cmd::Keys(keys)) => socket.write_all(&encode(&keys))?,
            Ok(Cmd::Size(cols, rows)) => socket.write_all(&telnet.resize((cols, rows)))?,
            // Un service qui ne parle pas Telnet prendrait ces deux octets pour du texte.
            Err(RecvTimeoutError::Timeout) if telnet.spoken => socket.write_all(&[IAC, NOP])?,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    const NAMED: &[u8] = b"\xff\xfa\x18\x00xterm-256color\xff\xf0";

    /// Le même flux, d'un bloc puis octet par octet, donne le même résultat.
    fn receive(bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let whole = Telnet::new((80, 24)).receive(bytes);
        let (mut t, mut cut) = (Telnet::new((80, 24)), (Vec::new(), Vec::new()));
        for b in bytes {
            let (text, reply) = t.receive(&[*b]);
            cut.0.extend(text);
            cut.1.extend(reply);
        }
        assert_eq!(whole, cut, "flux coupé entre deux paquets");
        whole
    }

    #[test]
    fn le_texte_sort_sans_les_commandes() {
        let (text, reply) = receive(b"a\xff\xffb\xff\xf1c\r\0d\r\n\0e");
        assert_eq!((text.as_slice(), reply.as_slice()), (&b"a\xffbc\rd\r\n\0e"[..], &b""[..]));
        assert_eq!(encode(b"ls\r\xff\r\n").as_slice(), b"ls\r\0\xff\xff\r\n");
    }

    #[test]
    fn negociation_d_un_commutateur() {
        // WILL ECHO, WILL SGA, DO TERMINAL-TYPE, DO NAWS, puis la demande du nom.
        let (text, reply) = receive(b"\xff\xfb\x01\xff\xfb\x03\xff\xfd\x18\xff\xfd\x1f\xff\xfa\x18\x01\xff\xf0Username: ");
        assert_eq!(text, b"Username: ");
        let expected = [&b"\xff\xfd\x01\xff\xfd\x03\xff\xfb\x18\xff\xfb\x1f\xff\xfa\x1f\x00\x50\x00\x18\xff\xf0"[..], NAMED];
        assert_eq!(reply, expected.concat());
    }

    #[test]
    fn la_taille_suit_la_fenetre() {
        let mut t = Telnet::new((80, 24));
        assert!(t.resize((100, 30)).is_empty(), "le serveur ne l'a pas demandée");
        t.receive(&[IAC, DO, NAWS]);
        assert_eq!(t.resize((255, 30)), [IAC, SB, NAWS, 0, 255, 255, 0, 30, IAC, SE], "octet 255 doublé");
        assert!(t.resize((255, 30)).is_empty(), "taille inchangée");
        assert_eq!(t.receive(&[IAC, DONT, NAWS]).1, [IAC, WONT, NAWS]);
        assert!(t.resize((90, 30)).is_empty());
    }

    #[test]
    fn negociation_hostile_sans_boucle_ni_memoire() {
        let mut t = Telnet::new((80, 24));
        let mut all = Vec::new();
        for verb in [WILL, WONT, DO, DONT] {
            all.extend((0..=255).flat_map(|o| [IAC, verb, o]));
        }
        let reply = t.receive(&all).1;
        // Chaque réponse est renvoyée telle quelle : le serveur ne tire plus rien de nouveau.
        let mut answers = BTreeSet::new();
        for r in reply.chunks(3).filter(|r| r[1] == DONT || r[1] == WONT) {
            assert!(answers.insert(r.to_vec()), "deux fois la même réponse : {r:?}");
        }
        for _ in 0..1000 {
            assert!(t.receive(&[IAC, WILL, 99, IAC, DO, 99, IAC, WONT, ECHO, IAC, DONT, NAWS]).1.is_empty());
        }
        t.receive(&[IAC, DO, TERMINAL_TYPE]);
        let names = t.receive(&[IAC, SB, TERMINAL_TYPE, 1, IAC, SE].repeat(1000)).1;
        assert_eq!(names, NAMED.repeat(MAX_NAMES as usize));
        // Sous-négociation sans fin, puis jamais fermée.
        t.receive(&[IAC, SB, TERMINAL_TYPE, 1]);
        assert_eq!(t.receive(&vec![1; 1 << 20]), (vec![], vec![]));
        assert!(t.sub.capacity() <= 2 * MAX_SUB);
        assert_eq!(t.receive(&[IAC, SE, b'x']), (b"x".to_vec(), vec![]));
        assert_eq!(t.receive(&[IAC, SB, 5, IAC, WILL, ECHO, b'y']), (b"y".to_vec(), vec![IAC, DO, ECHO]));
    }

    fn login() -> Login {
        Login::new("admin", Some(Zeroizing::new("Exemple-1".to_string())))
    }

    fn typed(l: &mut Login, text: &str) -> Option<String> {
        l.seen(text.as_bytes()).map(|k| String::from_utf8(k.to_vec()).unwrap())
    }

    #[test]
    fn identifiant_envoye_une_seule_fois() {
        let mut l = login();
        assert_eq!(typed(&mut l, "Bienvenue\r\nLast login: "), None);
        assert_eq!(typed(&mut l, "mardi\r\n\x1b[1mswitch-01 lo"), None);
        assert_eq!(typed(&mut l, "gin:\x1b[0m").as_deref(), Some("admin\r"));
        assert_eq!(typed(&mut l, " "), None, "fin de la même invite");
        assert_eq!(typed(&mut l, "admin\r\nMot de passe\u{a0}: ").as_deref(), Some("Exemple-1\r"));
        assert_eq!(typed(&mut l, "\r\nLogin incorrect\r\nlogin: "), None, "refus : rien n'est rejoué");
        assert_eq!(typed(&mut l, "Password: "), None);
    }

    #[test]
    fn utilisateur_refuse_le_mot_de_passe_reste_ici() {
        let mut l = login();
        assert!(typed(&mut l, "Username: ").is_some());
        assert_eq!(typed(&mut l, "\r\nUsername: "), None);
        assert_eq!(typed(&mut l, "\r\nPassword: "), None);
        assert!(l.password.is_none());
    }

    #[test]
    fn mot_de_passe_seul_et_invites_douteuses() {
        for text in ["New password: ", "Old password:", "password", "Le mot de passe : ", "Password expired:", "a b login:", "Password:x"] {
            assert_eq!(typed(&mut login(), text), None, "{text}");
        }
        let mut l = login();
        assert_eq!(typed(&mut l, "User Access Verification\r\n\r\nPassword: ").as_deref(), Some("Exemple-1\r"));
        assert_eq!(typed(&mut l, "\r\nUsername: "), None);
        let mut l = login();
        assert_eq!(typed(&mut l, &"x".repeat(1 << 20)), None);
        assert!(l.line.len() <= MAX_LINE);
    }

    struct Seen {
        client: TelnetClient,
        text: Arc<Mutex<Vec<u8>>>,
    }

    fn connect(host: &str, port: u16, login: Option<Login>) -> Seen {
        let text = Arc::new(Mutex::new(Vec::new()));
        let t = text.clone();
        let output: Output = Arc::new(move |b: &[u8]| t.lock().unwrap().extend_from_slice(b));
        Seen { client: TelnetClient::connect(host, port, login, (80, 24), output, Arc::new(|| ())), text }
    }

    fn until(what: &str, mut ok: impl FnMut() -> bool) {
        let start = Instant::now();
        while !ok() {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Lit exactement ce qui est attendu : tout octet de trop ou de moins se voit.
    fn expect(s: &mut TcpStream, bytes: &[u8]) {
        let mut got = vec![0; bytes.len()];
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        s.read_exact(&mut got).unwrap();
        assert_eq!(got, bytes);
    }

    #[test]
    fn session_complete_puis_fermee_par_le_serveur() {
        let l = TcpListener::bind("127.77.23.1:0").unwrap();
        let seen = connect("127.77.23.1", l.local_addr().unwrap().port(), Some(login()));
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"\xff\xfb\x01\xff").unwrap();
        s.write_all(b"\xfd\x1flogin: ").unwrap();
        expect(&mut s, b"\xff\xfd\x01\xff\xfb\x1f\xff\xfa\x1f\x00\x50\x00\x18\xff\xf0admin\r\0");
        s.write_all(b"admin\r\nPassword: ").unwrap();
        expect(&mut s, b"Exemple-1\r\0");
        s.write_all(b"\r\nswitch>").unwrap();
        until("texte affiché", || seen.text.lock().unwrap().ends_with(b"switch>"));
        assert_eq!(seen.text.lock().unwrap().as_slice(), b"login: admin\r\nPassword: \r\nswitch>", "jamais le mot de passe");
        assert_eq!(seen.client.status(), Status::Ready);
        assert!(seen.client.login_in_doubt());
        seen.client.write(b"exit\r".to_vec());
        assert!(!seen.client.login_in_doubt(), "accepté : une reconnexion peut le renvoyer");
        seen.client.resize(100, 30);
        expect(&mut s, b"exit\r\0\xff\xfa\x1f\x00\x64\x00\x1e\xff\xf0");
        drop(s);
        until("fin", || matches!(seen.client.status(), Status::Ended(End::Other(_))));
    }

    #[test]
    fn une_frappe_arrete_l_envoi_automatique() {
        let l = TcpListener::bind("127.77.23.2:0").unwrap();
        let seen = connect("127.77.23.2", l.local_addr().unwrap().port(), Some(login()));
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"switch>").unwrap();
        // Une réponse du terminal n'est pas une frappe.
        seen.client.writer()(b"\x1b[0n".to_vec());
        expect(&mut s, b"\x1b[0n");
        assert!(seen.client.shared.login.lock().unwrap().is_some());
        seen.client.write(b"enable\r".to_vec());
        expect(&mut s, b"enable\r\0");
        s.write_all(b"\r\nPassword: ").unwrap();
        until("invite affichée", || seen.text.lock().unwrap().ends_with(b"Password: "));
        seen.client.write(b"x".to_vec());
        expect(&mut s, b"x");
    }

    #[test]
    fn coupure_refus_et_fermeture_de_l_onglet() {
        let l = TcpListener::bind("127.77.23.3:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = connect("127.77.23.3", port, None);
        let (s, _) = l.accept().unwrap();
        until("connectée", || seen.client.status() == Status::Ready);
        // Données jamais lues par le serveur : Windows coupe net au lieu de fermer.
        seen.client.write(vec![b'x'; 1000]);
        until("données arrivées", || s.peek(&mut [0; 1000]).is_ok_and(|n| n == 1000));
        drop(s);
        until("coupure", || matches!(seen.client.status(), Status::Ended(End::Network(_))));

        let seen = connect("127.77.23.3", port, None);
        let (mut s, _) = l.accept().unwrap();
        until("connectée", || seen.client.status() == Status::Ready);
        let shared = Arc::downgrade(&seen.client.shared);
        drop(seen);
        assert_eq!(s.read(&mut [0; 8]).unwrap_or(0), 0, "la connexion est fermée");
        until("fils libérés", || shared.strong_count() == 0);

        drop(l);
        let seen = connect("127.77.23.3", port, None);
        until("refus", || matches!(seen.client.status(), Status::Ended(End::Network(_))));
    }
}
