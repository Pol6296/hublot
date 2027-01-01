//! Client SSH interne (`russh`) : terminal et fichiers SFTP sur une seule
//! connexion. Aucun programme externe.
//!
//! La clé d'hôte est vérifiée avant tout envoi de mot de passe : inconnue, elle
//! est soumise à l'utilisateur ; changée, la connexion est refusée.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use russh::client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{ChannelMsg, Disconnect, MethodKind};
use russh_sftp::client::SftpSession;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};
use zeroize::Zeroizing;

use crate::hyper::Error;

/// Rappel appelé quand l'état change (redessiner l'interface).
pub type Notify = Arc<dyn Fn() + Send + Sync>;
/// Octets reçus du serveur, à donner au terminal.
pub type Output = Arc<dyn Fn(&[u8]) + Send + Sync>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Saisies de mot de passe acceptées avant d'abandonner.
const MAX_PROMPTS: u32 = 3;

#[derive(Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<Zeroizing<String>>,
    /// Fichier des clés d'hôtes connues.
    pub known_hosts: PathBuf,
    /// Clés privées essayées (`~/.ssh/id_*`).
    pub keys: Vec<PathBuf>,
    /// Serveur de rebond : la connexion passe par lui.
    pub via: Option<Box<Target>>,
}

impl Target {
    /// Cible avec les fichiers habituels d'OpenSSH (`%USERPROFILE%\.ssh`).
    pub fn new(host: &str, port: u16, user: &str, password: Option<Zeroizing<String>>) -> Self {
        let dir = std::env::home_dir().unwrap_or_default().join(".ssh");
        let keys = ["id_ed25519", "id_ecdsa", "id_rsa"].iter().map(|n| dir.join(n)).filter(|p| p.is_file()).collect();
        Self {
            host: host.trim().trim_start_matches('[').trim_end_matches(']').to_string(),
            port,
            user: user.trim().to_string(),
            password: password.filter(|p| !p.is_empty()),
            known_hosts: dir.join("known_hosts"),
            keys,
            via: None,
        }
    }

    pub fn through(mut self, via: Option<Target>) -> Self {
        self.via = via.map(Box::new);
        self
    }
}

/// Ce que la connexion demande à l'utilisateur ; `host` : le serveur concerné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    HostKey {
        host: String,
        algorithm: String,
        fingerprint: String,
        /// Une clé d'un autre type est déjà connue pour cet hôte : à signaler.
        other_known: bool,
    },
    User {
        host: String,
    },
    Secret {
        host: String,
        prompt: String,
        echo: bool,
        /// La réponse précédente a été refusée.
        retry: bool,
    },
}

/// Question en attente. La lâcher sans répondre annule la connexion.
pub struct Ask {
    pub question: Question,
    reply: oneshot::Sender<Zeroizing<String>>,
}

impl Ask {
    pub fn answer(self, text: Zeroizing<String>) {
        let _ = self.reply.send(text);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Ready,
    /// L'utilisateur a quitté le terminal.
    Closed,
    /// Terminal fermé par le serveur.
    Ended(String),
    /// Réseau coupé ou serveur injoignable.
    Lost(String),
    Failed(String),
}

/// Erreur due au réseau, jamais à un refus.
#[derive(Debug)]
struct Net(String);

impl std::fmt::Display for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Net {}

/// Fermeture sans code de sortie (commutateurs, pare-feu) : volontaire si l'on vient de taper.
const JUST_TYPED: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    pub name: String,
    pub dir: bool,
    pub link: bool,
    pub size: u64,
    /// Secondes Unix.
    pub modified: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub name: String,
    pub done: u64,
    pub total: u64,
    pub upload: bool,
}

/// Vue SFTP partagée avec l'interface.
#[derive(Debug, Clone, Default)]
pub struct Files {
    pub path: String,
    /// Partagé : l'interface relit cette vue à chaque image.
    pub entries: Arc<Vec<RemoteFile>>,
    pub busy: bool,
    pub error: Option<String>,
    /// Dernière opération réussie.
    pub info: Option<String>,
    pub transfer: Option<Transfer>,
}

