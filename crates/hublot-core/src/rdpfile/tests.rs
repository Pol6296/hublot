//! Tests du parseur `.rdp`. Tous les fichiers sont fictifs.
use super::*;

fn utf16(text: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    out
}

/// Fichier de broker RDS fictif, signé (la signature est factice).
const SIGNED: &str = "screen mode id:i:2\r\n\
use multimon:i:0\r\n\
full address:s:rds-broker.exemple.lan\r\n\
alternate full address:s:rds-broker.exemple.lan\r\n\
gatewayhostname:s:passerelle.exemple.fr\r\n\
gatewayusagemethod:i:2\r\n\
gatewayprofileusagemethod:i:1\r\n\
loadbalanceinfo:s:tsv://MS Terminal Services Plugin.1.Bureau_Exemple\r\n\
use redirection server name:i:1\r\n\
workspace id:s:rds-broker.exemple.lan\r\n\
remoteapplicationmode:i:0\r\n\
cle inconnue:s:valeur:avec:deux-points\r\n\
signscope:s:Full Address,Alternate Full Address,Use Redirection Server Name,GatewayHostname,GatewayUsageMethod,LoadBalanceInfo,Workspace Id\r\n\
signature:s:AQABAAEAAADZBAAAMIIExQYJKoZIhvcNAQcCoIIEtjCCBLICAQExDzANBglg\r\n";

#[test]
fn roundtrip_is_byte_exact_in_every_encoding() {
    let samples: Vec<Vec<u8>> = vec![
        utf16(SIGNED),
        b"full address:s:pc01\nusername:s:CORP\\jean\nfoo:i:1".to_vec(),
        [&[0xEF, 0xBB, 0xBF][..], b"full address:s:pc01\r\n\r\nligne libre sans cle\r\n"].concat(),
        utf16("full address:s:pc01\r\nmixte:i:1\nfin:s:x"),
    ];
    for bytes in samples {
        let doc = RdpDoc::parse(&bytes).unwrap();
        assert_eq!(doc.to_bytes(), bytes);
    }
}

#[test]
fn unknown_keys_survive_in_original_order() {
    let src = utf16("full address:s:pc01\r\nzz premiere:s:a\r\nusername:s:jean\r\naa derniere:i:7\r\n");
    let e = import("pc01", &src).unwrap();
    let out = file_bytes(&e).unwrap();
    assert_eq!(out, src, "fiche non modifiée : fichier identique");
    let doc = RdpDoc::parse(&out).unwrap();
    let keys: Vec<&str> = doc.lines().filter_map(|l| split_prop(l).map(|(k, _, _)| k)).collect();
    assert_eq!(keys, ["full address", "zz premiere", "username", "aa derniere"]);
}

#[test]
fn signed_file_unchanged_is_exported_byte_for_byte() {
    let src = utf16(SIGNED);
    let e = import("Bureau", &src).unwrap();
    assert!(is_signed(&e));
    assert!(broken_signature(&e).is_empty());
    assert_eq!(file_bytes(&e).unwrap(), src);
    // Survit à l'enregistrement dans la base.
    let json = serde_json::to_string(&e).unwrap();
    let back: Entry = serde_json::from_str(&json).unwrap();
    assert_eq!(file_bytes(&back).unwrap(), src);
}

#[test]
fn signed_fields_are_read_into_the_entry() {
    let e = import("Bureau", &utf16(SIGNED)).unwrap();
    assert_eq!(e.host, "rds-broker.exemple.lan");
    assert_eq!(e.rdp.gateway_host, "passerelle.exemple.fr");
    assert_eq!(e.rdp.gateway_usage, GatewayUsage::Use);
    assert!(e.rdp.gateway_bypass_local);
    assert_eq!(e.rdp.load_balance_info, "tsv://MS Terminal Services Plugin.1.Bureau_Exemple");
    assert_eq!(e.rdp.redirection_server_name, Tri::On);
    assert_eq!(e.rdp.workspace_id, "rds-broker.exemple.lan");
    assert_eq!(e.rdp.alternate_address, "rds-broker.exemple.lan");
    assert!(e.rdp.fullscreen);
}

