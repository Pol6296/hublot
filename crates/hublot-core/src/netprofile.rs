//! Profils de carte réseau : adresse, passerelle et DNS IPv4 à appliquer en un clic.
//!
//! Tout ce qui se décide sans Windows est ici : contrôle de la saisie, demande passée au programme
//! élevé, étapes à exécuter, vérification et retour en arrière. Windows est derrière [`Machine`].
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::lang::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub ip: Ipv4Addr,
    pub prefix: u8,
}

/// Réglages IPv4 d'une carte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetConfig {
    /// Vide : adresse, masque et passerelle donnés par le DHCP.
    pub addresses: Vec<Address>,
    pub gateway: Option<Ipv4Addr>,
    /// Vide : DNS donnés par le DHCP.
    pub dns: Vec<Ipv4Addr>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetProfile {
    pub id: Uuid,
    pub name: String,
    pub config: NetConfig,
}

/// Bornes d'une demande : bien au-delà d'une vraie carte.
pub const MAX_ADDRESSES: usize = 16;
pub const MAX_DNS: usize = 8;
const MAX_NAME: usize = 60;

impl Address {
    pub fn mask(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(u32::MAX.checked_shl(32 - self.prefix.min(32) as u32).unwrap_or(0))
    }

    fn contains(self, ip: Ipv4Addr) -> bool {
        (self.ip.to_bits() ^ ip.to_bits()) & self.mask().to_bits() == 0
    }

    /// Adresse du réseau (la première) ou de diffusion (la dernière) : jamais celle d'un appareil.
    fn is_edge(self, ip: Ipv4Addr) -> bool {
        let host = ip.to_bits() & !self.mask().to_bits();
        host == 0 || host == !self.mask().to_bits()
    }
}

impl NetConfig {
    pub fn dhcp(&self) -> bool {
        self.addresses.is_empty()
    }
}

// ---------- Règles ----------

/// Une adresse qu'un appareil peut porter.
fn check_host(ip: Ipv4Addr) -> Result<(), String> {
    let why = match ip.octets()[0] {
        0 => tr!("Une adresse ne commence pas par 0"),
        127 => tr!("Les adresses en 127 désignent le PC lui-même"),
        224..=239 => tr!("Adresse de multidiffusion : elle ne peut pas être donnée à un appareil"),
        240.. => tr!("Adresse réservée : elle ne peut pas être donnée à un appareil"),
        _ => return Ok(()),
    };
    Err(why.into())
}

fn check_prefix(prefix: u32) -> Result<u8, String> {
    match prefix {
        1..=30 => Ok(prefix as u8),
        31 | 32 => Err(tr!("Masque de 1 à 30 : en /31 et /32, il ne reste pas de place pour un réseau ordinaire").into()),
        _ => Err(tr!("Masque de 1 à 30, par exemple 255.255.255.0 ou /24").into()),
    }
}

fn check_address(a: Address) -> Result<(), String> {
    check_host(a.ip)?;
    check_prefix(a.prefix.into())?;
    if a.is_edge(a.ip) {
        return Err(tr!("C'est l'adresse du réseau ou de diffusion : prends-en une entre les deux").into());
    }
    Ok(())
}

fn check_gateway(gateway: Ipv4Addr, addresses: &[Address]) -> Result<(), String> {
    check_host(gateway)?;
    if addresses.iter().any(|a| a.ip == gateway) {
        return Err(tr!("La passerelle est un autre appareil : son adresse doit être différente").into());
    }
    match addresses.iter().find(|a| a.contains(gateway)) {
        None => Err(tr!("La passerelle doit être dans le même réseau que l'adresse").into()),
        Some(a) if a.is_edge(gateway) => Err(tr!("C'est l'adresse du réseau ou de diffusion, pas celle d'une passerelle").into()),
        Some(_) => Ok(()),
    }
}

/// Un serveur DNS peut tourner sur ce PC : 127.x est permis ici.
fn check_dns(ip: Ipv4Addr) -> Result<(), String> {
    if ip.is_loopback() {
        Ok(())
    } else {
        check_host(ip)
    }
}

