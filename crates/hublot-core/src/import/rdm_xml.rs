//! Export XML de Remote Desktop Manager. Les enveloppes varient selon les
//! versions (`ArrayOfConnection`, `RDMExport/Connections`…) : on prend tout
//! élément `Connection`, où qu'il soit.

use anyhow::{bail, Result};
use roxmltree::{Document, Node};

use super::{bad_file, BadFile, ImportResult, Raw};
use crate::model::{Entry, Protocol};
use crate::rdp_options::{AudioMode, ColorDepth, DesktopSize, GatewayUsage, KeyboardHook, RdpOptions, Tri};

pub fn parse_rdm_xml(text: &str) -> Result<ImportResult> {
    if let Some(bad) = bad_file::text(text) {
        bail!(bad);
    }
    let Ok(doc) = Document::parse(text.trim_start_matches('\u{feff}')) else { bail!(BadFile::Damaged) };
    let connections: Vec<Node> =
        doc.descendants().filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Connection")).collect();
    // D'autres logiciels ont aussi des balises `Connection` : celles de RDM ont un nom ou un type.
    if !connections.iter().any(|c| c.children().any(|n| is_named(&n, &["Name", "ConnectionType"]))) {
        bail!(bad_file::xml(&doc));
    }
    let without_credentials = !doc.descendants().any(|n| is_named(&n, &["Password", "SafePassword"]) && n.text().is_some());
    let mut out = ImportResult { rdm: true, without_credentials, ..Default::default() };
    for c in connections {
        let f = |names: &[&str]| field(c, names).unwrap_or_default();
        let password = field_with(c, &["Password"], false);
        let encrypted_password = password.is_none() && field(c, &["SafePassword"]).is_some();
        // Mot de passe rangé dans une autre entrée de RDM, qui n'est pas reprise.
        let linked = field(c, &["CredentialConnectionID"]).is_some_and(|id| id.chars().any(|c| c.is_ascii_hexdigit() && c != '0'));
        let in_rdm = without_credentials || password.is_some() || encrypted_password || linked;
        // Sans `ConnectionType`, RDM considère l'entrée comme du RDP (valeur
        // par défaut omise à l'export).
        let kind = field(c, &["ConnectionType"]).unwrap_or_else(|| "RDPConfigured".into());
        Raw {
            name: f(&["Name"]),
            kind,
            folder: f(&["Group"]),
            host: f(&["Url", "Host", "HostName", "WebBrowserUrl"]),
            port: f(&["Port"]),
            username: f(&["UserName", "Username"]),
            domain: f(&["Domain"]),
            notes: f(&["Description", "Notes"]),
            favorite: ["IsFavorite", "Favorite"].iter().any(|n| field(c, &[n]).is_some_and(|v| v.eq_ignore_ascii_case("true"))),
            password,
            encrypted_password,
            in_rdm,
            rdp: Some(rdp_options(c)),
        }
        .push_into(&mut out);
    }
    Ok(out)
}

