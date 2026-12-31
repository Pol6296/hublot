//! Options d'une fiche RDP, calquées sur les onglets de Remote Desktop
//! Manager (Général, Affichage, Ressources locales, Programmes, Expérience,
//! Authentification, RD Gateway, Avancé). « Par défaut » = la propriété
//! n'est pas écrite dans le `.rdp` : mstsc garde son comportement.

use serde::{Deserialize, Serialize};

use crate::launch::one_line;

/// Énumération à choix multiple, avec libellé français et liste complète.
/// La première variante est la valeur par défaut.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $first:ident => tr!($fl:literal) $(, $v:ident => tr!($l:literal))* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            #[default]
            $first,
            $($v),*
        }
        impl $name {
            pub const ALL: &'static [$name] = &[$name::$first $(, $name::$v)*];
            pub fn label(self) -> &'static str {
                match self {
                    $name::$first => tr!($fl),
                    $($name::$v => tr!($l)),*
                }
            }
        }
    };
}

choice!(
    /// Case à trois états : non écrite, activée, désactivée.
    Tri { Default => tr!("Par défaut"), On => tr!("Oui"), Off => tr!("Non") }
);
choice!(
    /// Type de connexion RDP.
    RdpType { Normal => tr!("Normal"), HyperV => tr!("Console Hyper-V") }
);
choice!(
    /// Taille du bureau distant (le plein écran reste `fullscreen`).
    DesktopSize { Default => tr!("Par défaut"), FitWindow => tr!("Ajuster à la fenêtre"), Custom => tr!("Personnalisée") }
);
choice!(
    ColorDepth { Default => tr!("Par défaut"), Bpp15 => tr!("15 bits"), Bpp16 => tr!("16 bits"), Bpp24 => tr!("24 bits"), Bpp32 => tr!("32 bits") }
);
choice!(
    AudioMode { Default => tr!("Par défaut"), Local => tr!("Lire sur cet ordinateur"), Remote => tr!("Lire sur l'ordinateur distant"), Off => tr!("Ne pas lire") }
);
choice!(
    AudioQuality { Default => tr!("Par défaut"), Dynamic => tr!("Dynamique"), Medium => tr!("Moyenne"), High => tr!("Haute") }
);
choice!(
    KeyboardHook { Default => tr!("Par défaut"), Local => tr!("Sur l'ordinateur local"), Remote => tr!("Sur l'ordinateur distant"), FullScreen => tr!("En plein écran seulement") }
);
choice!(
    ConnectionType {
        Default => tr!("Par défaut"),
        Modem => tr!("Modem (56 kbit/s)"),
        LowBroadband => tr!("Haut débit faible (256 kbit/s – 2 Mbit/s)"),
        Satellite => tr!("Satellite (2 – 16 Mbit/s, latence élevée)"),
        HighBroadband => tr!("Haut débit élevé (2 – 10 Mbit/s)"),
        Wan => tr!("Réseau étendu (10 Mbit/s et plus, latence élevée)"),
        Lan => tr!("Réseau local (10 Mbit/s et plus)"),
        Auto => tr!("Détection automatique"),
    }
);
choice!(
    AuthLevel { Default => tr!("Par défaut"), Connect => tr!("Se connecter sans m'avertir"), Warn => tr!("M'avertir"), DontConnect => tr!("Ne pas se connecter") }
);
choice!(
    GatewayUsage { Default => tr!("Par défaut"), Detect => tr!("Détecter automatiquement"), Use => tr!("Utiliser ces paramètres"), DontUse => tr!("Ne pas utiliser de passerelle") }
);
choice!(
    GatewayCredentials { Default => tr!("Par défaut"), Ask => tr!("Me demander plus tard"), Password => tr!("Demander un mot de passe (NTLM)"), SmartCard => tr!("Carte à puce") }
);