/// Toutes les règles, sur une configuration entière. Le programme élevé les repasse de son côté.
pub fn check(c: &NetConfig) -> Result<(), String> {
    if c.addresses.len() > MAX_ADDRESSES || c.dns.len() > MAX_DNS {
        return Err(tr!("Trop d'adresses ou de DNS").into());
    }
    for (i, a) in c.addresses.iter().enumerate() {
        check_address(*a)?;
        if c.addresses[..i].iter().any(|b| b.ip == a.ip) {
            return Err(tr!("La même adresse est écrite deux fois").into());
        }
    }
    if let Some(g) = c.gateway {
        check_gateway(g, &c.addresses)?;
    }
    c.dns.iter().try_for_each(|d| check_dns(*d))
}

/// « 255.255.255.0 », « /24 » ou « 24 ».
pub fn parse_mask(text: &str) -> Result<u8, String> {
    let text = text.trim();
    let digits = text.strip_prefix('/').unwrap_or(text).trim();
    if let Ok(mask) = digits.parse::<Ipv4Addr>().map(Ipv4Addr::to_bits) {
        if mask.leading_ones() + mask.trailing_zeros() < 32 {
            return Err(tr!("Ce masque a un trou : écris par exemple 255.255.255.0 ou /24").into());
        }
        return check_prefix(mask.leading_ones());
    }
    let plain = !digits.is_empty() && digits.len() <= 3 && digits.bytes().all(|b| b.is_ascii_digit());
    check_prefix(plain.then(|| digits.parse().ok()).flatten().unwrap_or(0))
}

fn parse_ip(text: &str) -> Result<Ipv4Addr, String> {
    text.trim().parse().map_err(|_| tr!("Quatre nombres de 0 à 255 séparés par des points, comme 192.168.1.10").into())
}

// ---------- Saisie ----------

/// Champs du formulaire, tels qu'ils sont tapés.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// Profil modifié ; `None` : nouveau.
    pub id: Option<Uuid>,
    pub name: String,
    pub fixed: bool,
    pub ip: String,
    pub mask: String,
    pub gateway: String,
    pub dns: [String; 2],
}

/// Message sous chaque champ fautif.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Faults {
    pub name: Option<String>,
    pub ip: Option<String>,
    pub mask: Option<String>,
    pub gateway: Option<String>,
    pub dns: [Option<String>; 2],
}

/// Valeur d'un champ, ou son message rangé dans `fault`.
fn keep<T>(value: Result<T, String>, fault: &mut Option<String>) -> Option<T> {
    value.map_err(|e| *fault = Some(e)).ok()
}

impl Draft {
    pub fn from_profile(p: &NetProfile) -> Self {
        let mut d = Self { id: Some(p.id), name: p.name.clone(), ..Default::default() };
        d.fill(&p.config);
        d
    }

    /// Reprend les réglages d'une carte ; en DHCP, l'adresse reçue est proposée au cas où on la fixe.
    pub fn fill_from(&mut self, card: &Card) {
        self.fill(&card.config);
        if card.config.dhcp() {
            let received = card.live.addresses.first().filter(|a| !a.ip.is_link_local()).copied();
            self.fill_address(received, card.live.gateways.first().copied().filter(|_| received.is_some()));
        }
    }

    fn fill(&mut self, c: &NetConfig) {
        self.fixed = !c.dhcp();
        self.fill_address(c.addresses.first().copied(), c.gateway);
        self.dns = [0, 1].map(|i| c.dns.get(i).map(Ipv4Addr::to_string).unwrap_or_default());
    }

    fn fill_address(&mut self, a: Option<Address>, gateway: Option<Ipv4Addr>) {
        self.ip = a.map(|a| a.ip.to_string()).unwrap_or_default();
        self.mask = a.map(|a| a.mask().to_string()).unwrap_or_default();
        self.gateway = gateway.map(|g| g.to_string()).unwrap_or_default();
    }