/// Options RDP présentes dans la connexion ; une balise absente ou une
/// valeur inconnue laisse l'option d'une fiche neuve.
fn rdp_options(c: Node) -> RdpOptions {
    let mut o = Entry::new("", Protocol::Rdp).rdp;
    let get = |name: &str| field(c, &[name]);
    let lower = |name: &str| get(name).map(|v| v.to_ascii_lowercase());
    let boolean = |name: &str| match lower(name).as_deref() {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    };
    let tri = |name: &str| boolean(name).map_or(Tri::Default, |b| if b { Tri::On } else { Tri::Off });
    let number = |name: &str| get(name).and_then(|v| v.parse::<u32>().ok()).filter(|v| *v > 0);

    if let (Some(w), Some(h)) = (number("DesktopWidth"), number("DesktopHeight")) {
        o.desktop_size = DesktopSize::Custom;
        o.desktop_width = w;
        o.desktop_height = h;
    }
    // `C24Bits`, `24`… : on garde les chiffres.
    let bits: String = get("ScreenColor").unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
    o.color_depth = match bits.as_str() {
        "15" => ColorDepth::Bpp15,
        "16" => ColorDepth::Bpp16,
        "24" => ColorDepth::Bpp24,
        "32" => ColorDepth::Bpp32,
        _ => ColorDepth::Default,
    };
    o.audio_mode = match lower("SoundHook").as_deref() {
        Some("bringtothiscomputer") => AudioMode::Local,
        Some("leaveatremotecomputer") => AudioMode::Remote,
        Some("donotplay") => AudioMode::Off,
        _ => AudioMode::Default,
    };
    o.keyboard_hook = match lower("KeyboardHook").as_deref() {
        Some("onthelocalcomputer") => KeyboardHook::Local,
        Some("ontheremotecomputer") => KeyboardHook::Remote,
        Some("infullscreenmode") => KeyboardHook::FullScreen,
        _ => KeyboardHook::Default,
    };
    if let Some(b) = boolean("UsesClipboard") {
        o.redirect_clipboard = b;
    }
    if let Some(b) = boolean("UsesHardDrives") {
        o.redirect_drives = b;
    }
    o.redirect_printers = tri("UsesPrinters");
    o.redirect_com_ports = tri("UsesSerialPorts");
    o.redirect_smartcards = tri("UsesSmartDevices");
    // `DisableWallpaper=true` = fond d'écran masqué.
    o.wallpaper = boolean("DisableWallpaper").map_or(Tri::Default, |b| if b { Tri::Off } else { Tri::On });
    o.alternate_shell = get("AlternateShell").unwrap_or_default();
    o.shell_working_dir = get("ShellWorkingDirectory").unwrap_or_default();
    if let Some(program) = get("RemoteApplicationProgram") {
        o.remote_app = true;
        o.remote_app_program = program;
        o.remote_app_cmdline = get("RemoteApplicationCmdLine").unwrap_or_default();
    }
    if let Some(gw) = get("GatewayHostname") {
        o.gateway_usage = GatewayUsage::Use;
        o.gateway_host = gw;
    }
    o
}

fn is_named(n: &Node, names: &[&str]) -> bool {
    n.is_element() && names.iter().any(|w| n.tag_name().name().eq_ignore_ascii_case(w))
}

/// Première valeur non vide parmi `names` : d'abord dans les enfants directs
/// de la connexion, puis dans ses sous-éléments (`RDP`, `Terminal`, `VNC`…),
/// sans jamais descendre dans une autre `Connection`.
fn field(conn: Node, names: &[&str]) -> Option<String> {
    field_with(conn, names, true)
}

/// Recherche d'un champ ; `trim = false` pour les mots de passe, dont les
/// espaces en bordure comptent.
fn field_with(conn: Node, names: &[&str], trim: bool) -> Option<String> {
    let text = |n: Node| n.text().map(|t| if trim { t.trim() } else { t }).filter(|t| !t.is_empty()).map(str::to_owned);
    for name in names {
        if let Some(v) = conn.children().filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name)).find_map(text) {
            return Some(v);
        }
    }
    let mut stack: Vec<Node> = conn.children().filter(|n| n.is_element()).collect();
    stack.reverse();
    while let Some(n) = stack.pop() {
        if n.tag_name().name().eq_ignore_ascii_case("Connection") {
            continue;
        }
        if is_named(&n, names) {
            if let Some(v) = text(n) {
                return Some(v);
            }
        }
        let mut kids: Vec<Node> = n.children().filter(|k| k.is_element()).collect();
        kids.reverse();
        stack.extend(kids);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Telnet` et `Serial` sont les noms publiés par Devolutions (`New-RDMTemplate -Type`). Les balises
    /// d'une liaison série ne le sont pas : son port serait perdu, elle reste donc signalée.
    #[test]
    fn telnet_repris_et_serie_signalee() {
        let r = parse_rdm_xml(
            "<RDMExport><Connection><ConnectionType>Telnet</ConnectionType><Name>commutateur</Name>\
             <Terminal><Host>192.0.2.4</Host></Terminal></Connection>\
             <Connection><ConnectionType>Serial</ConnectionType><Name>console</Name></Connection></RDMExport>",
        )
        .unwrap();
        let e = &r.items[0].entry;
        assert_eq!((e.protocol, e.host.as_str(), e.port, e.telnet_login), (Protocol::Telnet, "192.0.2.4", 23, false));
        assert_eq!((r.items.len(), r.unsupported), (1, vec!["console (Serial)".to_string()]));
    }
}
