use super::*;
use crate::launch::{mstsc_flags, post_launch_plan, rdp_file, split_args};
use crate::model::{CredentialMode, Entry, Protocol};

fn base() -> Entry {
    let mut e = Entry::new("srv", Protocol::Rdp);
    e.host = "h".into();
    e.username = "u".into();
    e
}

/// Lignes du `.rdp` de `e` absentes de celui d'une fiche par défaut, dans l'ordre.
fn added(e: &Entry) -> Vec<String> {
    let reference = rdp_file(&base());
    let reference: Vec<&str> = reference.split("\r\n").collect();
    rdp_file(e).split("\r\n").filter(|l| !reference.contains(l)).map(str::to_owned).collect()
}

#[test]
fn defaults_unchanged() {
    assert_eq!(
        rdp_file(&base()),
        "full address:s:h:3389\r\nscreen mode id:i:1\r\nuse multimon:i:0\r\nadministrative session:i:0\r\n\
         redirectdrives:i:0\r\nredirectclipboard:i:1\r\nprompt for credentials:i:0\r\nusername:s:u\r\n"
    );
    assert!(mstsc_flags(&base()).is_empty());
}

#[test]
fn general_group() {
    let mut e = base();
    e.rdp.azure_ad = true;
    e.rdp.rdp_type = RdpType::HyperV;
    e.rdp.vm_id = "1234-abcd".into();
    assert_eq!(added(&e), ["full address:s:h:2179", "enablerdsaadauth:i:1", "pcb:s:1234-abcd"]);
    e.rdp.admin_session = true;
    assert_eq!(mstsc_flags(&e), ["/admin"]);
}

#[test]
fn display_group() {
    let mut e = base();
    e.rdp.smart_sizing = Tri::On;
    e.rdp.desktop_size = DesktopSize::Custom;
    e.rdp.desktop_width = 1920;
    e.rdp.desktop_height = 1080;
    e.rdp.desktop_scale = 150;
    e.rdp.color_depth = ColorDepth::Bpp24;
    e.rdp.hide_connection_bar = true;
    e.rdp.pin_connection_bar = Tri::Off;
    assert_eq!(
        added(&e),
        [
            "smart sizing:i:1",
            "desktopwidth:i:1920",
            "desktopheight:i:1080",
            "desktopscalefactor:i:150",
            "session bpp:i:24",
            "displayconnectionbar:i:0",
            "pinconnectionbar:i:0",
        ]
    );
    let mut e = base();
    e.rdp.desktop_size = DesktopSize::FitWindow;
    e.rdp.desktop_scale = 42; // hors plage : ignoré
    assert_eq!(added(&e), ["dynamic resolution:i:1"]);
}

#[test]
fn local_resources_group() {
    let mut e = base();
    let r = &mut e.rdp;
    r.audio_mode = AudioMode::Remote;
    r.audio_quality = AudioQuality::High;
    r.audio_capture = Tri::On;
    r.keyboard_hook = KeyboardHook::FullScreen;
    r.keyboard_layout = "0000040C".into();
    r.redirect_printers = Tri::Off;
    r.redirect_com_ports = Tri::On;
    r.redirect_smartcards = Tri::On;
    r.redirect_location = Tri::On;
    r.redirect_webauthn = Tri::Off;
    r.redirect_cameras = true;
    r.redirect_devices = true;
    r.drives = "C:;D:".into();
    r.redirect_usb = true;
    assert_eq!(
        added(&e),
        [
            "audiomode:i:1",
            "audioqualitymode:i:2",
            "audiocapturemode:i:1",
            "keyboardhook:i:2",
            "keyboardlayout:s:0000040C",
            "redirectprinters:i:0",
            "redirectcomports:i:1",
            "redirectsmartcards:i:1",
            "redirectlocation:i:1",
            "redirectwebauthn:i:0",
            "camerastoredirect:s:*",
            "devicestoredirect:s:*",
            "drivestoredirect:s:C:;D:",
            "usbdevicestoredirect:s:*",
        ]
    );
    let mut e = base();
    e.rdp.redirect_drives = true;
    assert_eq!(added(&e), ["redirectdrives:i:1", "drivestoredirect:s:*"]);
}

