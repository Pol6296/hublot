//! Aucun VPN : des journaux écrits par les tests, et de faux dossiers de profils.
use super::*;

const UP: &str = "2026-01-01 10:00:00 UDPv4 link remote: [AF_INET]192.0.2.1:1194\n2026-01-01 10:00:02 Initialization Sequence Completed\n";

struct Fake {
    dir: tempfile::TempDir,
    setup: Setup,
}

impl Fake {
    fn new(profiles: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (config, log) = (dir.path().join("config"), dir.path().join("log"));
        fs::create_dir_all(&log).unwrap();
        for p in profiles {
            let path = config.join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let setup = Setup { config_dirs: vec![config], log_dir: log, ..Default::default() };
        Self { dir, setup }
    }

    fn log(&self, name: &str, text: &str) -> PathBuf {
        let path = self.setup.log_of(name);
        fs::write(&path, text).unwrap();
        path
    }

    /// Garde le journal ouvert en écriture, comme `openvpn.exe`.
    fn hold(&self, name: &str) -> File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().append(true).share_mode(1).open(self.setup.log_of(name)).unwrap()
    }

    fn state(&self, asked: Option<(Order, SystemTime)>) -> State {
        self.setup.state("Client A", asked, SystemTime::now())
    }
}

#[test]
fn profils_comme_openvpn_gui_les_voit() {
    let f = Fake::new(&["Zèbre.ovpn", "B/double.ovpn", "A/Double.ovpn", "A/note.txt", "Accès & co (été)/Client d'été.OVPN"]);
    let names: Vec<_> = f.setup.profiles().into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Client d'été", "Double", "Zèbre"]);
    assert!(f.setup.profile("double").unwrap().path.ends_with("A/Double.ovpn"), "à nom égal, le premier trouvé");
    assert!(f.setup.profile("absent").unwrap_err().contains("Importe-le"));
}

#[test]
fn un_fichier_choisi_doit_etre_celui_d_openvpn_gui() {
    let f = Fake::new(&["A/Double.ovpn", "B/Double.ovpn"]);
    let config = f.dir.path().join("config");
    assert_eq!(f.setup.profile_of(&config.join("A/Double.ovpn")).unwrap().name, "Double");
    assert!(f.setup.profile_of(&config.join("B/Double.ovpn")).unwrap_err().contains("Renomme"));
    let away = f.dir.path().join("ailleurs.ovpn");
    fs::write(&away, "").unwrap();
    assert!(f.setup.profile_of(&away).unwrap_err().contains("Importe-le"));
    assert!(f.setup.profile_of(&f.dir.path().join("image.png")).unwrap_err().contains(".ovpn"));
}

#[test]
fn client_absent_multiple_ou_deplace() {
    let f = Fake::new(&[]);
    let mut s = f.setup.clone();
    assert!(s.client("").unwrap_err().contains("n'est pas installé"));
    s.connect_only = true;
    assert!(s.client("").unwrap_err().contains("OpenVPN Connect"));
    let exe = f.dir.path().join("openvpn gui.exe");
    fs::write(&exe, "").unwrap();
    s.clients = vec![exe.clone()];
    assert_eq!(s.client("").unwrap(), exe);
    s.clients.push("C:/autre/openvpn-gui.exe".into());
    assert!(s.client("").unwrap_err().contains("Plusieurs"));
    assert_eq!(s.client(exe.to_str().unwrap()).unwrap(), exe);
    assert!(s.client("C:/nulle/part.exe").unwrap_err().contains("introuvable"));
}