#[derive(Debug, Clone)]
pub enum FileCmd {
    /// Chemin vide = dossier personnel.
    List(String),
    Download {
        remote: String,
        local: PathBuf,
    },
    Upload {
        local: PathBuf,
        remote: String,
    },
    Mkdir(String),
    Rename {
        from: String,
        to: String,
    },
    /// Un dossier doit être vide.
    Delete {
        path: String,
        dir: bool,
    },
}

enum Cmd {
    Data(Vec<u8>),
    Resize(u16, u16),
    File(FileCmd),
}

pub(crate) struct Shared {
    pub(crate) status: Mutex<Status>,
    pub(crate) ask: Mutex<Option<Ask>>,
    files: Mutex<Files>,
    cancel: AtomicBool,
    notify: Notify,
    /// Personne pour répondre : la dernière question posée est notée, et reste sans réponse.
    quiet: bool,
    unanswered: Mutex<Option<Question>>,
}

impl Shared {
    pub(crate) fn new(notify: Notify) -> Arc<Self> {
        Arc::new(Self {
            status: Mutex::new(Status::Connecting),
            ask: Mutex::new(None),
            files: Mutex::new(Files::default()),
            cancel: AtomicBool::new(false),
            notify,
            quiet: false,
            unanswered: Mutex::new(None),
        })
    }

    fn quiet() -> Arc<Self> {
        let mut s = Self::new(Arc::new(|| {}));
        if let Some(s) = Arc::get_mut(&mut s) {
            s.quiet = true;
        }
        s
    }

    pub(crate) fn set_status(&self, s: Status) {
        *self.status.lock().unwrap() = s;
        (self.notify)();
    }

    async fn ask(&self, question: Question) -> Option<Zeroizing<String>> {
        if self.quiet {
            *self.unanswered.lock().unwrap() = Some(question);
            return None;
        }
        let (reply, rx) = oneshot::channel();
        *self.ask.lock().unwrap() = Some(Ask { question, reply });
        (self.notify)();
        rx.await.ok()
    }

    fn files(&self, f: impl FnOnce(&mut Files)) {
        f(&mut self.files.lock().unwrap());
        (self.notify)();
    }
}

pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("hublot-ssh").enable_all().build().expect("fil SSH")
    })
}

/// Connexion SSH vivante ; la lâcher la ferme.
pub struct SshClient {
    shared: Arc<Shared>,
    tx: mpsc::UnboundedSender<Cmd>,
    task: tokio::task::AbortHandle,
}

impl Drop for SshClient {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl SshClient {
    pub fn connect(target: Target, size: (u16, u16), output: Output, notify: Notify) -> Self {
        let shared = Shared::new(notify);
        let (tx, rx) = mpsc::unbounded_channel();
        let s = shared.clone();
        let task = runtime().spawn(async move {
            let end = match run(target, size, output, rx, s.clone()).await {
                Ok(end) => end,
                Err(e) => failure(e),
            };
            s.ask.lock().unwrap().take();
            s.set_status(end);
        });
        Self { shared, tx, task: task.abort_handle() }
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn question(&self) -> Option<Question> {
        self.shared.ask.lock().unwrap().as_ref().map(|a| a.question.clone())
    }

    /// Retire la question en attente pour y répondre (ou l'annuler en la lâchant).
    pub fn take_ask(&self) -> Option<Ask> {
        self.shared.ask.lock().unwrap().take()
    }

    pub fn write(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(Cmd::Data(bytes));
    }

    /// Écriture détachée du client, pour les réponses automatiques du terminal.
    pub fn writer(&self) -> impl Fn(Vec<u8>) + Send + Sync + 'static {
        let tx = self.tx.clone();
        move |b| drop(tx.send(Cmd::Data(b)))
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.tx.send(Cmd::Resize(cols, rows));
    }

