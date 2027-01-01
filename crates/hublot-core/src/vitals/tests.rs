use super::*;
use crate::hyper::hyperv::Value;

/// Deux lectures d'un Linux fictif, à 10 secondes d'écart.
fn linux(later: bool) -> String {
    let (up, busy, idle, rx, sectors, time) =
        if later { (110.5, 1400, 8600, 3_000_000, 4096, 700) } else { (100.5, 1000, 8000, 1_000_000, 2048, 200) };
    format!(
        "#temps\n{up} 300.00\n#cpu\ncpu  {busy} 0 0 {idle} 0 0 0 0 0 0\n#mem\nMemTotal:       8000000 kB\nMemFree:         100000 kB\nMemAvailable:    6000000 kB\nSwapTotal:       1000000 kB\nSwapFree:         750000 kB\n\
#net\nInter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets\n    lo: 999999 1 0 0 0 0 0 0 999999 1 0 0 0 0 0 0\n  eth0: {rx} 10 0 0 0 0 0 0 {rx} 10 0 0 0 0 0 0\nveth12: {rx} 1 0 0 0 0 0 0 5 1 0 0 0 0 0 0\n\
#blocs\nloop0\nsda\nsr0\n#disque\n   8       0 sda 10 0 {sectors} 5 10 0 {sectors} 5 0 5 10\n   8       1 sda1 10 0 999999 5 10 0 999999 5 0 5 10\n   7       0 loop0 10 0 999999 5 10 0 0 5 0 5 10\n\
#volumes\nFilesystem     1024-blocks    Used Available Capacity Mounted on\n/dev/sda1          1000000  250000    750000      25% /\ntmpfs               500000       0    500000       0% /run\n/dev/sdb1          2000000 1900000    100000      95% /mnt/mes données\n/dev/sdb1          2000000 1900000    100000      95% /srv/copie\n/dev/loop3           55000   55000         0     100% /snap/core/1\n\
#coeurs\n4\n#modele\nmodel name\t: Processeur  fictif @ 2.10GHz\n#systeme\nNAME=\"Debian GNU/Linux\"\nPRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\n#noyau\n6.1.0-28-amd64\n\
#page\n4096\n#programmes\n1 50 2000 systemd\n42 {time} 256000 mon service (test)\n"
    )
}

#[test]
fn linux_deux_lectures() {
    let mut m = Meter::default();
    assert_eq!(m.add(parse(&linux(false)).unwrap()), None, "une seule lecture ne donne pas de débit");
    let v = m.add(parse(&linux(true)).unwrap()).unwrap();
    assert_eq!(v.cpu, 0.4, "400 tics occupés sur 1000");
    assert_eq!(v.memory, (2_000_000 * 1024, 8_000_000 * 1024), "le cache n'est pas de la mémoire occupée");
    assert_eq!(v.swap, (250_000 * 1024, 1_000_000 * 1024));
    // Ni `/run`, ni les images snap, ni deux fois le même disque ; le plus rempli d'abord.
    let names: Vec<_> = v.volumes.iter().map(|d| (d.name.as_str(), (d.share() * 100.0).round())).collect();
    assert_eq!(names, [("/mnt/mes données", 95.0), ("/", 25.0)]);
    assert_eq!(v.disk, Some((2048.0 * 512.0 / 10.0, 2048.0 * 512.0 / 10.0)), "le disque entier, sans ses partitions");
    assert_eq!(v.flows, [Flow { name: "eth0".into(), received: 200_000.0, sent: 200_000.0, link: 0 }]);
    let top = &v.processes[0];
    assert_eq!((top.name.as_str(), top.memory), ("mon service (test)", 256_000 * 4096));
    assert!((top.cpu - 0.125).abs() < 1e-6, "5 s de calcul en 10 s, sur 4 cœurs : {}", top.cpu);
    let machine = Machine {
        system: "Debian GNU/Linux 12 (bookworm)".into(),
        build: "6.1.0-28-amd64".into(),
        processor: "Processeur fictif @ 2.10GHz".into(),
        cores: 4,
        uptime: 110,
    };
    assert_eq!(v.machine, machine);
}

/// Serveur redémarré entre deux lectures : pas de valeur absurde, puis tout repart.
#[test]
fn redemarrage_entre_deux_lectures() {
    let mut m = Meter::default();
    m.add(parse(&linux(true)).unwrap());
    assert_eq!(m.add(parse(&linux(false)).unwrap()), None);
    assert!(m.add(parse(&linux(true)).unwrap()).is_some());
}

