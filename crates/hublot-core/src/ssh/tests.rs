//! Vrai serveur SSH/SFTP dans le processus de test, adossé à un dossier temporaire.
use super::*;
use russh::keys::ssh_key::private::Ed25519Keypair;
use russh::server::{self, Auth, Msg, Response, Session};
use russh::{Channel, ChannelId, MethodSet};
use russh_sftp::protocol as sp;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Password,
    /// Mot de passe refusé, saisie interactive seulement.
    Interactive,
    PublicKey,
}

struct Srv {
    mode: Mode,
    root: PathBuf,
    /// Mots de passe reçus par le serveur.
    seen: Arc<Mutex<Vec<String>>>,
    channels: HashMap<ChannelId, Channel<Msg>>,
    accepted: keys::PublicKey,
    /// Commandes lancées sans terminal, et ce qu'elles ont reçu.
    commands: HashMap<ChannelId, Vec<u8>>,
}

fn key(seed: u8) -> keys::PrivateKey {
    Ed25519Keypair::from_seed(&[seed; 32]).into()
}

fn reject(m: MethodKind) -> Auth {
    let mut s = MethodSet::empty();
    s.push(m);
    Auth::Reject { proceed_with_methods: Some(s), partial_success: false }
}

impl Srv {
    fn kind(&self) -> MethodKind {
        match self.mode {
            Mode::Password => MethodKind::Password,
            Mode::Interactive => MethodKind::KeyboardInteractive,
            Mode::PublicKey => MethodKind::PublicKey,
        }
    }
    fn check(&self, pw: &str) -> Auth {
        self.seen.lock().unwrap().push(pw.into());
        if pw == "bon" {
            Auth::Accept
        } else {
            reject(self.kind())
        }
    }
}

impl server::Handler for Srv {
    type Error = anyhow::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth> {
        Ok(reject(self.kind()))
    }
    async fn auth_password(&mut self, _: &str, pw: &str) -> Result<Auth> {
        Ok(self.check(pw))
    }
    async fn auth_publickey(&mut self, _: &str, k: server::VerifiedPublicKey<'_>) -> Result<Auth> {
        let ok = self.mode == Mode::PublicKey && k.public_key.key_data() == self.accepted.key_data();
        Ok(if ok { Auth::Accept } else { reject(self.kind()) })
    }
    async fn auth_keyboard_interactive<'a>(&'a mut self, _: &str, _: &str, r: Option<Response<'a>>) -> Result<Auth> {
        let Some(mut r) = r else {
            return Ok(Auth::Partial { name: "".into(), instructions: "".into(), prompts: vec![("Password: ".into(), false)].into() });
        };
        let pw = String::from_utf8_lossy(&r.next().unwrap_or_default()).into_owned();
        Ok(self.check(&pw))
    }
    async fn channel_open_session(&mut self, c: Channel<Msg>, reply: server::ChannelOpenHandle, _: &mut Session) -> Result<()> {
        self.channels.insert(c.id(), c);
        reply.accept().await;
        Ok(())
    }
    async fn channel_open_direct_tcpip(
        &mut self,
        c: Channel<Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<()> {
        if host == "interdit" {
            reply.reject(russh::ChannelOpenFailure::AdministrativelyProhibited).await;
            return Ok(());
        }
        match tokio::net::TcpStream::connect((if host.ends_with(".essai") { "127.0.0.1" } else { host }, port as u16)).await {
            Ok(mut s) => {
                reply.accept().await;
                tokio::spawn(async move { tokio::io::copy_bidirectional(&mut s, &mut c.into_stream()).await });
            }
            Err(_) => reply.reject(russh::ChannelOpenFailure::ConnectFailed).await,
        }
        Ok(())
    }
    async fn shell_request(&mut self, c: ChannelId, s: &mut Session) -> Result<()> {
        s.data(c, b"bienvenue\r\n".to_vec())?;
        Ok(())
    }
    async fn data(&mut self, c: ChannelId, d: &[u8], s: &mut Session) -> Result<()> {
        if let Some(typed) = self.commands.get_mut(&c) {
            typed.extend_from_slice(d);
            return Ok(());
        }
        // Canal SFTP : ses octets vont au serveur de fichiers.
        if !self.channels.contains_key(&c) {
            return Ok(());
        }
        match d {
            b"exit\r" | b"coupe" => s.close(c)?,
            b"quitte" => {
                s.exit_status_request(c, 1)?;
                s.close(c)?;
            }
            b"tue" => {
                s.exit_signal_request(c, russh::Sig::TERM, false, "", "")?;
                s.close(c)?;
            }
            _ => s.data(c, [b"echo:", d].concat())?,
        }
        Ok(())
    }
    async fn exec_request(&mut self, c: ChannelId, command: &[u8], s: &mut Session) -> Result<()> {
        if command != b"sh" {
            return s.channel_failure(c).map_err(Into::into);
        }
        self.commands.insert(c, Vec::new());
        Ok(s.channel_success(c)?)
    }
    /// Un « sh » qui répond combien d'octets il a lus, ou se tait.
    async fn channel_eof(&mut self, c: ChannelId, s: &mut Session) -> Result<()> {
        if let Some(typed) = self.commands.remove(&c).filter(|t| t != b"rien") {
            s.data(c, format!("lu:{}", typed.len()).into_bytes())?;
            s.exit_status_request(c, 0)?;
            s.close(c)?;
        }
        Ok(())
    }
    async fn window_change_request(&mut self, c: ChannelId, w: u32, h: u32, _: u32, _: u32, s: &mut Session) -> Result<()> {
        s.data(c, format!("taille:{w}x{h}").into_bytes())?;
        Ok(())
    }
    async fn subsystem_request(&mut self, c: ChannelId, _: &str, s: &mut Session) -> Result<()> {
        let ch = self.channels.remove(&c).context("canal")?;
        s.channel_success(c)?;
        let fs = Fs { root: self.root.clone(), listed: false };
        tokio::spawn(async move { russh_sftp::server::run(ch.into_stream(), fs).await });
        Ok(())
    }
}