#[test]
fn editing_a_signed_field_breaks_the_signature() {
    let mut e = import("Bureau", &utf16(SIGNED)).unwrap();
    e.rdp.gateway_host = "autre.exemple.fr".into();
    assert_eq!(broken_signature(&e), ["gatewayhostname"]);
    assert!(!is_signed(&e));
    let doc = RdpDoc::parse(&file_bytes(&e).unwrap()).unwrap();
    assert_eq!(doc.get("gatewayhostname"), Some(("s", "autre.exemple.fr")));
    assert!(doc.get("signature").is_none() && doc.get("signscope").is_none());
    // L'inconnue reste là.
    assert_eq!(doc.get("cle inconnue"), Some(("s", "valeur:avec:deux-points")));
}

#[test]
fn editing_outside_the_scope_keeps_the_signature() {
    let mut e = import("Bureau", &utf16(SIGNED)).unwrap();
    e.rdp.multimon = true;
    assert!(broken_signature(&e).is_empty());
    let out = file_bytes(&e).unwrap();
    assert_eq!(out, utf16(&SIGNED.replace("use multimon:i:0", "use multimon:i:1")));
}

#[test]
fn credentials_mode_does_not_touch_the_signed_file() {
    let mut e = import("Bureau", &utf16(SIGNED)).unwrap();
    e.credentials = CredentialMode::Stored;
    e.username = String::new();
    assert_eq!(file_bytes(&e).unwrap(), utf16(SIGNED));
}

#[test]
fn dropping_the_signature_rebases_the_file() {
    let mut e = import("Bureau", &utf16(SIGNED)).unwrap();
    e.rdp.gateway_host = "autre.exemple.fr".into();
    drop_signature(&mut e).unwrap();
    assert!(broken_signature(&e).is_empty());
    assert!(!is_signed(&e));
    let doc = RdpDoc::parse(&file_bytes(&e).unwrap()).unwrap();
    assert!(doc.get("signature").is_none());
    assert_eq!(doc.get("gatewayhostname"), Some(("s", "autre.exemple.fr")));
}

#[test]
fn resetting_an_option_removes_its_line() {
    let src = utf16("full address:s:pc01\r\nredirectprinters:i:1\r\nautre:i:1\r\n");
    let mut e = import("pc01", &src).unwrap();
    assert_eq!(e.rdp.redirect_printers, Tri::On);
    e.rdp.redirect_printers = Tri::Default;
    assert_eq!(file_bytes(&e).unwrap(), utf16("full address:s:pc01\r\nautre:i:1\r\n"));
}

#[test]
fn export_of_a_new_entry_reimports_without_loss() {
    let mut e = Entry::new("dc01", Protocol::Rdp);
    e.host = "dc01.corp.lan".into();
    e.port = 3390;
    e.username = "admin".into();
    e.domain = "CORP".into();
    e.rdp.gateway_usage = GatewayUsage::Use;
    e.rdp.gateway_host = "gw.corp.lan".into();
    e.rdp.audio_mode = AudioMode::Remote;
    e.rdp.drives = "C:;D:".into();
    e.rdp.wallpaper = Tri::Off;
    e.rdp.load_balance_info = "tsv://x".into();
    let first = file_bytes(&e).unwrap();
    assert_eq!(&first[..2], &[0xFF, 0xFE], "format de mstsc : UTF-16 LE avec BOM");
    let back = import("dc01", &first).unwrap();
    assert_eq!(back.host, e.host);
    assert_eq!(back.port, 3390);
    assert_eq!((back.username.as_str(), back.domain.as_str()), ("admin", "CORP"));
    assert_eq!(back.rdp, e.rdp);
    assert_eq!(file_bytes(&back).unwrap(), first);
}

#[test]
fn host_and_port_forms() {
    assert_eq!(host_port("pc01"), ("pc01".into(), None));
    assert_eq!(host_port("pc01:3390"), ("pc01".into(), Some(3390)));
    assert_eq!(host_port("[fd00::1]:3390"), ("fd00::1".into(), Some(3390)));
    assert_eq!(host_port("fd00::1"), ("fd00::1".into(), None));
}

#[test]
fn not_an_rdp_file_is_rejected() {
    assert!(import("x", b"bonjour").is_err());
    assert!(RdpDoc::parse(&[0xFF, 0xFE, 0x41]).is_err());
}

#[test]
fn base64_roundtrip() {
    for data in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0, 255, 128, 7, 9]] {
        assert_eq!(b64_decode(&b64_encode(data)).unwrap(), data);
    }
    assert_eq!(b64_encode(b"Man"), "TWFu");
    assert_eq!(b64_encode(b"Ma"), "TWE=");
    assert!(b64_decode("@@").is_err());
}
