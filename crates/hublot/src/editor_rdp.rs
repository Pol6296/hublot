//! Sous-onglets RDP de l'éditeur, calqués sur Remote Desktop Manager.
//! « Par défaut » laisse mstsc décider (la propriété n'est pas écrite).
use eframe::egui::{self, RichText};
use hublot_core::rdp_options::*;
use hublot_core::Entry;

use crate::theme;

/// Page affichée sous la fiche dans l'éditeur.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Display,
    LocalResources,
    Programs,
    Experience,
    Authentication,
    Gateway,
    Advanced,
    Description,
    Tags,
    Status,
    Expiry,
    Interface,
}

impl Page {
    pub const RDP: [Page; 8] = [
        Page::General,
        Page::Display,
        Page::LocalResources,
        Page::Programs,
        Page::Experience,
        Page::Authentication,
        Page::Gateway,
        Page::Advanced,
    ];
    pub const COMMON: [Page; 5] = [Page::Description, Page::Tags, Page::Status, Page::Expiry, Page::Interface];

    pub fn label(self) -> &'static str {
        match self {
            Page::General => "Général",
            Page::Display => "Affichage",
            Page::LocalResources => "Ressources locales",
            Page::Programs => "Programmes",
            Page::Experience => "Expérience",
            Page::Authentication => "Authentification",
            Page::Gateway => "RD Gateway",
            Page::Advanced => "Avancé",
            Page::Description => "Description",
            Page::Tags => "Étiquettes",
            Page::Status => "Statut",
            Page::Expiry => "Expiration",
            Page::Interface => "Interface",
        }
    }

    pub fn is_rdp(self) -> bool {
        Page::RDP.contains(&self)
    }
}

/// Grille libellé / contrôle commune à toutes les pages.
pub fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]).min_col_width(230.0).show(ui, add);
}

/// Libellé d'une option ; dans une petite fenêtre il passe à la ligne, pour laisser voir l'option.
fn name(ui: &mut egui::Ui, label: &str) {
    if ui.ctx().content_rect().width() >= 1000.0 {
        ui.label(label);
        return;
    }
    theme::wrapped(ui, |ui| {
        ui.set_max_width(230.0);
        ui.label(label);
    });
}

/// Liste déroulante sur une énumération.
fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, label: &str, v: &mut T, all: &[T], shown: fn(T) -> &'static str) {
    name(ui, label);
    egui::ComboBox::from_id_salt(label).selected_text(shown(*v)).width(300.0).show_ui(ui, |ui| {
        for x in all {
            ui.selectable_value(v, *x, shown(*x));
        }
    });
    ui.end_row();
}

fn tri(ui: &mut egui::Ui, label: &str, v: &mut Tri) {
    name(ui, label);
    ui.horizontal(|ui| {
        for t in Tri::ALL {
            ui.selectable_value(v, *t, t.label());
        }
    });
    ui.end_row();
}

fn check(ui: &mut egui::Ui, label: &str, v: &mut bool) {
    ui.label("");
    theme::wrapped(ui, |ui| _ = ui.checkbox(v, label));
    ui.end_row();
}

fn text(ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str) {
    name(ui, label);
    ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(ui.available_width().min(300.0)));
    ui.end_row();
}

fn note(ui: &mut egui::Ui, s: &str) {
    let p = theme::palette(ui.ctx());
    ui.label(RichText::new(s).small().color(p.muted));
}

/// Résolutions proposées dans « Taille du bureau ».
const SIZES: [(u32, u32); 9] =
    [(1024, 768), (1280, 720), (1280, 1024), (1366, 768), (1440, 900), (1600, 900), (1920, 1080), (2560, 1440), (3840, 2160)];

const ZOOMS: [u32; 8] = [0, 100, 125, 150, 175, 200, 250, 300];

