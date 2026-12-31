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
            let text = tr!(
                "Cette fiche passe par « {name} » : c'est lui qui est vérifié ici. Le serveur final n'est joignable que depuis lui.",
                name = name
            );
            if !say(step(tr!("Rebond SSH"), Verdict::Unknown, text, &[])) {
                return;
            }
            (Some((host.clone(), *port)), false)
        }
        (None, true) => {
            let (host, port) = host_port(&e.rdp.gateway_host, 443);
            let text =
                tr!("Cette fiche passe par la passerelle {host} : c'est elle qui est vérifiée ici, pas le serveur final.", host = host);
            if !say(step(tr!("Passerelle RDP"), Verdict::Unknown, text, &[])) {
                return;
            }
            (Some((host, port)), false)
        }
        _ => (e.address(), true),
    };
    let Some((host, port)) = target.filter(|(h, _)| !h.trim().is_empty()) else {
        say(step(
            tr!("Adresse"),
            Verdict::Failed,
            tr!("La fiche n'a pas d'adresse utilisable."),
            &[tr!("Modifie la fiche et remplis « Hôte ».")],
        ));
        return;
    };
    let no_vpn = |hint| step("VPN", Verdict::Warning, tr!("Ce client a un VPN, et Hublot ne l'a pas ouvert."), &[hint]);
    if s.vpn == Some(false) && !say(no_vpn(tr!("Ouvre le VPN du client, puis relance le diagnostic."))) {
        return;
    }
    let Some(ips) = resolve(&host, &mut say) else { return };
    let ping = ips.iter().any(|ip| matches!(icmp::ping(*ip, Duration::from_millis(1500)), Ok(Some(_))));
    if !say(match ping {
        true => step(tr!("Réseau"), Verdict::Ok, tr!("Le serveur répond au ping."), &[]),
        false => step(
            tr!("Réseau"),
            Verdict::Warning,
            tr!("Pas de réponse au ping. Beaucoup de serveurs l'ignorent : ce n'est pas une preuve de panne."),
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
        let go = say(step(tr!("Nom (DNS)"), Verdict::Ok, tr!("{ip} est une adresse : aucun nom à chercher.", ip = ip), &[]));
        return go.then(|| vec![ip]);
    }
    let t = Instant::now();
    match (bare, 0u16).to_socket_addrs() {
        Ok(found) => {
            let mut ips: Vec<IpAddr> = found.map(|a| a.ip()).collect();
            ips.dedup();
            let list = ips.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
            let go = say(step(tr!("Nom (DNS)"), Verdict::Ok, format!("{bare} → {list} ({} ms)", t.elapsed().as_millis()), &[]));
            Some(ips).filter(|v| go && !v.is_empty())
        }
        Err(e) => {
            let (text, first) = match e.raw_os_error() {
                Some(11002) => (tr!("Le serveur DNS n'a pas répondu à temps."), tr!("Vérifie la connexion réseau de ce PC.")),
                _ => (tr!("Ce nom est introuvable depuis ce PC."), tr!("Vérifie l'orthographe du nom dans la fiche.")),
            };
            let advice = [
                first,
                tr!("Un nom interne n'est souvent connu que du réseau du client : ouvre son VPN."),
                tr!("Si tu connais l'adresse IP du serveur, essaie avec elle."),
            ];
            say(step(tr!("Nom (DNS)"), Verdict::Failed, text, &advice));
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
                let go = say(step(
                    tr!("Port"),
                    Verdict::Ok,
                    tr!("Le port {port} accepte la connexion ({} ms).", t.elapsed().as_millis(), port = port),
                    &[],
                ));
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
            tr!("Port"),
            Verdict::Failed,
            tr!("{host} refuse la connexion sur le port {port} : la machine est joignable, mais rien n'écoute sur ce port, ou un pare-feu refuse.", host = host, port = port),
            &[tr!("Vérifie le numéro de port de la fiche."), tr!("Sur le serveur, vérifie que le service est démarré.")],
        ),
        Some(NetworkUnreachable | HostUnreachable) => step(
            tr!("Port"),
            Verdict::Failed,
            tr!("Ce PC n'a pas de route vers cette adresse."),
            &[tr!("C'est probablement un réseau de client : ouvre son VPN."), tr!("Vérifie la connexion réseau de ce PC.")],
        ),
        _ if ping => step(
            tr!("Port"),
            Verdict::Failed,
            tr!("La machine est en ligne, mais le port {port} ne répond pas : probablement un pare-feu, ou un service arrêté.", port = port),
            &[tr!("Vérifie que le pare-feu autorise ce PC sur ce port."), tr!("Vérifie le numéro de port de la fiche.")],
        ),
        _ => step(
            tr!("Port"),
            Verdict::Failed,
            tr!("Aucune réponse, ni au ping ni sur le port {port}. Serveur éteint, mauvaise adresse, VPN fermé ou pare-feu : impossible de trancher d'ici.", port = port),
            &[tr!("Vérifie que le VPN du client est ouvert."), tr!("Essaie une autre machine du même réseau : si elle répond, le problème vient de ce serveur.")],
        ),
    }
}

/// Le bon service répond-il, et présente-t-il la clé ou le certificat attendu ?
fn service(s: &Subject, mut stream: TcpStream, tls: impl Fn(&Entry) -> Tls, say: &mut dyn FnMut(Step) -> bool) -> bool {
    let e = &s.entry;
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    let other = |what: &str| {
        let text = tr!("Le port est ouvert, mais ce qui répond n'est pas reconnu comme {what}.", what = what);
        step(tr!("Service"), Verdict::Warning, text, &[tr!("Vérifie le type et le port de la fiche.")])
    };
    match e.protocol {
        Protocol::Ssh => {
            let banner = read_some(&mut stream);
            drop(stream);
            let line = String::from_utf8_lossy(&banner).lines().find(|l| l.starts_with("SSH-")).map(str::to_string);
            let Some(line) = line else { return say(other(tr!("un serveur SSH"))) };
            if !say(step(tr!("Service"), Verdict::Ok, tr!("Serveur SSH : {}", printable(&line)), &[])) {
                return false;
            }
            let target = ssh::Target::new(&e.host, e.port, &e.username, None);
            say(match ssh::host_key(&target, TIMEOUT) {
                Ok(HostKey::Known) => step(tr!("Clé du serveur"), Verdict::Ok, tr!("C'est bien la clé que tu as acceptée."), &[]),
                Ok(HostKey::New(f)) => step(
                    tr!("Clé du serveur"),
                    Verdict::Warning,
                    tr!("Clé jamais acceptée sur ce PC : {f}", f = f),
                    &[tr!("Normal à la première connexion : compare l'empreinte avec celle du serveur, puis accepte-la.")],
                ),
                Ok(HostKey::Changed(line)) => step(
                    tr!("Clé du serveur"),
                    Verdict::Failed,
                    tr!("La clé du serveur n'est plus celle que tu avais acceptée. Hublot refuse la connexion."),
                    &[
                        tr!("Si le serveur a été réinstallé ou remplacé, c'est attendu. Sinon, quelqu'un se fait peut-être passer pour lui."),
                        &tr!("Une fois la raison connue, retire la ligne {line} de {}.", target.known_hosts.display(), line = line),
                    ],
                ),
                Err(e) => step(tr!("Clé du serveur"), Verdict::Unknown, tr!("La clé n'a pas pu être lue : {e}", e = format_args!("{e:#}")), &[]),
            })
        }
        Protocol::Rdp => {
            // Demande de connexion X.224, sans utilisateur : le serveur annonce ce qu'il accepte.
            const ASK: [u8; 19] = [3, 0, 0, 19, 14, 0xE0, 0, 0, 0, 0, 0, 1, 0, 8, 0, 3, 0, 0, 0];
            let answer = stream.write_all(&ASK).map(|()| read_some(&mut stream)).unwrap_or_default();
            let hyperv = e.port == crate::rdp_options::HYPERV_PORT;
            match (answer.get(..6), answer.get(11)) {
                (Some([3, 0, _, _, _, 0xD0]), Some(3)) => say(step(
                    tr!("Service"),
                    Verdict::Warning,
                    tr!("Le Bureau à distance répond, mais refuse le mode de sécurité proposé."),
                    &[tr!("Vérifie l'authentification réseau (NLA) dans les options RDP de la fiche.")],
                )),
                (Some([3, 0, _, _, _, 0xD0]), _) => say(step(tr!("Service"), Verdict::Ok, tr!("Le Bureau à distance répond."), &[])),
                // La console Hyper-V attend d'abord le nom de la machine virtuelle.
                _ if hyperv => {
                    say(step(tr!("Service"), Verdict::Unknown, tr!("Console Hyper-V : elle ne se présente pas avant l'ouverture."), &[]))
                }
                _ => say(other(tr!("un Bureau à distance"))),
            }
        }
        Protocol::Vnc => {
            let ok = read_some(&mut stream).starts_with(b"RFB ");
            say(if ok { step(tr!("Service"), Verdict::Ok, tr!("Le serveur VNC répond."), &[]) } else { other(tr!("un serveur VNC")) })
        }
        Protocol::Web if !e.is_hyperv() && crate::launch::web_url(e).starts_with("https") => {
            drop(stream);
            let name = tr!("Certificat");
            say(match tls(e) {
                Tls::Trusted => step(name, Verdict::Ok, tr!("Le certificat est reconnu par Windows."), &[]),
                Tls::Untrusted { accepted: true } => step(name, Verdict::Ok, tr!("Non reconnu par Windows, mais c'est celui que tu as accepté pour cette fiche."), &[]),
                Tls::Untrusted { accepted: false } => step(
                    name,
                    Verdict::Warning,
                    tr!("Windows ne reconnaît pas ce certificat : il peut être fait par l'équipement lui-même, expiré, ou établi pour un autre nom."),
                    &[
                        tr!("Courant sur une carte de gestion, un NAS ou un hyperviseur : Hublot te propose de l'accepter à l'ouverture."),
                        tr!("Sur un site public, c'est anormal : n'y saisis pas de mot de passe."),
                    ],
                ),
                Tls::Changed => step(
                    name,
                    Verdict::Warning,
                    tr!("Le certificat n'est plus celui que tu avais accepté."),
                    &[tr!("Normal après un renouvellement ou une réinstallation. Sinon, ne saisis pas de mot de passe.")],
                ),
                Tls::Failed(why) => step(name, Verdict::Unknown, tr!("Le certificat n'a pas pu être lu : {why}", why = why), &[]),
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

/// Refus que seul l'annuaire ou le serveur peut lever, tels que la session les annonce.
const ACCOUNT_REFUSALS: [&str; 6] = [
    msg!("Ce compte est désactivé"),
    msg!("Ce compte n'a pas le droit de se connecter"),
    msg!("Ce compte n'a pas le droit de faire cette action"),
    msg!("Ce compte est verrouillé"),
    msg!("Ce compte a expiré"),
    msg!("Le mot de passe doit être changé"),
];

/// Refus de l'utilisateur ou du mot de passe envoyés.
const LOGIN_REFUSALS: [&str; 10] = [
    msg!("Identifiants refusés"),
    msg!("Utilisateur ou mot de passe refusé"),
    msg!("Le serveur refuse ces identifiants enregistrés"),
    msg!("authentification refusée après {MAX_PROMPTS} essais"),
    msg!("authentification refusée : le serveur n'accepte ni mot de passe ni aucune de tes clés"),
    msg!("connexion refusée par le serveur"),
    msg!("Connexion refusée : {m}"),
    msg!("jeton refusé"),
    msg!("code refusé"),
    msg!("La session a expiré"),
];

/// L'erreur contient-elle un de ces messages ? Comparés dans la langue affichée, sur leur plus long passage sans valeur.
fn says(error: &str, messages: &[&'static str]) -> bool {
    let error = error.to_lowercase();
    messages.iter().any(|m| {
        let fixed = crate::lang::tr(m).split('{').enumerate().map(|(i, t)| if i == 0 { t } else { t.split_once('}').map_or("", |s| s.1) });
        let known = fixed.map(str::trim).max_by_key(|t| t.chars().count()).unwrap_or_default().to_lowercase();
        !known.is_empty() && error.contains(&known)
    })
}

/// Lit le dernier refus et l'état des identifiants. Rien n'est envoyé.
fn authentication(s: &Subject) -> Step {
    let name = tr!("Authentification");
    let e = &s.entry;
    let said = s.last_error.as_deref().unwrap_or_default();
    let quoted = || tr!("Au dernier essai : « {} ».", s.last_error.as_deref().unwrap_or_default().trim_end_matches('.'));
    if says(said, &ACCOUNT_REFUSALS) {
        return step(name, Verdict::Failed, quoted(), &[tr!("Le réglage est à faire sur le serveur ou dans l'annuaire, pas dans Hublot.")]);
    }
    if says(said, &LOGIN_REFUSALS) {
        let mut st = step(
            name,
            Verdict::Failed,
            quoted(),
            &[
                tr!("Vérifie l'utilisateur, puis ressaisis le mot de passe dans la fiche."),
                tr!("N'insiste pas : plusieurs refus de suite peuvent bloquer le compte."),
            ],
        );
        if e.protocol == Protocol::Rdp && e.domain.is_empty() && !e.username.contains(['\\', '@']) {
            st.advice.insert(1, tr!("La fiche n'a pas de domaine : s'il s'agit d'un compte du domaine, ajoute-le.").into());
        }
        return st;
    }
    let (verdict, text, advice): (_, _, &[&str]) = match s.credentials {
        Credentials::VaultLocked => {
            (Verdict::Warning, tr!("Le coffre est verrouillé : Hublot ne peut pas fournir le mot de passe."), &[tr!("Ouvre le coffre.")])
        }
        Credentials::Missing => (Verdict::Warning, tr!("Aucun mot de passe enregistré pour cette fiche : il sera demandé."), &[]),
        Credentials::Ready | Credentials::Asked => (
            Verdict::Unknown,
            tr!("Non testée : Hublot n'envoie pas de mot de passe pendant un diagnostic, pour ne pas bloquer le compte."),
            &[],
        ),
    };
    step(name, verdict, text, advice)
}

/// Phrase de fin : jusqu'où on est arrivé, sans rien affirmer de plus.
pub fn conclusion(steps: &[Step]) -> String {
    match steps.iter().find(|s| s.verdict == Verdict::Failed) {
        Some(s) => tr!("Ça bloque à l'étape « {} ».", s.name),
        None if steps.iter().any(|s| s.verdict == Verdict::Warning) => tr!("Rien de bloquant trouvé, mais lis les points signalés.").into(),
        None => tr!(
            "Rien d'anormal trouvé d'ici. Si la connexion échoue encore, regarde du côté des identifiants ou des droits sur le serveur."
        )
        .into(),
    }
}

/// Texte à copier dans un ticket. Ni compte ni mot de passe.
pub fn report(name: &str, steps: &[Step]) -> String {
    let mut out = tr!("Diagnostic Hublot : {name}\r\n", name = name);
    for s in steps {
        let mark = match s.verdict {
            Verdict::Ok => "OK",
            Verdict::Warning => tr!("À VOIR"),
            Verdict::Failed => "ÉCHEC",
            Verdict::Unknown => tr!("NON VÉRIFIÉ"),
        };
        out.push_str(&tr!("[{mark}] {} : {}\r\n", s.name, s.text, mark = mark));
        for a in &s.advice {
            out.push_str(&tr!("    à essayer : {a}\r\n", a = a));
        }
    }
    out + &conclusion(steps)
}

#[cfg(test)]
mod tests;
