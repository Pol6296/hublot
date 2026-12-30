//! Diagnostic d'une connexion, étape par étape : nom, réseau, port, service, clé ou
//! certificat, puis lecture du dernier refus. Aucun identifiant n'est jamais envoyé :
//! un essai de plus pourrait bloquer le compte.
//!
//! Ce qui n'est pas prouvé est annoncé comme probable.
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::ssh::{self, HostKey};
use crate::{icmp, Entry, Protocol};

const TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// À savoir, sans être forcément la cause.
    Warning,
    /// La connexion ne peut pas aboutir au-delà.
    Failed,
    /// Pas vérifiable d'ici.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: &'static str,
    pub verdict: Verdict,
    pub text: String,
    pub advice: Vec<String>,
}

pub(crate) fn step(name: &'static str, verdict: Verdict, text: impl Into<String>, advice: &[&str]) -> Step {
    Step { name, verdict, text: text.into(), advice: advice.iter().map(|a| a.to_string()).collect() }
}

/// Certificat d'un service HTTPS, vu par Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tls {
    Trusted,
    /// Non reconnu par Windows ; `accepted` : c'est celui déjà accepté pour la fiche.
    Untrusted {
        accepted: bool,
    },
    /// Différent de celui accepté pour la fiche.
    Changed,
    Failed(String),
}

/// Identifiants dont dispose la fiche ; jamais leur contenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credentials {
    /// Hublot en a.
    Ready,
    VaultLocked,
    Missing,
    /// Demandés à chaque ouverture, ou sans objet.
    Asked,
}

pub struct Subject {
    /// Fiche complétée par ses dossiers et son compte partagé.
    pub entry: Entry,
    /// Rebond : nom, hôte et port du serveur SSH par lequel passer.
    pub via: Option<(String, String, u16)>,
    /// VPN du client, s'il en a un, et ouvert ou non.
    pub vpn: Option<bool>,
    pub credentials: Credentials,
    /// Dernière erreur affichée dans l'onglet.
    pub last_error: Option<String>,
}

/// L'erreur vient de la recherche du nom (codes Winsock 11001 à 11004).
pub fn name_error(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(11001..=11004))
}

/// Déroule les étapes ; `tell` reçoit chacune dès qu'elle est finie et renvoie `false` pour arrêter.
/// S'arrête à la première impasse.
pub fn run(s: &Subject, tls: impl Fn(&Entry) -> Tls, mut tell: impl FnMut(Step) -> bool) {
    let mut failed = false;
    let mut say = |s: Step| {
        failed |= s.verdict == Verdict::Failed;
        failed |= !tell(s);
        !failed
    };
    let e = &s.entry;
    let (target, direct) = match (&s.via, e.uses_gateway()) {
        (Some((name, host, port)), _) => {
            let text = format!(
                "Cette fiche passe par « {name} » : c'est lui qui est vérifié ici. Le serveur final n'est joignable que depuis lui."
            );
            if !say(step("Rebond SSH", Verdict::Unknown, text, &[])) {
                return;
            }
            (Some((host.clone(), *port)), false)
        }
        (None, true) => {
            let (host, port) = host_port(&e.rdp.gateway_host, 443);
            let text = format!("Cette fiche passe par la passerelle {host} : c'est elle qui est vérifiée ici, pas le serveur final.");
            if !say(step("Passerelle RDP", Verdict::Unknown, text, &[])) {
                return;
            }
            (Some((host, port)), false)
        }
        _ => (e.address(), true),
    };
    let Some((host, port)) = target.filter(|(h, _)| !h.trim().is_empty()) else {
        say(step("Adresse", Verdict::Failed, "La fiche n'a pas d'adresse utilisable.", &["Modifie la fiche et remplis « Hôte »."]));
        return;
    };
    if s.vpn == Some(false) {
        if !say(step(
            "VPN",
            Verdict::Warning,
            "Ce client a un VPN, et Hublot ne l'a pas ouvert.",
            &["Ouvre le VPN du client, puis relance le diagnostic."],
        )) {
            return;
        }
    }
    let Some(ips) = resolve(&host, &mut say) else { return };
    let ping = ips.iter().any(|ip| matches!(icmp::ping(*ip, Duration::from_millis(1500)), Ok(Some(_))));
    if !say(match ping {
        true => step("Réseau", Verdict::Ok, "Le serveur répond au ping.", &[]),
        false => step(
            "Réseau",
            Verdict::Warning,
            "Pas de réponse au ping. Beaucoup de serveurs l'ignorent : ce n'est pas une preuve de panne.",
            &[],
        ),
    }) {
        return;
    }
    let Some(stream) = port_step(&host, port, &ips, ping, &mut say) else { return };
    if direct && !service(s, stream, tls, &mut say) {
        return;
    }
    say(authentication(s));
}

