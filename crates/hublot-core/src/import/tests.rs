use super::*;
use crate::model::Protocol;
use crate::vault::KdfParams;

const RDM: &str = include_str!("../../tests/fixtures/sample.rdm");
const CSV: &str = include_str!("../../tests/fixtures/sample.csv");
const FAST: KdfParams = KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };

fn find<'a>(r: &'a ImportResult, name: &str) -> &'a Imported {
    r.items.iter().find(|i| i.entry.name == name).unwrap_or_else(|| panic!("entrée {name} absente"))
}

fn item(name: &str, protocol: Protocol, host: &str, user: &str) -> Imported {
    let mut entry = Entry::new(name, protocol);
    entry.host = host.into();
    entry.username = user.into();
    Imported { entry, password: None, encrypted_password: false, in_rdm: false }
}

#[test]
fn json_import_is_normalized() {
    let mut e = Entry::new("  srv  ", Protocol::Rdp);
    e.host = " h ".into();
    e.port = 0;
    e.folder = "A\\B//C/".into();
    let json = serde_json::to_string(&vec![e]).unwrap();
    let r = parse_json(&json).unwrap();
    let got = &r.items[0].entry;
    assert_eq!((got.name.as_str(), got.host.as_str(), got.port, got.folder.as_str()), ("srv", "h", 3389, "A/B/C"));
}

#[test]
fn passwords_keep_their_spaces_and_dot_segments_are_dropped() {
    let csv = "Name,Host,Password,Group\nsrv,h, motdepasse ,A/../B/./C\n";
    let r = parse_csv(csv).unwrap();
    assert_eq!(r.items[0].password.as_deref(), Some(" motdepasse "));
    assert_eq!(r.items[0].entry.folder, "A/B/C");
}

#[test]
fn rdp_entry_parsed() {
    let r = parse_rdm_xml(RDM).unwrap();
    let ad = find(&r, "Contrôleur AD");
    assert_eq!(ad.entry.protocol, Protocol::Rdp);
    assert_eq!(ad.entry.host, "srv-ad01.exemple.lan");
    assert_eq!(ad.entry.port, 3389);
    assert_eq!(ad.entry.username, "admin.exemple");
    assert_eq!(ad.entry.domain, "EXEMPLE");
    assert_eq!(ad.entry.notes, "Contrôleur de domaine principal");
    assert!(ad.entry.favorite);

    let ssh = find(&r, "Routeur");
    assert_eq!(ssh.entry.protocol, Protocol::Ssh);
    assert_eq!((ssh.entry.host.as_str(), ssh.entry.port), ("10.0.0.1", 2222));
    assert_eq!(ssh.entry.username, "root");
    let vnc = find(&r, "Écran atelier");
    assert_eq!((vnc.entry.protocol, vnc.entry.port), (Protocol::Vnc, 5900));
    let web = find(&r, "Interface pare-feu");
    assert_eq!(web.entry.protocol, Protocol::Web);
    assert_eq!(web.entry.host, "https://fw.exemple.lan:8443/login");
    assert_eq!(web.entry.notes, "Console d'administration");
    let ps = find(&r, "Hyper-V");
    assert_eq!((ps.entry.protocol, ps.entry.folder.as_str()), (Protocol::PowerShell, ""));
    // Les groupes ne donnent pas d'entrée.
    assert_eq!(r.items.len(), 8);
    assert!(!r.items.iter().any(|i| i.entry.name == "École"));
}

#[test]
fn nested_groups_become_folder_paths() {
    let r = parse_rdm_xml(RDM).unwrap();
    assert_eq!(find(&r, "Contrôleur AD").entry.folder, "Clients/École");
    assert_eq!(find(&r, "Serveur TS").entry.folder, "Clients/École/Serveurs");
    assert_eq!(find(&r, "Routeur").entry.folder, "Labo/Linux");
}

#[test]
fn url_with_port_is_split() {
    let r = parse_rdm_xml(RDM).unwrap();
    let ts = find(&r, "Serveur TS");
    assert_eq!((ts.entry.host.as_str(), ts.entry.port), ("srv-ts.exemple.lan", 3390));
    let v6 = find(&r, "Poste IPv6");
    assert_eq!((v6.entry.host.as_str(), v6.entry.port), ("fd00::10", 3389));
    assert_eq!(split_host_port("[::1]:3390"), ("::1".to_string(), Some(3390)));
    assert_eq!(split_host_port("fd00::1"), ("fd00::1".to_string(), None));
    assert_eq!(split_host_port("hote"), ("hote".to_string(), None));
}