    pub fn files(&self) -> Files {
        self.shared.files.lock().unwrap().clone()
    }

    pub fn file(&self, cmd: FileCmd) {
        self.shared.files(|f| {
            f.busy = true;
            f.error = None;
            f.info = None;
        });
        let _ = self.tx.send(Cmd::File(cmd));
    }

    pub fn cancel_transfer(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }
}

/// Ce que l'on sait de la clé d'un serveur, sans s'y identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKey {
    Known,
    /// Jamais acceptée ; empreinte SHA-256.
    New(String),
    /// Différente de celle acceptée ; ligne de `known_hosts`.
    Changed(usize),
}

struct Peek {
    host: String,
    port: u16,
    known_hosts: PathBuf,
    seen: Arc<Mutex<Option<HostKey>>>,
}

impl client::Handler for Peek {
    type Error = anyhow::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool> {
        if let PublicKeyOrCertificate::PublicKey { key, .. } = key {
            let found = match keys::known_hosts::check_known_hosts_path(&self.host, self.port, key, &self.known_hosts) {
                Ok(true) => Some(HostKey::Known),
                Ok(false) => Some(HostKey::New(key.fingerprint(HashAlg::Sha256).to_string())),
                Err(keys::Error::KeyChanged { line }) => Some(HostKey::Changed(line)),
                Err(_) => None,
            };
            *self.seen.lock().unwrap() = found;
        }
        // Rien de plus à savoir : la connexion s'arrête avant tout identifiant.
        Ok(false)
    }
}

/// Lit la clé du serveur et la compare à `known_hosts`, sans rien envoyer d'autre ni rien enregistrer.
pub fn host_key(t: &Target, limit: Duration) -> Result<HostKey> {
    let seen = Arc::new(Mutex::new(None));
    let peek = Peek { host: t.host.clone(), port: t.port, known_hosts: t.known_hosts.clone(), seen: seen.clone() };
    let config = Arc::new(client::Config { preferred: preferred(t), ..Default::default() });
    let failed = runtime().block_on(async {
        let connect = async { client::connect_stream(config, dial(&t.host, t.port).await?, peek).await.map(|_| ()) };
        match tokio::time::timeout(limit, connect).await {
            Ok(r) => r.err(),
            Err(_) => Some(anyhow!(tr!("pas de réponse SSH"))),
        }
    });
    let found = seen.lock().unwrap().take();
    found.ok_or_else(|| failed.unwrap_or_else(|| anyhow!(tr!("clé du serveur illisible"))))
}

pub(crate) struct Checker {
    host: String,
    port: u16,
    known_hosts: PathBuf,
    shared: Arc<Shared>,
}

impl client::Handler for Checker {
    type Error = anyhow::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            bail!(tr!("clé d'hôte sous forme de certificat : non gérée"));
        };
        match keys::known_hosts::check_known_hosts_path(&self.host, self.port, key, &self.known_hosts) {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(keys::Error::KeyChanged { line }) => bail!(tr!(
                "la clé de {} a changé : connexion refusée. Si le serveur a bien été réinstallé, retire la ligne {line} de {}",
                self.host,
                self.known_hosts.display(),
                line = line
            )),
            Err(e) => return Err(anyhow!(e).context(tr!("lecture de known_hosts"))),
        }
        let other_known = keys::known_hosts::known_host_keys_path(&self.host, self.port, &self.known_hosts).is_ok_and(|v| !v.is_empty());
        let question = Question::HostKey {
            host: self.host.clone(),
            algorithm: key.algorithm().to_string(),
            fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
            other_known,
        };
        if self.shared.ask(question).await.is_none() {
            bail!(tr!("connexion annulée : clé d'hôte non acceptée"));
        }
        keys::known_hosts::learn_known_hosts_path(&self.host, self.port, key, &self.known_hosts).context(tr!("écriture de known_hosts"))?;
        Ok(true)
    }
}