/// Affiche une page RDP ; ne fait rien pour les pages communes.
pub fn page_ui(ui: &mut egui::Ui, page: Page, e: &mut Entry) {
    let r = &mut e.rdp;
    match page {
        Page::General => {
            grid(ui, "rdp-general", |ui| {
                check(ui, "Hôte Azure AD / Entra ID", &mut r.azure_ad);
                combo(ui, "Type RDP", &mut r.rdp_type, RdpType::ALL, RdpType::label);
                if r.rdp_type == RdpType::HyperV {
                    text(ui, "ID de la machine virtuelle", &mut r.vm_id, "GUID de la VM");
                }
                check(ui, "Ouvrir la console (mode Admin)", &mut r.admin_session);
            });
            if r.rdp_type == RdpType::HyperV {
                note(ui, &format!("Console Hyper-V : connexion sur le port {HYPERV_PORT} de l'hôte Hyper-V."));
            }
            note(ui, "Hublot ouvre toujours la session dans la fenêtre de mstsc.");
        }
        Page::Display => grid(ui, "rdp-display", |ui| {
            tri(ui, "Mode de calibrage d'écran (smart sizing)", &mut r.smart_sizing);
            size_combo(ui, r);
            if r.desktop_size == DesktopSize::Custom {
                ui.label("Largeur × hauteur");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut r.desktop_width).range(200..=8192));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut r.desktop_height).range(200..=8192));
                });
                ui.end_row();
            }
            check(ui, "Utiliser tous les écrans (multi-écran)", &mut r.multimon);
            ui.label("Zoom");
            let zoom_label = |z: u32| if z == 0 { "Par défaut".to_string() } else { format!("{z} %") };
            egui::ComboBox::from_id_salt("rdp-zoom").selected_text(zoom_label(r.desktop_scale)).width(300.0).show_ui(ui, |ui| {
                for z in ZOOMS {
                    ui.selectable_value(&mut r.desktop_scale, z, zoom_label(z));
                }
            });
            ui.end_row();
            combo(ui, "Profondeur de couleur", &mut r.color_depth, ColorDepth::ALL, ColorDepth::label);
            check(ui, "Désactiver la barre de connexion en plein écran", &mut r.hide_connection_bar);
            tri(ui, "Épingler la barre de connexion", &mut r.pin_connection_bar);
        }),
        Page::LocalResources => grid(ui, "rdp-local", |ui| {
            combo(ui, "Son", &mut r.audio_mode, AudioMode::ALL, AudioMode::label);
            combo(ui, "Qualité audio", &mut r.audio_quality, AudioQuality::ALL, AudioQuality::label);
            tri(ui, "Enregistrement audio à distance", &mut r.audio_capture);
            combo(ui, "Combinaisons de touches Windows", &mut r.keyboard_hook, KeyboardHook::ALL, KeyboardHook::label);
            text(ui, "Disposition du clavier", &mut r.keyboard_layout, "ex. 0000040C ; vide = par défaut");
            check(ui, "Presse-papiers", &mut r.redirect_clipboard);
            tri(ui, "Imprimantes", &mut r.redirect_printers);
            tri(ui, "Ports série", &mut r.redirect_com_ports);
            tri(ui, "Cartes à puce", &mut r.redirect_smartcards);
            tri(ui, "Emplacement", &mut r.redirect_location);
            tri(ui, "WebAuthn (Windows Hello, clés de sécurité)", &mut r.redirect_webauthn);
            check(ui, "Caméras", &mut r.redirect_cameras);
            check(ui, "Autres périphériques Plug-and-Play", &mut r.redirect_devices);
            check(ui, "Lecteurs locaux", &mut r.redirect_drives);
            text(ui, "Disques", &mut r.drives, "* = tous, ou C:;D: ; vide = selon la case");
            check(ui, "Périphériques USB RemoteFX", &mut r.redirect_usb);
        }),
        Page::Programs => {
            grid(ui, "rdp-programs", |ui| {
                text(ui, "Shell alternatif", &mut r.alternate_shell, "C:\\outils\\menu.exe");
                text(ui, "Dossier de démarrage", &mut r.shell_working_dir, "");
                check(ui, "RemoteApp", &mut r.remote_app);
                if r.remote_app {
                    text(ui, "Programme", &mut r.remote_app_program, "||alias ou chemin");
                    text(ui, "Paramètres", &mut r.remote_app_cmdline, "");
                    text(ui, "Nom affiché", &mut r.remote_app_name, "");
                }
                ui.label("Exécuter un programme local après la connexion");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut r.post_program)
                            .hint_text("C:\\…\\programme.exe")
                            .desired_width((ui.available_width() - 120.0).clamp(120.0, 300.0)),
                    );
                    if ui.button("Parcourir…").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Programme", &["exe"]).pick_file() {
                            r.post_program = path.display().to_string();
                        }
                    }
                });
                ui.end_row();
                text(ui, "Arguments", &mut r.post_args, "/k \"C:\\Mes documents\"");
                ui.label("Délai");
                ui.add(egui::DragValue::new(&mut r.post_delay_ms).range(0..=600_000).suffix(" ms"));
                ui.end_row();
            });
            note(ui, "Le programme local est lancé directement, sans invite de commandes : seul un .exe est accepté.");
        }
        Page::Experience => grid(ui, "rdp-experience", |ui| {
            combo(ui, "Performance (type de connexion)", &mut r.connection_type, ConnectionType::ALL, ConnectionType::label);
            tri(ui, "Détecter automatiquement la qualité du réseau", &mut r.network_autodetect);
            tri(ui, "Arrière-plan du Bureau", &mut r.wallpaper);
            tri(ui, "Lissage des polices", &mut r.font_smoothing);
            tri(ui, "Composition du bureau", &mut r.desktop_composition);
            tri(ui, "Afficher le contenu de la fenêtre pendant le glissement", &mut r.window_drag);
            tri(ui, "Animation des menus et des fenêtres", &mut r.menu_anims);
            tri(ui, "Styles visuels", &mut r.themes);
            tri(ui, "Mise en cache persistante des bitmaps", &mut r.bitmap_cache);
            tri(ui, "Rediriger la lecture vidéo", &mut r.video_playback);
            tri(ui, "Rétablir la connexion si elle est interrompue", &mut r.auto_reconnect);
            tri(ui, "Détecter la bande passante", &mut r.bandwidth_autodetect);
            tri(ui, "Compression", &mut r.compression);
        }),
        Page::Authentication => {
            grid(ui, "rdp-auth", |ui| {
                combo(ui, "Si l'authentification du serveur échoue", &mut r.auth_level, AuthLevel::ALL, AuthLevel::label);
                tri(ui, "Authentification au niveau du réseau (NLA / CredSSP)", &mut r.nla);
                check(ui, "Authentification unique Azure AD / Entra ID", &mut r.azure_ad);
                check(ui, "Protection des identifiants à distance (Remote Credential Guard)", &mut r.remote_guard);
                check(ui, "Mode administration restreint", &mut r.restricted_admin);
                check(ui, "Demander les identifiants sur le client", &mut r.prompt_on_client);
                check(ui, "Mode public (aucune donnée mise en cache)", &mut r.public_mode);
                text(ui, "URL du serveur KDC", &mut r.kdc_proxy, "kdc.domaine.lan");
            });
            note(ui, "TLS, SSPI et cartes à puce émulées suivent la politique de Windows.");
        }
        Page::Gateway => {
            grid(ui, "rdp-gateway", |ui| {
                combo(ui, "Paramètres de la passerelle", &mut r.gateway_usage, GatewayUsage::ALL, GatewayUsage::label);
                text(ui, "Hôte", &mut r.gateway_host, "passerelle.domaine.lan");
                combo(ui, "Mode de connexion", &mut r.gateway_credentials, GatewayCredentials::ALL, GatewayCredentials::label);
                check(ui, "Contourner pour les adresses locales", &mut r.gateway_bypass_local);
                check(ui, "Utiliser mes identifiants de passerelle pour l'ordinateur distant", &mut r.gateway_same_credentials);
            });
            note(ui, "Le jeton d'accès de la passerelle n'est pas repris : il ne doit jamais être écrit sur disque.");
        }
        Page::Advanced => grid(ui, "rdp-advanced", |ui| {
            check(ui, "Agitateur de souris", &mut r.jiggler);
            if r.jiggler {
                ui.label("Intervalle");
                if r.jiggler_secs == 0 {
                    r.jiggler_secs = r.jiggler_interval();
                }
                ui.add(egui::DragValue::new(&mut r.jiggler_secs).range(5..=3600).suffix(" s"));
                ui.end_row();
            }
            check(ui, "Désactiver le transport UDP", &mut r.disable_udp);
            text(ui, "Nom du serveur", &mut r.server_name, "");
            text(ui, "ID d'espace de travail", &mut r.workspace_id, "");
            tri(ui, "Utiliser le nom du serveur de redirection", &mut r.redirection_server_name);
            text(ui, "Autre adresse complète", &mut r.alternate_address, "");
            text(ui, "Info d'équilibrage de charge", &mut r.load_balance_info, "");
        }),
        _ => {}
    }
}