#[test]
fn clear_password_kept_encrypted_flagged() {
    let r = parse_rdm_xml(RDM).unwrap();
    let ad = find(&r, "Contrôleur AD");
    assert_eq!(ad.password.as_deref(), Some("Exemple-123"));
    assert!(!ad.encrypted_password);
    let ts = find(&r, "Serveur TS");
    assert_eq!(ts.password, None);
    assert!(ts.encrypted_password);
    assert_eq!(find(&r, "Routeur").password.as_deref(), Some("Exemple-456"));
}

#[test]
fn unknown_type_listed_unsupported() {
    let r = parse_rdm_xml(RDM).unwrap();
    assert_eq!(r.unsupported, vec!["Compte de service (Credential)".to_string()]);
}

#[test]
fn invalid_xml_is_an_error() {
    assert_eq!(why(parse_rdm_xml("<RDMExport><Connection><Name>x</Connection>")), BadFile::Damaged);
    assert_eq!(why(parse_rdm_xml("<html><body>pas un export</body></html>")), BadFile::Foreign);
}

#[test]
fn csv_headers_mapped() {
    let r = parse_csv(CSV).unwrap();
    assert_eq!(r.items.len(), 4);
    assert_eq!(r.unsupported, vec!["Coffre (Credential)".to_string()]);
    let ad = find(&r, "Contrôleur AD");
    assert_eq!(ad.entry.protocol, Protocol::Rdp);
    assert_eq!(ad.entry.folder, "Clients/École");
    assert_eq!(ad.entry.host, "srv-ad01.exemple.lan");
    assert_eq!((ad.entry.username.as_str(), ad.entry.domain.as_str()), ("admin.exemple", "EXEMPLE"));
    assert_eq!(ad.password.as_deref(), Some("Exemple-123"));
    assert_eq!(ad.entry.notes, "Contrôleur principal");
    let ssh = find(&r, "Routeur");
    assert_eq!((ssh.entry.protocol, ssh.entry.port), (Protocol::Ssh, 2222));
    assert_eq!(ssh.password, None);
    assert_eq!(find(&r, "Interface pare-feu").entry.host, "https://fw.exemple.lan:8443/login");
    let ts = find(&r, "Serveur TS");
    assert_eq!((ts.entry.host.as_str(), ts.entry.port), ("srv-ts.exemple.lan", 3390));

    // Séparateur « ; » et BOM acceptés, en-têtes en anglais.
    let r = parse_csv("\u{feff}name;ConnectionType;URL;username\nA;SSHShell;10.0.0.5;bob\n").unwrap();
    let a = find(&r, "A");
    assert_eq!((a.entry.protocol, a.entry.host.as_str(), a.entry.port), (Protocol::Ssh, "10.0.0.5", 22));
    assert_eq!(a.entry.username, "bob");
    assert!(parse_csv("foo,bar\n1,2\n").is_err());
}

#[test]
fn duplicate_detected() {
    let mut db = Database::default();
    let mut e = Entry::new("AD", Protocol::Rdp);
    e.host = "SRV-AD01.exemple.lan".into();
    e.username = "Admin".into();
    db.upsert(e.clone());
    let same = item("autre nom", Protocol::Rdp, "srv-ad01.EXEMPLE.lan", "admin");
    let other_proto = item("x", Protocol::Ssh, "srv-ad01.exemple.lan", "admin");
    let mut other_port = item("x", Protocol::Rdp, "srv-ad01.exemple.lan", "admin");
    other_port.entry.port = 3390;
    let items = [same, other_proto, other_port];
    assert_eq!(duplicates(&db, &items), [true, false, false]);
    let [same, ..] = items;

    let report = apply(&mut db, None, vec![same], DupPolicy::Skip).unwrap();
    assert_eq!((report.added, report.skipped), (0, 1));
    assert_eq!(db.entries.len(), 1);
    let again = item("copie", Protocol::Rdp, "srv-ad01.exemple.lan", "admin");
    let report = apply(&mut db, None, vec![again], DupPolicy::Duplicate).unwrap();
    assert_eq!(report.added, 1);
    assert_eq!(db.entries.len(), 2);
    assert_ne!(db.entries[0].id, db.entries[1].id);
}

