//! Profils OpenVPN, ouverts par OpenVPN GUI (`openvpn-gui.exe`).
//!
//! OpenVPN GUI reçoit ses ordres par `--command`, mais ne répond jamais si la
//! connexion a abouti. L'état est donc lu dans le journal du profil :
//! `openvpn.exe` le garde ouvert en écriture tant qu'il tourne, et y écrit une
//! ligne connue une fois le tunnel établi. Rien n'est supposé : sans journal
//! lisible, l'état est « inconnu ».
//!
//! Le profil n'est jamais lu ni modifié, et aucun identifiant ne passe par ici :
//! OpenVPN GUI les demande lui-même.
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::diag::{step, Step, Verdict};

/// Profondeur parcourue par OpenVPN GUI sous un dossier de profils.
const MAX_DEPTH: usize = 20;
/// Fin de journal relue : bien plus qu'une connexion bavarde.
const TAIL: u64 = 4 * 1024 * 1024;
/// Sans effet après ce délai, OpenVPN GUI n'a pas suivi l'ordre.
const START_LIMIT: Duration = Duration::from_secs(20);

/// Ce qu'OpenVPN GUI utilise sur ce PC.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Setup {
    /// `openvpn-gui.exe` trouvés.
    pub clients: Vec<PathBuf>,
    /// Dossiers de profils, dans l'ordre où OpenVPN GUI les parcourt.
    pub config_dirs: Vec<PathBuf>,
    pub log_dir: PathBuf,
    /// OpenVPN Connect est présent : il ne sait pas ouvrir un profil donné.
    pub connect_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Nom donné à OpenVPN GUI : le nom du fichier, sans extension.
    pub name: String,
    pub path: PathBuf,
}

impl Setup {
    /// Client à utiliser ; `chosen` vient des réglages.
    pub fn client(&self, chosen: &str) -> Result<PathBuf, String> {
        let chosen = chosen.trim();
        if !chosen.is_empty() {
            let path = PathBuf::from(chosen);
            return match path.is_file() {
                true => Ok(path),
                false => {
                    Err(tr!("OpenVPN GUI est introuvable : {chosen}. Corrige son chemin dans Réglages › Connexions.", chosen = chosen))
                }
            };
        }
        match self.clients.as_slice() {
            [one] => Ok(one.clone()),
            [] if self.connect_only => {
                Err(tr!("Seul OpenVPN Connect est installé, et il ne permet pas d'ouvrir un profil précis. Installe OpenVPN GUI.").into())
            }
            [] => {
                Err(tr!("OpenVPN GUI n'est pas installé sur ce PC, ou se trouve ailleurs : indique son chemin dans Réglages › Connexions.")
                    .into())
            }
            _ => Err(tr!("Plusieurs OpenVPN GUI sont installés : choisis lequel utiliser dans Réglages › Connexions.").into()),
        }
    }

    /// Profils connus d'OpenVPN GUI. À nom égal, il ne garde que le premier trouvé.
    pub fn profiles(&self) -> Vec<Profile> {
        fn walk(dir: &Path, depth: usize, out: &mut Vec<Profile>) {
            let mut items: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
            items.sort();
            let (dirs, files): (Vec<_>, Vec<_>) = items.into_iter().partition(|p| p.is_dir());
            for path in files.into_iter().filter(|p| is_profile(p)) {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                if !out.iter().any(|p| same(&p.name, &name)) {
                    out.push(Profile { name, path });
                }
            }
            if depth < MAX_DEPTH {
                dirs.iter().for_each(|d| walk(d, depth + 1, out));
            }
        }
        let mut out = Vec::new();
        self.config_dirs.iter().for_each(|d| walk(d, 0, &mut out));
        out.sort_by_cached_key(|p| p.name.to_lowercase());
        out
    }

    pub fn profile(&self, name: &str) -> Result<Profile, String> {
        self.profiles().into_iter().find(|p| same(&p.name, name.trim())).ok_or_else(|| {
            tr!("Le profil « {} » n'est pas dans les dossiers d'OpenVPN GUI. Importe-le d'abord dans OpenVPN GUI.", name.trim())
        })
    }

    /// Profil correspondant à un fichier choisi à la main.
    pub fn profile_of(&self, file: &Path) -> Result<Profile, String> {
        if !is_profile(file) {
            return Err(tr!("Ce n'est pas un profil OpenVPN : choisis un fichier .ovpn.").into());
        }
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let known = self.profile(&name)?;
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        match real(&known.path) == real(file) {
            true => Ok(known),
            false => Err(tr!(
                "OpenVPN GUI connaît un autre profil nommé « {name} » : {}. Renomme l'un des deux.",
                known.path.display(),
                name = name
            )),
        }
    }