/// Options propres aux sessions RDP.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RdpOptions {
    // --- Historiques (toujours écrits) ---
    pub fullscreen: bool,
    pub multimon: bool,
    pub admin_session: bool,
    pub redirect_drives: bool,
    pub redirect_clipboard: bool,

    // --- Général ---
    /// Hôte Azure AD / Entra ID (SSO) : `enablerdsaadauth:i:1`.
    pub azure_ad: bool,
    pub rdp_type: RdpType,
    /// Identifiant de la VM Hyper-V (`pcb:s:`).
    pub vm_id: String,

    // --- Affichage ---
    pub smart_sizing: Tri,
    pub desktop_size: DesktopSize,
    pub desktop_width: u32,
    pub desktop_height: u32,
    /// Zoom en % (100–300) ; 0 = par défaut.
    pub desktop_scale: u32,
    pub color_depth: ColorDepth,
    /// Désactiver la barre de connexion en plein écran.
    pub hide_connection_bar: bool,
    pub pin_connection_bar: Tri,

    // --- Ressources locales ---
    pub audio_mode: AudioMode,
    pub audio_quality: AudioQuality,
    pub audio_capture: Tri,
    pub keyboard_hook: KeyboardHook,
    /// Disposition du clavier (code hexadécimal, ex. `0000040C`) ; vide = défaut.
    pub keyboard_layout: String,
    pub redirect_printers: Tri,
    pub redirect_com_ports: Tri,
    pub redirect_smartcards: Tri,
    pub redirect_location: Tri,
    pub redirect_webauthn: Tri,
    pub redirect_cameras: bool,
    pub redirect_devices: bool,
    /// Disques : `*` ou liste `C:;D:` ; vide = selon `redirect_drives`.
    pub drives: String,
    pub redirect_usb: bool,

    // --- Programmes ---
    pub alternate_shell: String,
    pub shell_working_dir: String,
    pub remote_app: bool,
    pub remote_app_program: String,
    pub remote_app_cmdline: String,
    pub remote_app_name: String,
    /// Programme local lancé après la connexion (chemin d'un `.exe`).
    pub post_program: String,
    pub post_args: String,
    pub post_delay_ms: u32,

    // --- Expérience ---
    pub connection_type: ConnectionType,
    pub network_autodetect: Tri,
    pub wallpaper: Tri,
    pub font_smoothing: Tri,
    pub desktop_composition: Tri,
    /// Afficher le contenu de la fenêtre pendant le glissement.
    pub window_drag: Tri,
    pub menu_anims: Tri,
    /// Styles visuels.
    pub themes: Tri,
    pub bitmap_cache: Tri,
    pub video_playback: Tri,
    pub auto_reconnect: Tri,
    pub bandwidth_autodetect: Tri,
    pub compression: Tri,

    // --- Authentification ---
    pub auth_level: AuthLevel,
    /// NLA (CredSSP).
    pub nla: Tri,
    /// `/remoteGuard`.
    pub remote_guard: bool,
    /// `/restrictedAdmin`.
    pub restricted_admin: bool,
    pub prompt_on_client: bool,
    /// `/public`.
    pub public_mode: bool,
    pub kdc_proxy: String,

    // --- RD Gateway ---
    pub gateway_usage: GatewayUsage,
    pub gateway_host: String,
    pub gateway_credentials: GatewayCredentials,
    pub gateway_bypass_local: bool,
    pub gateway_same_credentials: bool,

    // --- Avancé ---
    /// Agitateur de souris : bouge la souris de 1 px toutes les
    /// `jiggler_secs` s tant que la fenêtre mstsc est au premier plan.
    pub jiggler: bool,
    pub jiggler_secs: u32,
    pub disable_udp: bool,
    pub server_name: String,
    pub workspace_id: String,
    pub redirection_server_name: Tri,
    pub alternate_address: String,
    pub load_balance_info: String,
}

/// Port de la console Hyper-V (VMConnect).
pub const HYPERV_PORT: u16 = 2179;

