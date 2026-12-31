use super::*;
use std::net::TcpListener;

fn subject(p: Protocol, host: &str, port: u16) -> Subject {
    let entry = Entry { host: host.into(), port, ..Entry::new("essai", p) };
    Subject { entry, via: None, vpn: None, credentials: Credentials::Ready, last_error: None }
}

fn steps(s: &Subject) -> Vec<Step> {
    steps_tls(s, Tls::Trusted)
}

fn steps_tls(s: &Subject, tls: Tls) -> Vec<Step> {
    let mut out = Vec::new();
    run(
        s,
        |_| tls.clone(),
        |s| {
            out.push(s);
            true
        },
    );
    out
}

fn of<'a>(steps: &'a [Step], name: &str) -> &'a Step {
    steps.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name} absent : {steps:?}"))
}

/// Service local qui envoie `answer` à chaque connexion, après avoir lu si `wait`.
fn server(answer: &'static [u8], wait: bool) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            if wait {
                let _ = s.read(&mut [0u8; 64]);
            }
            let _ = s.write_all(answer);
        }
    });
    port
}

fn closed() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

#[test]
fn unknown_name_stops_at_dns() {
    // « .invalid » est réservé : ce nom n'existe nulle part.
    let r = steps(&subject(Protocol::Ssh, "serveur.invalid", 22));
    assert_eq!((r.len(), of(&r, "Nom (DNS)").verdict), (1, Verdict::Failed));
    assert!(!of(&r, "Nom (DNS)").advice.is_empty() && conclusion(&r).contains("Nom (DNS)"));
}

#[test]
fn refused_port_is_not_called_a_firewall_for_sure() {
    let r = steps(&subject(Protocol::Rdp, "127.0.0.1", closed()));
    let port = of(&r, "Port");
    assert_eq!(port.verdict, Verdict::Failed);
    assert!(port.text.contains("refuse la connexion"), "{}", port.text);
    assert!(r.iter().all(|s| s.name != "Authentification"), "rien au-delà d'une impasse");
}

#[test]
fn each_service_is_recognized_or_doubted() {
    const RDP: &[u8] = &[3, 0, 0, 19, 14, 0xD0, 0, 0, 0x12, 0x34, 0, 2, 0, 8, 0, 1, 0, 0, 0];
    const NLA: &[u8] = &[3, 0, 0, 19, 14, 0xD0, 0, 0, 0x12, 0x34, 0, 3, 0, 8, 0, 5, 0, 0, 0];
    let service = |p, answer, wait| of(&steps(&subject(p, "127.0.0.1", server(answer, wait))), "Service").clone();
    assert_eq!(service(Protocol::Rdp, RDP, true).verdict, Verdict::Ok);
    assert!(service(Protocol::Rdp, NLA, true).advice[0].contains("NLA"));
    assert_eq!(service(Protocol::Rdp, b"HTTP/1.1 400 Bad Request\r\n", true).verdict, Verdict::Warning);
    assert_eq!(service(Protocol::Vnc, b"RFB 003.008\n", false).verdict, Verdict::Ok);
    assert_eq!(service(Protocol::Vnc, b"", false).verdict, Verdict::Warning);
    assert_eq!(service(Protocol::Ssh, b"220 smtp\r\n", false).verdict, Verdict::Warning);
    // Un serveur SSH qui coupe après s'être annoncé : la clé reste inconnue, pas « bonne ».
    let r = steps(&subject(Protocol::Ssh, "127.0.0.1", server(b"SSH-2.0-essai\r\n", false)));
    assert_eq!((of(&r, "Service").verdict, of(&r, "Clé du serveur").verdict), (Verdict::Ok, Verdict::Unknown));
}

#[test]
fn certificates() {
    let s = subject(Protocol::Web, &format!("https://127.0.0.1:{}", server(b"", false)), 443);
    for (tls, want) in [
        (Tls::Trusted, Verdict::Ok),
        (Tls::Untrusted { accepted: true }, Verdict::Ok),
        (Tls::Untrusted { accepted: false }, Verdict::Warning),
        (Tls::Changed, Verdict::Warning),
        (Tls::Failed("délai".into()), Verdict::Unknown),
    ] {
        assert_eq!(of(&steps_tls(&s, tls.clone()), "Certificat").verdict, want, "{tls:?}");
    }
}