    fn log_of(&self, name: &str) -> PathBuf {
        self.log_dir.join(format!("{name}.log"))
    }

    /// État du profil. `asked` : ordre donné par Hublot, et quand.
    pub fn state(&self, name: &str, asked: Option<(Order, SystemTime)>, now: SystemTime) -> State {
        if !self.log_dir.is_dir() {
            return State::Unknown(tr!("le dossier des journaux d'OpenVPN GUI est introuvable").into());
        }
        let log = self.log_of(name.trim());
        let written = match fs::metadata(&log).and_then(|m| m.modified()) {
            Ok(at) => Some(at),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return State::Unknown(tr!("journal illisible ({e})", e = e)),
        };
        let recent = |since: SystemTime| now.duration_since(since).unwrap_or_default() < START_LIMIT;
        let waiting = |since: SystemTime| match recent(since) {
            true => State::Connecting,
            false => State::Failed(tr!("OpenVPN GUI n'a pas démarré ce profil. Regarde s'il affiche un message.").into()),
        };
        let opened = asked.and_then(|(o, at)| (o == Order::Connect).then_some(at));
        // Un journal plus ancien que l'ordre raconte une connexion passée.
        let current = written.is_some_and(|w| opened.is_none_or(|at| w + Duration::from_secs(1) >= at));
        let Some(_) = written else { return opened.map_or(State::Disconnected, waiting) };
        let held = match held(&log) {
            Ok(h) => h,
            Err(e) => return State::Unknown(tr!("journal illisible ({e})", e = e)),
        };
        if !held && !current {
            return opened.map_or(State::Disconnected, waiting);
        }
        let mark = match tail(&log) {
            Ok(text) => last_mark(&text),
            Err(e) => return State::Unknown(tr!("journal illisible ({e})", e = e)),
        };
        match (held, mark) {
            (true, _) if matches!(asked, Some((Order::Disconnect, at)) if recent(at)) => State::Disconnecting,
            (true, Mark::Up) => State::Connected,
            (true, Mark::Doubtful) => State::Unknown(tr!("OpenVPN s'est connecté en signalant des erreurs : regarde son journal").into()),
            (true, Mark::Starting | Mark::Refused | Mark::Failed) => State::Connecting,
            (true, Mark::None) => State::Unknown(tr!("le journal ne dit pas encore où en est la connexion").into()),
            // Le programme est arrêté : seule une tentative lancée d'ici mérite une explication.
            (false, Mark::Refused) if opened.is_some() => {
                State::Failed(tr!("Le serveur a refusé l'identifiant ou le mot de passe.").into())
            }
            (false, Mark::Failed) if opened.is_some() => {
                State::Failed(tr!("OpenVPN s'est arrêté sur une erreur : regarde son journal.").into())
            }
            (false, _) => State::Disconnected,
        }
    }
}

fn is_profile(p: &Path) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ovpn"))
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Connect,
    Disconnect,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Failed(String),
    /// Aucune information fiable, et pourquoi.
    Unknown(String),
}

impl State {
    pub fn label(&self) -> &'static str {
        match self {
            State::Disconnected => tr!("Déconnecté"),
            State::Connecting => tr!("Connexion en cours"),
            State::Connected => tr!("Connecté"),
            State::Disconnecting => tr!("Déconnexion en cours"),
            State::Failed(_) => tr!("Échec"),
            State::Unknown(_) => tr!("État inconnu"),
        }
    }

    pub fn why(&self) -> Option<&str> {
        match self {
            State::Failed(w) | State::Unknown(w) => Some(w),
            _ => None,
        }
    }

    /// Rien à attendre : l'état ne changera pas de lui-même sous peu.
    pub fn settled(&self) -> bool {
        !matches!(self, State::Connecting | State::Disconnecting)
    }
}

/// Dernière ligne parlante du journal d'OpenVPN.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    None,
    Starting,
    Up,
    Doubtful,
    Refused,
    Failed,
}

fn last_mark(text: &str) -> Mark {
    let of = |line: &str| {
        let has = |s: &str| line.contains(s);
        Some(if has("Initialization Sequence Completed With Errors") {
            Mark::Doubtful
        } else if has("Initialization Sequence Completed") {
            Mark::Up
        } else if has("AUTH_FAILED") || has("auth-failure") {
            Mark::Refused
        } else if has("Exiting due to fatal error") || has("Options error:") {
            Mark::Failed
        } else if has("process restarting") || has("Restart pause") || has("link remote:") {
            Mark::Starting
        } else {
            return None;
        })
    };
    let any = if text.trim().is_empty() { Mark::None } else { Mark::Starting };
    text.lines().rev().find_map(of).unwrap_or(any)
}

