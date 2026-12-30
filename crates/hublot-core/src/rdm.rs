//! Récupération des mots de passe depuis Remote Desktop Manager.
//!
//! Un export `.rdm` ne contient que des mots de passe chiffrés par RDM. Le
//! module officiel `Devolutions.PowerShell` sait les lire avec les droits de
//! l'utilisateur. Les échanges passent par l'entrée et la sortie standard du
//! processus : aucun mot de passe sur le disque, en argument ou dans un journal.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde::Deserialize;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::import::folder_path;
use crate::store::Database;
use crate::vault::Vault;

/// Commande qui installe le module (à lancer dans PowerShell 7).
pub const INSTALL_COMMAND: &str = "Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force";

/// Commande qui installe PowerShell, ou le met à jour.
pub const POWERSHELL_COMMAND: &str = "winget install --id Microsoft.PowerShell --source winget";

/// Première version de PowerShell acceptée par le module Devolutions actuel.
const POWERSHELL: (u32, u32) = (7, 6);

const TIMEOUT: Duration = Duration::from_secs(300);

/// Cherche le module sans le charger.
const CHECK: &str = "$v = $PSVersionTable.PSVersion\n\
    ConvertTo-Json -Compress @{ major = $v.Major; minor = $v.Minor; module = [bool](Get-Module -ListAvailable -Name Devolutions.PowerShell) }";

/// Lit les noms voulus sur l'entrée standard, puis écrit une ligne JSON par
/// entrée RDM de même nom. Ne contient aucune donnée.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$utf8 = [Text.UTF8Encoding]::new($false)
$in = [IO.StreamReader]::new([Console]::OpenStandardInput(), $utf8)
$out = [IO.StreamWriter]::new([Console]::OpenStandardOutput(), $utf8)
function Send($o) { $out.WriteLine((ConvertTo-Json $o -Compress)); $out.Flush() }
$names = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($n in ($in.ReadToEnd() | ConvertFrom-Json)) { [void]$names.Add($n) }
try { Import-Module Devolutions.PowerShell -WarningAction SilentlyContinue | Out-Null } catch { Send @{ error = 'module' }; exit }
try {
  $vaults = @(Get-RDMVault)
  if ($vaults.Count -eq 0) { $vaults = @($null) }
  foreach ($v in $vaults) {
    if ($null -ne $v) { $v | Set-RDMCurrentVault | Out-Null }
    foreach ($e in @(Get-RDMEntry)) {
      if (-not $names.Contains([string]$e.Name)) { continue }
      $p = $null
      try { $p = Get-RDMEntryPassword -InputObject $e -AsPlainText } catch { }
      Send @{ name = [string]$e.Name; group = [string]$e.Group; password = [string]$p }
    }
  }
  Send @{ done = $true }
} catch { Send @{ error = 'rdm'; message = $_.Exception.Message } }
"#;

/// Pourquoi rien n'a pu être lu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RdmError {
    /// PowerShell 7 introuvable.
    NoPowerShell,
    /// Module Devolutions absent ou incomplet.
    NoModule,
    Other(String),
}

impl fmt::Display for RdmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RdmError::NoPowerShell => f.write_str(tr!("PowerShell 7 est introuvable sur ce PC")),
            RdmError::NoModule => f.write_str(tr!("Le module Devolutions.PowerShell est absent ou incomplet")),
            RdmError::Other(m) => f.write_str(m),
        }
    }
}

/// Ce dont la récupération a besoin sur ce PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tools {
    /// RDM est installé, ou a déjà servi dans cette session Windows.
    pub rdm: bool,
    /// Version de PowerShell ; `None` : absent.
    pub powershell: Option<(u32, u32)>,
    pub module: bool,
}

impl Tools {
    /// Un ancien PowerShell suffit s'il a déjà le module, dans une version faite pour lui.
    pub fn powershell_ok(&self) -> bool {
        self.powershell.is_some_and(|v| self.module || v >= POWERSHELL)
    }

    /// Sans RDM trouvé, l'essai reste possible : il peut être rangé ailleurs.
    pub fn ready(&self) -> bool {
        self.powershell_ok() && self.module
    }
}

