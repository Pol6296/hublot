use super::*;

const CARD: Uuid = Uuid::from_u128(0x1b776a37_7f81_4634_a0d9_27cc956c3c01);

fn ip(s: &str) -> Ipv4Addr {
    s.parse().unwrap()
}

fn fixed(addresses: &[&str], gateway: &str, dns: &[&str]) -> NetConfig {
    let address = |a: &&str| {
        let (i, p) = a.split_once('/').unwrap();
        Address { ip: ip(i), prefix: p.parse().unwrap() }
    };
    NetConfig {
        addresses: addresses.iter().map(address).collect(),
        gateway: (!gateway.is_empty()).then(|| ip(gateway)),
        dns: dns.iter().map(|d| ip(d)).collect(),
    }
}

fn dhcp(dns: &[&str]) -> NetConfig {
    fixed(&[], "", dns)
}

fn office() -> NetConfig {
    fixed(&["10.20.0.50/24"], "10.20.0.1", &["10.20.0.10", "1.1.1.1"])
}

/// Carte branchée dont l'état suit exactement la configuration.
fn card(config: NetConfig) -> Card {
    let live = match config.addresses.is_empty() {
        true => Live { addresses: fixed(&["192.168.1.23/24"], "", &[]).addresses, gateways: vec![ip("192.168.1.1")], ..Default::default() },
        false => Live { addresses: config.addresses.clone(), gateways: config.gateway.into_iter().collect(), ..Default::default() },
    };
    let dns = if config.dns.is_empty() && config.dhcp() { vec![ip("192.168.1.1")] } else { config.dns.clone() };
    Card {
        id: CARD,
        index: 7,
        name: "Wi-Fi".into(),
        description: "Carte fictive".into(),
        connected: true,
        exact: true,
        metric: false,
        config,
        live: Live { dns, ..live },
    }
}

// ---------- Saisie ----------

fn draft() -> Draft {
    Draft {
        id: None,
        name: "Bureau".into(),
        fixed: true,
        ip: "10.20.0.50".into(),
        mask: "255.255.255.0".into(),
        gateway: "10.20.0.1".into(),
        dns: ["10.20.0.10".into(), "1.1.1.1".into()],
    }
}

fn faults(change: impl FnOnce(&mut Draft)) -> Faults {
    let mut d = draft();
    change(&mut d);
    *d.read(&[]).expect_err("saisie refusée")
}

#[test]
fn masque_sous_ses_trois_formes() {
    for text in ["255.255.255.0", "/24", "24", " / 24 "] {
        assert_eq!(parse_mask(text), Ok(24), "{text}");
    }
    assert_eq!(parse_mask("128.0.0.0"), Ok(1));
    assert_eq!(parse_mask("255.255.255.252"), Ok(30));
    assert_eq!(Address { ip: ip("10.0.0.1"), prefix: 20 }.mask(), ip("255.255.240.0"));
}

#[test]
fn masques_refuses() {
    for text in ["", "0", "/0", "33", "/99", "+24", "-1", "2 4", "255.0.255.0", "0.0.0.0", "255.255.255.256", "abc", "24/24"] {
        assert!(parse_mask(text).is_err(), "{text}");
    }
    for text in ["31", "/32", "255.255.255.254", "255.255.255.255"] {
        let why = parse_mask(text).unwrap_err();
        assert!(why.contains("1 à 30"), "{text} : {why}");
    }
}

#[test]
fn saisie_correcte() {
    let p = draft().read(&[]).unwrap();
    assert_eq!((p.name.as_str(), &p.config), ("Bureau", &office()));
    let bare = Draft { gateway: String::new(), dns: [String::new(), " 1.1.1.1 ".into()], mask: "/24".into(), ..draft() };
    assert_eq!(bare.read(&[]).unwrap().config, fixed(&["10.20.0.50/24"], "", &["1.1.1.1"]));
}

#[test]
fn en_dhcp_l_adresse_tapee_ne_compte_pas() {
    let d = Draft { fixed: false, ip: "n'importe quoi".into(), mask: "".into(), gateway: "x".into(), ..draft() };
    assert_eq!(d.read(&[]).unwrap().config, dhcp(&["10.20.0.10", "1.1.1.1"]));
}