/// Préférences par défaut, les types de clé déjà connus pour l'hôte en tête :
/// le serveur présente alors la clé que l'on sait vérifier.
fn preferred(t: &Target) -> russh::Preferred {
    let mut p = russh::Preferred::default();
    let known: Vec<_> = keys::known_hosts::known_host_keys_path(&t.host, t.port, &t.known_hosts)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, k)| k.algorithm())
        .collect();
    let mut algos = p.key.to_vec();
    // Tous les types RSA (SHA-1, SHA-2) valent pour une même clé RSA.
    algos.sort_by_key(|a| !known.iter().any(|k| k == a || (k.clone().is_rsa() && a.clone().is_rsa())));
    p.key = Cow::Owned(algos);
    p
}

/// État final d'une connexion en erreur : coupure ou refus.
pub(crate) fn failure(e: anyhow::Error) -> Status {
    match e.downcast_ref::<Net>() {
        Some(net) => Status::Lost(net.to_string()),
        None => Status::Failed(format!("{e:#}")),
    }
}

/// Connexion authentifiée. Les rebonds vivent autant qu'elle.
pub(crate) struct Conn {
    pub handle: Arc<Handle<Checker>>,
    _via: Option<Box<Conn>>,
}

/// Ouvre un canal vers `host:port` depuis le serveur connecté.
pub(crate) async fn forward(h: &Handle<Checker>, from: &str, host: &str, port: u16) -> Result<russh::Channel<client::Msg>> {
    let opening = h.channel_open_direct_tcpip(host, port.into(), "127.0.0.1", 0);
    match tokio::time::timeout(CONNECT_TIMEOUT, opening).await {
        Ok(Ok(c)) => Ok(c),
        Ok(Err(russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::AdministrativelyProhibited))) => {
            bail!(tr!("{from} interdit les rebonds (AllowTcpForwarding dans sa configuration SSH)", from = from))
        }
        Ok(Err(russh::Error::ChannelOpenFailure(_))) | Err(_) => {
            Err(Net(tr!("{host} ne répond pas sur le port {port} depuis {from}", host = host, port = port, from = from)).into())
        }
        Ok(Err(_)) => Err(Net(tr!("{from} a coupé la connexion", from = from)).into()),
    }
}

/// Connecte et authentifie `target`, en passant par ses rebonds.
pub(crate) fn open(mut target: Target, shared: Arc<Shared>) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Conn>> + Send>> {
    Box::pin(async move {
        let via = match target.via.take() {
            Some(t) => {
                let name = t.host.clone();
                let conn = open(*t, shared.clone()).await.with_context(|| tr!("rebond par {name}", name = name))?;
                Some((name, Box::new(conn)))
            }
            None => None,
        };
        let config = Arc::new(client::Config {
            keepalive_interval: Some(Duration::from_secs(15)),
            nodelay: true,
            preferred: preferred(&target),
            ..Default::default()
        });
        let checker =
            Checker { host: target.host.clone(), port: target.port, known_hosts: target.known_hosts.clone(), shared: shared.clone() };
        let connected = match &via {
            Some((name, conn)) => {
                let channel = forward(&conn.handle, name, &target.host, target.port).await?;
                client::connect_stream(config, channel.into_stream(), checker).await
            }
            None => client::connect_stream(config, dial(&target.host, target.port).await?, checker).await,
        };
        let mut handle = connected.map_err(|e| match e.downcast_ref::<russh::Error>() {
            Some(russh::Error::IO(_) | russh::Error::HUP | russh::Error::Disconnect | russh::Error::ConnectionTimeout) => {
                anyhow!(Net(tr!("{} a coupé la connexion", target.host)))
            }
            _ => e,
        })?;
        authenticate(&mut handle, &shared, target).await?;
        Ok(Conn { handle: Arc::new(handle), _via: via.map(|(_, c)| c) })
    })
}