struct Fs {
    root: PathBuf,
    listed: bool,
}

type R<T> = std::result::Result<T, sp::StatusCode>;

impl Fs {
    fn at(&self, p: &[u8]) -> PathBuf {
        self.root.join(String::from_utf8_lossy(p).trim_start_matches('/'))
    }
    fn attrs(p: &Path) -> R<sp::FileAttributes> {
        let m = std::fs::metadata(p).map_err(|_| sp::StatusCode::NoSuchFile)?;
        let mut a = sp::FileAttributes::empty();
        a.size = Some(m.len());
        a.permissions = Some(if m.is_dir() { 0o040755 } else { 0o100644 });
        a.mtime = Some(1_700_000_000);
        Ok(a)
    }
    fn done(id: u32, r: std::io::Result<()>) -> R<sp::Status> {
        r.map_err(|_| sp::StatusCode::Failure)?;
        Ok(sp::Status { id, status_code: sp::StatusCode::Ok, error_message: "Ok".into(), language_tag: "en".into() })
    }
}

impl russh_sftp::server::Handler for Fs {
    type Error = sp::StatusCode;

    fn unimplemented(&self) -> sp::StatusCode {
        sp::StatusCode::OpUnsupported
    }
    async fn open(&mut self, id: u32, f: sp::SftpString, flags: sp::OpenFlags, _: sp::FileAttributes) -> R<sp::Handle> {
        let p = self.at(f.as_bytes());
        if flags.contains(sp::OpenFlags::CREATE) {
            std::fs::File::create(&p).map_err(|_| sp::StatusCode::PermissionDenied)?;
        } else if !p.is_file() {
            return Err(sp::StatusCode::NoSuchFile);
        }
        Ok(sp::Handle { id, handle: f.as_bytes().to_vec().into() })
    }
    async fn close(&mut self, id: u32, _: sp::SftpHandle) -> R<sp::Status> {
        Self::done(id, Ok(()))
    }
    async fn read(&mut self, id: u32, h: sp::SftpHandle, offset: u64, len: u32) -> R<sp::Data> {
        let mut f = std::fs::File::open(self.at(h.as_bytes())).map_err(|_| sp::StatusCode::Failure)?;
        f.seek(SeekFrom::Start(offset)).map_err(|_| sp::StatusCode::Failure)?;
        let mut data = Vec::new();
        f.take(len.into()).read_to_end(&mut data).map_err(|_| sp::StatusCode::Failure)?;
        if data.is_empty() {
            return Err(sp::StatusCode::Eof);
        }
        Ok(sp::Data { id, data })
    }
    async fn write(&mut self, id: u32, h: sp::SftpHandle, offset: u64, data: Vec<u8>) -> R<sp::Status> {
        let r = std::fs::OpenOptions::new().write(true).open(self.at(h.as_bytes())).and_then(|mut f| {
            f.seek(SeekFrom::Start(offset))?;
            f.write_all(&data)
        });
        Self::done(id, r)
    }
    async fn stat(&mut self, id: u32, p: sp::SftpString) -> R<sp::Attrs> {
        Ok(sp::Attrs { id, attrs: Self::attrs(&self.at(p.as_bytes()))? })
    }
    async fn fstat(&mut self, id: u32, h: sp::SftpHandle) -> R<sp::Attrs> {
        Ok(sp::Attrs { id, attrs: Self::attrs(&self.at(h.as_bytes()))? })
    }
    async fn opendir(&mut self, id: u32, p: sp::SftpString) -> R<sp::Handle> {
        self.listed = false;
        Ok(sp::Handle { id, handle: p.as_bytes().to_vec().into() })
    }
    async fn readdir(&mut self, id: u32, h: sp::SftpHandle) -> R<sp::Name> {
        if std::mem::replace(&mut self.listed, true) {
            return Err(sp::StatusCode::Eof);
        }
        let files = std::fs::read_dir(self.at(h.as_bytes()))
            .map_err(|_| sp::StatusCode::NoSuchFile)?
            .flatten()
            .map(|e| sp::File::new(e.file_name().to_string_lossy().into_owned(), Self::attrs(&e.path()).unwrap()))
            .collect();
        Ok(sp::Name { id, files })
    }
    async fn remove(&mut self, id: u32, p: sp::SftpString) -> R<sp::Status> {
        Self::done(id, std::fs::remove_file(self.at(p.as_bytes())))
    }
    async fn rmdir(&mut self, id: u32, p: sp::SftpString) -> R<sp::Status> {
        Self::done(id, std::fs::remove_dir(self.at(p.as_bytes())))
    }
    async fn mkdir(&mut self, id: u32, p: sp::SftpString, _: sp::FileAttributes) -> R<sp::Status> {
        Self::done(id, std::fs::create_dir(self.at(p.as_bytes())))
    }
    async fn rename(&mut self, id: u32, a: sp::SftpString, b: sp::SftpString) -> R<sp::Status> {
        Self::done(id, std::fs::rename(self.at(a.as_bytes()), self.at(b.as_bytes())))
    }
    async fn realpath(&mut self, id: u32, p: sp::SftpString) -> R<sp::Name> {
        let s = String::from_utf8_lossy(p.as_bytes()).into_owned();
        Ok(sp::Name { id, files: vec![sp::File::dummy(if s == "." { "/".to_string() } else { s })] })
    }
}

