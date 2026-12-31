//! Fichiers `.rdp` : lecture et écriture sans perte.
//!
//! Un fichier est gardé ligne par ligne, avec sa fin de ligne et son
//! encodage d'origine : le réécrire sans rien changer redonne exactement les
//! mêmes octets, clés inconnues et ordre compris.
//!
//! Une fiche importée garde les octets du fichier (`RdpFileData::original`)
//! et les lignes que Hublot produisait pour elle à l'import
//! (`RdpFileData::baseline`). À l'ouverture et à l'export, seules les lignes
//! dont la valeur a changé depuis l'import sont réécrites. Un fichier signé
//! (`signscope` + `signature`) dont aucune clé couverte n'a changé ressort donc
//! octet pour octet.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::launch::{self, one_line};
use crate::model::{CredentialMode, Entry, Protocol};
use crate::rdp_options::*;

/// Encodage d'un fichier `.rdp`. mstsc écrit en UTF-16 LE avec BOM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf16Le,
    Utf8Bom,
    Utf8,
}

/// Une ligne et sa fin de ligne d'origine (`"\r\n"`, `"\n"` ou vide en fin de fichier).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    text: String,
    eol: String,
}

/// Fichier `.rdp` en mémoire, réécrivable à l'identique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RdpDoc {
    lines: Vec<Line>,
    pub encoding: Encoding,
}

/// Découpe `clé:type:valeur`. La clé peut contenir des espaces, la valeur des `:`.
pub fn split_prop(line: &str) -> Option<(&str, &str, &str)> {
    let (key, rest) = line.split_once(':')?;
    let (ty, value) = rest.split_once(':')?;
    let key = key.trim();
    (!key.is_empty() && ty.len() == 1).then_some((key, ty, value))
}

impl RdpDoc {
    /// Document vide, au format de mstsc.
    pub fn new() -> Self {
        Self { lines: Vec::new(), encoding: Encoding::Utf16Le }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (text, encoding) = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            if rest.len() % 2 != 0 {
                bail!(tr!("fichier .rdp UTF-16 tronqué"));
            }
            let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
            (String::from_utf16(&units).context(tr!("fichier .rdp UTF-16 invalide"))?, Encoding::Utf16Le)
        } else if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            (String::from_utf8(rest.to_vec()).context(tr!("fichier .rdp UTF-8 invalide"))?, Encoding::Utf8Bom)
        } else {
            (String::from_utf8(bytes.to_vec()).context(tr!("fichier .rdp illisible (ni UTF-16 ni UTF-8)"))?, Encoding::Utf8)
        };
        let mut lines = Vec::new();
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let (text, eol, next) = match rest.find('\n') {
                Some(i) if i > 0 && rest.as_bytes()[i - 1] == b'\r' => (&rest[..i - 1], "\r\n", &rest[i + 1..]),
                Some(i) => (&rest[..i], "\n", &rest[i + 1..]),
                None => (rest, "", ""),
            };
            lines.push(Line { text: text.to_string(), eol: eol.to_string() });
            rest = next;
        }
        Ok(Self { lines, encoding })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let text: String = self.lines.iter().flat_map(|l| [l.text.as_str(), l.eol.as_str()]).collect();
        match self.encoding {
            Encoding::Utf16Le => {
                let mut out = vec![0xFF, 0xFE];
                out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
                out
            }
            Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
            Encoding::Utf8 => text.into_bytes(),
        }
    }

    /// Lignes sans leur fin de ligne.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|l| l.text.as_str())
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.lines.iter().position(|l| split_prop(&l.text).is_some_and(|(k, _, _)| k.eq_ignore_ascii_case(key)))
    }

    /// `(type, valeur)` de la première ligne portant cette clé (casse ignorée).
    pub fn get(&self, key: &str) -> Option<(&str, &str)> {
        let i = self.position(key)?;
        split_prop(&self.lines[i].text).map(|(_, t, v)| (t, v))
    }

    /// Remplace la ligne de cette clé, ou l'ajoute en fin de fichier.
    pub fn set_line(&mut self, line: &str) {
        let Some((key, _, _)) = split_prop(line) else { return };
        match self.position(key) {
            Some(i) => self.lines[i].text = line.to_string(),
            None => {
                let eol = self.lines.iter().find(|l| !l.eol.is_empty()).map_or("\r\n", |l| l.eol.as_str()).to_string();
                if let Some(last) = self.lines.last_mut().filter(|l| l.eol.is_empty()) {
                    last.eol = eol.clone();
                }
                self.lines.push(Line { text: line.to_string(), eol });
            }
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|l| !split_prop(&l.text).is_some_and(|(k, _, _)| k.eq_ignore_ascii_case(key)));
    }

    /// Clés couvertes par la signature, si le fichier est signé.
    pub fn signscope(&self) -> Option<Vec<String>> {
        self.get("signature")?;
        let (_, scope) = self.get("signscope")?;
        Some(scope.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()).collect())
    }
}