    /// Le profil saisi, ou ce qui ne va pas, champ par champ.
    pub fn read(&self, others: &[NetProfile]) -> Result<NetProfile, Box<Faults>> {
        let mut f = Faults::default();
        let name = self.name.trim();
        if name.is_empty() {
            f.name = Some(tr!("Donne un nom au profil").into());
        } else if name.chars().count() > MAX_NAME {
            f.name = Some(tr!("Nom trop long : {} caractères au plus", MAX_NAME));
        } else if taken(others, name, self.id) {
            f.name = Some(tr!("Un autre profil porte déjà ce nom").into());
        }
        let mut config = NetConfig::default();
        if self.fixed {
            let ip = keep(parse_ip(&self.ip).and_then(|ip| check_host(ip).map(|_| ip)), &mut f.ip);
            let prefix = keep(parse_mask(&self.mask), &mut f.mask);
            if let (Some(ip), Some(prefix)) = (ip, prefix) {
                let a = Address { ip, prefix };
                keep(check_address(a), &mut f.ip);
                config.addresses.push(a);
            }
            if !self.gateway.trim().is_empty() {
                let known = f.ip.is_none() && f.mask.is_none();
                // Sans adresse valable, on ne peut pas dire si la passerelle est dans le réseau.
                let checked = |g| if known { check_gateway(g, &config.addresses) } else { check_host(g) }.map(|_| g);
                config.gateway = keep(parse_ip(&self.gateway).and_then(checked), &mut f.gateway);
            }
        }
        for (text, fault) in self.dns.iter().zip(&mut f.dns) {
            if text.trim().is_empty() {
                continue;
            }
            let once = |d| if config.dns.contains(&d) { Err(tr!("Déjà écrit au-dessus").into()) } else { Ok(d) };
            let dns = parse_ip(text).and_then(|d| check_dns(d).map(|_| d)).and_then(once);
            config.dns.extend(keep(dns, fault));
        }
        if f != Faults::default() {
            return Err(f.into());
        }
        Ok(NetProfile { id: self.id.unwrap_or_else(Uuid::new_v4), name: name.into(), config })
    }
}

// ---------- Profils ----------

/// Profils livrés avec Hublot. Leur nom se traduit à l'affichage.
pub fn provided() -> [NetProfile; 3] {
    let dhcp = |id, name: &str, dns: &[[u8; 4]]| NetProfile {
        id: Uuid::from_u128(id),
        name: name.into(),
        config: NetConfig { dns: dns.iter().map(|d| Ipv4Addr::from(*d)).collect(), ..Default::default() },
    };
    [
        dhcp(1, msg!("DHCP"), &[]),
        dhcp(2, msg!("DHCP + DNS Google"), &[[8, 8, 8, 8], [8, 8, 4, 4]]),
        dhcp(3, msg!("DHCP + DNS Cloudflare"), &[[1, 1, 1, 1], [1, 0, 0, 1]]),
    ]
}

impl NetProfile {
    /// Nom affiché : traduit pour un profil fourni, tel quel pour un profil de l'utilisateur.
    pub fn title(&self) -> &str {
        if is_provided(self.id) {
            tr(&self.name)
        } else {
            &self.name
        }
    }
}

pub fn is_provided(id: Uuid) -> bool {
    provided().iter().any(|p| p.id == id)
}

/// Nom déjà porté par un autre profil, fourni ou non ?
fn taken(list: &[NetProfile], name: &str, except: Option<Uuid>) -> bool {
    let provided = provided();
    let name = name.to_lowercase();
    let same = |p: &NetProfile| Some(p.id) != except && (p.name.to_lowercase() == name || p.title().to_lowercase() == name);
    list.iter().chain(&provided).any(same)
}

/// Ajoute ou remplace ; `false` pour un profil fourni.
pub fn store(list: &mut Vec<NetProfile>, profile: NetProfile) -> bool {
    if is_provided(profile.id) {
        return false;
    }
    match list.iter_mut().find(|p| p.id == profile.id) {
        Some(p) => *p = profile,
        None => list.push(profile),
    }
    true
}

/// Supprime ; `false` pour un profil fourni ou absent.
pub fn remove(list: &mut Vec<NetProfile>, id: Uuid) -> bool {
    let before = list.len();
    list.retain(|p| p.id != id);
    list.len() < before
}

pub fn duplicate(list: &[NetProfile], profile: &NetProfile) -> NetProfile {
    // Un nom très long laisse la place à « (copie) ».
    let base: String = profile.title().chars().take(MAX_NAME - 12).collect();
    let mut name = tr!("{} (copie)", base);
    let mut n = 2;
    while taken(list, &name, None) {
        name = tr!("{} (copie {n})", base, n = n);
        n += 1;
    }
    NetProfile { id: Uuid::new_v4(), name, config: profile.config.clone() }
}

