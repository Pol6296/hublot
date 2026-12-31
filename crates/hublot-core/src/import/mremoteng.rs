//! Fichier de connexions de mRemoteNG (`confCons.xml`) : des `Node` imbriqués,
//! tout en attributs. Les mots de passe y sont chiffrés avec le mot de passe de
//! mRemoteNG : ils sont signalés, jamais devinés.
use anyhow::{bail, Result};
use roxmltree::{Document, Node};

use super::{ImportResult, Raw};
use crate::model::{Entry, Protocol};
use crate::rdp_options::{GatewayUsage, RdpOptions, Tri};

/// Imbrication au-delà de laquelle le fichier n'est plus pris au sérieux.
const MAX_DEPTH: usize = 64;

/// Réglages sans équivalent : attribut, valeurs qui ne veulent rien dire, nom affiché.
const DROPPED: [(&str, &[&str], &str); 9] = [
    ("PuttySession", &["Default Settings"], msg!("Session PuTTY")),
    ("PreExtApp", &[], msg!("Programme lancé avant la connexion")),
    ("PostExtApp", &[], msg!("Programme lancé après la connexion")),
    ("MacAddress", &[], msg!("Adresse MAC")),
    ("UserField", &[], msg!("Champ libre")),
    ("SSHTunnelConnectionName", &[], msg!("Tunnel SSH : à refaire avec « Passer par »")),
    ("SSHOptions", &[], msg!("Options SSH")),
    ("OpeningCommand", &[], msg!("Commande d'ouverture SSH")),
    ("VNCProxyIP", &[], "Proxy VNC"),
];

pub fn is_mremoteng(text: &str) -> bool {
    Document::parse(text.trim_start_matches('\u{feff}')).is_ok_and(|d| {
        let r = d.root_element();
        r.tag_name().namespace().is_some_and(|n| n.contains("mremoteng"))
            || r.tag_name().name() == "Connections" && (r.has_attribute("ConfVersion") || r.children().any(|c| c.has_tag_name("Node")))
    })
}

pub fn parse(text: &str) -> Result<ImportResult> {
    let doc = Document::parse(text.trim_start_matches('\u{feff}'))?;
    let root = doc.root_element();
    if root.attribute("FullFileEncryption").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        bail!(tr!("ce fichier mRemoteNG est chiffré en entier : Hublot ne sait pas le lire. \
             Dans mRemoteNG, décoche « Chiffrer entièrement le fichier de connexions » (Options › Sécurité), enregistre, puis recommence"));
    }
    let mut out = ImportResult { mremoteng: true, ..Default::default() };
    walk(root, "", 0, &mut out)?;
    if out.items.is_empty() && out.unsupported.is_empty() {
        bail!(tr!("aucune connexion dans ce fichier mRemoteNG"));
    }
    Ok(out)
}

fn walk(parent: Node, folder: &str, depth: usize, out: &mut ImportResult) -> Result<()> {
    if depth > MAX_DEPTH {
        bail!(tr!("dossiers trop imbriqués dans ce fichier mRemoteNG"));
    }
    for n in parent.children().filter(|n| n.has_tag_name("Node")) {
        let name = n.attribute("Name").unwrap_or_default().trim();
        if n.attribute("Type").is_some_and(|t| t.eq_ignore_ascii_case("Container")) {
            // Un « / » dans un nom n'est pas un sous-dossier.
            let own = name.replace(['/', '\\'], "-");
            walk(n, &if folder.is_empty() { own } else { format!("{folder}/{own}") }, depth + 1, out)?;
        } else {
            connection(n, name, folder, out);
        }
    }
    Ok(())
}

/// Valeur d'un réglage, prise dans le dossier si la connexion en hérite.
fn value<'a>(n: Node<'a, 'a>, name: &str) -> &'a str {
    let own = n.attribute(name).unwrap_or_default();
    let inherits = n.attribute(format!("Inherit{name}").as_str()).is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let above = n.parent_element().filter(|p| inherits && p.has_tag_name("Node")).map_or("", |p| value(p, name));
    if above.is_empty() {
        own
    } else {
        above
    }
}