impl Default for RdpDoc {
    fn default() -> Self {
        Self::new()
    }
}

/// Ce qu'une fiche garde du fichier `.rdp` dont elle vient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RdpFileData {
    /// Octets du fichier d'origine, en base64.
    pub original: String,
    /// Lignes que Hublot produisait pour la fiche juste après l'import.
    pub baseline: Vec<String>,
}

impl RdpFileData {
    pub fn doc(&self) -> Result<RdpDoc> {
        RdpDoc::parse(&b64_decode(&self.original).context(tr!("copie du fichier .rdp corrompue"))?)
    }
}

/// Résultat de la fusion des réglages de la fiche dans son fichier d'origine.
#[derive(Debug)]
pub struct Merged {
    pub doc: RdpDoc,
    /// Clés couvertes par la signature que la fiche a modifiées (vide = signature intacte).
    pub broken_scope: Vec<String>,
    /// Le fichier d'origine est signé.
    pub signed: bool,
}

fn generated(e: &Entry) -> Vec<String> {
    launch::rdp_file(e).lines().map(str::to_string).collect()
}

fn key_of(line: &str) -> Option<String> {
    split_prop(line).map(|(k, _, _)| k.to_ascii_lowercase())
}

/// Applique au fichier d'origine les seules valeurs changées depuis l'import.
pub fn merge(e: &Entry, data: &RdpFileData) -> Result<Merged> {
    let mut doc = data.doc()?;
    let scope: Vec<String> = doc.signscope().unwrap_or_default().iter().map(|k| k.to_ascii_lowercase()).collect();
    let signed = !scope.is_empty();
    let now = generated(e);
    let mut touched: Vec<String> = Vec::new();
    for line in &now {
        if data.baseline.iter().any(|b| b == line) {
            continue;
        }
        if let Some(k) = key_of(line) {
            doc.set_line(line);
            touched.push(k);
        }
    }
    // Réglage remis sur « par défaut » depuis l'import : la ligne disparaît.
    let now_keys: Vec<String> = now.iter().filter_map(|l| key_of(l)).collect();
    for b in &data.baseline {
        if let Some(k) = key_of(b) {
            if !now_keys.contains(&k) && doc.get(&k).is_some() {
                doc.remove(&k);
                touched.push(k);
            }
        }
    }
    let mut broken_scope: Vec<String> = touched.into_iter().filter(|k| scope.contains(k)).collect();
    broken_scope.sort();
    broken_scope.dedup();
    if signed && !broken_scope.is_empty() {
        doc.remove("signature");
        doc.remove("signscope");
    }
    Ok(Merged { doc, broken_scope, signed })
}

/// Octets du fichier à passer à mstsc ou à exporter pour cette fiche.
pub fn file_bytes(e: &Entry) -> Result<Vec<u8>> {
    match &e.rdp_file {
        Some(data) => Ok(merge(e, data)?.doc.to_bytes()),
        None => {
            let mut doc = RdpDoc::new();
            for l in generated(e) {
                doc.set_line(&l);
            }
            Ok(doc.to_bytes())
        }
    }
}

/// Clés signées que les modifications de la fiche invalideraient.
pub fn broken_signature(e: &Entry) -> Vec<String> {
    e.rdp_file.as_ref().and_then(|d| merge(e, d).ok()).filter(|m| m.signed).map(|m| m.broken_scope).unwrap_or_default()
}

/// La fiche vient d'un fichier signé encore valide.
pub fn is_signed(e: &Entry) -> bool {
    e.rdp_file.as_ref().and_then(|d| merge(e, d).ok()).is_some_and(|m| m.signed && m.broken_scope.is_empty())
}

/// Abandonne la signature : le fichier gardé devient la version modifiée, sans signature.
pub fn drop_signature(e: &mut Entry) -> Result<()> {
    let Some(data) = &e.rdp_file else { return Ok(()) };
    let mut doc = merge(e, data)?.doc;
    doc.remove("signature");
    doc.remove("signscope");
    e.rdp_file = Some(RdpFileData { original: b64_encode(&doc.to_bytes()), baseline: generated(e) });
    Ok(())
}

