//! Journal technique : `hublot.log`, à côté du carnet. Actions, erreurs et
//! plantages, une ligne chacun. Aucun mot de passe : rien de ce qui est tapé
//! n'y entre, et ce qui ressemble à un secret est masqué.
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use anyhow::{Context, Result};

use crate::multiping::fmt_local;
use crate::store::now_secs;

pub const FILE: &str = "hublot.log";
/// Au-delà, le fichier devient « ancien » et un nouveau commence : 4 Mo au plus sur le disque.
const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Une erreur bavarde ne doit pas noyer le reste.
const MAX_LINE: usize = 4000;
const START: &str = "Démarrage";
const STOP: &str = "Arrêt normal";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Clic, menu, raccourci.
    Action,
    /// Ce que Hublot a fait.
    Info,
    Warn,
    Error,
    Crash,
}

impl Level {
    pub const ALL: [Level; 5] = [Level::Action, Level::Info, Level::Warn, Level::Error, Level::Crash];

    pub fn label(self) -> &'static str {
        match self {
            Level::Action => "ACTION",
            Level::Info => "INFO",
            Level::Warn => "ATTENTION",
            Level::Error => "ERREUR",
            Level::Crash => "PLANTAGE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Date et heure locales, comme dans le fichier.
    pub at: String,
    pub level: Level,
    pub text: String,
}

struct Log {
    path: PathBuf,
    file: File,
    size: u64,
    max: u64,
}

static LOG: OnceLock<Mutex<Log>> = OnceLock::new();

pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name(FILE)
}

/// Fichier précédent, gardé après une rotation.
pub fn old_path(path: &Path) -> PathBuf {
    path.with_file_name("hublot-ancien.log")
}

impl Log {
    fn open(path: &Path, max: u64) -> Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path).with_context(|| format!("ouverture de {}", path.display()))?;
        let size = file.metadata()?.len();
        Ok(Self { path: path.to_path_buf(), file, size, max })
    }

    fn write(&mut self, level: Level, text: &str) -> Result<()> {
        if self.size > self.max {
            // Un autre Hublot peut tenir le fichier ouvert : on continue alors dans le même.
            if std::fs::rename(&self.path, old_path(&self.path)).is_ok() {
                *self = Self::open(&self.path, self.max)?;
            }
        }
        let line = format!("{}  {:<9}  {}\n", fmt_local(now_secs()), level.label(), one_line(&redact(text)));
        // Écrit tout de suite : la dernière ligne avant un plantage est la plus utile.
        self.file.write_all(line.as_bytes())?;
        self.size += line.len() as u64;
        Ok(())
    }
}

fn one_line(text: &str) -> String {
    let mut out = text.trim_end().replace('\r', "").replace('\n', " ⏎ ");
    if out.chars().count() > MAX_LINE {
        out = out.chars().take(MAX_LINE).collect::<String>() + "…";
    }
    out
}

/// Masque ce qui ressemble à un secret : `mot-clé=valeur`, `mot-clé: valeur`,
/// `--mot-clé valeur` et `://compte:secret@`. Au moindre doute, tout le reste du mot est masqué.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut hide = false;
    for word in text.split_inclusive(char::is_whitespace) {
        let body = word.trim_end();
        let shown = if body.is_empty() {
            String::new()
        } else if hide {
            // `Authorization: Bearer xxx` : le secret est le mot suivant.
            hide = matches!(body.to_lowercase().as_str(), "bearer" | "basic" | "=" | ":");
            if hide {
                body.into()
            } else {
                "***".into()
            }
        } else {
            let body = match url_login(body) {
                Some((before, user, after)) => format!("{before}{user}:***@{after}"),
                None => body.to_string(),
            };
            match secret_at(&body) {
                Some(i) if i < body.len() => format!("{}***", &body[..i]),
                at => {
                    hide = at.is_some() || body.starts_with("--") && is_key(&body);
                    body
                }
            }
        };
        out.push_str(&shown);
        out.push_str(&word[body.len()..]);
    }
    out
}