#[test]
fn adresses_hors_regles() {
    let bad = [
        "",
        "10.20.0",
        "10.20.0.256",
        "010.1.1.1",
        "10.20.0.50 x",
        "0.0.0.0",
        "0.1.2.3",
        "127.0.0.1",
        "224.0.0.1",
        "239.1.1.1",
        "240.0.0.1",
        "255.255.255.255",
    ];
    for text in bad {
        let f = faults(|d| d.ip = text.into());
        assert!(f.ip.is_some(), "{text}");
        assert!(f.gateway.is_none(), "un seul message par erreur : {text}");
    }
}

#[test]
fn adresse_du_reseau_ou_de_diffusion_refusee() {
    for text in ["10.20.0.0", "10.20.0.255"] {
        assert!(faults(|d| d.ip = text.into()).ip.is_some(), "{text}");
    }
    // Les mêmes, au milieu d'un réseau plus grand, sont des adresses ordinaires.
    let d = Draft { ip: "10.20.0.255".into(), mask: "/16".into(), ..draft() };
    assert!(d.read(&[]).is_ok());
    // Bornes d'un /30 : deux adresses utiles.
    let small = |last: &str| Draft { ip: format!("10.0.0.{last}"), mask: "30".into(), gateway: "".into(), ..draft() }.read(&[]).is_ok();
    assert_eq!(["4", "5", "6", "7"].map(small), [false, true, true, false]);
}

#[test]
fn passerelle_dans_le_reseau_et_differente() {
    for text in ["10.20.1.1", "10.20.0.50", "10.20.0.0", "10.20.0.255", "abc", "0.0.0.0"] {
        let f = faults(|d| d.gateway = text.into());
        assert!(f.gateway.is_some() && f.ip.is_none() && f.mask.is_none(), "{text}");
    }
}

#[test]
fn dns_controles() {
    for text in ["8.8.8", "0.0.0.0", "224.0.0.251", "255.255.255.255", "dns.google"] {
        assert!(faults(|d| d.dns[0] = text.into()).dns[0].is_some(), "{text}");
        assert!(faults(|d| d.dns[1] = text.into()).dns[1].is_some(), "{text}");
    }
    assert!(faults(|d| d.dns[1] = "10.20.0.10".into()).dns[1].is_some(), "deux fois le même");
    // Un résolveur installé sur ce PC est un cas réel.
    assert!(Draft { dns: ["127.0.0.1".into(), "".into()], ..draft() }.read(&[]).is_ok());
}

#[test]
fn nom_non_vide_et_unique() {
    let mut list = vec![draft().read(&[]).unwrap()];
    assert!(faults(|d| d.name = "  ".into()).name.is_some());
    let again = |name: &str, id| Draft { name: name.into(), id, ..draft() }.read(&list);
    assert!(again("bureau ", None).unwrap_err().name.is_some());
    assert!(again("dhcp", None).unwrap_err().name.is_some(), "nom d'un profil fourni");
    assert!(again("Bureau", Some(list[0].id)).is_ok(), "le profil modifié garde son nom");
    assert!(faults(|d| d.name = "x".repeat(200)).name.is_some());
    let copy = duplicate(&list, &list[0]);
    assert_ne!(copy.id, list[0].id);
    assert_eq!(copy.name, "Bureau (copie)");
    list.push(copy);
    assert_eq!(duplicate(&list, &list[0]).name, "Bureau (copie 2)");
}

#[test]
fn toutes_les_erreurs_d_un_coup() {
    let f = Draft { fixed: true, ..Default::default() }.read(&[]).unwrap_err();
    assert!(f.name.is_some() && f.ip.is_some() && f.mask.is_some());
    assert!(f.gateway.is_none() && f.dns == [None, None], "facultatifs");
}

#[test]
fn saisie_reprise_d_un_profil_ou_de_la_carte() {
    let p = draft().read(&[]).unwrap();
    let d = Draft::from_profile(&p);
    assert_eq!(d.mask, "255.255.255.0");
    assert_eq!(d.read(&[]).unwrap(), p);
    // En automatique, on part de ce que la carte a vraiment reçu.
    let mut d = Draft { name: "Maison".into(), ..Default::default() };
    d.fill_from(&card(dhcp(&[])));
    assert!(!d.fixed);
    assert_eq!([&d.ip, &d.mask, &d.gateway], ["192.168.1.23", "255.255.255.0", "192.168.1.1"]);
    assert_eq!(d.dns, ["", ""], "DNS automatiques");
    d.fill_from(&card(office()));
    assert!(d.fixed);
    assert_eq!(d.read(&[]).unwrap().config, office());
}