async fn dial(host: &str, port: u16) -> Result<tokio::net::TcpStream> {
    let stream = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect((host, port)))
        .await
        .map_err(|_| Net(tr!("{host} ne répond pas sur le port {port}", host = host, port = port)))?
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::ConnectionRefused => Net(tr!("{host} refuse la connexion sur le port {port}", host = host, port = port)),
            _ if crate::diag::name_error(&e) => Net(tr!("le nom {host} est introuvable (DNS)", host = host)),
            _ => Net(tr!("{host} est injoignable", host = host)),
        })?;
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

async fn run(
    target: Target,
    size: (u16, u16),
    output: Output,
    mut rx: mpsc::UnboundedReceiver<Cmd>,
    shared: Arc<Shared>,
) -> Result<Status> {
    let conn = open(target, shared.clone()).await?;
    let handle = conn.handle.clone();
    let channel = handle.channel_open_session().await.context(tr!("ouverture du terminal"))?;
    channel.request_pty(false, "xterm-256color", size.0.into(), size.1.into(), 0, 0, &[]).await?;
    channel.request_shell(false).await?;
    let (mut read, write) = channel.split();
    shared.set_status(Status::Ready);

    let (file_tx, file_rx) = mpsc::unbounded_channel();
    // Les transferts ne bloquent pas le terminal ; `JoinSet` les arrête avec la session.
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(files_task(handle.clone(), file_rx, shared.clone()));

    let lost = || Net(tr!("Connexion coupée").into());
    let mut exited = false;
    let mut typed: Option<std::time::Instant> = None;
    let end = loop {
        tokio::select! {
            msg = read.wait() => match msg {
                Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                    output(&data);
                    (shared.notify)();
                }
                Some(ChannelMsg::ExitStatus { .. }) => exited = true,
                Some(ChannelMsg::ExitSignal { .. }) => break Status::Ended(tr!("Session fermée par le serveur").into()),
                Some(ChannelMsg::Close) if exited || typed.is_some_and(|t| t.elapsed() < JUST_TYPED) => break Status::Closed,
                Some(ChannelMsg::Close) => break Status::Ended(tr!("Session fermée par le serveur").into()),
                None if exited => break Status::Closed,
                None => return Err(lost().into()),
                _ => {}
            },
            cmd = rx.recv() => match cmd {
                Some(Cmd::Data(d)) => {
                    if d.iter().any(|b| matches!(b, b'\r' | b'\n' | 4)) {
                        typed = Some(std::time::Instant::now());
                    }
                    // Un envoi impossible : la vraie cause arrive par `read`.
                    let _ = write.data_bytes(d).await;
                }
                Some(Cmd::Resize(c, r)) => drop(write.window_change(c.into(), r.into(), 0, 0).await),
                Some(Cmd::File(f)) => { let _ = file_tx.send(f); }
                None => break Status::Closed,
            },
        }
    };
    let _ = handle.disconnect(Disconnect::ByApplication, "", "").await;
    Ok(end)
}