// ---------- Demande passée au programme élevé ----------

/// Tout ce que le programme élevé accepte : une carte et des adresses. Ni nom, ni chemin, ni commande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub card: Uuid,
    pub config: NetConfig,
}

impl Request {
    /// `1;<carte>;<adresse/préfixe,…>;<passerelle>;<dns,…>`, « - » pour une liste vide.
    /// Rien que des chiffres et de la ponctuation simple : aucune protection à prévoir en ligne de commande.
    pub fn encode(&self) -> String {
        let list = |v: Vec<String>| if v.is_empty() { "-".into() } else { v.join(",") };
        let c = &self.config;
        let addresses = list(c.addresses.iter().map(|a| format!("{}/{}", a.ip, a.prefix)).collect());
        let gateway = list(c.gateway.iter().map(Ipv4Addr::to_string).collect());
        let dns = list(c.dns.iter().map(Ipv4Addr::to_string).collect());
        format!("1;{};{addresses};{gateway};{dns}", self.card)
    }

    /// Lecture stricte : la demande doit être écrite exactement comme [`Request::encode`] l'écrit,
    /// et respecter les règles de la saisie.
    pub fn decode(text: &str) -> Option<Self> {
        if text.len() > 600 {
            return None;
        }
        let parts: Vec<&str> = text.split(';').collect();
        let ["1", card, addresses, gateway, dns] = parts[..] else { return None };
        let list = |s: &'_ str| s.split(',').filter(|_| s != "-").map(String::from).collect::<Vec<_>>();
        let address = |s: String| {
            let (ip, prefix) = s.split_once('/')?;
            Some(Address { ip: ip.parse().ok()?, prefix: prefix.parse().ok()? })
        };
        let config = NetConfig {
            addresses: list(addresses).into_iter().map(address).collect::<Option<_>>()?,
            gateway: list(gateway).first().map(|g| g.parse()).transpose().ok()?,
            dns: list(dns).iter().map(|d| d.parse().ok()).collect::<Option<_>>()?,
        };
        let r = Self { card: Uuid::parse_str(card).ok()?, config };
        (r.encode() == text && check(&r.config).is_ok()).then_some(r)
    }
}

// ---------- Carte ----------

/// Ce que la carte utilise en ce moment, DHCP compris.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Live {
    pub addresses: Vec<Address>,
    /// Adresses que Windows a écartées : un autre appareil les porte déjà.
    pub conflicts: Vec<Ipv4Addr>,
    pub gateways: Vec<Ipv4Addr>,
    pub dns: Vec<Ipv4Addr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// GUID donné par Windows : il ne change pas, contrairement au nom et à l'index.
    pub id: Uuid,
    pub index: u32,
    pub name: String,
    pub description: String,
    pub connected: bool,
    /// Réglages enregistrés par Windows : ceux qui reviennent au redémarrage.
    pub config: NetConfig,
    /// `config` dit tout. Sinon la carte a des réglages que Hublot ne sait pas remettre.
    pub exact: bool,
    /// Métrique de passerelle choisie à la main : un profil la remet en automatique.
    pub metric: bool,
    pub live: Live,
}

impl Card {
    /// Hublot saura-t-il remettre ces réglages ?
    pub fn restorable(&self) -> bool {
        self.exact && !self.metric && check(&self.config).is_ok()
    }

    /// Réglages enregistrés, et adresse fixe vraiment en service si la carte est branchée.
    fn follows(&self, want: &NetConfig) -> bool {
        self.set_to(want) && (!self.connected || want.addresses.iter().all(|a| self.live.addresses.contains(a)))
    }

    pub fn set_to(&self, want: &NetConfig) -> bool {
        self.exact && self.config == *want
    }

    /// Adresse utilisable ; 169.254 : Windows s'en est donné une faute de réponse du DHCP.
    fn received(&self) -> Option<Address> {
        self.live.addresses.iter().find(|a| !a.ip.is_link_local()).copied()
    }
}

/// Plus rien à attendre : carte réglée, et adresse reçue si elle vient du DHCP.
pub fn settled(card: &Card, want: &NetConfig) -> bool {
    card.follows(want) && (!card.connected || card.received().is_some())
}