/// L'aperçu annonce exactement ce que l'import ignorera, et rien de distinct n'est perdu.
#[test]
fn repeated_in_the_file_but_never_lost() {
    let at = |name: &str, folder: &str, host: &str| {
        let mut i = item(name, Protocol::Rdp, host, "admin");
        i.entry.folder = folder.into();
        i
    };
    let mut items = vec![
        at("srv", "Acme", "192.168.1.10"),
        at("srv encore", "Acme", "192.168.1.10"),
        at("srv", "Beta", "192.168.1.10"),
        at("sans adresse 1", "Acme", ""),
        at("sans adresse 2", "Acme", ""),
    ];
    for vm in ["vm-a", "vm-b"] {
        let mut i = at(vm, "Acme", "hyperviseur");
        i.entry.rdp.vm_id = vm.into();
        items.push(i);
    }
    let dups = duplicates(&Database::default(), &items);
    assert_eq!(dups, [false, true, false, false, false, false, false]);
    let mut db = Database::default();
    let report = apply(&mut db, None, items, DupPolicy::Skip).unwrap();
    assert_eq!((report.added, report.skipped), (6, 1));
}

#[test]
fn merge_fills_empty_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create_with(&dir.path().join("vault.bin"), "maître-123", FAST).unwrap();
    let mut db = Database::default();
    let mut existing = Entry::new("AD", Protocol::Rdp);
    existing.host = "srv-ad01.exemple.lan".into();
    existing.username = "admin".into();
    existing.notes = "notes existantes".into();
    db.upsert(existing.clone());
    let mut with_pwd = Entry::new("Autre", Protocol::Ssh);
    with_pwd.host = "10.0.0.1".into();
    db.upsert(with_pwd.clone());
    vault.set(with_pwd.id, "Ancien-000").unwrap();

    let mut a = item("Nouveau nom", Protocol::Rdp, "srv-ad01.exemple.lan", "admin");
    a.entry.notes = "notes importées".into();
    a.entry.domain = "EXEMPLE".into();
    a.entry.folder = "Clients/École".into();
    a.password = Some("Exemple-123".into());
    let mut b = item("Autre", Protocol::Ssh, "10.0.0.1", "");
    b.password = Some("Exemple-456".into());
    let report = apply(&mut db, Some(&mut vault), vec![a, b], DupPolicy::Merge).unwrap();

    assert_eq!((report.merged, report.added, report.passwords, report.passwords_skipped), (2, 0, 1, 1));
    let m = db.get(existing.id).unwrap();
    assert_eq!(m.name, "AD");
    assert_eq!(m.notes, "notes existantes");
    assert_eq!(m.domain, "EXEMPLE");
    assert_eq!(m.folder, "Clients/École");
    assert_eq!(vault.get(existing.id), Some("Exemple-123"));
    assert_eq!(vault.get(with_pwd.id), Some("Ancien-000"));
}

#[test]
fn passwords_go_to_vault_not_db() {
    let dir = tempfile::tempdir().unwrap();
    let vault_path = dir.path().join("vault.bin");
    let mut vault = Vault::create_with(&vault_path, "maître-123", FAST).unwrap();
    let mut db = Database::default();
    let items = parse_rdm_xml(RDM).unwrap().items;
    let report = apply(&mut db, Some(&mut vault), items, DupPolicy::Skip).unwrap();
    assert_eq!((report.added, report.passwords, report.passwords_skipped), (8, 2, 0));
    let ad = db.entries.iter().find(|e| e.name == "Contrôleur AD").unwrap();
    assert_eq!(vault.get(ad.id), Some("Exemple-123"));
    let json = serde_json::to_string(&db).unwrap();
    assert!(!json.contains("Exemple-123") && !json.contains("Exemple-456"));
    // Rouvert depuis le disque : le mot de passe y est.
    drop(vault);
    let reopened = Vault::open(&vault_path, "maître-123").unwrap();
    assert_eq!(reopened.get(ad.id), Some("Exemple-123"));

    // Sans coffre : les mots de passe sont comptés comme non importés.
    let mut db = Database::default();
    let items = parse_rdm_xml(RDM).unwrap().items;
    let report = apply(&mut db, None, items, DupPolicy::Skip).unwrap();
    assert_eq!((report.added, report.passwords, report.passwords_skipped), (8, 0, 2));
}