/// Un compteur réseau reparti de zéro donne un débit nul, pas un débit immense.
#[test]
fn carte_remise_a_zero() {
    let (mut a, mut b) = (parse(&linux(false)).unwrap(), parse(&linux(true)).unwrap());
    a.cards[0].received = 9_000_000_000;
    b.cards.push(Card { name: "eth9".into(), ..Default::default() });
    let v = between(&a, &b).unwrap();
    assert_eq!((v.flows.len(), v.flows[0].received), (1, 0.0), "une carte apparue attend la lecture suivante");
}

#[test]
fn ni_linux_ni_reponse_vide() {
    let err = |t: &str| parse(t).unwrap_err().to_string();
    assert!(err("#autre FreeBSD\n").contains("FreeBSD"));
    assert!(err("% Invalid input detected at '^' marker.\n").contains("comme un Linux"));
    assert!(err("").contains("comme un Linux"));
    // Noyau ancien et conteneur : rien de facultatif n'est obligatoire.
    let s = parse("#temps\n5.0 1.0\n#cpu\ncpu 1 1 1 1\n#mem\nMemTotal: 100 kB\nMemFree: 10 kB\nBuffers: 10 kB\nCached: 30 kB\n").unwrap();
    assert_eq!((s.memory, s.disk, s.machine.system.as_str()), ((50 * 1024, 100 * 1024), None, "Linux"));
}

/// Le script n'a besoin que de `sh` : il est essayé avec celui de Git, qui répond « pas un Linux ».
#[test]
#[ignore = "dépend du poste : sh de Git pour Windows"]
fn script_compris_par_sh() {
    use std::io::Write;
    let mut sh = std::process::Command::new("sh").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    sh.stdin.take().unwrap().write_all(format!("{SCRIPT}{PROGRAMS}").as_bytes()).unwrap();
    let out = String::from_utf8(sh.wait_with_output().unwrap().stdout).unwrap();
    assert!(parse(&out).unwrap_err().to_string().contains("MINGW"), "{out}");
}

/// Serveur WMI fictif : une réponse par classe interrogée.
struct FakeWmi {
    turn: u64,
    asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    broken: bool,
}

fn row(v: &[(&str, Value)]) -> Row {
    Row(v.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())
}

fn text(n: impl ToString) -> Value {
    Value::Text(n.to_string())
}