// ---------- Étapes ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Dhcp,
    /// Première adresse, qui remplace toutes les autres, et passerelle.
    Fixed(Address, Option<Ipv4Addr>),
    Add(Address),
    DnsAuto,
    /// Premier DNS, qui remplace toute la liste ; `None` : aucun DNS.
    Dns(Option<Ipv4Addr>),
    AddDns(Ipv4Addr, usize),
}

/// Moment où l'application s'est arrêtée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Address,
    Dns,
    /// Windows a dit oui, mais la carte relue n'est pas comme demandé.
    Check,
    Conflict,
}

impl Step {
    fn stage(&self) -> Stage {
        match self {
            Step::Dhcp | Step::Fixed(..) | Step::Add(_) => Stage::Address,
            Step::DnsAuto | Step::Dns(_) | Step::AddDns(..) => Stage::Dns,
        }
    }

    /// Arguments de netsh, un par un. La carte y est désignée par son index, jamais par son nom.
    pub fn netsh(&self, index: u32) -> Vec<String> {
        let (verb, object, mut rest) = match self {
            Step::Dhcp => ("set", "address", vec!["source=dhcp".into()]),
            Step::Fixed(a, gateway) => {
                let gateway = gateway.map_or("none".into(), |g| g.to_string());
                let mask = format!("mask={}", a.mask());
                ("set", "address", vec!["source=static".into(), format!("address={}", a.ip), mask, format!("gateway={gateway}")])
            }
            Step::Add(a) => ("add", "address", vec![format!("address={}", a.ip), format!("mask={}", a.mask())]),
            Step::DnsAuto => ("set", "dnsservers", vec!["source=dhcp".into()]),
            Step::Dns(d) => {
                let d = d.map_or("none".into(), |d| d.to_string());
                ("set", "dnsservers", vec!["source=static".into(), format!("address={d}"), "validate=no".into()])
            }
            Step::AddDns(d, i) => ("add", "dnsservers", vec![format!("address={d}"), format!("index={i}"), "validate=no".into()]),
        };
        if object == "address" {
            rest.push("store=persistent".into());
        }
        let mut args: Vec<String> = ["interface", "ipv4", verb, object].map(String::from).into();
        args.push(format!("name={index}"));
        args.append(&mut rest);
        args
    }
}

/// Étapes pour passer de l'état de la carte à `want`, sans toucher à ce qui est déjà bon :
/// changer les DNS seuls ne coupe rien.
pub fn steps(now: &Card, want: &NetConfig) -> Vec<Step> {
    let mut out = vec![];
    let same = now.exact && (&now.config.addresses, now.config.gateway) == (&want.addresses, want.gateway);
    if !same {
        match want.addresses.split_first() {
            None => out.push(Step::Dhcp),
            Some((first, rest)) => {
                out.push(Step::Fixed(*first, want.gateway));
                out.extend(rest.iter().copied().map(Step::Add));
            }
        }
    }
    // Une adresse changée peut entraîner les DNS avec elle : ils sont alors toujours réécrits.
    if !same || now.config.dns != want.dns {
        match want.dns.split_first() {
            None if want.dhcp() => out.push(Step::DnsAuto),
            None => out.push(Step::Dns(None)),
            Some((first, rest)) => {
                out.push(Step::Dns(Some(*first)));
                out.extend(rest.iter().enumerate().map(|(i, d)| Step::AddDns(*d, i + 2)));
            }
        }
    }
    out
}

// ---------- Appliquer, relire, rétablir ----------

/// Windows, ou un essai.
pub trait Machine {
    fn read(&mut self, card: Uuid) -> Option<Card>;
    /// `false` : Windows a refusé cette étape.
    fn run(&mut self, card: Uuid, step: &Step) -> bool;
    /// Courte pause entre deux relectures.
    fn wait(&mut self);
}

/// Relectures avant de conclure : dix secondes avec des pauses d'un quart de seconde. Windows
/// vérifie d'abord, pendant environ trois secondes, que personne n'a déjà l'adresse.
const READS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Applied,
    /// Demande mal écrite ou hors des règles.
    BadRequest,
    NoRights,
    NoCard,
    /// `netsh.exe` introuvable dans Windows.
    NoTool,
    /// Échec, et configuration d'avant remise.
    Restored(Stage),
    /// Échec, et configuration d'avant impossible à remettre.
    Stuck(Stage),
    /// Autorisation refusée dans la fenêtre de Windows.
    Declined,
    /// Programme élevé impossible à lancer (code Windows).
    NotStarted(u32),
    /// Pas de réponse dans le délai.
    Late,
    /// Programme élevé arrêté avec un code inconnu : plantage, arrêt forcé.
    Unknown(u32),
}

