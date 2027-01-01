//! Performances d'un serveur : processeur, mémoire, disques, réseau.
//! Des compteurs bruts sont lus deux fois ; les pourcentages et les débits se calculent ici,
//! de la même façon pour Windows (WMI) et pour Linux (`/proc`, par SSH).
use std::collections::HashMap;

use crate::hyper::hyperv::{Row, WmiLink};
use crate::hyper::{Error, Result};

pub const NAMESPACE: &str = r"root\cimv2";
/// Programmes montrés dans les détails.
const TOP: usize = 8;

/// Ce qui ne change pas d'une lecture à l'autre, ou presque.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// « Windows Server 2022 Standard », « Debian GNU/Linux 12 (bookworm) ».
    pub system: String,
    /// Numéro de version ou noyau.
    pub build: String,
    pub processor: String,
    pub cores: u32,
    /// Secondes depuis le démarrage.
    pub uptime: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Volume {
    /// `C:` ou point de montage.
    pub name: String,
    pub label: String,
    pub used: u64,
    pub total: u64,
}

impl Volume {
    /// Part occupée, de 0 à 1.
    pub fn share(&self) -> f32 {
        share(self.used, self.total)
    }
}

pub fn share(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

/// Compteurs d'une carte réseau, en octets depuis le démarrage.
#[derive(Debug, Clone, Default, PartialEq)]
struct Card {
    name: String,
    received: u64,
    sent: u64,
    /// Bits par seconde annoncés par la carte ; 0 : inconnus.
    link: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Program {
    id: u64,
    name: String,
    /// Secondes de processeur depuis son lancement.
    time: f64,
    memory: u64,
}

/// Une lecture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    /// Horloge du serveur, en secondes : seul son écart sert.
    clock: f64,
    /// Temps occupé et temps total du processeur, dans la même unité.
    busy: f64,
    spent: f64,
    machine: Machine,
    memory: (u64, u64),
    swap: (u64, u64),
    volumes: Vec<Volume>,
    /// Octets lus et écrits par les disques depuis le démarrage.
    disk: Option<(u64, u64)>,
    cards: Vec<Card>,
    programs: Vec<Program>,
}

/// Octets par seconde.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flow {
    pub name: String,
    pub received: f64,
    pub sent: f64,
    pub link: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Process {
    pub name: String,
    /// Part du processeur entier, de 0 à 1.
    pub cpu: f32,
    pub memory: u64,
}

/// Ce que la page affiche.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vitals {
    pub machine: Machine,
    /// De 0 à 1.
    pub cpu: f32,
    /// Octets occupés et octets en tout.
    pub memory: (u64, u64),
    pub swap: (u64, u64),
    /// Le plus rempli d'abord.
    pub volumes: Vec<Volume>,
    /// Octets lus et écrits par seconde.
    pub disk: Option<(f64, f64)>,
    /// La plus active d'abord.
    pub flows: Vec<Flow>,
    /// Les plus gourmands d'abord ; vide tant que les détails sont fermés.
    pub processes: Vec<Process>,
}

/// Un serveur dont on sait lire les compteurs.
pub trait Source: Send {
    /// `details` : lit aussi la liste des programmes.
    fn read(&mut self, details: bool) -> Result<Sample>;
}

/// Transforme les lectures successives en valeurs affichables.
#[derive(Default)]
pub struct Meter {
    last: Option<Sample>,
}

impl Meter {
    /// `None` à la première lecture, ou si le serveur a redémarré entre les deux.
    pub fn add(&mut self, now: Sample) -> Option<Vitals> {
        let out = self.last.as_ref().and_then(|before| between(before, &now));
        self.last = Some(now);
        out
    }
}