/// Banc d'essai : serveur, dossier distant, fichiers locaux.
struct Lab {
    dir: tempfile::TempDir,
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
    out: Arc<Mutex<Vec<u8>>>,
}

fn lab(mode: Mode, host_seed: u8) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("distant")).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = Arc::new(server::Config {
        keys: vec![key(host_seed)],
        auth_rejection_time: Duration::from_millis(1),
        auth_rejection_time_initial: Some(Duration::ZERO),
        ..Default::default()
    });
    let (root, s) = (dir.path().join("distant"), seen.clone());
    runtime().spawn(async move {
        let l = tokio::net::TcpListener::from_std(listener).unwrap();
        while let Ok((stream, _)) = l.accept().await {
            let srv = Srv {
                mode,
                root: root.clone(),
                seen: s.clone(),
                channels: HashMap::new(),
                accepted: key(42).public_key().clone(),
                commands: HashMap::new(),
            };
            let config = config.clone();
            tokio::spawn(async move {
                if let Ok(s) = server::run_stream(config, stream, srv).await {
                    let _ = s.await;
                }
            });
        }
    });
    Lab { dir, port, seen, out: Arc::default() }
}

impl Lab {
    fn known_hosts(&self) -> PathBuf {
        self.dir.path().join("known_hosts")
    }
    fn trust(&self, seed: u8) {
        keys::known_hosts::learn_known_hosts_path("127.0.0.1", self.port, key(seed).public_key(), self.known_hosts()).unwrap();
    }
    fn connect(&self, password: Option<&str>, keys: Vec<PathBuf>) -> SshClient {
        self.run(self.target(password, keys))
    }
    fn target(&self, password: Option<&str>, keys: Vec<PathBuf>) -> Target {
        Target {
            host: "127.0.0.1".into(),
            port: self.port,
            user: "pol".into(),
            password: password.map(|p| Zeroizing::new(p.to_string())),
            known_hosts: self.known_hosts(),
            keys,
            via: None,
        }
    }
    fn run(&self, t: Target) -> SshClient {
        let out = self.out.clone();
        SshClient::connect(t, (80, 24), Arc::new(move |b| out.lock().unwrap().extend_from_slice(b)), Arc::new(|| {}))
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }
}

fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let t = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(t.elapsed() < Duration::from_secs(20), "délai dépassé : {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_ready(c: &SshClient) {
    wait("connexion", || match c.status() {
        Status::Ready => Some(()),
        Status::Failed(e) => panic!("{e}"),
        _ => None,
    })
}

fn wait_failed(c: &SshClient) -> String {
    wait("échec", || match c.status() {
        Status::Failed(e) => Some(e),
        Status::Ready => panic!("connexion acceptée"),
        _ => None,
    })
}

fn wait_end(c: &SshClient) -> Status {
    wait("fin", || Some(c.status()).filter(|s| !matches!(s, Status::Connecting | Status::Ready)))
}

/// Relais TCP vers le serveur, pour couper le réseau à volonté.
fn relay(to: u16) -> (u16, impl FnOnce()) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let ends = Arc::new(Mutex::new(Vec::new()));
    let kept = ends.clone();
    std::thread::spawn(move || {
        let (a, _) = l.accept().unwrap();
        drop(l);
        let b = std::net::TcpStream::connect(("127.0.0.1", to)).unwrap();
        kept.lock().unwrap().extend([a.try_clone().unwrap(), b.try_clone().unwrap()]);
        let (mut a2, mut b2) = (a.try_clone().unwrap(), b.try_clone().unwrap());
        let (mut a, mut b) = (a, b);
        std::thread::spawn(move || std::io::copy(&mut a, &mut b));
        let _ = std::io::copy(&mut b2, &mut a2);
    });
    (port, move || ends.lock().unwrap().iter().for_each(|s| drop(s.shutdown(std::net::Shutdown::Both))))
}

#[test]
fn chaque_fin_de_session_donne_sa_cause() {
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let end = |sent: &[u8]| {
        let c = l.connect(Some("bon"), vec![]);
        wait_ready(&c);
        c.write(sent.to_vec());
        wait_end(&c)
    };
    assert_eq!(end(b"quitte"), Status::Closed, "code de sortie, même non nul");
    assert_eq!(end(b"exit\r"), Status::Closed, "fermeture sans code juste après une commande");
    assert!(matches!(end(b"coupe"), Status::Ended(_)), "fermeture sans code ni commande");
    assert!(matches!(end(b"tue"), Status::Ended(_)), "terminal tué par le serveur");
}

#[test]
fn coupure_reseau_distincte_d_un_refus() {
    let mut l = lab(Mode::Password, 1);
    let (port, cut) = relay(l.port);
    l.port = port;
    l.trust(1);
    let c = l.connect(Some("bon"), vec![]);
    wait_ready(&c);
    cut();
    assert!(matches!(wait_end(&c), Status::Lost(_)), "{:?}", c.status());
    // Le relais n'écoute plus : serveur injoignable, donc encore une panne de réseau.
    let c = l.connect(Some("bon"), vec![]);
    assert!(matches!(wait_end(&c), Status::Lost(_)), "{:?}", c.status());
}