const STAGES: [Stage; 4] = [Stage::Address, Stage::Dns, Stage::Check, Stage::Conflict];

impl Outcome {
    /// Code de sortie du programme élevé : 0 appliqué ; 10 demande refusée ; 11 pas les droits ;
    /// 12 carte absente ; 13 netsh absent ; 20 à 23 échec puis retour ; 30 à 33 échec et retour raté.
    /// L'unité dit où : 0 adresse, 1 DNS, 2 vérification, 3 adresse déjà prise.
    pub fn code(self) -> u32 {
        match self {
            Outcome::Applied => 0,
            Outcome::BadRequest => 10,
            Outcome::NoRights => 11,
            Outcome::NoCard => 12,
            Outcome::NoTool => 13,
            Outcome::Restored(s) => 20 + s as u32,
            Outcome::Stuck(s) => 30 + s as u32,
            // Jamais renvoyés par le programme élevé.
            Outcome::Declined | Outcome::NotStarted(_) | Outcome::Late => 1,
            Outcome::Unknown(c) => c,
        }
    }

    pub fn from_code(code: u32) -> Self {
        match code {
            0 => Outcome::Applied,
            10 => Outcome::BadRequest,
            11 => Outcome::NoRights,
            12 => Outcome::NoCard,
            13 => Outcome::NoTool,
            20..=23 => Outcome::Restored(STAGES[code as usize - 20]),
            30..=33 => Outcome::Stuck(STAGES[code as usize - 30]),
            c => Outcome::Unknown(c),
        }
    }

    /// La carte a-t-elle pu changer ? Sinon, l'ancienne « configuration précédente » reste la bonne.
    pub fn may_have_changed(self) -> bool {
        matches!(self, Outcome::Applied | Outcome::Stuck(_) | Outcome::Late | Outcome::Unknown(_))
    }
}

/// Applique la demande et ne dit « appliqué » qu'après relecture ; en cas d'échec, remet l'état d'avant.
pub fn apply(m: &mut dyn Machine, r: &Request) -> Outcome {
    let Some(before) = m.read(r.card) else { return Outcome::NoCard };
    let mut failed = None;
    for step in steps(&before, &r.config) {
        if !m.run(r.card, &step) {
            failed = Some(step.stage());
            break;
        }
    }
    let Some(stage) = failed.or_else(|| verify(m, r)) else { return Outcome::Applied };
    let Some(now) = m.read(r.card) else { return Outcome::Stuck(stage) };
    // Chaque étape est tentée même si la précédente échoue : seule la relecture juge.
    for step in steps(&now, &before.config) {
        m.run(r.card, &step);
    }
    let back = |c: Card| c.config == before.config && c.exact == before.exact;
    if until(m, r.card, |c| back(c).then_some(())).is_some() {
        Outcome::Restored(stage)
    } else {
        Outcome::Stuck(stage)
    }
}

/// Relit la carte jusqu'à ce que `f` conclue, ou que le délai passe.
fn until<T>(m: &mut dyn Machine, card: Uuid, f: impl Fn(Card) -> Option<T>) -> Option<T> {
    for i in 0..READS {
        if i > 0 {
            m.wait();
        }
        if let Some(out) = m.read(card).and_then(&f) {
            return Some(out);
        }
    }
    None
}

fn verify(m: &mut dyn Machine, r: &Request) -> Option<Stage> {
    let verdict = |c: Card| {
        if r.config.addresses.iter().any(|a| c.live.conflicts.contains(&a.ip)) {
            return Some(Some(Stage::Conflict));
        }
        c.follows(&r.config).then_some(None)
    };
    until(m, r.card, verdict).unwrap_or(Some(Stage::Check))
}

// ---------- Ce qui est montré ----------

/// Une ligne de la comparaison avant / après. `label` se traduit à l'affichage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: &'static str,
    pub before: String,
    pub after: String,
    pub changed: bool,
}