async fn authenticate(h: &mut Handle<Checker>, shared: &Shared, t: Target) -> Result<()> {
    let host = t.host.clone();
    let user = if t.user.is_empty() {
        let u = shared.ask(Question::User { host: host.clone() }).await.context(tr!("connexion annulée"))?;
        if u.trim().is_empty() {
            bail!(tr!("aucun utilisateur indiqué"));
        }
        u.trim().to_string()
    } else {
        t.user
    };
    let mut methods = match h.authenticate_none(&user).await? {
        AuthResult::Success => return Ok(()),
        AuthResult::Failure { remaining_methods, .. } => remaining_methods,
    };
    let had_password = t.password.is_some();
    let mut stored = t.password;
    let mut keys = t.keys.into_iter();
    let mut prompts = 0;
    loop {
        // Mot de passe de la fiche d'abord ; sinon les clés, puis la saisie.
        if stored.is_none() && methods.contains(&MethodKind::PublicKey) {
            if let Some(path) = keys.next() {
                let Some(key) = load_key(&host, &path, shared).await else { continue };
                let hash = h.best_supported_rsa_hash().await?.flatten();
                match h.authenticate_publickey(&user, PrivateKeyWithHashAlg::new(Arc::new(key), hash)).await? {
                    AuthResult::Success => return Ok(()),
                    AuthResult::Failure { remaining_methods, .. } => methods = remaining_methods,
                }
                continue;
            }
        }
        if stored.is_none() {
            if prompts == MAX_PROMPTS {
                bail!(tr!("authentification refusée après {MAX_PROMPTS} essais", MAX_PROMPTS = MAX_PROMPTS));
            }
            prompts += 1;
        }
        if methods.contains(&MethodKind::Password) {
            let pw = match stored.take() {
                Some(p) => p,
                None => {
                    let q = Question::Secret {
                        host: host.clone(),
                        prompt: tr!("Mot de passe de {user}", user = user),
                        echo: false,
                        retry: had_password || prompts > 1,
                    };
                    shared.ask(q).await.context(tr!("connexion annulée"))?
                }
            };
            match h.authenticate_password(&user, pw.as_str()).await? {
                AuthResult::Success => return Ok(()),
                AuthResult::Failure { remaining_methods, .. } => methods = remaining_methods,
            }
        } else if methods.contains(&MethodKind::KeyboardInteractive) {
            let mut r = h.authenticate_keyboard_interactive_start(&user, None).await?;
            loop {
                match r {
                    KeyboardInteractiveAuthResponse::Success => return Ok(()),
                    KeyboardInteractiveAuthResponse::Failure { remaining_methods, .. } => {
                        methods = remaining_methods;
                        stored = None;
                        break;
                    }
                    KeyboardInteractiveAuthResponse::InfoRequest { prompts: asked, .. } => {
                        let mut answers = Vec::with_capacity(asked.len());
                        for p in asked {
                            // Le mot de passe de la fiche ne répond qu'une fois, à une saisie masquée.
                            let a = match stored.take_if(|_| !p.echo) {
                                Some(s) => s,
                                None => {
                                    let q = Question::Secret { host: host.clone(), prompt: p.prompt, echo: p.echo, retry: prompts > 1 };
                                    shared.ask(q).await.context(tr!("connexion annulée"))?
                                }
                            };
                            answers.push(a.to_string());
                        }
                        r = h.authenticate_keyboard_interactive_respond(answers).await?;
                    }
                }
            }
        } else {
            bail!(tr!("authentification refusée : le serveur n'accepte ni mot de passe ni aucune de tes clés"));
        }
    }
}

/// Clé privée ; sa phrase secrète est demandée si besoin. `None` = clé ignorée.
async fn load_key(host: &str, path: &Path, shared: &Shared) -> Option<keys::PrivateKey> {
    match keys::load_secret_key(path, None) {
        Ok(k) => Some(k),
        Err(keys::Error::KeyIsEncrypted) => {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let pass = shared
                .ask(Question::Secret {
                    host: host.into(),
                    prompt: tr!("Phrase secrète de la clé {name}", name = name),
                    echo: false,
                    retry: false,
                })
                .await?;
            keys::load_secret_key(path, Some(&pass)).ok()
        }
        Err(_) => None,
    }
}

// ---------- Commandes sans terminal ----------

/// Ce qu'une commande peut écrire : au-delà, le serveur n'est pas celui que l'on croit.
const MAX_OUTPUT: usize = 4 << 20;

/// Connexion sans terminal ni question : elle échoue plutôt que de demander.
/// Le mot de passe de la fiche n'est envoyé qu'une fois.
pub struct Remote {
    conn: Conn,
    limit: Duration,
}

