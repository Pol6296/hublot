//! Récupération des mots de passe depuis Remote Desktop Manager.
//!
//! Un export `.rdm` ne contient que des mots de passe chiffrés par RDM. Le
//! module officiel `Devolutions.PowerShell` sait les lire avec les droits de
//! l'utilisateur. Les échanges passent par l'entrée et la sortie standard du
//! processus : aucun mot de passe sur le disque, en argument ou dans un journal.

use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::import::folder_path;
use crate::store::Database;
use crate::vault::Vault;

/// Commande qui installe le module (à lancer dans PowerShell 7).
pub const INSTALL_COMMAND: &str = "Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force";

const TIMEOUT: Duration = Duration::from_secs(300);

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
            RdmError::NoPowerShell => f.write_str("PowerShell 7 est introuvable sur ce PC"),
            RdmError::NoModule => f.write_str("Le module Devolutions.PowerShell est absent ou incomplet"),
            RdmError::Other(m) => f.write_str(m),
        }
    }
}

/// Mots de passe lus dans RDM ; plusieurs entrées peuvent partager un nom.
#[derive(Default)]
pub struct Found(Vec<(String, String, Zeroizing<String>)>);

impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Found({} entrées)", self.0.len())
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
}

/// Fiches sans mot de passe dans le coffre et qui en attendent un.
pub fn wanted(db: &Database, vault: &Vault) -> Vec<Uuid> {
    db.entries
        .iter()
        .filter(|e| {
            e.credentials == crate::CredentialMode::Stored
                && e.bitwarden_item.is_none()
                && vault.get(e.id).is_none()
                && db.effective(e, false).account.is_none()
        })
        .map(|e| e.id)
        .collect()
}

fn pwsh() -> Option<PathBuf> {
    crate::launch::which("pwsh.exe").or_else(|| {
        let p = PathBuf::from(std::env::var_os("ProgramFiles")?).join("PowerShell\\7\\pwsh.exe");
        p.is_file().then_some(p)
    })
}

/// Lit dans RDM les mots de passe des entrées portant l'un de ces noms.
pub fn read(names: &[String]) -> std::result::Result<Found, RdmError> {
    let exe = pwsh().ok_or(RdmError::NoPowerShell)?;
    read_with(Command::new(exe), SCRIPT, names)
}

fn read_with(mut cmd: Command, script: &str, names: &[String]) -> std::result::Result<Found, RdmError> {
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]);
    let out = run(cmd, names).map_err(|e| RdmError::Other(format!("{e:#}")))?;
    parse(&out)
}