// ---------- Profils fournis ----------

#[test]
fn profils_fournis_intouchables() {
    let provided = provided();
    let dns = provided.each_ref().map(|p| p.config.clone());
    assert_eq!(dns, [dhcp(&[]), dhcp(&["8.8.8.8", "8.8.4.4"]), dhcp(&["1.1.1.1", "1.0.0.1"])]);
    let mut list = vec![];
    for p in &provided {
        assert!(is_provided(p.id) && check(&p.config).is_ok());
        assert!(!store(&mut list, NetProfile { name: "Pris".into(), ..p.clone() }), "pas modifiable");
        assert!(!remove(&mut list, p.id), "pas supprimable");
        assert!(!is_provided(duplicate(&list, p).id), "une copie se modifie");
    }
    assert!(list.is_empty());
}

#[test]
fn profil_enregistre_modifie_supprime() {
    let mut list = vec![];
    let p = draft().read(&[]).unwrap();
    assert!(store(&mut list, p.clone()));
    assert!(store(&mut list, NetProfile { name: "Atelier".into(), ..p.clone() }));
    assert_eq!((list.len(), list[0].name.as_str()), (1, "Atelier"));
    assert!(remove(&mut list, p.id) && list.is_empty());
}

// ---------- Demande passée au programme élevé ----------

#[test]
fn demande_aller_retour() {
    let many = fixed(&["10.0.0.5/8", "192.168.1.9/24"], "192.168.1.1", &["127.0.0.1"]);
    for config in [dhcp(&[]), dhcp(&["8.8.8.8", "8.8.4.4"]), office(), many] {
        let r = Request { card: CARD, config };
        let text = r.encode();
        assert_eq!(Request::decode(&text), Some(r));
        assert!(text.chars().all(|c| c.is_ascii_hexdigit() || "-./,;".contains(c)), "rien à protéger en ligne de commande : {text}");
    }
    assert_eq!(
        Request { card: CARD, config: office() }.encode(),
        "1;1b776a37-7f81-4634-a0d9-27cc956c3c01;10.20.0.50/24;10.20.0.1;10.20.0.10,1.1.1.1"
    );
}

#[test]
fn demandes_piegees_refusees() {
    let good = Request { card: CARD, config: office() }.encode();
    assert!(Request::decode(&good).is_some());
    for (from, to) in [
        ("1;1b", "2;1b"),
        ("1;1b", "1;{1b"),
        ("1b776a37-", "1B776A37-"),
        ("1b776a37-", "1b776a37"),
        ("1b776a37", "zzzzzzzz"),
        ("1b776a37-7f81-4634-a0d9-27cc956c3c01", ""),
        ("1b776a37-7f81-4634-a0d9-27cc956c3c01", "Wi-Fi"),
        ("10.20.0.50/24", "\"10.20.0.50/24\""),
        ("10.20.0.50/24", "10.20.0.50/24 & calc"),
        ("10.20.0.50/24", "10.20.0.50/24|calc"),
        ("10.20.0.50/24", "10.20.0.50/24\n"),
        ("10.20.0.50/24", "10.20.0.50/24\r\nset"),
        ("10.20.0.50/24", "--demo"),
        ("10.20.0.50/24", "/?"),
        ("10.20.0.50/24", "10.20.0.50"),
        ("10.20.0.50/24", "10.20.0.50/024"),
        ("10.20.0.50/24", "10.20.0.50/+24"),
        ("10.20.0.50/24", "10.20.0.50/31"),
        ("10.20.0.50/24", "10.20.0.0/24"),
        ("10.20.0.50/24", "127.0.0.1/8"),
        ("10.20.0.50/24", "10.20.0.50/24,10.20.0.50/24"),
        ("10.20.0.50/24", "10.20.0.50/24,"),
        ("10.20.0.50/24", "-"),
        ("10.20.0.50/24", ""),
        (";10.20.0.1;", ";10.99.0.1;"),
        (";10.20.0.1;", ";10.20.0.1,10.20.0.2;"),
        (";10.20.0.1;", ";;"),
        ("1.1.1.1", "255.255.255.255"),
        ("1.1.1.1", "1.1.1.1;"),
        ("1.1.1.1", "1.1.1.1 "),
        ("1.1.1.1", "1.1.1.1;C:\\Windows\\x.bat"),
        ("1.1.1.1", "1.1.1.1\0"),
        ("1.1.1.1", "１.1.1.1"),
    ] {
        let text = good.replacen(from, to, 1);
        assert_ne!(text, good, "{from}");
        assert_eq!(Request::decode(&text), None, "{text:?}");
    }
    assert_eq!(Request::decode(""), None);
    let long = vec!["1.1.1.1"; 5000].join(",");
    assert_eq!(Request::decode(&format!("1;{CARD};-;-;{long}")), None);
}