impl Remote {
    /// À appeler hors du fil d'affichage.
    pub fn open(target: Target, limit: Duration) -> Result<Self, Error> {
        let shared = Shared::quiet();
        let had_password = target.password.is_some();
        let opened = runtime().block_on(async { tokio::time::timeout(limit, open(target, shared.clone())).await });
        match opened {
            Ok(Ok(conn)) => Ok(Self { conn, limit }),
            Err(_) => Err(Error::Timeout),
            Ok(Err(e)) => Err(match (e.downcast_ref::<Net>(), shared.unanswered.lock().unwrap().take()) {
                (Some(net), _) => Error::Unreachable(net.to_string()),
                (None, Some(Question::HostKey { host, .. })) => {
                    Error::Other(tr!("la clé SSH de {host} n'a jamais été acceptée : ouvre une fois une session", host = host))
                }
                (None, Some(Question::User { .. })) => Error::Login(tr!("la fiche n'a pas d'utilisateur").into()),
                (None, Some(Question::Secret { .. })) if had_password => Error::Login(String::new()),
                (None, Some(Question::Secret { .. })) => Error::Login(tr!("la fiche n'a pas de mot de passe enregistré").into()),
                (None, None) => Error::Other(format!("{e:#}")),
            }),
        }
    }
}

impl crate::vitals::Shell for Remote {
    fn run(&mut self, script: &str) -> Result<String, Error> {
        let work = async {
            let channel = self.conn.handle.channel_open_session().await?;
            let (mut read, write) = channel.split();
            write.exec(true, "sh").await?;
            write.data_bytes(script.as_bytes().to_vec()).await?;
            write.eof().await?;
            let mut out = Vec::new();
            while let Some(msg) = read.wait().await {
                match msg {
                    ChannelMsg::Data { data } if out.len() + data.len() <= MAX_OUTPUT => out.extend_from_slice(&data),
                    ChannelMsg::Data { .. } => bail!(tr!("réponse trop longue")),
                    ChannelMsg::Failure => bail!(tr!("ce serveur n'accepte pas de commande")),
                    _ => {}
                }
            }
            Ok(String::from_utf8_lossy(&out).into_owned())
        };
        match runtime().block_on(async { tokio::time::timeout(self.limit, work).await }) {
            Err(_) => Err(Error::Timeout),
            Ok(Ok(text)) => Ok(text),
            Ok(Err(_)) if self.conn.handle.is_closed() => Err(Error::Unreachable(tr!("Connexion coupée").into())),
            Ok(Err(e)) => Err(Error::Other(format!("{e:#}"))),
        }
    }
}

// ---------- SFTP ----------

/// Joint un nom à un dossier distant.
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// Dossier parent d'un chemin distant absolu.
pub fn parent(path: &str) -> String {
    match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((p, _)) => p.into(),
    }
}

/// Nom de fichier Windows sûr à partir d'un nom distant (qui n'est pas de confiance).
pub fn local_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let s = s.trim_end_matches(['.', ' ']);
    if s.is_empty() {
        tr!("fichier").into()
    } else {
        s.into()
    }
}

async fn files_task(handle: Arc<Handle<Checker>>, mut rx: mpsc::UnboundedReceiver<FileCmd>, shared: Arc<Shared>) {
    let mut sftp: Option<SftpSession> = None;
    while let Some(cmd) = rx.recv().await {
        let r = async {
            if sftp.is_none() {
                let ch = handle.channel_open_session().await?;
                ch.request_subsystem(true, "sftp").await?;
                sftp = Some(SftpSession::new(ch.into_stream()).await.context(tr!("ce serveur ne propose pas SFTP"))?);
            }
            file_cmd(sftp.as_ref().unwrap(), cmd, &shared).await
        }
        .await;
        shared.files(|f| {
            f.busy = false;
            f.transfer = None;
            match r {
                Ok(info) => f.info = info,
                Err(e) => f.error = Some(format!("{e:#}")),
            }
        });
    }
}