/// Crée une fiche à partir d'un fichier `.rdp`. Toutes les lignes du fichier
/// sont gardées ; les clés connues remplissent les champs de la fiche.
pub fn import(name: &str, bytes: &[u8]) -> Result<Entry> {
    let doc = RdpDoc::parse(bytes)?;
    if doc.get("full address").is_none() {
        bail!(tr!("pas de ligne « full address » : ce n'est pas un fichier .rdp"));
    }
    let mut e = Entry::new(name, Protocol::Rdp);
    // Les valeurs absentes du fichier gardent le comportement de mstsc.
    e.rdp.redirect_clipboard = false;
    e.credentials = CredentialMode::None;
    for line in doc.lines() {
        if let Some((k, _, v)) = split_prop(line) {
            apply(&mut e, &k.to_ascii_lowercase(), &one_line(v));
        }
    }
    e.rdp_file = Some(RdpFileData { original: b64_encode(bytes), baseline: generated(&e) });
    Ok(e)
}

fn int(v: &str) -> Option<u32> {
    v.trim().parse().ok()
}

fn tri(v: &str, invert: bool) -> Tri {
    match int(v) {
        Some(0) if invert => Tri::On,
        Some(0) => Tri::Off,
        Some(_) if invert => Tri::Off,
        Some(_) => Tri::On,
        None => Tri::Default,
    }
}

/// `hôte`, `hôte:port`, `[v6]:port` ou `v6`.
fn host_port(v: &str) -> (String, Option<u16>) {
    let v = v.trim();
    if let Some(rest) = v.strip_prefix('[') {
        if let Some((h, after)) = rest.split_once(']') {
            return (h.to_string(), after.strip_prefix(':').and_then(|p| p.parse().ok()));
        }
    }
    match v.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => match p.parse() {
            Ok(port) => (h.to_string(), Some(port)),
            Err(_) => (v.to_string(), None),
        },
        _ => (v.to_string(), None),
    }
}