#[test]
fn trop_de_valeurs_refuse() {
    let many: Vec<String> = (1..=MAX_ADDRESSES + 1).map(|i| format!("10.0.0.{i}/24")).collect();
    let config = |n: usize| fixed(&many[..n].iter().map(|s| &**s).collect::<Vec<_>>(), "", &[]);
    assert!(check(&config(MAX_ADDRESSES)).is_ok());
    assert!(check(&config(MAX_ADDRESSES + 1)).is_err());
    assert!(check(&dhcp(&["1.1.1.1"; MAX_DNS + 1])).is_err());
}

// ---------- Commandes ----------

#[test]
fn commandes_de_windows() {
    let line = |s: Step| s.netsh(12).join(" ");
    let a = Address { ip: ip("10.20.0.50"), prefix: 24 };
    assert_eq!(line(Step::Dhcp), "interface ipv4 set address name=12 source=dhcp store=persistent");
    assert_eq!(
        line(Step::Fixed(a, Some(ip("10.20.0.1")))),
        "interface ipv4 set address name=12 source=static address=10.20.0.50 mask=255.255.255.0 gateway=10.20.0.1 store=persistent"
    );
    assert!(line(Step::Fixed(a, None)).contains("gateway=none"), "l'ancienne passerelle ne doit pas rester");
    assert_eq!(line(Step::Add(a)), "interface ipv4 add address name=12 address=10.20.0.50 mask=255.255.255.0 store=persistent");
    assert_eq!(line(Step::DnsAuto), "interface ipv4 set dnsservers name=12 source=dhcp");
    assert_eq!(line(Step::Dns(None)), "interface ipv4 set dnsservers name=12 source=static address=none validate=no");
    assert_eq!(line(Step::Dns(Some(ip("8.8.8.8")))), "interface ipv4 set dnsservers name=12 source=static address=8.8.8.8 validate=no");
    assert_eq!(line(Step::AddDns(ip("8.8.4.4"), 2)), "interface ipv4 add dnsservers name=12 address=8.8.4.4 index=2 validate=no");
}

#[test]
fn seulement_les_etapes_utiles() {
    let google = dhcp(&["8.8.8.8", "8.8.4.4"]);
    // Changer les DNS ne touche pas à l'adresse : rien n'est coupé.
    assert_eq!(steps(&card(dhcp(&[])), &google), [Step::Dns(Some(ip("8.8.8.8"))), Step::AddDns(ip("8.8.4.4"), 2)]);
    assert_eq!(steps(&card(google), &dhcp(&[])), [Step::DnsAuto]);
    // Fixe vers DHCP : les DNS fixes ne restent pas, même déjà vides.
    assert_eq!(steps(&card(office()), &dhcp(&[])), [Step::Dhcp, Step::DnsAuto]);
    assert_eq!(steps(&card(office()), &office()), []);
    let many = fixed(&["10.0.0.5/8", "192.168.1.9/24"], "192.168.1.1", &[]);
    let [a, b] = [many.addresses[0], many.addresses[1]];
    assert_eq!(steps(&card(dhcp(&[])), &many), [Step::Fixed(a, Some(ip("192.168.1.1"))), Step::Add(b), Step::Dns(None)]);
    // Des adresses en plus que Hublot ne sait pas décrire : tout est refait.
    let odd = Card { exact: false, ..card(office()) };
    assert_eq!(steps(&odd, &office()).len(), 3);
}