#[test]
fn last_refusal_is_read_without_guessing() {
    let mut s = subject(Protocol::Rdp, "h", 3389);
    let mut read = |last: Option<&str>, c| {
        (s.last_error, s.credentials) = (last.map(String::from), c);
        authentication(&s)
    };
    let refused = read(Some("Utilisateur ou mot de passe refusé"), Credentials::Ready);
    assert_eq!(refused.verdict, Verdict::Failed);
    assert!(refused.advice.iter().any(|a| a.contains("domaine")));
    assert!(read(Some("Ce compte est verrouillé"), Credentials::Ready).advice[0].contains("annuaire"));
    // Un port fermé n'est pas un mot de passe refusé.
    assert_eq!(read(Some("srv refuse la connexion sur le port 22"), Credentials::Ready).verdict, Verdict::Unknown);
    assert_eq!(read(Some("Connexion coupée"), Credentials::Ready).verdict, Verdict::Unknown);
    let ssh = tr!("authentification refusée après {MAX_PROMPTS} essais", MAX_PROMPTS = 3);
    assert_eq!(read(Some(&ssh), Credentials::Ready).verdict, Verdict::Failed);
    assert!(read(None, Credentials::VaultLocked).text.contains("verrouillé"));
    assert_eq!(read(None, Credentials::Missing).verdict, Verdict::Warning);
}

#[test]
fn jump_and_gateway_are_said_to_hide_the_final_server() {
    let mut s = subject(Protocol::Ssh, "10.255.255.1", 22);
    s.via = Some(("bastion".into(), "127.0.0.1".into(), closed()));
    let r = steps(&s);
    assert!(r[0].text.contains("« bastion »") && of(&r, "Port").verdict == Verdict::Failed);
    let mut s = subject(Protocol::Rdp, "10.255.255.1", 3389);
    s.entry.rdp.gateway_host = format!("127.0.0.1:{}", server(b"", false));
    let r = steps(&s);
    assert!(r[0].name == "Passerelle RDP" && r.iter().all(|s| s.name != "Service"), "{r:?}");
}

#[test]
fn report_has_no_account() {
    let mut s = subject(Protocol::Rdp, "127.0.0.1", closed());
    (s.entry.username, s.entry.domain) = ("jean-secret".into(), "DOMAINE-SECRET".into());
    let r = report("essai", &steps(&s));
    assert!(r.contains("[ÉCHEC] Port") && !r.to_lowercase().contains("secret"), "{r}");
    assert!(steps(&subject(Protocol::Ssh, " ", 22))[0].text.contains("pas d'adresse"));
}

#[test]
fn silence_is_not_a_proof() {
    use std::io::ErrorKind::{NetworkUnreachable, TimedOut};
    let alone = port_failure(Some(TimedOut), "srv.exemple.lan", 3389, false);
    assert!(alone.text.contains("impossible de trancher"), "{}", alone.text);
    assert!(alone.advice[0].contains("VPN"));
    let pinged = port_failure(Some(TimedOut), "srv.exemple.lan", 3389, true);
    assert!(pinged.text.contains("en ligne") && pinged.text.contains("probablement"), "hypothèse présentée comme telle");
    assert!(port_failure(Some(NetworkUnreachable), "srv.exemple.lan", 3389, false).text.contains("pas de route"));
}

#[test]
fn stopping_ends_the_run() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let s = subject(Protocol::Ssh, "127.0.0.1", l.local_addr().unwrap().port());
    let mut heard = 0;
    run(
        &s,
        |_| Tls::Trusted,
        |_| {
            heard += 1;
            false
        },
    );
    assert_eq!(heard, 1, "plus rien après l'arrêt");
}

#[test]
fn report_keeps_the_advice() {
    let steps = [step("Port", Verdict::Failed, "Refusé.", &["Vérifie le port."])];
    let text = report("Essai", &steps);
    assert!(text.contains("[ÉCHEC] Port : Refusé.") && text.contains("à essayer : Vérifie le port."), "{text}");
}

/// Le refus d'une session est reconnu dans la langue où il s'affiche.
#[test]
fn refus_reconnu_dans_chaque_langue() {
    for l in crate::lang::Lang::ALL {
        crate::lang::with(l, || {
            for (reason, account) in [(2055, false), (3335, true), (2823, true), (3079, true), (3591, true), (3847, true), (5639, false)] {
                let crate::session_end::End::Other(m) = crate::session_end::rdp_end(false, reason, 0) else { panic!("{reason}") };
                assert_eq!(says(&m, &ACCOUNT_REFUSALS), account, "{l:?} : {m}");
                assert_eq!(says(&m, &LOGIN_REFUSALS), !account, "{l:?} : {m}");
            }
            let crate::session_end::End::Network(m) = crate::session_end::rdp_end(true, 2308, 0) else { panic!() };
            assert!(!says(&m, &ACCOUNT_REFUSALS) && !says(&m, &LOGIN_REFUSALS), "{l:?} : {m}");
            // Refus sans rapport avec le compte.
            for reason in 7..=9 {
                let crate::session_end::End::Other(m) = crate::session_end::rdp_end(false, 0, reason) else { panic!("{reason}") };
                assert!(!says(&m, &ACCOUNT_REFUSALS) && !says(&m, &LOGIN_REFUSALS), "{l:?} : {m}");
            }
            let ssh = tr!("authentification refusée après {MAX_PROMPTS} essais", MAX_PROMPTS = 3);
            assert!(says(&ssh, &LOGIN_REFUSALS), "{l:?} : {ssh}");
        });
    }
}