#[test]
fn json_export_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.json");
    let mut db = Database::default();
    let mut e = Entry::new("srv", Protocol::Ssh);
    e.host = "10.0.0.3".into();
    e.folder = "Labo".into();
    db.upsert(e.clone());
    db.export(&path).unwrap();
    let r = parse_file(&path).unwrap();
    assert_eq!(r.items.len(), 1);
    let got = &r.items[0].entry;
    assert_ne!(got.id, e.id);
    assert_eq!(Entry { id: e.id, ..got.clone() }, e);

    let rdm = dir.path().join("export.rdm");
    std::fs::write(&rdm, RDM).unwrap();
    assert_eq!(parse_file(&rdm).unwrap().items.len(), 8);
    let csv = dir.path().join("export.CSV");
    std::fs::write(&csv, CSV).unwrap();
    assert_eq!(parse_file(&csv).unwrap().items.len(), 4);
    // Export enregistré en UTF-16 LE avec BOM.
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(RDM.replace("utf-8", "utf-16").encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let xml = dir.path().join("export16.xml");
    std::fs::write(&xml, utf16).unwrap();
    assert_eq!(parse_file(&xml).unwrap().items.len(), 8);
    assert!(parse_file(&dir.path().join("x.txt")).is_err());
}

#[test]
fn rdm_rdp_options_imported() {
    use crate::rdp_options::*;
    let r = parse_rdm_xml(RDM).unwrap();
    let app = find(&r, "Serveur RemoteApp");
    let o = &app.entry.rdp;
    assert_eq!(app.entry.notes, "Applications métier");
    assert_eq!((o.desktop_size, o.desktop_width, o.desktop_height), (DesktopSize::Custom, 1920, 1080));
    assert_eq!(o.color_depth, ColorDepth::Bpp24);
    assert_eq!(o.audio_mode, AudioMode::Remote);
    assert_eq!(o.keyboard_hook, KeyboardHook::FullScreen);
    assert!(!o.redirect_clipboard);
    assert_eq!((o.redirect_printers, o.redirect_com_ports, o.redirect_smartcards), (Tri::On, Tri::Off, Tri::On));
    assert!(o.redirect_drives);
    assert_eq!(o.wallpaper, Tri::Off);
    assert_eq!(o.alternate_shell, "C:\\outils\\menu.exe");
    assert_eq!(o.shell_working_dir, "C:\\outils");
    assert!(o.remote_app);
    assert_eq!((o.remote_app_program.as_str(), o.remote_app_cmdline.as_str()), ("||gestion", "/lecture"));
    assert_eq!(o.gateway_host, "gw.exemple.lan");
    assert_eq!(o.gateway_usage, GatewayUsage::Use);

    // Sans balise : options par défaut (presse-papiers activé comme une fiche neuve).
    let ad = find(&r, "Contrôleur AD");
    assert_eq!(ad.entry.rdp, Entry::new("x", Protocol::Rdp).rdp);
}

#[test]
fn rdm_unknown_option_values_are_ignored() {
    let xml = "<Connections><Connection><Name>a</Name><Url>h</Url><RDP>\
        <ScreenColor>bizarre</ScreenColor><SoundHook>???</SoundHook><DesktopWidth>abc</DesktopWidth>\
        <usesclipboard>TRUE</usesclipboard></RDP></Connection></Connections>";
    let r = parse_rdm_xml(xml).unwrap();
    let o = &r.items[0].entry.rdp;
    assert_eq!(o.color_depth, crate::rdp_options::ColorDepth::Default);
    assert_eq!(o.audio_mode, crate::rdp_options::AudioMode::Default);
    assert_eq!(o.desktop_size, crate::rdp_options::DesktopSize::Default);
    assert!(o.redirect_clipboard);
}

// ---------- Fichiers qui ne peuvent pas être importés ----------