impl WmiLink for FakeWmi {
    fn query(&mut self, wql: &str) -> Result<Vec<Row>> {
        let class = wql.split(" FROM ").nth(1).unwrap().split(' ').next().unwrap();
        self.asked.lock().unwrap().push(class.into());
        let t = self.turn;
        Ok(match class {
            "Win32_Processor" => {
                let socket = row(&[("Name", text("Processeur  fictif   CPU")), ("NumberOfLogicalProcessors", Value::Int(4))]);
                vec![socket.clone(), socket]
            }
            "Win32_OperatingSystem" => vec![row(&[
                ("Caption", text("Microsoft Windows Server 2022 Standard ")),
                ("Version", text("10.0.20348")),
                ("LastBootUpTime", text("20251231235900.500000+060")),
                ("LocalDateTime", text("20260101000100.000000+060")),
                ("TotalVisibleMemorySize", text(16 << 20)),
                ("FreePhysicalMemory", text(4 << 20)),
            ])],
            "Win32_PerfRawData_PerfOS_Processor" => {
                // 10 s plus tard, 7,5 s de repos.
                vec![row(&[
                    ("PercentProcessorTime", text(1_000_000_000 + t * 75_000_000)),
                    ("Timestamp_Sys100NS", text(134_000_000_000_000_000 + t * 100_000_000)),
                ])]
            }
            "Win32_LogicalDisk" => vec![
                row(&[
                    ("DeviceID", text("C:")),
                    ("VolumeName", text("Système")),
                    ("Size", text(100u64 << 30)),
                    ("FreeSpace", text(60u64 << 30)),
                ]),
                row(&[
                    ("DeviceID", text("D:")),
                    ("VolumeName", text("Données")),
                    ("Size", text(1000u64 << 30)),
                    ("FreeSpace", text(50u64 << 30)),
                ]),
                row(&[("DeviceID", text("E:")), ("Size", Value::Null), ("FreeSpace", Value::Null)]),
            ],
            _ if self.broken => return Err(Error::Other("classe absente".into())),
            "Win32_PerfRawData_PerfDisk_PhysicalDisk" => {
                vec![row(&[("DiskReadBytesPersec", text(t * 10_000)), ("DiskWriteBytesPersec", text(t * 20_000))])]
            }
            "Win32_PerfRawData_Tcpip_NetworkInterface" => ["Carte lente", "Carte active", "isatap.lan"]
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    row(&[
                        ("Name", text(n)),
                        ("BytesReceivedPersec", text(5 + t * 1000 * i as u64)),
                        ("BytesSentPersec", text(0)),
                        ("CurrentBandwidth", text(1_000_000_000)),
                    ])
                })
                .collect(),
            "Win32_PerfRawData_PerfProc_Process" => vec![
                row(&[("Name", text("Idle")), ("IDProcess", Value::Int(0)), ("PercentProcessorTime", text(t * 800_000_000))]),
                row(&[("Name", text("_Total")), ("IDProcess", Value::Int(0)), ("PercentProcessorTime", text(t * 800_000_000))]),
                // Le numéro change entre deux lectures, pas le programme.
                row(&[
                    ("Name", text(format!("sqlservr#{t}"))),
                    ("IDProcess", Value::Int(700)),
                    ("PercentProcessorTime", text(t * 400_000_000)),
                    ("WorkingSetPrivate", text(7u64 << 30)),
                ]),
            ],
            other => panic!("classe imprévue : {other}"),
        })
    }

    fn call(&mut self, _: &str, _: &str, _: &[(&'static str, Value)]) -> Result<Row> {
        unreachable!("une lecture ne change rien sur le serveur")
    }
}

fn windows(broken: bool, details: bool) -> (Vitals, Vec<String>) {
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut m = Meter::default();
    let mut w = Windows::new(Box::new(FakeWmi { turn: 1, asked: asked.clone(), broken }));
    assert!(m.add(w.read(details).unwrap()).is_none());
    let processor = w.processor.clone();
    let mut w = Windows { link: Box::new(FakeWmi { turn: 2, asked: asked.clone(), broken }), processor };
    let v = m.add(w.read(details).unwrap()).unwrap();
    let asked = asked.lock().unwrap().clone();
    (v, asked)
}

#[test]
fn windows_deux_lectures() {
    let (v, asked) = windows(false, true);
    assert!((v.cpu - 0.25).abs() < 1e-4, "{}", v.cpu);
    assert_eq!(v.memory, (12 << 30, 16 << 30));
    assert_eq!(v.swap, (0, 0));
    let m = &v.machine;
    assert_eq!((m.system.as_str(), m.build.as_str()), ("Windows Server 2022 Standard", "10.0.20348"));
    assert_eq!((m.processor.as_str(), m.cores, m.uptime), ("Processeur fictif CPU", 8, 120), "démarré la veille au soir");
    let volumes: Vec<_> = v.volumes.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(volumes, ["D:", "C:"], "lecteur sans taille ignoré, le plus rempli d'abord");
    assert_eq!(v.disk.map(|(r, w)| (r.round(), w.round())), Some((1000.0, 2000.0)));
    assert_eq!(v.flows.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Carte active", "Carte lente"]);
    assert_eq!(v.processes.len(), 1, "ni le repos, ni le total");
    assert_eq!((v.processes[0].name.as_str(), v.processes[0].memory), ("sqlservr", 7 << 30));
    assert!((v.processes[0].cpu - 0.5).abs() < 1e-4, "{}", v.processes[0].cpu);
    assert_eq!(asked.iter().filter(|c| *c == "Win32_Processor").count(), 1, "lu une fois : cette classe est lente");
}

/// Compteurs abîmés et détails fermés : l'essentiel reste, et rien d'inutile n'est demandé.
#[test]
fn windows_compteurs_absents() {
    let (v, asked) = windows(true, false);
    assert!(v.disk.is_none() && v.flows.is_empty() && v.processes.is_empty() && v.volumes.len() == 2);
    assert!(!asked.iter().any(|c| c.contains("Process") && c.contains("PerfProc")));
}

#[test]
fn dates_wmi() {
    let gap = |a: &str, b: &str| cim_seconds(b).unwrap() - cim_seconds(a).unwrap();
    assert_eq!(gap("20240228000000.0+000", "20240301000000.0+000"), 2 * 86_400, "année bissextile");
    assert_eq!(gap("20250228000000.0+000", "20250301000000.0+000"), 86_400);
    assert_eq!((cim_seconds(""), cim_seconds("2025é")), (None, None));
}

#[test]
fn refus_windows_expliques() {
    assert!(matches!(windows_failure(0x8007_0005), Error::Login(m) if m.contains("administrateur")));
    assert!(matches!(windows_failure(0x8007_06BA), Error::Unreachable(m) if m.contains("135")));
    assert!(matches!(windows_failure(0x1234), Error::Other(m) if m.contains("0x00001234")));
}