fn between(a: &Sample, b: &Sample) -> Option<Vitals> {
    let (time, spent) = (b.clock - a.clock, b.spent - a.spent);
    if time <= 0.0 || spent <= 0.0 {
        return None;
    }
    // Un compteur remis à zéro (carte réseau débranchée) ne donne pas de débit.
    let rate = |from: u64, to: u64| to.checked_sub(from).map_or(0.0, |d| d as f64 / time);
    let mut flows: Vec<Flow> = b
        .cards
        .iter()
        .filter_map(|c| {
            let old = a.cards.iter().find(|o| o.name == c.name)?;
            Some(Flow { name: c.name.clone(), received: rate(old.received, c.received), sent: rate(old.sent, c.sent), link: c.link })
        })
        .collect();
    flows.sort_by(|x, y| (y.received + y.sent).total_cmp(&(x.received + x.sent)).then_with(|| x.name.cmp(&y.name)));
    // Liste demandée à l'instant : la lecture suivante dira ce que fait chaque programme.
    let measured = !a.programs.is_empty();
    let old: HashMap<u64, &Program> = a.programs.iter().map(|p| (p.id, p)).collect();
    let cores = f64::from(b.machine.cores.max(1));
    let mut processes: Vec<Process> = b
        .programs
        .iter()
        .filter(|_| measured)
        .map(|p| {
            // Numéro repris par un autre programme, ou programme tout neuf : pas encore de mesure.
            let spent = old.get(&p.id).filter(|o| o.name == p.name).map_or(0.0, |o| p.time - o.time);
            Process { name: p.name.clone(), cpu: (spent / time / cores).clamp(0.0, 1.0) as f32, memory: p.memory }
        })
        .collect();
    processes.sort_by(|x, y| y.cpu.total_cmp(&x.cpu).then(y.memory.cmp(&x.memory)));
    processes.truncate(TOP);
    let mut volumes = b.volumes.clone();
    volumes.sort_by(|x, y| y.share().total_cmp(&x.share()).then_with(|| x.name.cmp(&y.name)));
    Some(Vitals {
        machine: b.machine.clone(),
        cpu: ((b.busy - a.busy) / spent).clamp(0.0, 1.0) as f32,
        memory: b.memory,
        swap: b.swap,
        volumes,
        disk: a.disk.zip(b.disk).map(|(x, y)| (rate(x.0, y.0), rate(x.1, y.1))),
        flows,
        processes,
    })
}

// ---------- Windows ----------

/// Serveur Windows, lu par WMI.
pub struct Windows {
    link: Box<dyn WmiLink>,
    /// Lu une seule fois.
    processor: Option<(String, u32)>,
}

impl Windows {
    pub fn new(link: Box<dyn WmiLink>) -> Self {
        Self { link, processor: None }
    }

    fn one(&mut self, wql: &str) -> Result<Row> {
        self.link.query(wql)?.into_iter().next().ok_or_else(|| Error::Other(tr!("Réponse incomplète du serveur").into()))
    }
}

const TICKS: f64 = 1e7;