fn wait_files(c: &SshClient) -> Files {
    wait("fichiers", || Some(c.files()).filter(|f| !f.busy))
}

#[test]
fn le_mot_de_passe_de_la_fiche_ouvre_le_terminal_sans_rien_demander() {
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let c = l.connect(Some("bon"), vec![]);
    wait_ready(&c);
    c.write(b"ls".to_vec());
    c.resize(100, 30);
    wait("écho", || (l.text().contains("echo:ls") && l.text().contains("taille:100x30")).then_some(()));
    assert!(l.text().contains("bienvenue"));
    c.write(b"exit\r".to_vec());
    wait("fin", || (c.status() == Status::Closed).then_some(()));
}

#[test]
fn hote_inconnu_demande_avant_d_envoyer_le_mot_de_passe() {
    let l = lab(Mode::Password, 1);
    let c = l.connect(Some("bon"), vec![]);
    let q = wait("question", || c.question());
    let Question::HostKey { fingerprint, other_known, .. } = q else { panic!("{q:?}") };
    assert_eq!(fingerprint, key(1).public_key().fingerprint(HashAlg::Sha256).to_string());
    assert!(!other_known);
    assert!(l.seen.lock().unwrap().is_empty(), "mot de passe envoyé avant l'accord");
    c.take_ask().unwrap().answer(Zeroizing::default());
    wait_ready(&c);
    drop(c);
    // La clé est retenue : plus de question la fois suivante.
    wait_ready(&l.connect(Some("bon"), vec![]));
}

#[test]
fn refuser_la_cle_d_hote_annule_sans_rien_enregistrer() {
    let l = lab(Mode::Password, 1);
    let c = l.connect(Some("bon"), vec![]);
    wait("question", || c.question());
    drop(c.take_ask());
    assert!(wait_failed(&c).contains("non acceptée"));
    assert!(!l.known_hosts().exists());
    assert!(l.seen.lock().unwrap().is_empty());
}

#[test]
fn cle_d_hote_changee_refusee_sans_question_ni_mot_de_passe() {
    let l = lab(Mode::Password, 1);
    l.trust(2);
    let c = l.connect(Some("bon"), vec![]);
    let e = wait_failed(&c);
    assert!(e.contains("a changé"), "{e}");
    assert!(c.question().is_none());
    assert!(l.seen.lock().unwrap().is_empty());
}

/// Diagnostic : la clé est lue et comparée, sans mot de passe envoyé ni clé enregistrée.
#[test]
fn cle_d_hote_lue_sans_s_identifier() {
    let l = lab(Mode::Password, 1);
    let read = || host_key(&l.target(Some("bon"), vec![]), Duration::from_secs(10)).unwrap();
    assert!(matches!(read(), HostKey::New(f) if f.starts_with("SHA256:")));
    assert!(!l.known_hosts().exists(), "rien n'est accepté à la place de l'utilisateur");
    l.trust(1);
    assert_eq!(read(), HostKey::Known);
    std::fs::remove_file(l.known_hosts()).unwrap();
    l.trust(2);
    assert!(matches!(read(), HostKey::Changed(_)));
    assert!(l.seen.lock().unwrap().is_empty());
}

#[test]
fn nom_introuvable_dit_comme_tel() {
    let l = lab(Mode::Password, 1);
    let c = l.run(Target { host: "serveur.invalid".into(), ..l.target(None, vec![]) });
    assert!(matches!(wait_end(&c), Status::Lost(e) if e.contains("introuvable (DNS)")));
}

#[test]
fn mot_de_passe_refuse_puis_saisi_a_la_main() {
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let c = l.connect(Some("faux"), vec![]);
    let q = wait("question", || c.question());
    assert!(matches!(q, Question::Secret { echo: false, .. }));
    c.take_ask().unwrap().answer(Zeroizing::new("bon".into()));
    wait_ready(&c);
    assert_eq!(*l.seen.lock().unwrap(), ["faux", "bon"]);
}

#[test]
fn abandonne_apres_trois_saisies_fausses() {
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let c = l.connect(None, vec![]);
    for _ in 0..3 {
        wait("question", || c.take_ask()).answer(Zeroizing::new("faux".into()));
    }
    assert!(wait_failed(&c).contains("refusée"));
}