pub fn list(ips: &[Ipv4Addr]) -> String {
    ips.iter().map(Ipv4Addr::to_string).collect::<Vec<_>>().join(", ")
}

/// Réglage, adresse, masque, passerelle, DNS.
fn cells(c: &NetConfig, live: Option<&Live>) -> [String; 5] {
    let none = || tr!("aucune").to_string();
    let auto = || tr!("donnée par le DHCP").to_string();
    let join = |f: fn(&Address) -> Ipv4Addr, a: &[Address]| list(&a.iter().map(f).collect::<Vec<_>>());
    let address = match (c.dhcp(), live) {
        (false, _) => [join(|a| a.ip, &c.addresses), join(|a| a.mask(), &c.addresses), c.gateway.map_or_else(none, |g| g.to_string())],
        (true, Some(l)) => {
            let or_none = |s: String| if s.is_empty() { none() } else { s };
            [or_none(join(|a| a.ip, &l.addresses)), or_none(join(|a| a.mask(), &l.addresses)), or_none(list(&l.gateways))]
        }
        (true, None) => [auto(), auto(), auto()],
    };
    let dns = match (c.dns.is_empty(), c.dhcp(), live) {
        (false, ..) => list(&c.dns),
        (true, true, Some(l)) if !l.dns.is_empty() => tr!("{} (automatiques)", list(&l.dns)),
        (true, true, _) => tr!("automatiques").into(),
        (true, false, _) => tr!("aucun").into(),
    };
    let [ip, mask, gateway] = address;
    [if c.dhcp() { tr!("Automatique (DHCP)") } else { tr!("Adresse fixe") }.into(), ip, mask, gateway, dns]
}

const LABELS: [&str; 5] = [msg!("Réglage"), msg!("Adresse"), msg!("Masque"), msg!("Passerelle"), msg!("DNS")];