impl RdpOptions {
    /// Intervalle effectif de l'agitateur de souris (60 s si non renseigné).
    pub fn jiggler_interval(&self) -> u32 {
        if self.jiggler_secs == 0 {
            60
        } else {
            self.jiggler_secs.max(5)
        }
    }

    /// Lignes `.rdp` ajoutées par les options étendues (rien pour une fiche
    /// laissée « par défaut »). Toute valeur texte passe par `one_line`.
    pub(crate) fn extra_lines(&self) -> Vec<String> {
        let mut w = Writer(Vec::new());
        // Général
        w.flag("enablerdsaadauth", self.azure_ad);
        if self.rdp_type == RdpType::HyperV {
            w.text("pcb", &self.vm_id);
        }
        // Affichage
        w.tri("smart sizing", self.smart_sizing, false);
        match self.desktop_size {
            DesktopSize::Default => {}
            DesktopSize::FitWindow => w.int("dynamic resolution", 1),
            DesktopSize::Custom if self.desktop_width > 0 && self.desktop_height > 0 => {
                w.int("desktopwidth", self.desktop_width);
                w.int("desktopheight", self.desktop_height);
            }
            DesktopSize::Custom => {}
        }
        if (100..=300).contains(&self.desktop_scale) {
            w.int("desktopscalefactor", self.desktop_scale);
        }
        let bpp = match self.color_depth {
            ColorDepth::Default => None,
            ColorDepth::Bpp15 => Some(15),
            ColorDepth::Bpp16 => Some(16),
            ColorDepth::Bpp24 => Some(24),
            ColorDepth::Bpp32 => Some(32),
        };
        w.opt("session bpp", bpp);
        if self.hide_connection_bar {
            w.int("displayconnectionbar", 0);
        }
        w.tri("pinconnectionbar", self.pin_connection_bar, false);
        // Ressources locales
        let audio = match self.audio_mode {
            AudioMode::Default => None,
            AudioMode::Local => Some(0),
            AudioMode::Remote => Some(1),
            AudioMode::Off => Some(2),
        };
        w.opt("audiomode", audio);
        let quality = match self.audio_quality {
            AudioQuality::Default => None,
            AudioQuality::Dynamic => Some(0),
            AudioQuality::Medium => Some(1),
            AudioQuality::High => Some(2),
        };
        w.opt("audioqualitymode", quality);
        w.tri("audiocapturemode", self.audio_capture, false);
        let hook = match self.keyboard_hook {
            KeyboardHook::Default => None,
            KeyboardHook::Local => Some(0),
            KeyboardHook::Remote => Some(1),
            KeyboardHook::FullScreen => Some(2),
        };
        w.opt("keyboardhook", hook);
        w.text("keyboardlayout", &self.keyboard_layout);
        w.tri("redirectprinters", self.redirect_printers, false);
        w.tri("redirectcomports", self.redirect_com_ports, false);
        w.tri("redirectsmartcards", self.redirect_smartcards, false);
        w.tri("redirectlocation", self.redirect_location, false);
        w.tri("redirectwebauthn", self.redirect_webauthn, false);
        if self.redirect_cameras {
            w.text("camerastoredirect", "*");
        }
        if self.redirect_devices {
            w.text("devicestoredirect", "*");
        }
        if !one_line(&self.drives).trim().is_empty() {
            w.text("drivestoredirect", &self.drives);
        } else if self.redirect_drives {
            w.text("drivestoredirect", "*");
        }
        if self.redirect_usb {
            w.text("usbdevicestoredirect", "*");
        }
        // Programmes
        w.text("alternate shell", &self.alternate_shell);
        w.text("shell working directory", &self.shell_working_dir);
        if self.remote_app {
            w.int("remoteapplicationmode", 1);
            w.text("remoteapplicationprogram", &self.remote_app_program);
            w.text("remoteapplicationcmdline", &self.remote_app_cmdline);
            w.text("remoteapplicationname", &self.remote_app_name);
        }
        // Expérience
        let ct = ConnectionType::ALL.iter().position(|c| *c == self.connection_type).filter(|&i| i > 0);
        w.opt("connection type", ct.map(|i| i as u32));
        w.tri("networkautodetect", self.network_autodetect, false);
        w.tri("disable wallpaper", self.wallpaper, true);
        w.tri("allow font smoothing", self.font_smoothing, false);
        w.tri("allow desktop composition", self.desktop_composition, false);
        w.tri("disable full window drag", self.window_drag, true);
        w.tri("disable menu anims", self.menu_anims, true);
        w.tri("disable themes", self.themes, true);
        w.tri("bitmapcachepersistenable", self.bitmap_cache, false);
        w.tri("videoplaybackmode", self.video_playback, false);
        w.tri("autoreconnection enabled", self.auto_reconnect, false);
        w.tri("bandwidthautodetect", self.bandwidth_autodetect, false);
        w.tri("compression", self.compression, false);
        // Authentification
        let level = match self.auth_level {
            AuthLevel::Default => None,
            AuthLevel::Connect => Some(0),
            AuthLevel::Warn => Some(2),
            AuthLevel::DontConnect => Some(1),
        };
        w.opt("authentication level", level);
        w.tri("enablecredsspsupport", self.nla, false);
        w.flag("prompt for credentials on client", self.prompt_on_client);
        w.text("kdcproxyname", &self.kdc_proxy);
        // RD Gateway : « détecter » reprend le réglage par défaut de mstsc (4/0).
        let usage = match self.gateway_usage {
            GatewayUsage::Default => None,
            GatewayUsage::Detect => Some((4, 0)),
            GatewayUsage::Use if self.gateway_bypass_local => Some((2, 1)),
            GatewayUsage::Use => Some((1, 1)),
            GatewayUsage::DontUse => Some((0, 1)),
        };
        if let Some((method, profile)) = usage {
            w.int("gatewayusagemethod", method);
            w.int("gatewayprofileusagemethod", profile);
        }
        w.text("gatewayhostname", &self.gateway_host);
        let source = match self.gateway_credentials {
            GatewayCredentials::Default => None,
            GatewayCredentials::Ask => Some(4),
            GatewayCredentials::Password => Some(0),
            GatewayCredentials::SmartCard => Some(1),
        };
        w.opt("gatewaycredentialssource", source);
        w.flag("promptcredentialonce", self.gateway_same_credentials);
        // Avancé
        w.flag("disableudptransport", self.disable_udp);
        w.text("server name", &self.server_name);
        w.text("workspace id", &self.workspace_id);
        w.tri(tr!("use redirection server name"), self.redirection_server_name, false);
        w.text("alternate full address", &self.alternate_address);
        w.text("loadbalanceinfo", &self.load_balance_info);
        w.0
    }
}

/// Accumulateur de lignes `.rdp`.
struct Writer(Vec<String>);

impl Writer {
    fn int(&mut self, key: &str, v: u32) {
        self.0.push(format!("{key}:i:{v}"));
    }

    fn opt(&mut self, key: &str, v: Option<u32>) {
        if let Some(v) = v {
            self.int(key, v);
        }
    }

    /// `key:i:1` si `on`.
    fn flag(&mut self, key: &str, on: bool) {
        if on {
            self.int(key, 1);
        }
    }

    /// Case à trois états ; `invert` pour les clés « disable … ».
    fn tri(&mut self, key: &str, t: Tri, invert: bool) {
        let v = match t {
            Tri::Default => return,
            Tri::On => !invert,
            Tri::Off => invert,
        };
        self.int(key, u32::from(v));
    }

    /// Valeur texte nettoyée (`one_line`), omise si vide.
    fn text(&mut self, key: &str, v: &str) {
        let v = one_line(v);
        let v = v.trim();
        if !v.is_empty() {
            self.0.push(format!("{key}:s:{v}"));
        }
    }
}

#[cfg(test)]
mod tests;