#[test]
fn la_saisie_interactive_recoit_le_mot_de_passe_de_la_fiche() {
    let l = lab(Mode::Interactive, 1);
    l.trust(1);
    wait_ready(&l.connect(Some("bon"), vec![]));
    assert_eq!(*l.seen.lock().unwrap(), ["bon"]);
}

#[test]
fn cle_privee_acceptee_sans_mot_de_passe() {
    let l = lab(Mode::PublicKey, 1);
    l.trust(1);
    let path = l.dir.path().join("id_ed25519");
    std::fs::write(&path, key(42).to_openssh(Default::default()).unwrap().as_bytes()).unwrap();
    wait_ready(&l.connect(None, vec![path]));
}

#[test]
fn sftp_parcourt_envoie_recoit_renomme_et_supprime() {
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let remote = l.dir.path().join("distant");
    std::fs::create_dir(remote.join("zone")).unwrap();
    std::fs::write(remote.join("a.txt"), b"bonjour").unwrap();
    let c = l.connect(Some("bon"), vec![]);
    wait_ready(&c);

    c.file(FileCmd::List(String::new()));
    let f = wait_files(&c);
    assert_eq!(f.error, None);
    assert_eq!(f.path, "/");
    // Dossiers d'abord.
    assert_eq!(f.entries.iter().map(|e| (e.name.as_str(), e.dir)).collect::<Vec<_>>(), [("zone", true), ("a.txt", false)]);
    assert_eq!(f.entries[1].size, 7);

    // Plus gros qu'un bloc SFTP : l'ordre des morceaux compte.
    let big: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
    let local = l.dir.path().join("gros.bin");
    std::fs::write(&local, &big).unwrap();
    c.file(FileCmd::Upload { local, remote: join("/", "gros.bin") });
    let f = wait_files(&c);
    assert_eq!(f.error, None);
    assert!(f.entries.iter().any(|e| e.name == "gros.bin"));
    assert!(std::fs::read(remote.join("gros.bin")).unwrap() == big);

    let back = l.dir.path().join("retour.bin");
    c.file(FileCmd::Download { remote: "/gros.bin".into(), local: back.clone() });
    assert_eq!(wait_files(&c).error, None);
    assert!(std::fs::read(&back).unwrap() == big);
    assert!(!l.dir.path().join("retour.bin.part").exists());

    c.file(FileCmd::Rename { from: "/gros.bin".into(), to: "/zone/petit.bin".into() });
    assert_eq!(wait_files(&c).error, None);
    c.file(FileCmd::Delete { path: "/zone".into(), dir: true });
    assert!(wait_files(&c).error.unwrap().contains("doit être vide"));
    assert!(remote.join("zone/petit.bin").exists());
    c.file(FileCmd::Delete { path: "/zone/petit.bin".into(), dir: false });
    assert_eq!(wait_files(&c).error, None);
    c.file(FileCmd::Mkdir("/neuf".into()));
    let f = wait_files(&c);
    assert!(f.entries.iter().any(|e| e.name == "neuf" && e.dir));
}

#[test]
fn chemins_distants_et_noms_locaux_surs() {
    assert_eq!(join("/", "a"), "/a");
    assert_eq!(join("/home/pol", "a"), "/home/pol/a");
    assert_eq!(parent("/home/pol"), "/home");
    assert_eq!(parent("/home"), "/");
    assert_eq!(parent("/"), "/");
    assert_eq!(local_name("..\\..\\x.exe"), ".._.._x.exe");
    assert_eq!(local_name("a:b?.txt"), "a_b_.txt");
    assert_eq!(local_name(".."), "fichier");
}