fn tail(log: &Path) -> std::io::Result<String> {
    let mut f = File::open(log)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    f.take(TAIL).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Un programme écrit-il encore dans ce journal ? Windows refuse alors de
/// l'ouvrir à qui n'accepte pas de le partager en écriture.
#[cfg(windows)]
fn held(log: &Path) -> std::io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    match fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(log) {
        Ok(_) => Ok(false),
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => Ok(true),
        Err(e) => Err(e),
    }
}

#[cfg(not(windows))]
fn held(_: &Path) -> std::io::Result<bool> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Donne un ordre à OpenVPN GUI pour ce seul profil. Les arguments sont passés
/// un par un, sans interpréteur de commandes. Le programme rendu peut rester
/// ouvert : c'est OpenVPN GUI lui-même, s'il ne tournait pas encore.
pub fn send(client: &Path, order: Order, profile: &str) -> Result<Child, String> {
    let verb = match order {
        Order::Connect => "connect",
        Order::Disconnect => "disconnect",
    };
    let mut cmd = Command::new(client);
    cmd.args(["--command", verb, profile]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().map_err(|e| match e.raw_os_error() {
        Some(740) => tr!("OpenVPN GUI demande des droits d'administrateur : ouvre-le toi-même une fois, puis réessaie ici.").into(),
        _ => tr!("OpenVPN GUI ne se lance pas : {e}", e = e),
    })
}

/// Réponse d'OpenVPN GUI à un ordre, d'après son code de sortie.
pub fn answer(order: Order, code: Option<i32>) -> Result<(), String> {
    match (order, code) {
        (_, Some(0)) => Ok(()),
        (_, Some(2)) => Err(tr!("OpenVPN GUI ne répond pas.").into()),
        (_, Some(3)) => Err(tr!("OpenVPN GUI est encore en train de démarrer : réessaie dans un instant.").into()),
        (Order::Connect, _) => Err(tr!("OpenVPN GUI a refusé d'ouvrir ce profil. Vérifie qu'il apparaît dans son menu.").into()),
        (Order::Disconnect, _) => Err(tr!("OpenVPN GUI n'est pas ouvert : il ne peut pas couper cette connexion.").into()),
    }
}

/// Étapes du diagnostic d'une fiche OpenVPN ; `tell` renvoie `false` pour arrêter.
pub fn diagnose(setup: &Setup, chosen: &str, profile: &str, asked: Option<(Order, SystemTime)>, tell: &mut dyn FnMut(Step) -> bool) {
    let client = match setup.client(chosen) {
        Ok(exe) => step(tr!("Client OpenVPN"), Verdict::Ok, tr!("OpenVPN GUI : {}", exe.display()), &[]),
        Err(why) => {
            tell(step(tr!("Client OpenVPN"), Verdict::Failed, why, &[]));
            return;
        }
    };
    if !tell(client) {
        return;
    }
    let profile = match setup.profile(profile) {
        Ok(p) => p,
        Err(why) => {
            tell(step(tr!("Profil"), Verdict::Failed, why, &[tr!("Ou choisis un autre profil dans la fiche.")]));
            return;
        }
    };
    if !tell(step(tr!("Profil"), Verdict::Ok, tr!("Connu d'OpenVPN GUI : {}", profile.path.display()), &[])) {
        return;
    }
    let journal = tr!("Lis la fin du journal : {}", setup.log_of(&profile.name).display());
    let found = match setup.state(&profile.name, asked, SystemTime::now()) {
        State::Connected => step(
            tr!("Connexion"),
            Verdict::Ok,
            tr!("Le journal d'OpenVPN confirme que le tunnel est établi."),
            &[tr!("Si un serveur du client reste injoignable, lance le diagnostic de sa fiche.")],
        ),
        State::Disconnected => step(
            tr!("Connexion"),
            Verdict::Unknown,
            tr!("Le VPN est fermé : rien de plus à vérifier d'ici."),
            &[tr!("Connecte-toi depuis la fiche, puis relance le diagnostic.")],
        ),
        State::Connecting | State::Disconnecting => step(
            tr!("Connexion"),
            Verdict::Warning,
            tr!("OpenVPN tourne, mais le tunnel n'est pas établi."),
            &[tr!("OpenVPN GUI attend peut-être un identifiant : regarde sa fenêtre."), &journal],
        ),
        State::Failed(why) => step(tr!("Connexion"), Verdict::Failed, why, &[&journal]),
        State::Unknown(why) => step(tr!("Connexion"), Verdict::Unknown, tr!("Impossible de le dire : {why}.", why = why), &[&journal]),
    };
    tell(found);
}

#[cfg(test)]
mod tests;