// ---------- Appliquer, relire, rétablir ----------

/// Windows simulé : aucune vraie carte n'est lue ni modifiée.
struct Fake {
    card: Option<Card>,
    /// Étapes que Windows refuse, d'après leur rang.
    refuse: Vec<usize>,
    /// Étapes annoncées réussies, mais sans effet.
    ignore: Vec<usize>,
    conflict: Option<Ipv4Addr>,
    vanish_at: Option<usize>,
    done: Vec<Step>,
    waits: usize,
}

fn fake(config: NetConfig) -> Fake {
    Fake { card: Some(card(config)), refuse: vec![], ignore: vec![], conflict: None, vanish_at: None, done: vec![], waits: 0 }
}

impl Machine for Fake {
    fn read(&mut self, id: Uuid) -> Option<Card> {
        self.card.clone().filter(|c| c.id == id)
    }

    fn run(&mut self, id: Uuid, step: &Step) -> bool {
        assert_eq!(id, CARD);
        let rank = self.done.len();
        self.done.push(step.clone());
        if self.vanish_at == Some(rank) {
            self.card = None;
        }
        let Some(c) = self.card.as_mut().filter(|_| !self.refuse.contains(&rank)) else { return false };
        if self.ignore.contains(&rank) {
            return true;
        }
        let mut config = c.config.clone();
        match step {
            Step::Dhcp => (config.addresses, config.gateway) = (vec![], None),
            Step::Fixed(a, g) => (config.addresses, config.gateway) = (vec![*a], *g),
            Step::Add(a) => config.addresses.push(*a),
            Step::DnsAuto | Step::Dns(None) => config.dns.clear(),
            Step::Dns(Some(d)) => config.dns = vec![*d],
            Step::AddDns(d, i) => {
                assert_eq!(*i, config.dns.len() + 1);
                config.dns.push(*d)
            }
        }
        let connected = c.connected;
        *c = Card { connected, ..card(config) };
        if !connected {
            c.live = Live::default();
        }
        if let Some(i) = self.conflict {
            if c.live.addresses.iter().any(|a| a.ip == i) {
                c.live.addresses.retain(|a| a.ip != i);
                c.live.conflicts = vec![i];
            }
        }
        true
    }

    fn wait(&mut self) {
        self.waits += 1;
    }
}

fn ask(m: &mut Fake, config: NetConfig) -> Outcome {
    apply(m, &Request { card: CARD, config })
}

#[test]
fn application_reussie_et_verifiee() {
    let mut m = fake(dhcp(&[]));
    assert_eq!(ask(&mut m, office()), Outcome::Applied);
    assert_eq!(m.card.as_ref().unwrap().config, office());
    assert_eq!(ask(&mut m, dhcp(&["8.8.8.8", "8.8.4.4"])), Outcome::Applied);
    assert_eq!(m.card.unwrap().config, dhcp(&["8.8.8.8", "8.8.4.4"]));
}

#[test]
fn carte_debranchee_acceptee() {
    let mut m = fake(dhcp(&[]));
    let c = m.card.as_mut().unwrap();
    (c.connected, c.live) = (false, Live::default());
    assert_eq!(ask(&mut m, office()), Outcome::Applied);
}

#[test]
fn carte_disparue() {
    let mut m = fake(dhcp(&[]));
    m.card = None;
    assert_eq!(ask(&mut m, office()), Outcome::NoCard);
    assert!(m.done.is_empty(), "rien n'est tenté");
    let mut m = Fake { vanish_at: Some(1), ..fake(dhcp(&[])) };
    assert_eq!(ask(&mut m, office()), Outcome::Stuck(Stage::Dns), "retirée en cours de route");
}

#[test]
fn adresse_refusee_puis_retour() {
    let mut m = Fake { refuse: vec![0], ..fake(dhcp(&[])) };
    assert_eq!(ask(&mut m, office()), Outcome::Restored(Stage::Address));
    assert_eq!(m.done.len(), 1, "rien n'avait changé : rien à refaire");
}