impl Source for Windows {
    fn read(&mut self, details: bool) -> Result<Sample> {
        let (processor, cores) = match &self.processor {
            Some(p) => p.clone(),
            None => {
                let rows = self.link.query("SELECT Name, NumberOfLogicalProcessors FROM Win32_Processor")?;
                let name = rows.first().map(|r| clean(r.text("Name"))).unwrap_or_default();
                let cores = rows.iter().filter_map(|r| r.num("NumberOfLogicalProcessors")).sum::<u64>() as u32;
                self.processor.insert((name, cores)).clone()
            }
        };
        let os = self.one(
            "SELECT Caption, Version, LastBootUpTime, LocalDateTime, TotalVisibleMemorySize, FreePhysicalMemory, \
             SizeStoredInPagingFiles, FreeSpaceInPagingFiles FROM Win32_OperatingSystem",
        )?;
        let kb = |k: &str| os.num(k).unwrap_or(0) * 1024;
        let used = |total: u64, free: u64| (total.saturating_sub(free), total);
        let uptime = cim_seconds(os.text("LocalDateTime"))
            .zip(cim_seconds(os.text("LastBootUpTime")))
            .map_or(0, |(now, boot)| u64::try_from(now - boot).unwrap_or(0));
        // Ce compteur mesure le temps de repos.
        let cpu =
            self.one("SELECT PercentProcessorTime, Timestamp_Sys100NS FROM Win32_PerfRawData_PerfOS_Processor WHERE Name='_Total'")?;
        let (idle, clock) =
            (cpu.num("PercentProcessorTime").unwrap_or(0) as f64 / TICKS, cpu.num("Timestamp_Sys100NS").unwrap_or(0) as f64 / TICKS);
        let volumes = self
            .link
            .query("SELECT DeviceID, VolumeName, Size, FreeSpace FROM Win32_LogicalDisk WHERE DriveType=3")?
            .iter()
            .filter_map(|r| {
                // Lecteur verrouillé par BitLocker ou vide : aucune taille.
                let total = r.num("Size").filter(|t| *t > 0)?;
                let used = total.saturating_sub(r.num("FreeSpace").unwrap_or(0));
                Some(Volume { name: r.text("DeviceID").into(), label: r.text("VolumeName").into(), used, total })
            })
            .collect();
        // Compteurs facultatifs : un serveur où ils sont abîmés montre quand même le reste.
        let disk = self
            .one("SELECT DiskReadBytesPersec, DiskWriteBytesPersec FROM Win32_PerfRawData_PerfDisk_PhysicalDisk WHERE Name='_Total'")
            .ok()
            .and_then(|r| Some((r.num("DiskReadBytesPersec")?, r.num("DiskWriteBytesPersec")?)));
        let cards = self
            .link
            .query("SELECT Name, BytesReceivedPersec, BytesSentPersec, CurrentBandwidth FROM Win32_PerfRawData_Tcpip_NetworkInterface")
            .unwrap_or_default()
            .iter()
            .map(|r| Card {
                // Windows écrit `[R]` pour `(R)` dans ses compteurs.
                name: r.text("Name").replace('[', "(").replace(']', ")"),
                received: r.num("BytesReceivedPersec").unwrap_or(0),
                sent: r.num("BytesSentPersec").unwrap_or(0),
                link: r.num("CurrentBandwidth").unwrap_or(0),
            })
            .filter(|c| !["isatap", "Teredo", "6TO4"].iter().any(|t| c.name.starts_with(t)))
            .collect();
        let programs = if details {
            self.link
                .query("SELECT Name, IDProcess, PercentProcessorTime, WorkingSetPrivate FROM Win32_PerfRawData_PerfProc_Process")
                .unwrap_or_default()
                .iter()
                // « Idle » porte aussi le numéro 0.
                .filter_map(|r| {
                    let id = r.num("IDProcess").filter(|id| *id > 0)?;
                    let name = r.text("Name");
                    Some(Program {
                        id,
                        // `svchost#12` : le numéro dépend des voisins et change tout seul.
                        name: name.split('#').next().unwrap_or(name).into(),
                        time: r.num("PercentProcessorTime").unwrap_or(0) as f64 / TICKS,
                        memory: r.num("WorkingSetPrivate").unwrap_or(0),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Sample {
            clock,
            busy: clock - idle,
            spent: clock,
            machine: Machine { system: clean(os.text("Caption")), build: os.text("Version").into(), processor, cores, uptime },
            memory: used(kb("TotalVisibleMemorySize"), kb("FreePhysicalMemory")),
            swap: used(kb("SizeStoredInPagingFiles"), kb("FreeSpaceInPagingFiles")),
            volumes,
            disk,
            cards,
            programs,
        })
    }
}

/// Espaces en trop et « Microsoft » devant le nom du système.
fn clean(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.strip_prefix("Microsoft ").map_or_else(|| s.clone(), str::to_string)
}

/// Secondes d'une date WMI (`20260101083000.500000+060`), sans fuseau : seuls des écarts en sont tirés.
fn cim_seconds(s: &str) -> Option<i64> {
    let n = |from: usize, to: usize| s.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    // Jours depuis une origine fixe, calendrier grégorien.
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d;
    Some(days * 86_400 + n(8, 10)? * 3600 + n(10, 12)? * 60 + n(12, 14)?)
}

/// Message pour un code d'erreur de Windows ou de WMI, pendant une lecture des performances.
pub fn windows_failure(code: u32) -> Error {
    let account =
        || tr!("il faut un compte administrateur de ce serveur. Hors domaine, écris l'utilisateur sous la forme SERVEUR\\nom").to_string();
    match code {
        0x8007_0005 | 0x8007_052E | 0x8007_051F | 0x8007_06FD | 0x8007_0721 => Error::Login(account()),
        0x8004_1003 | 0x8004_1062 => Error::Login(account()),
        0x8007_06BA => Error::Unreachable(
            tr!("RPC (port 135) ne répond pas. Vérifie la règle « Infrastructure de gestion Windows (WMI) » du pare-feu du serveur").into(),
        ),
        0x8007_06BE | 0x8007_06BF | 0x8001_0108 | 0x8004_01FD | 0x8004_1015 | 0x8004_1086 => {
            Error::Unreachable(tr!("la liaison WMI avec le serveur est coupée").into())
        }
        0x8001_0002 | 0x8004_1069 | 0x8004_1088 => Error::Timeout,
        _ => Error::Other(tr!("WMI : erreur {code}", code = format_args!("0x{code:08X}"))),
    }
}

// ---------- Linux ----------

/// Lu par `sh` sur son entrée : le shell de l'utilisateur n'a rien à interpréter.
/// Rien n'est écrit sur le serveur.
const SCRIPT: &str = r##"LC_ALL=C; export LC_ALL
s=$(uname -s 2>/dev/null)
if [ "$s" != Linux ]; then echo "#autre $s"; exit 0; fi
echo '#temps'; cat /proc/uptime
echo '#cpu'; head -n 1 /proc/stat
echo '#mem'; cat /proc/meminfo
echo '#net'; cat /proc/net/dev
echo '#blocs'; ls /sys/block 2>/dev/null
echo '#disque'; cat /proc/diskstats 2>/dev/null
echo '#volumes'; df -kPl 2>/dev/null || df -kP 2>/dev/null
echo '#coeurs'; grep -c '^processor' /proc/cpuinfo
echo '#modele'; grep -m 1 '^model name' /proc/cpuinfo
echo '#systeme'; cat /etc/os-release 2>/dev/null
echo '#noyau'; uname -r
"##;

const PROGRAMS: &str = r##"echo '#page'; getconf PAGESIZE 2>/dev/null || echo 4096
echo '#programmes'; cat /proc/[0-9]*/stat 2>/dev/null | awk '{ id=$1; c=$0; sub(/^[0-9]+ \(/,"",c); r=c; sub(/^.*\) /,"",r); n=substr(c,1,length(c)-length(r)-2); split(r,f," "); print id, f[12]+f[13], f[22], n }'
"##;

/// Exécute un script `sh` sur le serveur et rend ce qu'il écrit.
pub trait Shell: Send {
    fn run(&mut self, script: &str) -> Result<String>;
}

pub struct Linux {
    shell: Box<dyn Shell>,
}

impl Linux {
    pub fn new(shell: Box<dyn Shell>) -> Self {
        Self { shell }
    }
}

impl Source for Linux {
    fn read(&mut self, details: bool) -> Result<Sample> {
        let script = if details { format!("{SCRIPT}{PROGRAMS}") } else { SCRIPT.to_string() };
        parse(&self.shell.run(&script)?)
    }
}

/// Tics d'horloge par seconde dans `/proc` : 100 sur toutes les architectures courantes.
const HZ: f64 = 100.0;

fn parse(text: &str) -> Result<Sample> {
    let mut parts: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut here = "";
    for line in text.lines() {
        match line.strip_prefix('#') {
            Some(title) => {
                if let Some(other) = title.strip_prefix("autre") {
                    let other = Some(other.trim()).filter(|o| !o.is_empty()).unwrap_or("?");
                    return Err(Error::Other(tr!("Cette lecture est prévue pour Linux et Windows, pas pour {other}", other = other)));
                }
                here = title.trim();
                parts.entry(here).or_default();
            }
            None => parts.entry(here).or_default().push(line),
        }
    }
    let part = |k: &str| parts.get(k).map(Vec::as_slice).unwrap_or_default();
    let first = |k: &str| part(k).first().copied().unwrap_or_default();
    let clock: f64 = first("temps").split_whitespace().next().and_then(|s| s.parse().ok()).ok_or_else(|| {
        // Commutateur, pare-feu : la commande n'y veut rien dire.
        Error::Other(tr!("Ce serveur n'a pas répondu comme un Linux : pas de mesures possibles").into())
    })?;
    // utilisateur, nice, système, repos, attente disque, interruptions, volé…
    let ticks: Vec<f64> = first("cpu").split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect();
    let spent: f64 = ticks.iter().sum();
    let idle = ticks.get(3).copied().unwrap_or(0.0) + ticks.get(4).copied().unwrap_or(0.0);

    let kb = |k: &str| {
        let line = part("mem").iter().find_map(|l| l.strip_prefix(k)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok().map(|n| n * 1024)
    };
    let total = kb("MemTotal").unwrap_or(0);
    // Noyaux d'avant 2014 : sans `MemAvailable`, le cache compte comme libre.
    let free = kb("MemAvailable").unwrap_or_else(|| ["MemFree", "Buffers", "Cached"].into_iter().filter_map(kb).sum());
    let swap = kb("SwapTotal").unwrap_or(0);

    let cards = part("net")
        .iter()
        .filter_map(|l| {
            let (name, n) = l.split_once(':')?;
            let n: Vec<u64> = n.split_whitespace().filter_map(|n| n.parse().ok()).collect();
            Some(Card { name: name.trim().into(), received: *n.first()?, sent: *n.get(8)?, link: 0 })
        })
        .filter(|c| c.name != "lo" && !c.name.starts_with("veth"))
        .collect();

    // Disques entiers seulement : une partition ou un volume logique compterait deux fois.
    let whole =
        |name: &str| part("blocs").contains(&name) && !["loop", "ram", "zram", "dm-", "md", "sr"].iter().any(|p| name.starts_with(p));
    let mut disk = None;
    for l in part("disque") {
        let f: Vec<&str> = l.split_whitespace().collect();
        let sectors = |i: usize| f.get(i).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) * 512;
        if f.get(2).is_some_and(|n| whole(n)) {
            let (r, w) = disk.unwrap_or((0, 0));
            disk = Some((r + sectors(5), w + sectors(9)));
        }
    }

    let mut volumes: Vec<Volume> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for l in part("volumes").iter().skip(1) {
        let f: Vec<&str> = l.split_whitespace().collect();
        let [device, total, used, _, _, ..] = f[..] else { continue };
        let mount = f[5..].join(" ");
        let fake = ["tmpfs", "devtmpfs", "udev", "none", "shm", "efivarfs"].contains(&device) || device.starts_with("/dev/loop");
        let aside =
            ["/proc", "/sys", "/dev", "/run", "/snap", "/boot/efi"].iter().any(|m| mount == *m || mount.starts_with(&format!("{m}/")));
        // Un même disque monté à plusieurs endroits n'est montré qu'une fois ; `overlay` : conteneurs.
        if fake || aside || seen.contains(&device) || (device == "overlay" && mount != "/") {
            continue;
        }
        let (Ok(total), Ok(used)) = (total.parse::<u64>(), used.parse::<u64>()) else { continue };
        if total > 0 {
            seen.push(device);
            volumes.push(Volume { name: mount, label: device.into(), used: used * 1024, total: total * 1024 });
        }
    }

    let page = first("page").trim().parse::<u64>().unwrap_or(4096);
    let programs = part("programmes")
        .iter()
        .filter_map(|l| {
            let mut f = l.splitn(4, ' ');
            let (id, time, pages) = (f.next()?.parse().ok()?, f.next()?.parse::<f64>().ok()?, f.next()?.parse::<u64>().ok()?);
            Some(Program { id, name: f.next()?.into(), time: time / HZ, memory: pages * page })
        })
        .collect();

    let system = part("systeme").iter().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or("Linux", |s| s.trim_matches(['"', '\'']));
    Ok(Sample {
        clock,
        busy: spent - idle,
        spent,
        machine: Machine {
            system: system.into(),
            build: first("noyau").trim().into(),
            processor: first("modele").split_once(':').map(|(_, m)| clean(m)).unwrap_or_default(),
            cores: first("coeurs").trim().parse().unwrap_or(0),
            uptime: clock as u64,
        },
        memory: (total.saturating_sub(free), total),
        swap: (swap.saturating_sub(kb("SwapFree").unwrap_or(0)), swap),
        volumes,
        disk,
        cards,
        programs,
    })
}

#[cfg(test)]
mod tests;