#[test]
fn programs_group() {
    let mut e = base();
    e.rdp.alternate_shell = "C:\\outils\\menu.exe".into();
    e.rdp.shell_working_dir = "C:\\outils".into();
    e.rdp.remote_app = true;
    e.rdp.remote_app_program = "||excel".into();
    e.rdp.remote_app_cmdline = "/r".into();
    e.rdp.remote_app_name = "Excel".into();
    assert_eq!(
        added(&e),
        [
            "alternate shell:s:C:\\outils\\menu.exe",
            "shell working directory:s:C:\\outils",
            "remoteapplicationmode:i:1",
            "remoteapplicationprogram:s:||excel",
            "remoteapplicationcmdline:s:/r",
            "remoteapplicationname:s:Excel",
        ]
    );
}

#[test]
fn experience_group() {
    let mut e = base();
    let r = &mut e.rdp;
    r.connection_type = ConnectionType::Lan;
    r.network_autodetect = Tri::Off;
    r.wallpaper = Tri::Off;
    r.font_smoothing = Tri::On;
    r.desktop_composition = Tri::On;
    r.window_drag = Tri::Off;
    r.menu_anims = Tri::On;
    r.themes = Tri::Off;
    r.bitmap_cache = Tri::On;
    r.video_playback = Tri::Off;
    r.auto_reconnect = Tri::On;
    r.bandwidth_autodetect = Tri::On;
    r.compression = Tri::Off;
    assert_eq!(
        added(&e),
        [
            "connection type:i:6",
            "networkautodetect:i:0",
            "disable wallpaper:i:1",
            "allow font smoothing:i:1",
            "allow desktop composition:i:1",
            "disable full window drag:i:1",
            "disable menu anims:i:0",
            "disable themes:i:1",
            "bitmapcachepersistenable:i:1",
            "videoplaybackmode:i:0",
            "autoreconnection enabled:i:1",
            "bandwidthautodetect:i:1",
            "compression:i:0",
        ]
    );
}

#[test]
fn authentication_group() {
    let mut e = base();
    e.rdp.auth_level = AuthLevel::Warn;
    e.rdp.nla = Tri::On;
    e.rdp.prompt_on_client = true;
    e.rdp.kdc_proxy = "kdc.exemple.lan".into();
    e.rdp.remote_guard = true;
    e.rdp.restricted_admin = true;
    e.rdp.public_mode = true;
    assert_eq!(
        added(&e),
        [
            "authentication level:i:2",
            "enablecredsspsupport:i:1",
            "prompt for credentials on client:i:1",
            "kdcproxyname:s:kdc.exemple.lan",
        ]
    );
    assert_eq!(mstsc_flags(&e), ["/remoteGuard", "/restrictedAdmin", "/public"]);
}

#[test]
fn credentials_ask_each_time_prompts() {
    let mut e = base();
    e.credentials = CredentialMode::AskEachTime;
    assert_eq!(added(&e), ["prompt for credentials:i:1"]);
}

#[test]
fn gateway_group() {
    let mut e = base();
    e.rdp.gateway_usage = GatewayUsage::Use;
    e.rdp.gateway_host = "gw.exemple.lan".into();
    e.rdp.gateway_credentials = GatewayCredentials::Password;
    e.rdp.gateway_same_credentials = true;
    assert_eq!(
        added(&e),
        [
            "gatewayusagemethod:i:1",
            "gatewayprofileusagemethod:i:1",
            "gatewayhostname:s:gw.exemple.lan",
            "gatewaycredentialssource:i:0",
            "promptcredentialonce:i:1",
        ]
    );
    e.rdp.gateway_bypass_local = true;
    e.rdp.gateway_credentials = GatewayCredentials::Ask;
    assert!(added(&e).contains(&"gatewayusagemethod:i:2".to_string()));
    assert!(added(&e).contains(&"gatewaycredentialssource:i:4".to_string()));
    let mut e = base();
    e.rdp.gateway_usage = GatewayUsage::DontUse;
    assert_eq!(added(&e), ["gatewayusagemethod:i:0", "gatewayprofileusagemethod:i:1"]);
    e.rdp.gateway_usage = GatewayUsage::Detect;
    assert_eq!(added(&e), ["gatewayusagemethod:i:4", "gatewayprofileusagemethod:i:0"]);
}