/// Où commence la valeur d'un mot-clé sensible, dans un mot sans espace.
fn secret_at(word: &str) -> Option<usize> {
    let key_start = |i: usize| word[..i].rfind(['?', '&', ';', ',', '{', '(', '=']).map_or(0, |s| s + 1);
    word.char_indices().filter(|(_, c)| matches!(c, '=' | ':')).find(|(i, _)| is_key(&word[key_start(*i)..*i])).map(|(i, _)| i + 1)
}

fn is_key(name: &str) -> bool {
    const KEYS: [&str; 13] = [
        "authorization",
        "password",
        "passwd",
        "passphrase",
        "pwd",
        "token",
        "secret",
        "apikey",
        "api_key",
        "api-key",
        "session",
        "cookie",
        "mdp",
    ];
    let name = name.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    KEYS.iter().any(|w| name.strip_suffix(w).is_some_and(|before| before.is_empty() || before.ends_with(['_', '-'])))
}

/// `https://compte:secret@hôte` → (`https://`, `compte`, `hôte`).
fn url_login(word: &str) -> Option<(&str, &str, &str)> {
    let start = word.find("://")? + 3;
    let rest = &word[start..];
    let end = rest.find('/').unwrap_or(rest.len());
    let at = rest[..end].rfind('@')?;
    let (user, _) = rest[..at].split_once(':')?;
    Some((&word[..start], user, &rest[at + 1..]))
}