fn run(mut cmd: Command, names: &[String]) -> Result<Zeroizing<Vec<u8>>> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().context("lancement de PowerShell")?;
    let mut stdin = child.stdin.take().context("entrée de PowerShell")?;
    let mut stdout = child.stdout.take().context("sortie de PowerShell")?;
    let reader = std::thread::spawn(move || {
        // Grande capacité d'emblée : pas de copie laissée en mémoire en grandissant.
        let mut b = Zeroizing::new(Vec::with_capacity(1 << 20));
        stdout.read_to_end(&mut b).map(|_| b)
    });
    let sent = stdin.write_all(&serde_json::to_vec(names)?);
    drop(stdin);
    let limit = Instant::now() + TIMEOUT;
    while child.try_wait()?.is_none() {
        if Instant::now() > limit {
            let _ = child.kill();
            bail!("RDM n'a pas répondu en 5 minutes");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    sent.context("envoi à PowerShell")?;
    Ok(reader.join().ok().context("lecture de PowerShell")??)
}

fn parse(out: &[u8]) -> std::result::Result<Found, RdmError> {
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
    let mut found = Found::default();
    let mut done = false;
    for l in out.split(|b| *b == b'\n') {
        let Ok(l) = serde_json::from_slice::<Line>(l) else { continue };
        match l.error.as_deref() {
            Some("module") => return Err(RdmError::NoModule),
            Some(_) => return Err(RdmError::Other(format!("RDM : {}", l.message.lines().next().unwrap_or_default()))),
            None => {}
        }
        done |= l.done;
        if let Some(p) = l.password.filter(|p| !p.is_empty()) {
            found.0.push((l.name, folder_path(&l.group), p));
        }
    }
    if done {
        Ok(found)
    } else {
        Err(RdmError::Other("RDM n'a pas renvoyé de réponse complète".into()))
    }
}

/// Range les mots de passe trouvés dans le coffre, pour les fiches `ids` qui
/// n'en ont toujours pas. Le dossier départage les homonymes ; dans le doute,
/// la fiche est laissée vide et signalée.
pub fn fill(db: &Database, vault: &mut Vault, ids: &[Uuid], found: &Found) -> Result<Recovered> {
    let mut by_name: HashMap<String, Vec<(&str, &str)>> = HashMap::new();
    for (name, group, pw) in &found.0 {
        by_name.entry(name.trim().to_lowercase()).or_default().push((group, pw));
    }
    let mut r = Recovered::default();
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
        let mut candidates = if exact.is_empty() { same.iter().map(|(_, p)| *p).collect() } else { exact };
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
        Found(v.iter().map(|(n, g, p)| (n.to_string(), folder_path(g), Zeroizing::new(p.to_string()))).collect())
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
        let ids = wanted(&db, &v);
        assert_eq!(ids.len(), 5);
        let f = found(&[
            ("srv-hv-01", "Clients\\Exemple", "p1"),
            ("DC", "Clients\\A", "pa"),
            ("DC", "Clients\\B", "pb"),
            ("NAS", "", "autre"),
            ("Seul", "Déplacé", "ps"),
        ]);
        let r = fill(&db, &mut v, &ids, &f).unwrap();
        assert_eq!(r, Recovered { filled: 4, missing: vec!["Absent".into()], ambiguous: vec![] });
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
        let ids = wanted(&db, &v);
        let r = fill(&db, &mut v, &ids, &found(&[("DC", "A", "1"), ("DC", "B", "2")])).unwrap();
        assert_eq!((r.filled, r.ambiguous.len()), (0, 1));
        assert!(v.is_empty());
        // Même mot de passe partout : aucun doute.
        assert_eq!(fill(&db, &mut v, &ids, &found(&[("DC", "A", "1"), ("DC", "B", "1")])).unwrap().filled, 1);
    }

    #[test]
    fn reponses_d_erreur_et_debug_sans_secret() {
        assert_eq!(parse(b"{\"error\":\"module\"}\n").unwrap_err(), RdmError::NoModule);
        assert!(
            matches!(parse(b"{\"error\":\"rdm\",\"message\":\"verrou\\nsuite\"}").unwrap_err(), RdmError::Other(m) if m == "RDM : verrou")
        );
        assert!(parse(b"{\"name\":\"a\",\"group\":\"\",\"password\":\"zz\"}\n").is_err(), "réponse coupée");
        let f = parse("{\"name\":\"é\",\"group\":\"A\\\\B\",\"password\":\"zz\"}\r\n{\"done\":true}\r\n".as_bytes()).unwrap();
        assert_eq!(f.0[0].1, "A/B");
        assert!(!format!("{f:?}").contains("zz"));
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
        let f = call(&["hyper-v é", "Casse"]).unwrap();
        assert_eq!(f.0.len(), 1, "seules les entrées demandées et lisibles");
        assert_eq!((f.0[0].0.as_str(), f.0[0].1.as_str(), f.0[0].2.as_str()), ("Hyper-V é", "Clients/X", "pw \"€ Hyper-V é"));
        std::fs::remove_dir_all(&m).unwrap();
        assert_eq!(call(&["x"]).unwrap_err(), RdmError::NoModule);
    }
}