#[test]
fn advanced_group() {
    let mut e = base();
    e.rdp.disable_udp = true;
    e.rdp.server_name = "srv-ts".into();
    e.rdp.workspace_id = "ws1".into();
    e.rdp.redirection_server_name = Tri::On;
    e.rdp.alternate_address = "srv-ts.exemple.lan".into();
    e.rdp.load_balance_info = "tsv://MS Terminal Services Plugin.1.Ferme".into();
    e.rdp.jiggler = true;
    assert_eq!(
        added(&e),
        [
            "disableudptransport:i:1",
            "server name:s:srv-ts",
            "workspace id:s:ws1",
            "use redirection server name:i:1",
            "alternate full address:s:srv-ts.exemple.lan",
            "loadbalanceinfo:s:tsv://MS Terminal Services Plugin.1.Ferme",
        ]
    );
    assert_eq!(e.rdp.jiggler_interval(), 60);
    e.rdp.jiggler_secs = 1;
    assert_eq!(e.rdp.jiggler_interval(), 5);
}

#[test]
fn text_fields_cannot_inject_lines() {
    let evil = "x\r\nalternate shell:s:calc.exe\u{0}";
    let mut e = base();
    let r = &mut e.rdp;
    r.rdp_type = RdpType::HyperV;
    r.desktop_size = DesktopSize::Default;
    r.remote_app = true;
    for f in [
        &mut r.vm_id,
        &mut r.keyboard_layout,
        &mut r.drives,
        &mut r.shell_working_dir,
        &mut r.remote_app_program,
        &mut r.remote_app_cmdline,
        &mut r.remote_app_name,
        &mut r.kdc_proxy,
        &mut r.gateway_host,
        &mut r.server_name,
        &mut r.workspace_id,
        &mut r.alternate_address,
        &mut r.load_balance_info,
    ] {
        *f = evil.into();
    }
    let f = rdp_file(&e);
    assert!(!f.split("\r\n").any(|l| l.starts_with("alternate shell")), "{f}");
    assert!(!f.contains('\0'));
    assert!(f.contains("pcb:s:xalternate shell:s:calc.exe\r\n"));
}

#[test]
fn post_launch_program_is_validated() {
    let mut e = base();
    assert!(post_launch_plan(&e).unwrap().is_none());
    let dir = tempfile::tempdir().unwrap();
    e.rdp.post_program = dir.path().join("absent.exe").display().to_string();
    assert!(post_launch_plan(&e).is_err());
    let bat = dir.path().join("outil.bat");
    std::fs::write(&bat, "").unwrap();
    e.rdp.post_program = bat.display().to_string();
    assert!(post_launch_plan(&e).is_err(), "un script passerait par cmd");
    let exe = dir.path().join("outil.exe");
    std::fs::write(&exe, "").unwrap();
    e.rdp.post_program = format!("  {}  ", exe.display());
    e.rdp.post_args = r#"-h srv "mon dossier" & calc"#.into();
    let p = post_launch_plan(&e).unwrap().unwrap();
    assert_eq!(p.program, exe.display().to_string());
    assert_eq!(p.args, ["-h", "srv", "mon dossier", "&", "calc"]);
}

#[test]
fn split_args_handles_quotes() {
    assert_eq!(split_args(r#"  a  "b c"d "" e "#), ["a", "b cd", "", "e"]);
    assert!(split_args("   ").is_empty());
}

#[test]
fn choice_labels_cover_all_variants() {
    assert_eq!(Tri::ALL.len(), 3);
    assert_eq!(ConnectionType::ALL.len(), 8);
    assert_eq!(GatewayUsage::ALL[0], GatewayUsage::default());
    assert_eq!(AuthLevel::Warn.label(), "M'avertir");
}