/// Ce que la carte a maintenant, ligne par ligne.
pub fn describe(card: &Card) -> [(&'static str, String); 5] {
    let mut i = 0;
    cells(&card.config, Some(&card.live)).map(|v| {
        i += 1;
        (LABELS[i - 1], v)
    })
}

pub fn compare(card: &Card, want: &NetConfig) -> Vec<Row> {
    let c = &card.config;
    let address = !(c.dhcp() && want.dhcp());
    let prefixes = |c: &NetConfig| c.addresses.iter().map(|a| a.prefix).collect::<Vec<_>>();
    let ips = |c: &NetConfig| c.addresses.iter().map(|a| a.ip).collect::<Vec<_>>();
    let changed = [
        c.dhcp() != want.dhcp(),
        address && ips(c) != ips(want),
        address && prefixes(c) != prefixes(want),
        address && (c.dhcp() != want.dhcp() || c.gateway != want.gateway),
        c.dns != want.dns || c.dns.is_empty() && c.dhcp() != want.dhcp(),
    ];
    let after = cells(want, None);
    let row = |(((label, before), after), changed): (((&'static str, String), String), bool)| {
        let after = if changed { after } else { before.clone() };
        Row { label, before, after, changed }
    };
    describe(card).into_iter().zip(after).zip(changed).map(row).collect()
}

/// Ce qu'il faut savoir avant de confirmer.
pub fn warnings(card: &Card, others: &[Card], want: &NetConfig) -> Vec<String> {
    let mut out = vec![];
    if !card.connected {
        out.push(tr!("La carte est débranchée : Windows garde ces réglages pour quand elle sera branchée.").into());
    }
    let n = card.config.addresses.len();
    if !card.restorable() {
        out.push(tr!("Cette carte a des réglages particuliers que Hublot ne saura pas remettre : note-les avant de continuer.").into());
    } else if n > 1 && card.config.addresses != want.addresses {
        out.push(trn!("Cette carte a {} adresse(s) : toutes sont remplacées. « Rétablir » les remettra.", n));
    }
    let same = |c: &&Card| c.id != card.id && c.config.addresses.iter().any(|a| want.addresses.iter().any(|b| a.ip == b.ip));
    if let Some(c) = others.iter().find(same) {
        out.push(tr!("La carte « {} » a déjà cette adresse : Windows peut refuser.", c.name));
    }
    if want.gateway.is_some() && want.dns.is_empty() {
        out.push(tr!("Sans DNS, les sites et serveurs ne répondront que par leur adresse.").into());
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Bad,
}

/// Annonce finale. La carte relue (`after`) a le dernier mot sur ce que dit le programme élevé.
pub fn report(outcome: Outcome, profile: &str, want: &NetConfig, before: &NetConfig, after: Option<&Card>) -> (Tone, String) {
    let unchanged = |why: String| (Tone::Warn, tr!("{} : rien n'a changé.", why));
    match outcome {
        Outcome::Declined => unchanged(tr!("Autorisation refusée").into()),
        Outcome::BadRequest => unchanged(tr!("Demande refusée par le contrôle").into()),
        Outcome::NoRights => unchanged(tr!("Windows n'a pas donné les droits d'administrateur").into()),
        Outcome::NoCard => unchanged(tr!("Cette carte n'est plus là").into()),
        Outcome::NoTool => unchanged(tr!("L'outil réseau de Windows (netsh) est introuvable").into()),
        Outcome::NotStarted(code) => unchanged(tr!("Windows n'a pas pu lancer la demande (code {})", code)),
        Outcome::Applied => applied(profile, want, after),
        Outcome::Restored(stage) | Outcome::Stuck(stage) => {
            let why = match stage {
                Stage::Address => tr!("Windows a refusé l'adresse"),
                Stage::Dns => tr!("Windows a refusé les DNS"),
                Stage::Check => tr!("Windows n'a pas pris tous les réglages"),
                Stage::Conflict => tr!("cette adresse est déjà prise par un autre appareil du réseau"),
            };
            let back = matches!(outcome, Outcome::Restored(_)) && after.is_none_or(|c| c.config == *before);
            let end = if back {
                tr!("La configuration d'avant est remise.")
            } else {
                tr!("La configuration d'avant n'a pas pu être remise en entier : regarde celle de la carte, puis rétablis-la.")
            };
            (Tone::Bad, tr!("« {} » n'est pas appliqué : {why}. {end}", profile, why = why, end = end))
        }
        Outcome::Late | Outcome::Unknown(_) => {
            let why = match outcome {
                Outcome::Unknown(code) => tr!("L'application s'est arrêtée sans réponse claire (code {}).", code),
                _ => tr!("Windows n'a pas répondu à temps.").into(),
            };
            let (tone, end) = match after {
                Some(c) if c.set_to(want) => (Tone::Warn, tr!("La carte a bien les réglages de « {} ».", profile)),
                Some(c) if c.config == *before => (Tone::Warn, tr!("La carte n'a pas changé.").into()),
                Some(_) => (Tone::Bad, tr!("La carte n'a ni ses réglages d'avant, ni ceux de « {} » : vérifie-la.", profile)),
                None => (Tone::Bad, tr!("La carte n'a pas pu être relue : vérifie-la.").into()),
            };
            (tone, format!("{why} {end}"))
        }
    }
}

fn applied(profile: &str, want: &NetConfig, after: Option<&Card>) -> (Tone, String) {
    let Some(c) = after else {
        return (Tone::Warn, tr!("Windows a accepté « {} », mais la carte n'a pas pu être relue.", profile));
    };
    if !c.set_to(want) {
        return (Tone::Bad, tr!("Windows a accepté « {} », mais la carte n'a pas les réglages demandés : vérifie-la.", profile));
    }
    if !c.connected {
        return (Tone::Warn, tr!("« {} » est enregistré. La carte est débranchée : il servira quand elle sera branchée.", profile));
    }
    let Some(a) = c.received() else {
        return (Tone::Warn, tr!("« {} » est appliqué, mais aucune adresse n'est encore arrivée du DHCP.", profile));
    };
    if !want.dns.is_empty() && c.live.dns != want.dns {
        let used = list(&c.live.dns);
        let text = tr!(
            "« {} » est appliqué, mais Windows utilise d'autres DNS ({used}) : un VPN ou l'entreprise les impose peut-être.",
            profile,
            used = used
        );
        return (Tone::Warn, text);
    }
    (Tone::Good, tr!("« {} » est appliqué. Adresse de la carte : {ip}", profile, ip = a.ip))
}

#[cfg(test)]
mod tests;