/// Remplit la fiche avec une clé connue ; les autres restent dans le fichier.
fn apply(e: &mut Entry, key: &str, v: &str) {
    let r = &mut e.rdp;
    let on = int(v).is_some_and(|n| n != 0);
    let text = || v.trim().to_string();
    match key {
        "full address" => {
            let (h, p) = host_port(v);
            e.host = h;
            if let Some(p) = p {
                e.port = p;
            }
        }
        "server port" => {
            if let Ok(p) = v.trim().parse() {
                e.port = p;
            }
        }
        "username" => match v.trim().split_once('\\') {
            Some((d, u)) => {
                e.domain = d.to_string();
                e.username = u.to_string();
            }
            None => e.username = text(),
        },
        "prompt for credentials" => {
            e.credentials = if on { CredentialMode::AskEachTime } else { CredentialMode::None };
        }
        "screen mode id" => r.fullscreen = int(v) == Some(2),
        "use multimon" => r.multimon = on,
        "administrative session" => r.admin_session = on,
        "redirectdrives" => r.redirect_drives = on,
        "redirectclipboard" => r.redirect_clipboard = on,
        "enablerdsaadauth" => r.azure_ad = on,
        "pcb" => {
            r.vm_id = text();
            r.rdp_type = RdpType::HyperV;
        }
        "smart sizing" => r.smart_sizing = tri(v, false),
        "dynamic resolution" if on => r.desktop_size = DesktopSize::FitWindow,
        "desktopwidth" | "desktopheight" => {
            let n = int(v).unwrap_or(0);
            if key == "desktopwidth" {
                r.desktop_width = n;
            } else {
                r.desktop_height = n;
            }
            if r.desktop_size == DesktopSize::Default && r.desktop_width > 0 && r.desktop_height > 0 {
                r.desktop_size = DesktopSize::Custom;
            }
        }
        "desktopscalefactor" => r.desktop_scale = int(v).unwrap_or(0),
        "session bpp" => {
            r.color_depth = match int(v) {
                Some(15) => ColorDepth::Bpp15,
                Some(16) => ColorDepth::Bpp16,
                Some(24) => ColorDepth::Bpp24,
                Some(32) => ColorDepth::Bpp32,
                _ => ColorDepth::Default,
            }
        }
        "displayconnectionbar" => r.hide_connection_bar = int(v) == Some(0),
        "pinconnectionbar" => r.pin_connection_bar = tri(v, false),
        "audiomode" => {
            r.audio_mode = match int(v) {
                Some(0) => AudioMode::Local,
                Some(1) => AudioMode::Remote,
                Some(2) => AudioMode::Off,
                _ => AudioMode::Default,
            }
        }
        "audioqualitymode" => {
            r.audio_quality = match int(v) {
                Some(0) => AudioQuality::Dynamic,
                Some(1) => AudioQuality::Medium,
                Some(2) => AudioQuality::High,
                _ => AudioQuality::Default,
            }
        }
        "audiocapturemode" => r.audio_capture = tri(v, false),
        "keyboardhook" => {
            r.keyboard_hook = match int(v) {
                Some(0) => KeyboardHook::Local,
                Some(1) => KeyboardHook::Remote,
                Some(2) => KeyboardHook::FullScreen,
                _ => KeyboardHook::Default,
            }
        }
        "keyboardlayout" => r.keyboard_layout = text(),
        "redirectprinters" => r.redirect_printers = tri(v, false),
        "redirectcomports" => r.redirect_com_ports = tri(v, false),
        "redirectsmartcards" => r.redirect_smartcards = tri(v, false),
        "redirectlocation" => r.redirect_location = tri(v, false),
        "redirectwebauthn" => r.redirect_webauthn = tri(v, false),
        "camerastoredirect" => r.redirect_cameras = v.trim() == "*",
        "devicestoredirect" => r.redirect_devices = v.trim() == "*",
        "drivestoredirect" => match v.trim() {
            "*" => r.redirect_drives = true,
            d => r.drives = d.to_string(),
        },
        "usbdevicestoredirect" => r.redirect_usb = v.trim() == "*",
        "alternate shell" => r.alternate_shell = text(),
        "shell working directory" => r.shell_working_dir = text(),
        "remoteapplicationmode" => r.remote_app = on,
        "remoteapplicationprogram" => r.remote_app_program = text(),
        "remoteapplicationcmdline" => r.remote_app_cmdline = text(),
        "remoteapplicationname" => r.remote_app_name = text(),
        "connection type" => {
            r.connection_type = int(v).and_then(|i| ConnectionType::ALL.get(i as usize).copied()).unwrap_or_default();
        }
        "networkautodetect" => r.network_autodetect = tri(v, false),
        "disable wallpaper" => r.wallpaper = tri(v, true),
        "allow font smoothing" => r.font_smoothing = tri(v, false),
        "allow desktop composition" => r.desktop_composition = tri(v, false),
        "disable full window drag" => r.window_drag = tri(v, true),
        "disable menu anims" => r.menu_anims = tri(v, true),
        "disable themes" => r.themes = tri(v, true),
        "bitmapcachepersistenable" => r.bitmap_cache = tri(v, false),
        "videoplaybackmode" => r.video_playback = tri(v, false),
        "autoreconnection enabled" => r.auto_reconnect = tri(v, false),
        "bandwidthautodetect" => r.bandwidth_autodetect = tri(v, false),
        "compression" => r.compression = tri(v, false),
        "authentication level" => {
            r.auth_level = match int(v) {
                Some(0) => AuthLevel::Connect,
                Some(1) => AuthLevel::DontConnect,
                Some(2) => AuthLevel::Warn,
                _ => AuthLevel::Default,
            }
        }
        "enablecredsspsupport" => r.nla = tri(v, false),
        "prompt for credentials on client" => r.prompt_on_client = on,
        "kdcproxyname" => r.kdc_proxy = text(),
        "gatewayusagemethod" => {
            r.gateway_usage = match int(v) {
                Some(0) => GatewayUsage::DontUse,
                Some(1) => GatewayUsage::Use,
                Some(2) => {
                    r.gateway_bypass_local = true;
                    GatewayUsage::Use
                }
                Some(4) => GatewayUsage::Detect,
                _ => GatewayUsage::Default,
            }
        }
        "gatewayhostname" => r.gateway_host = text(),
        "gatewaycredentialssource" => {
            r.gateway_credentials = match int(v) {
                Some(0) => GatewayCredentials::Password,
                Some(1) => GatewayCredentials::SmartCard,
                Some(4) => GatewayCredentials::Ask,
                _ => GatewayCredentials::Default,
            }
        }
        "promptcredentialonce" => r.gateway_same_credentials = on,
        "disableudptransport" => r.disable_udp = on,
        "server name" => r.server_name = text(),
        "workspace id" => r.workspace_id = text(),
        "use redirection server name" => r.redirection_server_name = tri(v, false),
        "alternate full address" => r.alternate_address = text(),
        "loadbalanceinfo" => r.load_balance_info = text(),
        _ => {}
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn b64_decode(s: &str) -> Result<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = B64.iter().position(|&x| x == c).context(tr!("base64 invalide"))? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