fn lock() -> Option<MutexGuard<'static, Log>> {
    Some(LOG.get()?.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Ouvre le journal. Renvoie `true` si le Hublot précédent ne s'est pas arrêté normalement.
pub fn init(path: &Path, version: &str) -> Result<bool> {
    let abrupt = tail(path, 256 * 1024).map(|t| ended_abruptly(&t, alive)).unwrap_or(false);
    let log = Log::open(path, MAX_BYTES)?;
    let _ = LOG.set(Mutex::new(log));
    if abrupt {
        warn("Le Hublot précédent ne s'est pas arrêté normalement (plantage, programme tué ou PC éteint)");
    }
    info(&format!("{START} de Hublot {version}, processus {}", std::process::id()));
    Ok(abrupt)
}

/// À la fermeture normale.
pub fn stop() {
    info(&format!("{STOP}, processus {}", std::process::id()));
}

/// Sans effet tant que `init` n'a pas été appelé (démo, tests).
pub fn write(level: Level, text: &str) {
    if let Some(mut log) = lock() {
        let _ = log.write(level, text);
    }
}

pub fn action(text: &str) {
    write(Level::Action, text);
}

pub fn info(text: &str) {
    write(Level::Info, text);
}

pub fn warn(text: &str) {
    write(Level::Warn, text);
}

pub fn error(text: &str) {
    write(Level::Error, text);
}

/// Plantage : jamais d'attente, le fil fautif tient peut-être déjà le journal.
pub fn crash(text: &str) {
    let Some(log) = LOG.get() else { return };
    let mut log = match log.try_lock() {
        Ok(l) => l,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    let _ = log.write(Level::Crash, text);
}

/// Un démarrage sans arrêt, dont le programme ne tourne plus.
fn ended_abruptly(text: &str, alive: impl Fn(u32) -> bool) -> bool {
    let pid = |l: &Line| l.text.rsplit(' ').next().and_then(|p| p.parse::<u32>().ok());
    let lines = parse(text);
    let Some(i) = lines.iter().rposition(|l| l.level == Level::Info && l.text.starts_with(START)) else { return false };
    let Some(started) = pid(&lines[i]) else { return false };
    let stopped = lines[i..].iter().any(|l| l.level == Level::Info && l.text.starts_with(STOP) && pid(l) == Some(started));
    !stopped && !alive(started)
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    const QUERY_LIMITED: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let h = OpenProcess(QUERY_LIMITED, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE
    }
}

#[cfg(not(windows))]
fn alive(_pid: u32) -> bool {
    false
}

/// Fin du fichier, à partir d'une ligne entière.
fn tail(path: &Path, max: u64) -> Result<String> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let cut = len > max;
    if cut {
        f.seek(SeekFrom::End(-(max as i64)))?;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(if cut { text.split_once('\n').map(|(_, t)| t.to_string()).unwrap_or_default() } else { text.into_owned() })
}

pub fn parse(text: &str) -> Vec<Line> {
    text.lines()
        .filter_map(|l| {
            let (at, rest) = l.split_at_checked(19)?;
            let rest = rest.strip_prefix("  ")?;
            let (level, text) = rest.split_once("  ")?;
            let level = Level::ALL.into_iter().find(|x| x.label() == level.trim())?;
            Some(Line { at: at.into(), level, text: text.trim_start().into() })
        })
        .collect()
}

/// Dernières lignes des deux fichiers, de la plus ancienne à la plus récente.
pub fn load(path: &Path) -> Result<Vec<Line>> {
    let mut lines = parse(&tail(&old_path(path), MAX_BYTES).unwrap_or_default());
    match tail(path, 2 * MAX_BYTES) {
        Ok(t) => lines.extend(parse(&t)),
        Err(_) if !path.exists() => {}
        Err(e) => return Err(e.context(format!("lecture de {}", path.display()))),
    }
    Ok(lines)
}

/// Copie à transmettre : les lignes données, comme dans le fichier.
pub fn to_text<'a>(lines: impl IntoIterator<Item = &'a Line>) -> String {
    lines.into_iter().map(|l| format!("{}  {:<9}  {}\r\n", l.at, l.level.label(), l.text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_masques() {
        for (text, wanted) in [
            ("échec password=S3cret! sur srv", "échec password=*** sur srv"),
            ("--password S3cret! --port 22", "--password *** --port 22"),
            ("Authorization: Bearer S3cret! fin", "Authorization: Bearer *** fin"),
            ("https://root:S3cret!@srv:8006/x?a=1", "https://root:***@srv:8006/x?a=1"),
            ("GET https://srv/api?user=a&token=S3cret!", "GET https://srv/api?user=a&token=***"),
            ("BW_SESSION=S3cret!", "BW_SESSION=***"),
            (r#"{"password":"S3cret!"}"#, r#"{"password":***"#),
            ("mdp: S3cret!", "mdp: ***"),
        ] {
            assert_eq!(redact(text), wanted);
            assert!(!redact(text).contains("S3cret"), "{text}");
        }
        // Un message ordinaire reste lisible.
        for text in ["SRV-AD01 : session fermée", "Mot de passe copié, effacé dans 30 s", "http://srv:80/a@b  deux espaces", "SESSIONS : 3"]
        {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn ecrit_relu_et_limite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let mut log = Log::open(&path, 2000).unwrap();
        for i in 0..100 {
            log.write(Level::Error, &format!("erreur {i}\nsur deux lignes token=abc")).unwrap();
        }
        let lines = load(&path).unwrap();
        assert_eq!(lines.last().unwrap().text, "erreur 99 ⏎ sur deux lignes token=***");
        assert_eq!(lines.last().unwrap().level, Level::Error);
        assert!(old_path(&path).exists());
        let size = |p: &Path| std::fs::metadata(p).unwrap().len();
        assert!(size(&path) < 2200 && size(&old_path(&path)) < 2200, "la taille reste bornée");
        assert_eq!(parse(&to_text(&lines)), lines);
    }

    #[test]
    fn arret_brutal_reconnu() {
        let line = |t: &str| format!("2026-12-23 14:00:00  INFO       {t}\n");
        let start = |pid| line(&format!("{START} de Hublot 0.12.1, processus {pid}"));
        let stop = |pid| line(&format!("{STOP}, processus {pid}"));
        let dead = |_| false;
        assert!(!ended_abruptly("", dead));
        assert!(!ended_abruptly(&(start(7) + &stop(7)), dead));
        assert!(ended_abruptly(&(start(7) + &line("autre")), dead));
        assert!(ended_abruptly(&(start(7) + &stop(7) + &start(8)), dead));
        // Un autre Hublot encore ouvert n'est pas un plantage.
        assert!(!ended_abruptly(&start(7), |pid| pid == 7));
    }
}