/// Mots de passe lus dans RDM ; plusieurs entrées peuvent partager un nom.
#[derive(Default)]
pub struct Found {
    /// Nom, dossier, mot de passe.
    list: Vec<(String, String, Zeroizing<String>)>,
    /// Pourquoi la lecture s'est arrêtée en route ; `None` : tout a été lu.
    stopped: Option<String>,
}

impl Found {
    pub fn new(list: Vec<(String, String, Zeroizing<String>)>, stopped: Option<String>) -> Self {
        Self { list, stopped }
    }
}

impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Found({} entrées)", self.list.len())
    }
}

/// Bilan de la récupération.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Recovered {
    pub filled: usize,
    /// Fiches absentes de RDM, ou sans mot de passe lisible.
    pub missing: Vec<String>,
    /// Plusieurs mots de passe possibles : rien n'a été choisi.
    pub ambiguous: Vec<String>,
    /// Pourquoi la lecture s'est arrêtée en route : `missing` compte alors aussi les fiches pas encore lues.
    pub stopped: Option<String>,
}

/// Fiches sans mot de passe dans le coffre et qui en attendent un. Coffre fermé : celles qui
/// peuvent en attendre un.
pub fn wanted(db: &Database, vault: Option<&Vault>) -> Vec<Uuid> {
    db.entries
        .iter()
        .filter(|e| {
            e.credentials == crate::CredentialMode::Stored
                && e.bitwarden_item.is_none()
                && vault.is_none_or(|v| v.get(e.id).is_none())
                && db.effective(e, false).account.is_none()
        })
        .map(|e| e.id)
        .collect()
}

/// Retire des mots de passe attendus les fiches supprimées, remplies, ou couvertes par un compte
/// partagé. Vrai si la liste a changé.
pub fn prune_pending(db: &mut Database, vault: Option<&Vault>) -> bool {
    let before = db.settings.rdm_pending.len();
    if before == 0 {
        return false;
    }
    let still: HashSet<Uuid> = wanted(db, vault).into_iter().collect();
    db.settings.rdm_pending.retain(|id| still.contains(id));
    db.settings.rdm_pending.len() != before
}

fn pwsh() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    crate::launch::which("pwsh.exe")
        .or_else(|| env("ProgramFiles").map(|p| p.join("PowerShell\\7\\pwsh.exe")).filter(|p| p.is_file()))
        // Installé par le Microsoft Store : un alias, que `is_file` ne sait pas suivre.
        .or_else(|| env("LOCALAPPDATA").map(|p| p.join("Microsoft\\WindowsApps\\pwsh.exe")).filter(|p| p.symlink_metadata().is_ok()))
}

/// Dossier d'installation de RDM, ou sa configuration, que le module lit pour trouver les données.
fn has_rdm(env: impl Fn(&str) -> Option<OsString>) -> bool {
    let at = |var: &str, rest: &str| env(var).is_some_and(|p| PathBuf::from(p).join(rest).exists());
    let config = "Devolutions\\RemoteDesktopManager\\RemoteDesktopManager.cfg";
    ["RDM_POWERSHELL_CONFIG_PATH", "RDM_CONFIG_PATH"].iter().any(|v| at(v, "RemoteDesktopManager.cfg"))
        || ["LOCALAPPDATA", "APPDATA"].iter().any(|v| at(v, config))
        || ["ProgramFiles", "ProgramFiles(x86)"].iter().any(|v| at(v, "Devolutions\\Remote Desktop Manager"))
}

/// Cherche RDM, PowerShell 7 et le module Devolutions, sans rien lire dans RDM.
pub fn check() -> Tools {
    check_with(has_rdm(|k| std::env::var_os(k)), pwsh().map(Command::new), CHECK)
}

fn check_with(rdm: bool, pwsh: Option<Command>, script: &str) -> Tools {
    #[derive(Deserialize)]
    struct Answer {
        major: u32,
        minor: u32,
        module: bool,
    }
    let Some(cmd) = pwsh else { return Tools { rdm, powershell: None, module: false } };
    let answer = run(cmd, script, &[], Duration::from_secs(30)).ok();
    match answer.and_then(|(out, _)| serde_json::from_slice::<Answer>(&out).ok()) {
        Some(a) => Tools { rdm, powershell: Some((a.major, a.minor)), module: a.module },
        // Contrôle sans réponse : la récupération essaiera, et dira ce qui ne va pas.
        None => Tools { rdm, powershell: Some(POWERSHELL), module: true },
    }
}