#[test]
fn dns_refuses_puis_retour_a_toutes_les_adresses() {
    let many = fixed(&["10.0.0.5/8", "192.168.1.9/24"], "192.168.1.1", &["192.168.1.1"]);
    let mut m = Fake { refuse: vec![2], ..fake(many.clone()) };
    assert_eq!(ask(&mut m, office()), Outcome::Restored(Stage::Dns));
    assert_eq!(m.card.unwrap().config, many);
}

#[test]
fn retour_qui_echoue_aussi() {
    let mut m = Fake { refuse: vec![1, 2], ..fake(dhcp(&[])) };
    assert_eq!(ask(&mut m, office()), Outcome::Stuck(Stage::Dns));
    assert_eq!(m.done[3], Step::DnsAuto, "les DNS sont remis même si l'adresse ne l'est pas");
}

#[test]
fn succes_annonce_mais_sans_effet() {
    let mut m = Fake { ignore: vec![2], ..fake(dhcp(&[])) };
    assert_eq!(ask(&mut m, office()), Outcome::Restored(Stage::Check));
    assert!(m.waits > 0, "Windows a eu le temps de répondre");
    assert_eq!(m.card.unwrap().config, dhcp(&[]));
}

#[test]
fn adresse_deja_prise_sur_le_reseau() {
    let mut m = Fake { conflict: Some(ip("10.20.0.50")), ..fake(dhcp(&[])) };
    assert_eq!(ask(&mut m, office()), Outcome::Restored(Stage::Conflict));
    assert_eq!(m.card.unwrap().config, dhcp(&[]));
}

#[test]
fn codes_de_sortie_uniques() {
    let stages = [Stage::Address, Stage::Dns, Stage::Check, Stage::Conflict];
    let mut all = vec![Outcome::Applied, Outcome::BadRequest, Outcome::NoRights, Outcome::NoCard, Outcome::NoTool];
    all.extend(stages.map(Outcome::Restored));
    all.extend(stages.map(Outcome::Stuck));
    let codes: std::collections::BTreeSet<u32> = all.iter().map(|o| o.code()).collect();
    assert_eq!(codes.len(), all.len());
    for o in all {
        assert_eq!(Outcome::from_code(o.code()), o);
    }
    // Plantage, arrêt forcé ou code d'un autre programme : jamais pris pour une réussite.
    for code in [1, 101, 259, 0xC000_0005, u32::MAX] {
        assert_eq!(Outcome::from_code(code), Outcome::Unknown(code));
    }
}

// ---------- Ce qui est annoncé ----------

fn told(outcome: Outcome, want: &NetConfig, after: Option<&Card>) -> (Tone, String) {
    report(outcome, "Bureau", want, &dhcp(&[]), after)
}

#[test]
fn reussite_annoncee_seulement_si_relue() {
    let (tone, text) = told(Outcome::Applied, &office(), Some(&card(office())));
    assert_eq!(tone, Tone::Good);
    assert!(text.contains("Bureau") && text.contains("10.20.0.50"), "{text}");
    assert_eq!(told(Outcome::Applied, &office(), Some(&card(dhcp(&[])))).0, Tone::Bad);
    assert_eq!(told(Outcome::Applied, &office(), None).0, Tone::Warn);
}

#[test]
fn dhcp_sans_adresse_recue() {
    let mut c = card(dhcp(&[]));
    assert!(settled(&c, &dhcp(&[])));
    c.live.addresses = fixed(&["169.254.7.7/16"], "", &[]).addresses;
    assert!(!settled(&c, &dhcp(&[])));
    let (tone, text) = told(Outcome::Applied, &dhcp(&[]), Some(&c));
    assert!(tone == Tone::Warn && text.contains("aucune adresse"), "{text}");
    c.connected = false;
    assert!(settled(&c, &dhcp(&[])), "débranchée : inutile d'attendre");
    let (tone, text) = told(Outcome::Applied, &dhcp(&[]), Some(&c));
    assert!(tone == Tone::Warn && text.contains("débranchée"), "{text}");
}