fn host_port(s: &str, default: u16) -> (String, u16) {
    match s.trim().rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse().unwrap_or(default)),
        _ => (s.trim().to_string(), default),
    }
}

fn resolve(host: &str, say: &mut dyn FnMut(Step) -> bool) -> Option<Vec<IpAddr>> {
    let bare = host.trim_matches(['[', ']']);
    if let Ok(ip) = bare.parse() {
        let go = say(step("Nom (DNS)", Verdict::Ok, format!("{ip} est une adresse : aucun nom à chercher."), &[]));
        return go.then(|| vec![ip]);
    }
    let t = Instant::now();
    match (bare, 0u16).to_socket_addrs() {
        Ok(found) => {
            let mut ips: Vec<IpAddr> = found.map(|a| a.ip()).collect();
            ips.dedup();
            let list = ips.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
            let go = say(step("Nom (DNS)", Verdict::Ok, format!("{bare} → {list} ({} ms)", t.elapsed().as_millis()), &[]));
            Some(ips).filter(|v| go && !v.is_empty())
        }
        Err(e) => {
            let (text, first) = match e.raw_os_error() {
                Some(11002) => ("Le serveur DNS n'a pas répondu à temps.", "Vérifie la connexion réseau de ce PC."),
                _ => ("Ce nom est introuvable depuis ce PC.", "Vérifie l'orthographe du nom dans la fiche."),
            };
            let advice = [
                first,
                "Un nom interne n'est souvent connu que du réseau du client : ouvre son VPN.",
                "Si tu connais l'adresse IP du serveur, essaie avec elle.",
            ];
            say(step("Nom (DNS)", Verdict::Failed, text, &advice));
            None
        }
    }
}

fn port_step(host: &str, port: u16, ips: &[IpAddr], ping: bool, say: &mut dyn FnMut(Step) -> bool) -> Option<TcpStream> {
    let mut last = None;
    for ip in ips {
        let t = Instant::now();
        match TcpStream::connect_timeout(&SocketAddr::new(*ip, port), TIMEOUT) {
            Ok(s) => {
                let go =
                    say(step("Port", Verdict::Ok, format!("Le port {port} accepte la connexion ({} ms).", t.elapsed().as_millis()), &[]));
                return go.then_some(s);
            }
            Err(e) => last = Some(e),
        }
    }
    say(port_failure(last.map(|e| e.kind()), host, port, ping));
    None
}

fn port_failure(kind: Option<std::io::ErrorKind>, host: &str, port: u16, ping: bool) -> Step {
    use std::io::ErrorKind::*;
    match kind {
        Some(ConnectionRefused) => step(
            "Port",
            Verdict::Failed,
            format!("{host} refuse la connexion sur le port {port} : la machine est joignable, mais rien n'écoute sur ce port, ou un pare-feu refuse."),
            &["Vérifie le numéro de port de la fiche.", "Sur le serveur, vérifie que le service est démarré."],
        ),
        Some(NetworkUnreachable | HostUnreachable) => step(
            "Port",
            Verdict::Failed,
            "Ce PC n'a pas de route vers cette adresse.",
            &["C'est probablement un réseau de client : ouvre son VPN.", "Vérifie la connexion réseau de ce PC."],
        ),
        _ if ping => step(
            "Port",
            Verdict::Failed,
            format!("La machine est en ligne, mais le port {port} ne répond pas : probablement un pare-feu, ou un service arrêté."),
            &["Vérifie que le pare-feu autorise ce PC sur ce port.", "Vérifie le numéro de port de la fiche."],
        ),
        _ => step(
            "Port",
            Verdict::Failed,
            format!(
                "Aucune réponse, ni au ping ni sur le port {port}. Serveur éteint, mauvaise adresse, VPN fermé ou pare-feu : impossible de trancher d'ici."
            ),
            &["Vérifie que le VPN du client est ouvert.", "Essaie une autre machine du même réseau : si elle répond, le problème vient de ce serveur."],
        ),
    }
}