fn why(r: Result<ImportResult>) -> BadFile {
    let e = r.expect_err("ce fichier doit être refusé");
    *e.downcast_ref().unwrap_or_else(|| panic!("cause inconnue : {e:#}"))
}

fn read(name: &str, bytes: &[u8]) -> Result<ImportResult> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    parse_file(&path)
}

/// Octets sans ordre apparent, comme le contenu d'un fichier chiffré.
fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as u8
    };
    (0..n).map(|_| next()).collect()
}

/// Même apparence que du base64, sans en être un vrai.
fn base64_like(n: usize) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    noise(n).iter().map(|b| ABC[*b as usize % 64] as char).collect()
}

#[test]
fn fichier_chiffre_en_entier_reconnu() {
    assert_eq!(why(read("a.rdm", &noise(300))), BadFile::Encrypted, "petit fichier binaire");
    assert_eq!(why(read("a.xml", &noise(40_000))), BadFile::Encrypted, "gros fichier binaire");
    let b64 = base64_like(4000);
    assert_eq!(why(read("a.rdm", b64.as_bytes())), BadFile::Encrypted, "une seule ligne");
    let lines: Vec<&str> = b64.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap()).collect();
    assert_eq!(why(read("a.rdm", lines.join("\r\n").as_bytes())), BadFile::Encrypted, "lignes de 76");
    for xml in [
        format!("<RDMExport><EncryptedData>{b64}</EncryptedData></RDMExport>"),
        format!("<RDMExport><Connections>{b64}</Connections></RDMExport>"),
        format!("<?xml version=\"1.0\"?><ArrayOfConnection><Connection>{b64}</Connection></ArrayOfConnection>"),
        "<EncryptedData xmlns=\"http://www.w3.org/2001/04/xmlenc#\"><CipherData/></EncryptedData>".into(),
    ] {
        assert_eq!(why(read("a.rdm", xml.as_bytes())), BadFile::Encrypted, "{}", &xml[..60]);
    }
}

#[test]
fn fichier_d_un_autre_logiciel_reconnu() {
    let zip = [b"PK\x03\x04".to_vec(), noise(5000)].concat();
    let config = "<configuration><Connection server=\"x\"><Timeout>3</Timeout></Connection></configuration>";
    let photo = format!("<album><image>{}</image></album>", base64_like(500));
    let names = "srv01\nsrv02\nsrv-sauvegarde\nSRV3\n".repeat(20);
    for (what, bytes) in [
        ("archive zip", zip),
        ("autre XML", b"<html><body>bonjour</body></html>".to_vec()),
        ("autre XML avec une balise Connection", config.into()),
        ("autre XML avec une image", photo.into()),
        ("texte", b"Bonjour, ceci n'est pas un export.".to_vec()),
        ("liste de noms", names.into()),
    ] {
        assert_eq!(why(read("a.xml", &bytes)), BadFile::Foreign, "{what}");
    }
}

#[test]
fn fichier_vide_ou_coupe_reconnu() {
    for empty in [&b""[..], b" \r\n\t", b"\xEF\xBB\xBF", &[0; 4096]] {
        assert_eq!(why(read("a.rdm", empty)), BadFile::Empty);
    }
    let cut = |at: usize| why(read("a.rdm", &RDM.as_bytes()[..at]));
    assert_eq!(cut(RDM.len() / 2), BadFile::Damaged);
    assert_eq!(cut(RDM.find("École").unwrap() + 1), BadFile::Damaged, "coupé au milieu d'une lettre accentuée");
    assert_eq!(why(read("a.rdm", b"<RDMExport><Connections /></RDMExport>")), BadFile::NoEntries);
}

/// Un message d'erreur ne reprend jamais le contenu du fichier.
#[test]
fn refus_sans_contenu_du_fichier() {
    let e = read("a.rdm", b"<RDMExport><Connection><Password>secret-fictif</Password>").unwrap_err();
    assert!(!format!("{e:#} {e:?}").contains("secret-fictif"));
}

// ---------- Mots de passe à récupérer dans RDM ----------