#[test]
fn dns_imposes_par_un_vpn_signales() {
    let mut c = card(office());
    c.live.dns = vec![ip("100.100.100.100")];
    let (tone, text) = told(Outcome::Applied, &office(), Some(&c));
    assert!(tone == Tone::Warn && text.contains("100.100.100.100"), "{text}");
}

#[test]
fn autorisation_refusee_rien_n_a_change() {
    let (tone, text) = told(Outcome::Declined, &office(), Some(&card(dhcp(&[]))));
    assert!(tone == Tone::Warn && text.contains("rien n'a changé"), "{text}");
}

#[test]
fn echec_et_retour_dits_precisement() {
    let same = card(dhcp(&[]));
    let (tone, text) = told(Outcome::Restored(Stage::Dns), &office(), Some(&same));
    assert!(tone == Tone::Bad && text.contains("DNS") && text.contains("remise"), "{text}");
    // Le programme élevé dit avoir tout remis, mais la carte dit le contraire : la carte a raison.
    let (_, text) = told(Outcome::Restored(Stage::Dns), &office(), Some(&card(office())));
    assert!(text.contains("n'a pas pu être remise"), "{text}");
    let (tone, text) = told(Outcome::Stuck(Stage::Address), &office(), Some(&card(office())));
    assert!(tone == Tone::Bad && text.contains("n'a pas pu être remise"), "{text}");
}

#[test]
fn sans_reponse_la_carte_fait_foi() {
    for o in [Outcome::Late, Outcome::Unknown(0xC000_0005)] {
        assert!(told(o, &office(), Some(&card(dhcp(&[])))).1.contains("n'a pas changé"));
        assert!(told(o, &office(), Some(&card(office()))).1.contains("bien les réglages"));
        assert_eq!(told(o, &office(), Some(&card(dhcp(&["9.9.9.9"])))).0, Tone::Bad);
    }
}

#[test]
fn ancienne_configuration_gardee_si_la_carte_a_pu_changer() {
    for o in [Outcome::Applied, Outcome::Stuck(Stage::Dns), Outcome::Late, Outcome::Unknown(1)] {
        assert!(o.may_have_changed(), "{o:?}");
    }
    for o in
        [Outcome::Declined, Outcome::Restored(Stage::Dns), Outcome::NoCard, Outcome::NoRights, Outcome::BadRequest, Outcome::NotStarted(2)]
    {
        assert!(!o.may_have_changed(), "{o:?}");
    }
}

// ---------- Avant de confirmer ----------

#[test]
fn avant_et_apres_cote_a_cote() {
    let rows = compare(&card(dhcp(&[])), &office());
    let changed: Vec<_> = rows.iter().filter(|r| r.changed).map(|r| r.label).collect();
    assert_eq!(changed, ["Réglage", "Adresse", "Masque", "Passerelle", "DNS"]);
    assert!(rows[1].before.contains("192.168.1.23") && rows[1].after == "10.20.0.50");
    assert!(compare(&card(office()), &office()).iter().all(|r| !r.changed));
    let rows = compare(&card(dhcp(&[])), &dhcp(&["8.8.8.8"]));
    assert_eq!(rows.iter().filter(|r| r.changed).map(|r| r.label).collect::<Vec<_>>(), ["DNS"]);
}

#[test]
fn avertissements_avant_d_appliquer() {
    let base = card(dhcp(&[]));
    assert!(warnings(&base, &[], &office()).is_empty());
    let has = |c: &Card, others: &[Card], text: &str| warnings(c, others, &office()).iter().any(|w| w.contains(text));
    assert!(has(&Card { connected: false, ..base.clone() }, &[], "débranchée"));
    assert!(has(&card(fixed(&["10.0.0.5/8", "192.168.1.9/24"], "", &[])), &[], "2 adresses"));
    // Ce que Hublot ne saura pas remettre est dit avant, pas après.
    assert!(has(&Card { exact: false, ..base.clone() }, &[], "ne saura pas"));
    assert!(has(&Card { metric: true, ..base.clone() }, &[], "ne saura pas"));
    assert!(has(&card(fixed(&["10.0.0.5/32"], "", &[])), &[], "ne saura pas"));
    let other = Card { id: Uuid::from_u128(9), name: "Ethernet".into(), ..card(office()) };
    assert!(has(&base, &[base.clone(), other], "Ethernet"));
}
