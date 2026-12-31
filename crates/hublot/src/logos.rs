//! Logos des constructeurs et des produits, dessinés par la police `assets/logos.ttf`
//! (fabriquée par `tools/logos/build.py`).
use eframe::egui::Color32;
use hublot_core::rdp_options::RdpType;
use hublot_core::{Entry, Protocol, WebKind};

use crate::theme::{self, Palette};

pub struct Logo {
    /// Clé enregistrée dans la fiche.
    pub key: &'static str,
    pub glyph: &'static str,
    pub label: &'static str,
    /// Couleur de la marque, `0xRRGGBB`.
    color: u32,
    /// Débuts de mots qui le désignent dans le nom d'un site web.
    words: &'static [&'static str],
}

macro_rules! logos {
    ($($key:literal $glyph:literal $label:literal $color:literal [$($word:literal)*])*) => {
        &[$(Logo { key: $key, glyph: $glyph, label: $label, color: $color, words: &[$($word),*] }),*]
    };
}

/// Dans l'ordre de la police.
pub static ALL: &[Logo] = logos! {
    "logo-windows" "\u{F0000}" "Windows" 0x0078D4 ["windows"]
    "logo-powershell" "\u{F0001}" "PowerShell" 0x5391FE []
    "logo-proxmox" "\u{F0002}" "Proxmox" 0xE57000 ["proxmox" "pve"]
    "logo-dell" "\u{F0003}" "Dell" 0x007DB8 ["dell" "idrac"]
    "logo-fortinet" "\u{F0004}" "Fortinet" 0xEE3124 ["forti"]
    "logo-ubiquiti" "\u{F0005}" "Ubiquiti" 0x0559C9 ["ubiquiti" "unifi"]
    "logo-mikrotik" "\u{F0006}" "MikroTik" 0x293239 ["mikrotik"]
    "logo-pfsense" "\u{F0007}" "pfSense" 0x212121 ["pfsense"]
    "logo-opnsense" "\u{F0008}" "OPNsense" 0xD94F00 ["opnsense"]
    "logo-linux" "\u{F0009}" "Linux" 0xFCC624 ["linux"]
    "logo-ubuntu" "\u{F000A}" "Ubuntu" 0xE95420 ["ubuntu"]
    "logo-debian" "\u{F000B}" "Debian" 0xA81D33 ["debian"]
    "logo-redhat" "\u{F000C}" "Red Hat" 0xEE0000 ["redhat"]
    "logo-docker" "\u{F000D}" "Docker" 0x2496ED ["docker" "portainer"]
    "logo-grafana" "\u{F000E}" "Grafana" 0xF46800 ["grafana"]
    "logo-truenas" "\u{F000F}" "TrueNAS" 0x0095D5 ["truenas"]
    "logo-citrix" "\u{F0010}" "Citrix" 0x452170 ["citrix"]
    "logo-nutanix" "\u{F0011}" "Nutanix" 0x024DA1 ["nutanix"]
    "logo-cisco" "\u{F0012}" "Cisco" 0x1BA0D7 ["cisco"]
    "logo-synology" "\u{F0013}" "Synology" 0xB5B5B6 ["synology" "syno"]
    "logo-veeam" "\u{F0014}" "Veeam" 0x00B336 ["veeam"]
    "logo-vmware" "\u{F0015}" "VMware" 0x607078 ["vmware"]
    "logo-qnap" "\u{F0016}" "QNAP" 0x0C2E82 ["qnap"]
    "logo-ssh" "\u{F0017}" "SSH" 0x2E8B57 []
    "logo-vnc" "\u{F0018}" "VNC" 0x7B8CDE []
    "logo-ilo" "\u{F0019}" "HPE iLO" 0x01A982 ["ilo"]
    "logo-sophos" "\u{F001A}" "Sophos" 0x2006F7 ["sophos" "xgs" "sfos"]
    "logo-openvpn" "\u{F001B}" "OpenVPN" 0xEA7E20 ["openvpn"]
    "logo-aruba" "\u{F001C}" "Aruba" 0xFF8300 ["aruba"]
    "logo-hpe" "\u{F001D}" "HPE" 0x01A982 ["hpe" "proliant"]
    "logo-vcenter" "\u{F001E}" "vCenter" 0x1D7FB5 ["vcenter" "vsphere"]
    "logo-esxi" "\u{F001F}" "ESXi" 0x5C9A3A ["esxi" "esx"]
    "logo-hyperv" "\u{F0020}" "Hyper-V" 0x0063B1 ["hyperv"]
};

pub fn by_key(key: &str) -> Option<&'static Logo> {
    ALL.iter().find(|l| l.key == key)
}

pub fn by_glyph(glyph: &str) -> Option<&'static Logo> {
    ALL.iter().find(|l| l.glyph == glyph)
}

const HYPERV: &str = "logo-hyperv";

/// Port de la console d'administration d'un pare-feu Sophos.
const SOPHOS_ADMIN: u16 = 4444;