fn connection(n: Node, name: &str, folder: &str, out: &mut ImportResult) {
    let get = |k: &str| value(n, k).trim();
    let on = |k: &str| get(k).eq_ignore_ascii_case("true");
    let (host, proto) = (get("Hostname"), get("Protocol"));
    let name = if name.is_empty() { host } else { name };
    let kind = match proto.to_ascii_uppercase().as_str() {
        "RDP" => "rdp",
        "SSH1" | "SSH2" => "ssh",
        "VNC" | "ARD" => "vnc",
        "HTTP" | "HTTPS" => "web",
        "POWERSHELL" => "powershell",
        "TELNET" => "telnet",
        _ => {
            out.unsupported.push(format!("{name} ({})", if proto.is_empty() { tr!("type absent") } else { proto }));
            return;
        }
    };
    // Une page garde son adresse entière : le port y est écrit s'il sort de l'ordinaire.
    let (host, port) = match kind {
        "web" if !host.contains("://") => {
            let scheme = proto.to_ascii_lowercase();
            let usual = if scheme == "http" { "80" } else { "443" };
            let port = Some(get("Port")).filter(|p| !p.is_empty() && *p != "0" && *p != usual && !host.contains(':'));
            (format!("{scheme}://{host}{}", port.map(|p| format!(":{p}")).unwrap_or_default()), String::new())
        }
        _ => (host.to_string(), get("Port").to_string()),
    };
    for (key, usual, label) in DROPPED {
        let v = get(key);
        if !v.is_empty() && !usual.contains(&v) {
            *out.dropped.entry(crate::lang::tr(label)).or_default() += 1;
        }
    }
    if !get("RDGatewayPassword").is_empty() {
        *out.dropped.entry(tr!("Mot de passe de la passerelle RDP")).or_default() += 1;
    }
    Raw {
        name: name.into(),
        kind: kind.into(),
        folder: folder.into(),
        host,
        port,
        username: get("Username").into(),
        domain: get("Domain").into(),
        notes: get("Descr").into(),
        favorite: on("Favorite"),
        password: None,
        encrypted_password: !get("Password").is_empty(),
        in_rdm: false,
        rdp: Some(rdp(&get)),
    }
    .push_into(out);
}

fn rdp<'a>(get: &dyn Fn(&str) -> &'a str) -> RdpOptions {
    let mut o = Entry::new("", Protocol::Rdp).rdp;
    let boolean = |k: &str| match get(k).to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    };
    let tri = |k: &str| boolean(k).map_or(Tri::Default, |b| if b { Tri::On } else { Tri::Off });
    o.admin_session = boolean("ConnectToConsole").unwrap_or(o.admin_session);
    o.redirect_clipboard = boolean("RedirectClipboard").unwrap_or(o.redirect_clipboard);
    // Selon la version : « true », ou « None » / « Local » / « All ».
    o.redirect_drives = matches!(get("RedirectDiskDrives").to_ascii_lowercase().as_str(), "true" | "local" | "all");
    o.redirect_printers = tri("RedirectPrinters");
    o.redirect_smartcards = tri("RedirectSmartCards");
    o.redirect_com_ports = tri("RedirectPorts");
    o.nla = tri("UseCredSsp");
    o.load_balance_info = get("LoadBalanceInfo").into();
    o.alternate_shell = get("StartProgram").into();
    o.shell_working_dir = get("StartProgramWorkDir").into();
    o.gateway_host = get("RDGatewayHostname").into();
    o.gateway_usage = match get("RDGatewayUsageMethod").to_ascii_lowercase().as_str() {
        "always" if !o.gateway_host.is_empty() => GatewayUsage::Use,
        "detect" if !o.gateway_host.is_empty() => GatewayUsage::Detect,
        // Passerelle écrite mais pas utilisée : gardée, inactive.
        _ if !o.gateway_host.is_empty() => GatewayUsage::DontUse,
        _ => o.gateway_usage,
    };
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<mrng:Connections xmlns:mrng="http://mremoteng.org" Name="Connections" Export="false" EncryptionEngine="AES" BlockCipherMode="GCM" KdfIterations="1000" FullFileEncryption="false" Protected="abcd" ConfVersion="2.6">
  <Node Name="Clients" Type="Container" Expanded="true">
    <Node Name="Acme / Lyon" Type="Container" Username="admin" Domain="ACME" Password="Q2hpZmZyw6k=" RDGatewayUsageMethod="Always" RDGatewayHostname="gw.acme.exemple">
      <Node Name="SRV-AD" Type="Connection" Descr="Contrôleur &amp; DNS" Hostname="10.0.0.5" Protocol="RDP" Port="3390" InheritUsername="true" InheritDomain="true" InheritPassword="true" InheritRDGatewayHostname="true" InheritRDGatewayUsageMethod="true" ConnectToConsole="true" UseCredSsp="true" PuttySession="Default Settings" RedirectDiskDrives="Local" Favorite="true"/>
      <Node Name="web" Type="Connection" Hostname="intranet.exemple" Protocol="HTTP" Port="8080" />
      <Node Name="routeur" Type="Connection" Hostname="10.0.0.1" Protocol="SSH2" Port="22" Username="root" Password="" PuttySession="Vieux serveurs" MacAddress="00:11:22:33:44:55"/>
    </Node>
  </Node>
  <Node Name="vieux" Type="Connection" Hostname="10.0.0.9" Protocol="Telnet" Port="2323" Username="admin"/>
  <Node Name="ancien" Type="Connection" Hostname="10.0.0.8" Protocol="Rlogin" Port="513"/>
  <Node Name="" Type="Connection" Hostname="srv-sans-nom" Protocol="VNC" Port="abc"/>
  <Node Name="cassé"/>