/// Lit dans RDM les mots de passe des entrées portant l'un de ces noms.
pub fn read(names: &[String]) -> std::result::Result<Found, RdmError> {
    let exe = pwsh().ok_or(RdmError::NoPowerShell)?;
    read_with(Command::new(exe), SCRIPT, names)
}

fn read_with(cmd: Command, script: &str, names: &[String]) -> std::result::Result<Found, RdmError> {
    let (out, late) = run(cmd, script, names, TIMEOUT).map_err(|e| RdmError::Other(format!("{e:#}")))?;
    parse(&out, if late { tr!("RDM n'a pas répondu en 5 minutes") } else { tr!("RDM n'a pas renvoyé de réponse complète") })
}

/// Ce que le script a écrit, et vrai s'il a fallu l'arrêter : ce qu'il avait déjà lu est gardé.
fn run(mut cmd: Command, script: &str, names: &[String], timeout: Duration) -> Result<(Zeroizing<Vec<u8>>, bool)> {
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().context(tr!("lancement de PowerShell"))?;
    let mut stdin = child.stdin.take().context(tr!("entrée de PowerShell"))?;
    let mut stdout = child.stdout.take().context(tr!("sortie de PowerShell"))?;
    let reader = std::thread::spawn(move || {
        // Grande capacité d'emblée : pas de copie laissée en mémoire en grandissant.
        let mut b = Zeroizing::new(Vec::with_capacity(1 << 20));
        stdout.read_to_end(&mut b).map(|_| b)
    });
    let sent = stdin.write_all(&serde_json::to_vec(names)?);
    drop(stdin);
    let limit = Instant::now() + timeout;
    let mut late = false;
    while child.try_wait()?.is_none() {
        if Instant::now() > limit {
            late = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if !late {
        sent.context(tr!("envoi à PowerShell"))?;
    }
    Ok((reader.join().ok().context(tr!("lecture de PowerShell"))??, late))
}

/// `cut` : ce qu'il faut dire si la réponse s'arrête avant la fin.
fn parse(out: &[u8], cut: &str) -> std::result::Result<Found, RdmError> {
    #[derive(Deserialize)]
    struct Line {
        #[serde(default)]
        name: String,
        #[serde(default)]
        group: String,
        password: Option<Zeroizing<String>>,
        error: Option<String>,
        #[serde(default)]
        message: String,
        #[serde(default)]
        done: bool,
    }
    let mut found = Found { list: Vec::new(), stopped: Some(cut.to_string()) };
    for l in out.split(|b| *b == b'\n') {
        let Ok(l) = serde_json::from_slice::<Line>(l) else { continue };
        match l.error.as_deref() {
            Some("module") => return Err(RdmError::NoModule),
            Some(_) => {
                let why = l.message.lines().next().unwrap_or_default();
                // Un message qui répéterait un mot de passe ne s'affiche pas.
                let safe = !found.list.iter().any(|(_, _, p)| why.contains(p.as_str()));
                found.stopped = Some(if safe { tr!("RDM : {why}", why = why) } else { cut.to_string() });
                break;
            }
            None => {}
        }
        if l.done {
            found.stopped = None;
        }
        if let Some(p) = l.password.filter(|p| !p.is_empty()) {
            found.list.push((l.name, folder_path(&l.group), p));
        }
    }
    match found.stopped {
        Some(why) if found.list.is_empty() => Err(RdmError::Other(why)),
        _ => Ok(found),
    }
}

/// Range les mots de passe trouvés dans le coffre, pour les fiches `ids` qui
/// n'en ont toujours pas. Le dossier départage les homonymes ; dans le doute,
/// la fiche est laissée vide et signalée. Après une lecture arrêtée en route, le dossier doit
/// correspondre : un homonyme peut se trouver dans la partie non lue.
pub fn fill(db: &Database, vault: &mut Vault, ids: &[Uuid], found: &Found) -> Result<Recovered> {
    let mut by_name: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
    for (name, group, pw) in &found.list {
        by_name.entry(name.trim().to_lowercase()).or_default().push((group, pw));
    }
    let mut r = Recovered { stopped: found.stopped.clone(), ..Default::default() };
    let mut set: Vec<(Uuid, &str)> = Vec::new();
    for e in ids.iter().filter_map(|id| db.get(*id)).filter(|e| vault.get(e.id).is_none()) {
        let same = by_name.get(&e.name.trim().to_lowercase()).map(Vec::as_slice).unwrap_or_default();
        let folder = e.folder.to_lowercase();
        // Dossier identique, ou rangé sous un dossier ajouté à l'import (« RDM/… »).
        let near = |g: &str| {
            let g = g.to_lowercase();
            g == folder || folder.ends_with(&format!("/{g}")) && !g.is_empty()
        };
        let exact: Vec<&str> = same.iter().filter(|(g, _)| near(g)).map(|(_, p)| *p).collect();
        let mut candidates = if exact.is_empty() && found.stopped.is_none() { same.iter().map(|(_, p)| *p).collect() } else { exact };
        candidates.sort_unstable();
        candidates.dedup();
        match candidates[..] {
            [] => r.missing.push(e.name.clone()),
            [p] => set.push((e.id, p)),
            _ => r.ambiguous.push(e.name.clone()),
        }
    }
    r.filled = set.len();
    vault.set_many(set)?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Protocol};
    use crate::vault::KdfParams;

    fn found(v: &[(&str, &str, &str)]) -> Found {
        Found::new(v.iter().map(|(n, g, p)| (n.to_string(), folder_path(g), Zeroizing::new(p.to_string()))).collect(), None)
    }

    fn setup(dir: &std::path::Path, entries: &[(&str, &str)]) -> (Database, Vault) {
        let mut db = Database::default();
        for (name, folder) in entries {
            let mut e = Entry::new(*name, Protocol::Rdp);
            e.folder = folder.to_string();
            db.upsert(e);
        }
        let params = KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };
        (db, Vault::create_with(&dir.join("vault.bin"), "maître de test", params).unwrap())
    }

    #[test]
    fn remplit_par_nom_et_dossier_sans_rien_ecraser() {
        let dir = tempfile::tempdir().unwrap();
        let (db, mut v) = setup(
            dir.path(),
            &[
                ("SRV-HV-01", "Clients/Exemple"),
                ("DC", "RDM/Clients/A"),
                ("DC", "Clients/B"),
                ("NAS", ""),
                ("Seul", "Ailleurs"),
                ("Absent", ""),
            ],
        );
        let id = |i: usize| db.entries[i].id;
        v.set(id(3), "déjà là").unwrap();
        let ids = wanted(&db, Some(&v));
        assert_eq!(ids.len(), 5);
        let f = found(&[
            ("srv-hv-01", "Clients\\Exemple", "p1"),
            ("DC", "Clients\\A", "pa"),
            ("DC", "Clients\\B", "pb"),
            ("NAS", "", "autre"),
            ("Seul", "Déplacé", "ps"),
        ]);
        let r = fill(&db, &mut v, &ids, &f).unwrap();
        assert_eq!(r, Recovered { filled: 4, missing: vec!["Absent".into()], ..Default::default() });
        assert_eq!(v.get(id(0)), Some("p1"));
        assert_eq!(v.get(id(1)), Some("pa"));
        assert_eq!(v.get(id(2)), Some("pb"));
        assert_eq!(v.get(id(3)), Some("déjà là"));
        assert_eq!(v.get(id(4)), Some("ps"));
    }

    #[test]
    fn homonymes_ambigus_laisses_vides() {
        let dir = tempfile::tempdir().unwrap();
        let (db, mut v) = setup(dir.path(), &[("DC", "Perdu")]);
        let ids = wanted(&db, Some(&v));
        let r = fill(&db, &mut v, &ids, &found(&[("DC", "A", "1"), ("DC", "B", "2")])).unwrap();
        assert_eq!((r.filled, r.ambiguous.len()), (0, 1));
        assert!(v.is_empty());
        // Même mot de passe partout : aucun doute.
        assert_eq!(fill(&db, &mut v, &ids, &found(&[("DC", "A", "1"), ("DC", "B", "1")])).unwrap().filled, 1);
    }

    #[test]
    fn reponses_d_erreur_et_debug_sans_secret() {
        let parse = |out: &str| parse(out.as_bytes(), "coupé");
        assert_eq!(parse("{\"error\":\"module\"}\n").unwrap_err(), RdmError::NoModule);
        assert_eq!(parse("{\"error\":\"rdm\",\"message\":\"verrou\\nsuite\"}").unwrap_err(), RdmError::Other("RDM : verrou".into()));
        assert_eq!(parse("").unwrap_err(), RdmError::Other("coupé".into()));
        let f = parse("{\"name\":\"é\",\"group\":\"A\\\\B\",\"password\":\"zz\"}\r\n{\"done\":true}\r\n").unwrap();
        assert_eq!((f.list[0].1.as_str(), &f.stopped), ("A/B", &None));
        assert!(!format!("{f:?}").contains("zz"));
    }

    /// Arrêt en route : ce qui est lu est rangé, le reste est annoncé, rien n'est deviné.
    #[test]
    fn lecture_arretee_en_route_garde_le_debut() {
        let one =
            "{\"name\":\"A\",\"group\":\"Nord\",\"password\":\"fictif-1\"}\n{\"name\":\"B\",\"group\":\"Sud\",\"password\":\"fictif-2\"}\n";
        let cut = format!("{one}{{\"name\":\"C\",\"group\":\"\",\"passw");
        let broken = format!("{one}{{\"error\":\"rdm\",\"message\":\"source fermée\"}}\n");
        let leaky = format!("{one}{{\"error\":\"rdm\",\"message\":\"refus de fictif-1\"}}\n");
        for (out, why) in [(cut, "coupé"), (broken, "RDM : source fermée"), (leaky, "coupé")] {
            let dir = tempfile::tempdir().unwrap();
            let (db, mut v) = setup(dir.path(), &[("A", "Nord"), ("B", "Est"), ("C", "")]);
            let f = parse(out.as_bytes(), "coupé").unwrap();
            let ids = wanted(&db, Some(&v));
            let r = fill(&db, &mut v, &ids, &f).unwrap();
            assert_eq!((r.filled, r.stopped.as_deref()), (1, Some(why)));
            assert_eq!(r.missing, ["B", "C"], "même nom dans un autre dossier : pas assez sûr");
            assert_eq!(v.get(db.entries[0].id), Some("fictif-1"));
        }
    }

    /// Le rappel tient après un redémarrage, puis chaque fiche en sort quand elle n'attend plus rien.
    #[test]
    fn attente_conservee_puis_videe() {
        let dir = tempfile::tempdir().unwrap();
        let (mut db, mut v) = setup(dir.path(), &[("rempli", ""), ("compte", ""), ("supprimé", ""), ("autre", ""), ("reste", "")]);
        let id: Vec<Uuid> = db.entries.iter().map(|e| e.id).collect();
        db.settings.rdm_pending = id.clone();
        let path = dir.path().join("data.json");
        db.save(&path).unwrap();
        let mut db = Database::load(&path).unwrap();
        assert!(!prune_pending(&mut db, None) && !prune_pending(&mut db, Some(&v)));
        assert_eq!(db.settings.rdm_pending, id);

        v.set(id[0], "fictif").unwrap();
        assert!(!prune_pending(&mut db, None), "coffre fermé : on ne sait pas encore");
        let account = crate::Credential::new();
        db.get_mut(id[1]).unwrap().credential = Some(account.id);
        db.upsert_credential(account);
        db.remove(id[2]);
        db.get_mut(id[3]).unwrap().credentials = crate::CredentialMode::AskEachTime;
        assert!(prune_pending(&mut db, Some(&v)));
        assert_eq!(db.settings.rdm_pending, [id[4]]);
    }

    #[test]
    fn chaque_outil_manquant() {
        let all = Tools { rdm: true, powershell: Some((7, 6)), module: true };
        assert!(all.ready() && all.powershell_ok());
        assert!(!Tools { powershell: None, module: false, ..all }.powershell_ok());
        let old = Tools { powershell: Some((7, 4)), module: false, ..all };
        assert!(!old.powershell_ok() && !old.ready(), "trop ancien pour installer le module");
        assert!(Tools { module: true, ..old }.ready(), "ancien, mais déjà équipé");
        let no_module = Tools { module: false, ..all };
        assert!(no_module.powershell_ok() && !no_module.ready());
        assert!(Tools { rdm: false, ..all }.ready(), "RDM peut être rangé ailleurs");
        assert_eq!(check_with(true, None, CHECK), Tools { rdm: true, powershell: None, module: false });
        let absent = Some(Command::new("pwsh-qui-n-existe-pas.exe"));
        assert!(check_with(false, absent, CHECK).ready(), "contrôle impossible : ne bloque pas");
    }

    #[test]
    fn rdm_trouve_par_son_dossier_ou_sa_configuration() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!has_rdm(|_| None));
        let rdm = |only: &'static str| has_rdm(|k| (k == only).then(|| dir.path().as_os_str().to_owned()));
        assert!(!rdm("LOCALAPPDATA") && !rdm("ProgramFiles"));
        std::fs::create_dir_all(dir.path().join("Devolutions\\RemoteDesktopManager")).unwrap();
        assert!(!rdm("LOCALAPPDATA"));
        std::fs::write(dir.path().join("Devolutions\\RemoteDesktopManager\\RemoteDesktopManager.cfg"), "").unwrap();
        assert!(rdm("LOCALAPPDATA") && rdm("APPDATA") && !rdm("ProgramFiles"));
        std::fs::create_dir_all(dir.path().join("Devolutions\\Remote Desktop Manager")).unwrap();
        assert!(rdm("ProgramFiles"));
    }

    /// Vrai PowerShell 7, avec un faux module Devolutions.
    #[cfg(windows)]
    #[test]
    fn lit_le_module_par_l_entree_et_la_sortie_standard() {
        let Some(exe) = pwsh() else { return };
        let dir = tempfile::tempdir().unwrap();
        let call = |names: &[&str]| {
            let mut c = Command::new(&exe);
            c.env("USERPROFILE", dir.path()).env("HOME", dir.path());
            // PowerShell ajoute le dossier Documents en tête : sans cette ligne, le vrai module serait chargé à la place.
            let script = format!("$env:PSModulePath = '{}'\n{SCRIPT}", dir.path().display());
            read_with(c, &script, &names.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        };
        let tools = || {
            let mut c = Command::new(&exe);
            c.env("USERPROFILE", dir.path()).env("HOME", dir.path());
            check_with(true, Some(c), &format!("$env:PSModulePath = '{}'\n{CHECK}", dir.path().display()))
        };
        assert!(!tools().module && tools().powershell.is_some_and(|v| v.0 >= 7));
        let m = dir.path().join("Devolutions.PowerShell");
        std::fs::create_dir(&m).unwrap();
        std::fs::write(
            m.join("Devolutions.PowerShell.psm1"),
            "$script:v = ''\n\
             function Get-RDMVault { 'V1', 'V2' }\n\
             function Set-RDMCurrentVault { param([Parameter(ValueFromPipeline)]$Repository) process { $script:v = $Repository } }\n\
             function Get-RDMEntry { if ($script:v -eq 'V1') { [pscustomobject]@{ Name = 'Hyper-V é'; Group = 'Clients\\X' }; \
             [pscustomobject]@{ Name = 'Autre'; Group = '' } } else { [pscustomobject]@{ Name = 'Casse'; Group = '' } } }\n\
             function Get-RDMEntryPassword { param($InputObject, [switch]$AsPlainText) if ($InputObject.Name -eq 'Casse') { throw 'non' }; \
             'pw \"€ ' + $InputObject.Name }\n",
        )
        .unwrap();
        assert!(tools().ready());
        let f = call(&["hyper-v é", "Casse"]).unwrap();
        assert_eq!((f.list.len(), &f.stopped), (1, &None), "seules les entrées demandées et lisibles");
        assert_eq!((f.list[0].0.as_str(), f.list[0].1.as_str(), f.list[0].2.as_str()), ("Hyper-V é", "Clients/X", "pw \"€ Hyper-V é"));
        std::fs::remove_dir_all(&m).unwrap();
        assert_eq!(call(&["x"]).unwrap_err(), RdmError::NoModule);
    }
}