/// Logo d'une fiche selon son type ; un simple site est reconnu à son nom, ou au port de Sophos.
pub fn of(e: &Entry) -> Option<&'static Logo> {
    by_key(match (e.protocol, e.web_kind) {
        (Protocol::Rdp, _) => {
            let hyperv = e.rdp.rdp_type == RdpType::HyperV || named(&e.name).is_some_and(|l| l.key == HYPERV);
            if hyperv {
                HYPERV
            } else {
                "logo-windows"
            }
        }
        (Protocol::Ssh, _) => "logo-ssh",
        (Protocol::Vnc, _) => "logo-vnc",
        (Protocol::PowerShell, _) => "logo-powershell",
        (Protocol::OpenVpn, _) => "logo-openvpn",
        (Protocol::Telnet | Protocol::Serial, _) => return None,
        (Protocol::Web, WebKind::HyperV) => HYPERV,
        (Protocol::Web, WebKind::Ilo) => "logo-ilo",
        (Protocol::Web, WebKind::Idrac) => "logo-dell",
        (Protocol::Web, WebKind::Proxmox) => "logo-proxmox",
        // Un hôte seul s'administre comme un vCenter : son nom les distingue.
        (Protocol::Web, WebKind::VCenter) => {
            return named(&e.name).filter(|l| l.key == "logo-esxi").or_else(|| by_key("logo-vcenter"));
        }
        (Protocol::Web, WebKind::Veeam) => "logo-veeam",
        (Protocol::Web, WebKind::Synology) => "logo-synology",
        (Protocol::Web, WebKind::Qnap) => "logo-qnap",
        (Protocol::Web, WebKind::Site) => {
            let sophos = e.port == SOPHOS_ADMIN || e.host.trim_end_matches('/').ends_with(&format!(":{SOPHOS_ADMIN}"));
            return named(&e.name).or_else(|| by_key("logo-sophos").filter(|_| sophos));
        }
    })
}

fn named(name: &str) -> Option<&'static Logo> {
    let name = name.to_lowercase().replace("hyper-v", "hyperv").replace("hyper v", "hyperv");
    // « xgs136 » et « pve2 » comptent ; un mot court suivi de lettres, non.
    let is = |w: &str, k: &str| w.strip_prefix(k).is_some_and(|r| k.len() > 3 || r.chars().all(|c| c.is_ascii_digit()));
    let known = |w: &str| ALL.iter().find(|l| l.words.iter().any(|k| is(w, k)));
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).find_map(known)
}

impl Logo {
    /// Couleur de la marque, rapprochée du texte tant qu'elle se confond avec le fond du thème.
    pub fn tint(&self, p: &Palette) -> Color32 {
        let brand = Color32::from_rgb((self.color >> 16) as u8, (self.color >> 8) as u8, self.color as u8);
        let backs = [p.sidebar, p.bg, p.surface, p.raised, p.accent_soft];
        (0..=10)
            .map(|i| brand.lerp_to_gamma(p.text, i as f32 / 10.0))
            .find(|c| backs.iter().all(|b| theme::contrast(*c, *b) >= 3.0))
            .unwrap_or(p.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_type_a_son_logo() {
        for (proto, kind) in hublot_core::model::ENTRY_TYPES {
            let mut e = Entry::new("Portail", proto);
            e.web_kind = kind;
            let plain = matches!(proto, Protocol::Telnet | Protocol::Serial) || (proto == Protocol::Web && kind == WebKind::Site);
            assert_eq!(of(&e).is_none(), plain, "{proto:?} {kind:?}");
        }
        let site = |name: &str| of(&Entry::new(name, Protocol::Web)).map(|l| l.label);
        assert_eq!(site("FortiGate siège"), Some("Fortinet"));
        assert_eq!(site("Console PVE"), Some("Proxmox"));
        assert_eq!((site("vCenter (Lille)"), site("Portail VMware")), (Some("vCenter"), Some("VMware")));
        assert_eq!((site("ESX2"), site("ILO ESX 1"), site("Essexport")), (Some("ESXi"), Some("HPE iLO"), None));
        assert_eq!((site("Switch Aruba 2930"), site("HPE baie"), site("Accès OpenVPN")), (Some("Aruba"), Some("HPE"), Some("OpenVPN")));
        let of_kind = |name: &str, proto, kind| {
            let mut e = Entry::new(name, proto);
            e.web_kind = kind;
            of(&e).map(|l| l.label)
        };
        assert_eq!(of_kind("ESXi 3", Protocol::Web, WebKind::VCenter), Some("ESXi"));
        assert_eq!(of_kind("Lille", Protocol::Web, WebKind::VCenter), Some("vCenter"));
        for (name, wanted) in [("Hyper-V 1", "Hyper-V"), ("SRV-HYPERV2", "Hyper-V"), ("SRV-AD sous VMware", "Windows")] {
            assert_eq!(of_kind(name, Protocol::Rdp, WebKind::Site), Some(wanted), "{name}");
        }
        assert_eq!((site("Pare-feu Sophos"), site("fw XGS136")), (Some("Sophos"), Some("Sophos")));
        let mut wall = Entry::new("Pare-feu siège", Protocol::Web);
        assert!(of(&wall).is_none());
        wall.host = "https://192.0.2.1:4444/".into();
        assert_eq!(of(&wall).map(|l| l.label), Some("Sophos"));
        assert_eq!((site("Silo à grains"), site("Pilotage"), site("ilot central")), (None, None, None), "« ilo » seulement en entier");
    }

    #[test]
    fn cles_et_glyphes_uniques_et_dans_la_police() {
        for (i, l) in ALL.iter().enumerate() {
            assert_eq!(l.glyph.chars().next(), char::from_u32(0xF0000 + i as u32), "{}", l.key);
            assert!(std::ptr::eq(by_key(l.key).unwrap(), l) && std::ptr::eq(by_glyph(l.glyph).unwrap(), l));
        }
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        ctx.run_ui(Default::default(), |ui| {
            let font = eframe::egui::FontId::new(16.0, eframe::egui::FontFamily::Name("icons".into()));
            for l in ALL {
                assert!(ui.fonts_mut(|f| f.has_glyphs(&font, l.glyph)), "{} manque dans logos.ttf", l.key);
            }
        })
        .textures_delta
        .clear();
    }
}