/// Le bon service répond-il, et présente-t-il la clé ou le certificat attendu ?
fn service(s: &Subject, mut stream: TcpStream, tls: impl Fn(&Entry) -> Tls, say: &mut dyn FnMut(Step) -> bool) -> bool {
    let e = &s.entry;
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    let other = |what: &str| {
        let text = format!("Le port est ouvert, mais ce qui répond n'est pas reconnu comme {what}.");
        step("Service", Verdict::Warning, text, &["Vérifie le type et le port de la fiche."])
    };
    match e.protocol {
        Protocol::Ssh => {
            let banner = read_some(&mut stream);
            drop(stream);
            let line = String::from_utf8_lossy(&banner).lines().find(|l| l.starts_with("SSH-")).map(str::to_string);
            let Some(line) = line else { return say(other("un serveur SSH")) };
            if !say(step("Service", Verdict::Ok, format!("Serveur SSH : {}", printable(&line)), &[])) {
                return false;
            }
            let target = ssh::Target::new(&e.host, e.port, &e.username, None);
            say(match ssh::host_key(&target, TIMEOUT) {
                Ok(HostKey::Known) => step("Clé du serveur", Verdict::Ok, "C'est bien la clé que tu as acceptée.", &[]),
                Ok(HostKey::New(f)) => step(
                    "Clé du serveur",
                    Verdict::Warning,
                    format!("Clé jamais acceptée sur ce PC : {f}"),
                    &["Normal à la première connexion : compare l'empreinte avec celle du serveur, puis accepte-la."],
                ),
                Ok(HostKey::Changed(line)) => step(
                    "Clé du serveur",
                    Verdict::Failed,
                    "La clé du serveur n'est plus celle que tu avais acceptée. Hublot refuse la connexion.",
                    &[
                        "Si le serveur a été réinstallé ou remplacé, c'est attendu. Sinon, quelqu'un se fait peut-être passer pour lui.",
                        &format!("Une fois la raison connue, retire la ligne {line} de {}.", target.known_hosts.display()),
                    ],
                ),
                Err(e) => step("Clé du serveur", Verdict::Unknown, format!("La clé n'a pas pu être lue : {e:#}"), &[]),
            })
        }
        Protocol::Rdp => {
            // Demande de connexion X.224, sans utilisateur : le serveur annonce ce qu'il accepte.
            const ASK: [u8; 19] = [3, 0, 0, 19, 14, 0xE0, 0, 0, 0, 0, 0, 1, 0, 8, 0, 3, 0, 0, 0];
            let answer = stream.write_all(&ASK).map(|()| read_some(&mut stream)).unwrap_or_default();
            let hyperv = e.port == crate::rdp_options::HYPERV_PORT;
            match (answer.get(..6), answer.get(11)) {
                (Some([3, 0, _, _, _, 0xD0]), Some(3)) => say(step(
                    "Service",
                    Verdict::Warning,
                    "Le Bureau à distance répond, mais refuse le mode de sécurité proposé.",
                    &["Vérifie l'authentification réseau (NLA) dans les options RDP de la fiche."],
                )),
                (Some([3, 0, _, _, _, 0xD0]), _) => say(step("Service", Verdict::Ok, "Le Bureau à distance répond.", &[])),
                // La console Hyper-V attend d'abord le nom de la machine virtuelle.
                _ if hyperv => say(step("Service", Verdict::Unknown, "Console Hyper-V : elle ne se présente pas avant l'ouverture.", &[])),
                _ => say(other("un Bureau à distance")),
            }
        }
        Protocol::Vnc => {
            let ok = read_some(&mut stream).starts_with(b"RFB ");
            say(if ok { step("Service", Verdict::Ok, "Le serveur VNC répond.", &[]) } else { other("un serveur VNC") })
        }
        Protocol::Web if crate::launch::web_url(e).starts_with("https") => {
            drop(stream);
            let name = "Certificat";
            say(match tls(e) {
                Tls::Trusted => step(name, Verdict::Ok, "Le certificat est reconnu par Windows.", &[]),
                Tls::Untrusted { accepted: true } => step(name, Verdict::Ok, "Non reconnu par Windows, mais c'est celui que tu as accepté pour cette fiche.", &[]),
                Tls::Untrusted { accepted: false } => step(
                    name,
                    Verdict::Warning,
                    "Windows ne reconnaît pas ce certificat : il peut être fait par l'équipement lui-même, expiré, ou établi pour un autre nom.",
                    &[
                        "Courant sur une carte de gestion, un NAS ou un hyperviseur : Hublot te propose de l'accepter à l'ouverture.",
                        "Sur un site public, c'est anormal : n'y saisis pas de mot de passe.",
                    ],
                ),
                Tls::Changed => step(
                    name,
                    Verdict::Warning,
                    "Le certificat n'est plus celui que tu avais accepté.",
                    &["Normal après un renouvellement ou une réinstallation. Sinon, ne saisis pas de mot de passe."],
                ),
                Tls::Failed(why) => step(name, Verdict::Unknown, format!("Le certificat n'a pas pu être lu : {why}"), &[]),
            })
        }
        _ => true,
    }
}