async fn list(s: &SftpSession, path: &str, shared: &Shared) -> Result<()> {
    let path = s.canonicalize(if path.is_empty() { "." } else { path }).await?.to_string();
    let mut entries = Vec::new();
    for e in s.read_dir(path.as_str()).await? {
        let name = e.file_name().to_string();
        let meta = e.metadata();
        let link = e.file_type().is_symlink();
        // Lien : c'est la cible qui dit si on peut y entrer.
        let dir = if link { s.metadata(join(&path, &name)).await.is_ok_and(|m| m.file_type().is_dir()) } else { e.file_type().is_dir() };
        entries.push(RemoteFile { name, dir, link, size: meta.size.unwrap_or(0), modified: meta.mtime.map(u64::from) });
    }
    entries.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
    shared.files(|f| {
        f.path = path;
        f.entries = Arc::new(entries);
    });
    Ok(())
}

async fn file_cmd(s: &SftpSession, cmd: FileCmd, shared: &Shared) -> Result<Option<String>> {
    let here = shared.files.lock().unwrap().path.clone();
    let info = match cmd {
        FileCmd::List(p) => {
            list(s, &p, shared).await?;
            return Ok(None);
        }
        FileCmd::Download { remote, local } => {
            let total = s.metadata(remote.as_str()).await?.size.unwrap_or(0);
            let mut from = s.open(remote.as_str()).await?;
            // Fichier partiel à côté : jamais de fichier tronqué sous le vrai nom.
            let mut part = local.clone().into_os_string();
            part.push(".part");
            let mut to = tokio::fs::File::create(&part).await.context(tr!("création du fichier local"))?;
            let copied = copy(&mut from, &mut to, &remote, total, false, shared).await;
            drop(to);
            if let Err(e) = copied {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(e);
            }
            tokio::fs::rename(&part, &local).await.context(tr!("enregistrement du fichier local"))?;
            return Ok(Some(tr!("Reçu : {}", local.display())));
        }
        FileCmd::Upload { local, remote } => {
            let total = tokio::fs::metadata(&local).await?.len();
            let mut from = tokio::fs::File::open(&local).await?;
            let mut to = s.create(remote.as_str()).await?;
            copy(&mut from, &mut to, &remote, total, true, shared).await?;
            to.close().await?;
            tr!("Envoyé : {remote}", remote = remote)
        }
        FileCmd::Mkdir(p) => {
            s.create_dir(p.as_str()).await?;
            tr!("Dossier créé : {p}", p = p)
        }
        FileCmd::Rename { from, to } => {
            s.rename(from.as_str(), to.as_str()).await?;
            tr!("Renommé en {to}", to = to)
        }
        FileCmd::Delete { path, dir: true } => {
            s.remove_dir(path.as_str()).await.context(tr!("suppression impossible (le dossier doit être vide)"))?;
            tr!("Dossier supprimé : {path}", path = path)
        }
        FileCmd::Delete { path, dir: false } => {
            s.remove_file(path.as_str()).await?;
            tr!("Supprimé : {path}", path = path)
        }
    };
    list(s, &here, shared).await?;
    Ok(Some(info))
}

async fn copy(
    from: &mut (impl AsyncReadExt + Unpin),
    to: &mut (impl AsyncWriteExt + Unpin),
    path: &str,
    total: u64,
    upload: bool,
    shared: &Shared,
) -> Result<()> {
    shared.cancel.store(false, Ordering::Relaxed);
    let name = path.rsplit('/').next().unwrap_or(path).to_string();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        shared.files(|f| f.transfer = Some(Transfer { name: name.clone(), done, total, upload }));
        if shared.cancel.load(Ordering::Relaxed) {
            bail!(tr!("transfert annulé"));
        }
        let n = from.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n]).await?;
        done += n as u64;
    }
    to.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests;