#[test]
fn etat_lu_dans_le_journal_et_jamais_suppose() {
    let f = Fake::new(&[]);
    assert_eq!(f.state(None), State::Disconnected, "jamais connecté");
    f.log("Client A", UP);
    assert_eq!(f.state(None), State::Disconnected, "un vieux journal « établi » n'est pas une connexion");
    let hold = f.hold("Client A");
    assert_eq!(f.state(None), State::Connected);
    assert_eq!(f.state(Some((Order::Disconnect, SystemTime::now()))), State::Disconnecting);
    drop(hold);
    assert_eq!(f.state(Some((Order::Disconnect, SystemTime::now()))), State::Disconnected);

    for (text, wanted) in [
        ("OpenVPN 2.7.10 [SSL (OpenSSL)]\n", State::Connecting),
        (&format!("{UP}SIGUSR1[soft,ping-restart] received, process restarting\n"), State::Connecting),
        (&format!("{UP}AUTH: Received control message: AUTH_FAILED\n"), State::Connecting),
    ] {
        f.log("Client A", text);
        let _hold = f.hold("Client A");
        assert_eq!(f.state(None), wanted, "{text}");
    }
    for text in ["", "Initialization Sequence Completed With Errors\n"] {
        f.log("Client A", text);
        let _hold = f.hold("Client A");
        assert!(matches!(f.state(None), State::Unknown(_)), "{text}");
    }
    let nowhere = Setup::default();
    assert!(matches!(nowhere.state("x", None, SystemTime::now()), State::Unknown(_)));
}

#[test]
fn un_ordre_accepte_ne_vaut_pas_connexion() {
    let f = Fake::new(&[]);
    let now = SystemTime::now();
    assert_eq!(f.state(Some((Order::Connect, now))), State::Connecting);
    assert!(matches!(f.state(Some((Order::Connect, now - Duration::from_secs(60)))), State::Failed(_)), "jamais démarré");
    // Journal d'hier : il ne parle pas de l'ordre qui vient d'être donné.
    let log = f.log("Client A", UP);
    File::options().write(true).open(&log).unwrap().set_modified(now - Duration::from_secs(86_400)).unwrap();
    assert_eq!(f.state(Some((Order::Connect, now))), State::Connecting);
    for (text, word) in [
        ("AUTH: Received control message: AUTH_FAILED\nSIGTERM[soft,auth-failure] received, process exiting\n", "refusé"),
        ("Options error: x\n", "erreur"),
    ] {
        f.log("Client A", text);
        let state = f.state(Some((Order::Connect, now)));
        assert!(state.why().is_some_and(|w| w.contains(word)), "{state:?}");
        assert_eq!(f.state(None), State::Disconnected, "échec d'une autre fois");
    }
}

#[test]
fn chaque_profil_a_son_etat() {
    let f = Fake::new(&[]);
    f.log("Client A", UP);
    f.log("Client B", UP);
    let _b = f.hold("Client B");
    assert_eq!(f.state(None), State::Disconnected);
    assert_eq!(f.setup.state("Client B", None, SystemTime::now()), State::Connected);
}

#[test]
fn reponses_d_openvpn_gui() {
    assert!(answer(Order::Connect, Some(0)).is_ok());
    for (order, code) in [(Order::Connect, Some(1)), (Order::Connect, Some(2)), (Order::Disconnect, Some(1)), (Order::Disconnect, None)] {
        assert!(answer(order, code).is_err());
    }
    let missing = send(Path::new("C:/nulle/part/openvpn-gui.exe"), Order::Connect, "x").unwrap_err();
    assert!(missing.contains("ne se lance pas"));
}

#[test]
fn diagnostic_d_une_fiche() {
    let steps = |f: &Fake, name: &str| {
        let mut out = Vec::new();
        diagnose(&f.setup, "", name, None, &mut |s: Step| {
            out.push(s);
            true
        });
        out
    };
    let mut f = Fake::new(&["Client.ovpn"]);
    let out = steps(&f, "Client");
    assert!(out.len() == 1 && out[0].verdict == Verdict::Failed, "client absent : on s'arrête là");

    let exe = f.dir.path().join("openvpn-gui.exe");
    fs::write(&exe, "").unwrap();
    f.setup.clients = vec![exe];
    let out = steps(&f, "Inconnu");
    assert_eq!((out.len(), &out[1].verdict), (2, &Verdict::Failed));
    let out = steps(&f, "Client");
    assert_eq!((out.len(), &out[2].verdict), (3, &Verdict::Unknown), "fermé n'est pas une panne");
}