fn read_some(s: &mut TcpStream) -> Vec<u8> {
    let mut buf = [0u8; 512];
    let n = s.read(&mut buf).unwrap_or(0);
    buf[..n].to_vec()
}

fn printable(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Lit le dernier refus et l'état des identifiants. Rien n'est envoyé.
fn authentication(s: &Subject) -> Step {
    const NAME: &str = "Authentification";
    let e = &s.entry;
    let said = s.last_error.as_deref().unwrap_or_default().to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| said.contains(w));
    let quoted = || format!("Au dernier essai : « {} ».", s.last_error.as_deref().unwrap_or_default().trim_end_matches('.'));
    if has(&["verrouillé", "désactivé", "a expiré", "doit être changé", "pas le droit"]) && has(&["compte", "mot de passe"]) {
        return step(NAME, Verdict::Failed, quoted(), &["Le réglage est à faire sur le serveur ou dans l'annuaire, pas dans Hublot."]);
    }
    if has(&["refusé", "authentification", "identifiants"]) && !has(&["refuse la connexion"]) {
        let mut st = step(
            NAME,
            Verdict::Failed,
            quoted(),
            &[
                "Vérifie l'utilisateur, puis ressaisis le mot de passe dans la fiche.",
                "N'insiste pas : plusieurs refus de suite peuvent bloquer le compte.",
            ],
        );
        if e.protocol == Protocol::Rdp && e.domain.is_empty() && !e.username.contains(['\\', '@']) {
            st.advice.insert(1, "La fiche n'a pas de domaine : s'il s'agit d'un compte du domaine, ajoute-le.".into());
        }
        return st;
    }
    let (verdict, text, advice): (_, _, &[&str]) = match s.credentials {
        Credentials::VaultLocked => {
            (Verdict::Warning, "Le coffre est verrouillé : Hublot ne peut pas fournir le mot de passe.", &["Ouvre le coffre."])
        }
        Credentials::Missing => (Verdict::Warning, "Aucun mot de passe enregistré pour cette fiche : il sera demandé.", &[]),
        Credentials::Ready | Credentials::Asked => (
            Verdict::Unknown,
            "Non testée : Hublot n'envoie pas de mot de passe pendant un diagnostic, pour ne pas bloquer le compte.",
            &[],
        ),
    };
    step(NAME, verdict, text, advice)
}

/// Phrase de fin : jusqu'où on est arrivé, sans rien affirmer de plus.
pub fn conclusion(steps: &[Step]) -> String {
    match steps.iter().find(|s| s.verdict == Verdict::Failed) {
        Some(s) => format!("Ça bloque à l'étape « {} ».", s.name),
        None if steps.iter().any(|s| s.verdict == Verdict::Warning) => "Rien de bloquant trouvé, mais lis les points signalés.".into(),
        None => {
            "Rien d'anormal trouvé d'ici. Si la connexion échoue encore, regarde du côté des identifiants ou des droits sur le serveur."
                .into()
        }
    }
}

/// Texte à copier dans un ticket. Ni compte ni mot de passe.
pub fn report(name: &str, steps: &[Step]) -> String {
    let mut out = format!("Diagnostic Hublot : {name}\r\n");
    for s in steps {
        let mark = match s.verdict {
            Verdict::Ok => "OK",
            Verdict::Warning => "À VOIR",
            Verdict::Failed => "ÉCHEC",
            Verdict::Unknown => "NON VÉRIFIÉ",
        };
        out.push_str(&format!("[{mark}] {} : {}\r\n", s.name, s.text));
        for a in &s.advice {
            out.push_str(&format!("    à essayer : {a}\r\n"));
        }
    }
    out + &conclusion(steps)
}

#[cfg(test)]
mod tests;