#[test]
fn rebond_ssh_deux_cles_deux_mots_de_passe() {
    let (bastion, cible) = (lab(Mode::Password, 1), lab(Mode::Password, 2));
    bastion.trust(1);
    // La clé de la cible n'est pas connue : la question nomme la cible, pas le rebond.
    let via = bastion.target(Some("bon"), vec![]);
    let c = cible.run(Target { host: "localhost".into(), ..cible.target(None, vec![]) }.through(Some(via.clone())));
    let ask = wait("clé de la cible", || c.take_ask());
    assert!(matches!(&ask.question, Question::HostKey { host, .. } if host == "localhost"));
    ask.answer(Default::default());
    let ask = wait("mot de passe", || c.take_ask());
    assert!(matches!(&ask.question, Question::Secret { host, .. } if host == "localhost"));
    ask.answer(Zeroizing::new("bon".into()));
    wait_ready(&c);
    c.write(b"exit\r".to_vec());
    assert_eq!(wait_end(&c), Status::Closed);
    assert_eq!((bastion.seen.lock().unwrap().len(), cible.seen.lock().unwrap().len()), (1, 1));

    // Cible muette ou interdite : la cause cite le rebond.
    let c = cible.run(Target { port: 1, ..cible.target(None, vec![]) }.through(Some(via.clone())));
    assert_eq!(wait_end(&c), Status::Lost("127.0.0.1 ne répond pas sur le port 1 depuis 127.0.0.1".into()));
    let c = cible.run(Target { host: "interdit".into(), ..cible.target(None, vec![]) }.through(Some(via.clone())));
    assert!(wait_failed(&c).contains("interdit les rebonds"));
    // Clé du rebond changée : rien n'atteint la cible.
    let menteur = lab(Mode::Password, 9);
    menteur.trust(1);
    let c = cible.run(cible.target(Some("bon"), vec![]).through(Some(menteur.target(Some("bon"), vec![]))));
    assert!(wait_failed(&c).contains("a changé"));
    assert!(menteur.seen.lock().unwrap().is_empty());
}

/// Serveur TCP qui répond « > » suivi de ce qu'il reçoit.
fn echo() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let (mut s, mut b) = (s, [0u8; 256]);
                while let Ok(n @ 1..) = s.read(&mut b) {
                    let _ = s.write_all(&[b">", &b[..n]].concat());
                }
            });
        }
    });
    port
}

fn tcp(port: u16) -> std::net::TcpStream {
    let s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s
}

fn says(s: &mut std::net::TcpStream, text: &[u8]) -> String {
    s.write_all(text).unwrap();
    let mut b = vec![0u8; text.len() + 1];
    s.read_exact(&mut b).unwrap();
    String::from_utf8(b).unwrap()
}

#[test]
fn tunnel_direct_puis_coupure_puis_reprise() {
    use crate::tunnel::{Route, Tunnel};
    let l = lab(Mode::Password, 1);
    let (port, cut) = relay(l.port);
    keys::known_hosts::learn_known_hosts_path("127.0.0.1", port, key(1).public_key(), l.known_hosts()).unwrap();
    let via = Target { port, ..l.target(Some("bon"), vec![]) };
    let t = Tunnel::start(via, Route { host: "127.0.0.1".into(), port: echo(), socks: false }, 0, Arc::new(|| {})).unwrap();
    // Une connexion locale ouverte avant le rebond attend, puis passe.
    let mut a = tcp(t.port());
    assert_eq!(says(&mut a, b"un"), ">un");
    assert_eq!(says(&mut tcp(t.port()), b"\x05deux"), ">\x05deux", "sans proxy, tout va au serveur");
    assert_eq!(t.status(), Status::Ready);
    cut();
    wait("coupure", || matches!(t.status(), Status::Lost(_)).then_some(()));
    // Le rebond reste injoignable : l'échec revient, le port local ne change pas.
    t.reconnect();
    assert_eq!(t.status(), Status::Connecting);
    wait("échec", || matches!(t.status(), Status::Lost(_)).then_some(()));
    let p = t.port();
    drop(t);
    wait("port rendu", || std::net::TcpListener::bind(("127.0.0.1", p)).ok());
}