/// « Taille du bureau » façon RDM : plein écran, fenêtre ajustée, résolutions
/// courantes ou personnalisée.
fn size_combo(ui: &mut egui::Ui, r: &mut RdpOptions) {
    let current = if r.fullscreen {
        "Plein écran".to_string()
    } else {
        match r.desktop_size {
            DesktopSize::Default => "Par défaut".into(),
            DesktopSize::FitWindow => "Ajuster à la fenêtre".into(),
            DesktopSize::Custom if SIZES.contains(&(r.desktop_width, r.desktop_height)) => {
                format!("{} × {}", r.desktop_width, r.desktop_height)
            }
            DesktopSize::Custom => "Personnalisée".into(),
        }
    };
    let custom_default = (r.desktop_width == 0 || r.desktop_height == 0).then_some((1280, 800));
    ui.label("Taille du bureau");
    egui::ComboBox::from_id_salt("rdp-size").selected_text(current).width(300.0).show_ui(ui, |ui| {
        let mut set = |ui: &mut egui::Ui, label: &str, full: bool, size: DesktopSize, wh: Option<(u32, u32)>| {
            if ui.selectable_label(false, label).clicked() {
                r.fullscreen = full;
                r.desktop_size = size;
                if let Some((w, h)) = wh {
                    r.desktop_width = w;
                    r.desktop_height = h;
                }
            }
        };
        set(ui, "Par défaut", false, DesktopSize::Default, None);
        set(ui, "Plein écran", true, DesktopSize::Default, None);
        set(ui, "Ajuster à la fenêtre", false, DesktopSize::FitWindow, None);
        for (w, h) in SIZES {
            set(ui, &format!("{w} × {h}"), false, DesktopSize::Custom, Some((w, h)));
        }
        set(ui, "Personnalisée", false, DesktopSize::Custom, custom_default);
    });
    ui.end_row();
}