fn rdm_file(inner: &[&str]) -> Vec<Imported> {
    let one = |(i, x): (usize, &&str)| {
        format!("<Connection><ConnectionType>RDPConfigured</ConnectionType><Name>S{i}</Name><Url>192.0.2.{i}</Url>{x}</Connection>")
    };
    let xml: String = inner.iter().enumerate().map(one).collect();
    parse_rdm_xml(&format!("<RDMExport><Connections>{xml}</Connections></RDMExport>")).unwrap().items
}

const SAFE: &str = "<RDP><SafePassword>zzzz</SafePassword></RDP>";
const CLEAR: &str = "<RDP><Password>fictif-1</Password></RDP>";
const LINKED: &str = "<CredentialConnectionID>00000000-0000-4000-8000-000000000009</CredentialConnectionID>";
const UNLINKED: &str = "<CredentialConnectionID>00000000-0000-0000-0000-000000000000</CredentialConnectionID>";

fn pending(db: &Database) -> Vec<&str> {
    db.settings.rdm_pending.iter().map(|id| db.get(*id).unwrap().name.as_str()).collect()
}

#[test]
fn fiches_en_attente_de_mot_de_passe() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create_with(&dir.path().join("vault.bin"), "maître-123", FAST).unwrap();
    let mut db = Database::default();
    let items = rdm_file(&[SAFE, CLEAR, "", LINKED, UNLINKED]);
    let r = apply(&mut db, Some(&mut vault), items, DupPolicy::Skip).unwrap();
    assert_eq!((r.added, r.passwords, r.to_recover), (5, 1, 2));
    assert_eq!(pending(&db), ["S0", "S3"], "ni celle qui a son mot de passe, ni celles qui n'en ont pas dans RDM");
}

#[test]
fn rien_en_attente_quand_tout_est_importe() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create_with(&dir.path().join("vault.bin"), "maître-123", FAST).unwrap();
    let mut db = Database::default();
    let r = apply(&mut db, Some(&mut vault), rdm_file(&[CLEAR, CLEAR]), DupPolicy::Skip).unwrap();
    assert_eq!((r.passwords, r.to_recover), (2, 0));
    assert!(db.settings.rdm_pending.is_empty());
}

/// Coffre fermé : les mots de passe lisibles ne sont rangés nulle part, il faut le dire.
#[test]
fn mots_de_passe_en_clair_sans_coffre_restent_en_attente() {
    let mut db = Database::default();
    let r = apply(&mut db, None, rdm_file(&[CLEAR, ""]), DupPolicy::Skip).unwrap();
    assert_eq!((r.passwords, r.to_recover), (0, 1));
    assert_eq!(pending(&db), ["S0"]);
}

#[test]
fn export_sans_identifiants_signale() {
    let xml =
        "<RDMExport><Connection><ConnectionType>RDPConfigured</ConnectionType><Name>A</Name><Url>192.0.2.1</Url></Connection></RDMExport>";
    let r = parse_rdm_xml(xml).unwrap();
    assert!(r.rdm && r.without_credentials);
    let mut db = Database::default();
    assert_eq!(apply(&mut db, None, r.items, DupPolicy::Skip).unwrap().to_recover, 1);
    assert_eq!(pending(&db), ["A"]);
    let full = parse_rdm_xml(RDM).unwrap();
    assert!(full.rdm && !full.without_credentials);
    // Un CSV ne vient pas forcément de RDM : rien à y récupérer.
    assert!(!parse_csv(CSV).unwrap().rdm);
}

/// Réimporter le même fichier ne cache pas les mots de passe manquants, et ne compte rien deux fois.
#[test]
fn second_import_garde_les_fiches_en_attente() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create_with(&dir.path().join("vault.bin"), "maître-123", FAST).unwrap();
    let mut db = Database::default();
    apply(&mut db, Some(&mut vault), rdm_file(&[SAFE, SAFE]), DupPolicy::Skip).unwrap();
    vault.set(db.entries[0].id, "fictif-9").unwrap();
    let again = apply(&mut db, Some(&mut vault), rdm_file(&[SAFE, SAFE]), DupPolicy::Skip).unwrap();
    assert_eq!((again.added, again.skipped, again.to_recover), (0, 2, 1));
    db.settings.rdm_pending.clear();
    apply(&mut db, Some(&mut vault), rdm_file(&[SAFE, SAFE]), DupPolicy::Skip).unwrap();
    assert_eq!(pending(&db), ["S1"]);
}