#[test]
fn tunnel_socks_nom_resolu_par_le_rebond() {
    use crate::tunnel::{Route, Tunnel};
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let (dest, other) = (echo(), echo());
    let route = Route { host: "127.0.0.1".into(), port: dest, socks: true };
    let t = Tunnel::start(l.target(Some("bon"), vec![]), route, 0, Arc::new(|| {})).unwrap();
    let ask = |name: &str, port: u16| {
        let mut s = tcp(t.port());
        s.write_all(&[5, 1, 0]).unwrap();
        let mut b = [0u8; 2];
        s.read_exact(&mut b).unwrap();
        assert_eq!(b, [5, 0]);
        s.write_all(&[&[5, 1, 0, 3, name.len() as u8], name.as_bytes(), &port.to_be_bytes()].concat()).unwrap();
        let mut r = [0u8; 10];
        s.read_exact(&mut r).unwrap();
        (s, r[1])
    };
    // « .essai » n'existe que pour le serveur d'essai : ce PC ne le résout pas.
    let (mut s, code) = ask("intranet.essai", other);
    assert_eq!((code, says(&mut s, b"page").as_str()), (0, ">page"));
    assert_eq!(ask("127.0.0.1", 1).1, 4, "injoignable");
    // Lecture du certificat : connexion ordinaire, vers le serveur de la fiche.
    assert_eq!(says(&mut tcp(t.port()), b"\x16tls"), ">\x16tls");
}

#[test]
fn tunnel_mot_de_passe_refuse_puis_relance() {
    use crate::tunnel::{Route, Tunnel};
    let l = lab(Mode::Password, 1);
    l.trust(1);
    let route = Route { host: "127.0.0.1".into(), port: echo(), socks: false };
    let t = Tunnel::start(l.target(Some("faux"), vec![]), route, 0, Arc::new(|| {})).unwrap();
    drop(wait("question", || t.take_ask()));
    wait("annulé", || matches!(t.status(), Status::Failed(_)).then_some(()));
    assert_eq!(l.seen.lock().unwrap().as_slice(), ["faux"]);
    t.reconnect();
    wait("question", || t.take_ask()).answer(Zeroizing::new("bon".into()));
    wait("prêt", || (t.status() == Status::Ready).then_some(()));
}

/// Lecture sans terminal : plusieurs commandes sur une seule connexion, un seul mot de passe envoyé.
#[test]
fn commande_sans_terminal() {
    use crate::vitals::Shell;
    let lab = lab(Mode::Password, 1);
    lab.trust(1);
    let mut r = Remote::open(lab.target(Some("bon"), vec![]), Duration::from_secs(20)).unwrap();
    assert_eq!(r.run("uname -s\n").unwrap(), "lu:9");
    // Plus long qu'une fenêtre SSH : rien ne se perd.
    assert_eq!(r.run(&"x".repeat(200_000)).unwrap(), "lu:200000");
    assert_eq!(lab.seen.lock().unwrap().as_slice(), ["bon"]);
    r.limit = Duration::from_millis(200);
    assert_eq!(r.run("rien"), Err(Error::Timeout), "un serveur muet ne bloque pas la lecture");
}

/// Personne ne répond aux questions : chaque refus dit pourquoi, et le mot de passe n'est essayé qu'une fois.
#[test]
fn commande_refusee_sans_question() {
    let limit = Duration::from_secs(20);
    let lab = lab(Mode::Password, 1);
    let open = |t: Target| Remote::open(t, limit).err().expect("refus");
    assert!(matches!(open(lab.target(Some("bon"), vec![])), Error::Other(m) if m.contains("jamais été acceptée")));
    assert!(lab.seen.lock().unwrap().is_empty() && !lab.known_hosts().exists(), "rien envoyé ni accepté");
    lab.trust(1);
    assert_eq!(open(lab.target(Some("faux"), vec![])), Error::Login(String::new()));
    assert_eq!(lab.seen.lock().unwrap().as_slice(), ["faux"], "un seul essai");
    assert!(matches!(open(lab.target(None, vec![])), Error::Login(m) if m.contains("mot de passe")));
    assert!(
        matches!(open(Target { user: String::new(), ..lab.target(Some("bon"), vec![]) }), Error::Login(m) if m.contains("utilisateur"))
    );
    assert!(matches!(open(Target { host: "hote.invalid".into(), ..lab.target(Some("bon"), vec![]) }), Error::Unreachable(_)));
    assert_eq!(lab.seen.lock().unwrap().len(), 1);
}