</mrng:Connections>"#;

    #[test]
    fn nested_folders_inheritance_and_what_is_not_read() {
        assert!(is_mremoteng(FILE));
        let r = parse(FILE).unwrap();
        assert!(r.mremoteng);
        let by = |n: &str| r.items.iter().find(|i| i.entry.name == n).unwrap();
        let ad = by("SRV-AD");
        let e = &ad.entry;
        assert_eq!((e.folder.as_str(), e.host.as_str(), e.port), ("Clients/Acme - Lyon", "10.0.0.5", 3390));
        assert_eq!((e.username.as_str(), e.domain.as_str(), e.notes.as_str()), ("admin", "ACME", "Contrôleur & DNS"));
        assert_eq!((e.rdp.gateway_host.as_str(), e.rdp.gateway_usage), ("gw.acme.exemple", GatewayUsage::Use));
        assert!(e.favorite && e.rdp.admin_session && e.rdp.redirect_drives && e.rdp.nla == Tri::On);
        assert!(ad.encrypted_password && ad.password.is_none(), "signalé, jamais inventé");
        let web = by("web");
        assert_eq!((web.entry.host.as_str(), web.encrypted_password), ("http://intranet.exemple:8080", false));
        assert_eq!(web.entry.address(), Some(("intranet.exemple".into(), 8080)));
        assert!(!by("routeur").encrypted_password, "mot de passe vide");
        assert_eq!(by("srv-sans-nom").entry.port, 5900, "port illisible : celui du protocole");
        let old = &by("vieux").entry;
        assert_eq!((old.protocol, old.host.as_str(), old.port), (Protocol::Telnet, "10.0.0.9", 2323));
        assert!(old.username == "admin" && !old.telnet_login, "l'envoi en clair reste à activer");
        assert_eq!(r.unsupported, ["ancien (Rlogin)", "cassé (type absent)"]);
        assert_eq!(r.dropped.iter().map(|(k, n)| (*k, *n)).collect::<Vec<_>>(), [("Adresse MAC", 1), ("Session PuTTY", 1)]);
    }

    #[test]
    fn encrypted_empty_or_foreign_files_are_explained() {
        let full = FILE.replace("FullFileEncryption=\"false\"", "FullFileEncryption=\"true\"");
        assert!(parse(&full).unwrap_err().to_string().contains("chiffré en entier"));
        let empty = r#"<Connections Name="x" ConfVersion="2.6"></Connections>"#;
        assert!(is_mremoteng(empty) && parse(empty).unwrap_err().to_string().contains("aucune connexion"));
        // Un export RDM, avec sa propre balise `Connections`, n'est pas pris pour du mRemoteNG.
        assert!(!is_mremoteng("<RDMExport><Connections><Connection><Name>a</Name></Connection></Connections></RDMExport>"));
        assert!(
            !is_mremoteng("<Connections><Connection/></Connections>") && !is_mremoteng("<Connections ConfVersion=") && !is_mremoteng("")
        );
        let deep =
            format!("<Connections ConfVersion=\"2.6\">{}{}</Connections>", "<Node Type=\"Container\">".repeat(80), "</Node>".repeat(80));
        assert!(parse(&deep).unwrap_err().to_string().contains("imbriqués"));
    }

    /// Deux imports du même fichier : rien en double, rien d'écrasé.
    #[test]
    fn second_import_skips_everything() {
        let mut db = crate::Database::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("confCons.xml");
        std::fs::write(&path, FILE).unwrap();
        let read = || crate::import::parse_file(&path).unwrap().items;
        let first = crate::import::apply(&mut db, None, read(), Default::default()).unwrap();
        db.entries[0].notes = "à moi".into();
        let before = db.clone();
        let second = crate::import::apply(&mut db, None, read(), Default::default()).unwrap();
        assert_eq!((first.added, second.added, second.skipped), (5, 0, 5));
        assert_eq!(db, before);
    }
}
