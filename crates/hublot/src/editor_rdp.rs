//! Sous-onglets RDP de l'éditeur, calqués sur Remote Desktop Manager.
//! « Par défaut » laisse mstsc décider (la propriété n'est pas écrite).
use eframe::egui::{self, RichText};
use hublot_core::bulk::RdpField;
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
            Page::General => tr!("Général"),
            Page::Display => tr!("Affichage"),
            Page::LocalResources => tr!("Ressources locales"),
            Page::Programs => tr!("Programmes"),
            Page::Experience => tr!("Expérience"),
            Page::Authentication => tr!("Authentification"),
            Page::Gateway => "RD Gateway",
            Page::Advanced => tr!("Avancé"),
            Page::Description => tr!("Description"),
            Page::Tags => tr!("Étiquettes"),
            Page::Status => tr!("Statut"),
            Page::Expiry => tr!("Expiration"),
            Page::Interface => tr!("Interface"),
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
                check(ui, tr!("Hôte Azure AD / Entra ID"), &mut r.azure_ad);
                combo(ui, tr!("Type RDP"), &mut r.rdp_type, RdpType::ALL, RdpType::label);
                if r.rdp_type == RdpType::HyperV {
                    text(ui, tr!("ID de la machine virtuelle"), &mut r.vm_id, tr!("GUID de la VM"));
                }
                check(ui, tr!("Ouvrir la console (mode Admin)"), &mut r.admin_session);
            });
            if r.rdp_type == RdpType::HyperV {
                note(ui, &tr!("Console Hyper-V : connexion sur le port {HYPERV_PORT} de l'hôte Hyper-V.", HYPERV_PORT = HYPERV_PORT));
            }
            note(ui, tr!("Hublot ouvre toujours la session dans la fenêtre de mstsc."));
        }
        Page::Display => grid(ui, "rdp-display", |ui| {
            tri(ui, tr!("Mode de calibrage d'écran (smart sizing)"), &mut r.smart_sizing);
            ui.label(tr!("Taille du bureau"));
            size_combo(ui, r, 300.0);
            ui.end_row();
            if r.desktop_size == DesktopSize::Custom {
                ui.label(tr!("Largeur × hauteur"));
                custom_size(ui, r);
                ui.end_row();
            }
            check(ui, tr!("Utiliser tous les écrans (multi-écran)"), &mut r.multimon);
            ui.label(tr!("Zoom"));
            egui::ComboBox::from_id_salt("rdp-zoom").selected_text(zoom_label(r.desktop_scale)).width(300.0).show_ui(ui, |ui| {
                for z in ZOOMS {
                    ui.selectable_value(&mut r.desktop_scale, z, zoom_label(z));
                }
            });
            ui.end_row();
            combo(ui, tr!("Profondeur de couleur"), &mut r.color_depth, ColorDepth::ALL, ColorDepth::label);
            check(ui, tr!("Désactiver la barre de connexion en plein écran"), &mut r.hide_connection_bar);
            tri(ui, tr!("Épingler la barre de connexion"), &mut r.pin_connection_bar);
        }),
        Page::LocalResources => grid(ui, "rdp-local", |ui| {
            combo(ui, tr!("Son"), &mut r.audio_mode, AudioMode::ALL, AudioMode::label);
            combo(ui, tr!("Qualité audio"), &mut r.audio_quality, AudioQuality::ALL, AudioQuality::label);
            tri(ui, tr!("Enregistrement audio à distance"), &mut r.audio_capture);
            combo(ui, tr!("Combinaisons de touches Windows"), &mut r.keyboard_hook, KeyboardHook::ALL, KeyboardHook::label);
            text(ui, tr!("Disposition du clavier"), &mut r.keyboard_layout, tr!("ex. 0000040C ; vide = par défaut"));
            check(ui, tr!("Presse-papiers"), &mut r.redirect_clipboard);
            tri(ui, tr!("Imprimantes"), &mut r.redirect_printers);
            tri(ui, tr!("Ports série"), &mut r.redirect_com_ports);
            tri(ui, tr!("Cartes à puce"), &mut r.redirect_smartcards);
            tri(ui, tr!("Emplacement"), &mut r.redirect_location);
            tri(ui, tr!("WebAuthn (Windows Hello, clés de sécurité)"), &mut r.redirect_webauthn);
            check(ui, tr!("Caméras"), &mut r.redirect_cameras);
            check(ui, tr!("Autres périphériques Plug-and-Play"), &mut r.redirect_devices);
            check(ui, tr!("Lecteurs locaux"), &mut r.redirect_drives);
            text(ui, tr!("Disques"), &mut r.drives, tr!("* = tous, ou C:;D: ; vide = selon la case"));
            check(ui, tr!("Périphériques USB RemoteFX"), &mut r.redirect_usb);
        }),
        Page::Programs => {
            grid(ui, "rdp-programs", |ui| {
                text(ui, tr!("Shell alternatif"), &mut r.alternate_shell, "C:\\outils\\menu.exe");
                text(ui, tr!("Dossier de démarrage"), &mut r.shell_working_dir, "");
                check(ui, "RemoteApp", &mut r.remote_app);
                if r.remote_app {
                    text(ui, tr!("Programme"), &mut r.remote_app_program, tr!("||alias ou chemin"));
                    text(ui, tr!("Paramètres"), &mut r.remote_app_cmdline, "");
                    text(ui, tr!("Nom affiché"), &mut r.remote_app_name, "");
                }
                ui.label(tr!("Exécuter un programme local après la connexion"));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut r.post_program)
                            .hint_text(tr!("C:\\…\\programme.exe"))
                            .desired_width((ui.available_width() - 120.0).clamp(120.0, 300.0)),
                    );
                    if ui.button(tr!("Parcourir…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter(tr!("Programme"), &["exe"]).pick_file() {
                            r.post_program = path.display().to_string();
                        }
                    }
                });
                ui.end_row();
                text(ui, tr!("Arguments"), &mut r.post_args, "/k \"C:\\Mes documents\"");
                ui.label(tr!("Délai"));
                ui.add(egui::DragValue::new(&mut r.post_delay_ms).range(0..=600_000).suffix(" ms"));
                ui.end_row();
            });
            note(ui, tr!("Le programme local est lancé directement, sans invite de commandes : seul un .exe est accepté."));
        }
        Page::Experience => grid(ui, "rdp-experience", |ui| {
            combo(ui, tr!("Performance (type de connexion)"), &mut r.connection_type, ConnectionType::ALL, ConnectionType::label);
            tri(ui, tr!("Détecter automatiquement la qualité du réseau"), &mut r.network_autodetect);
            tri(ui, tr!("Arrière-plan du Bureau"), &mut r.wallpaper);
            tri(ui, tr!("Lissage des polices"), &mut r.font_smoothing);
            tri(ui, tr!("Composition du bureau"), &mut r.desktop_composition);
            tri(ui, tr!("Afficher le contenu de la fenêtre pendant le glissement"), &mut r.window_drag);
            tri(ui, tr!("Animation des menus et des fenêtres"), &mut r.menu_anims);
            tri(ui, tr!("Styles visuels"), &mut r.themes);
            tri(ui, tr!("Mise en cache persistante des bitmaps"), &mut r.bitmap_cache);
            tri(ui, tr!("Rediriger la lecture vidéo"), &mut r.video_playback);
            tri(ui, tr!("Rétablir la connexion si elle est interrompue"), &mut r.auto_reconnect);
            tri(ui, tr!("Détecter la bande passante"), &mut r.bandwidth_autodetect);
            tri(ui, tr!("Compression"), &mut r.compression);
        }),
        Page::Authentication => {
            grid(ui, "rdp-auth", |ui| {
                combo(ui, tr!("Si l'authentification du serveur échoue"), &mut r.auth_level, AuthLevel::ALL, AuthLevel::label);
                tri(ui, tr!("Authentification au niveau du réseau (NLA / CredSSP)"), &mut r.nla);
                check(ui, tr!("Authentification unique Azure AD / Entra ID"), &mut r.azure_ad);
                check(ui, tr!("Protection des identifiants à distance (Remote Credential Guard)"), &mut r.remote_guard);
                check(ui, tr!("Mode administration restreint"), &mut r.restricted_admin);
                check(ui, tr!("Demander les identifiants sur le client"), &mut r.prompt_on_client);
                check(ui, tr!("Mode public (aucune donnée mise en cache)"), &mut r.public_mode);
                text(ui, tr!("URL du serveur KDC"), &mut r.kdc_proxy, "kdc.domaine.lan");
            });
            note(ui, tr!("TLS, SSPI et cartes à puce émulées suivent la politique de Windows."));
        }
        Page::Gateway => {
            grid(ui, "rdp-gateway", |ui| {
                combo(ui, tr!("Paramètres de la passerelle"), &mut r.gateway_usage, GatewayUsage::ALL, GatewayUsage::label);
                text(ui, tr!("Hôte"), &mut r.gateway_host, "passerelle.domaine.lan");
                combo(ui, tr!("Mode de connexion"), &mut r.gateway_credentials, GatewayCredentials::ALL, GatewayCredentials::label);
                check(ui, tr!("Contourner pour les adresses locales"), &mut r.gateway_bypass_local);
                check(ui, tr!("Utiliser mes identifiants de passerelle pour l'ordinateur distant"), &mut r.gateway_same_credentials);
            });
            note(ui, tr!("Le jeton d'accès de la passerelle n'est pas repris : il ne doit jamais être écrit sur disque."));
        }
        Page::Advanced => grid(ui, "rdp-advanced", |ui| {
            check(ui, tr!("Agitateur de souris"), &mut r.jiggler);
            if r.jiggler {
                ui.label(tr!("Intervalle"));
                if r.jiggler_secs == 0 {
                    r.jiggler_secs = r.jiggler_interval();
                }
                ui.add(egui::DragValue::new(&mut r.jiggler_secs).range(5..=3600).suffix(" s"));
                ui.end_row();
            }
            check(ui, tr!("Désactiver le transport UDP"), &mut r.disable_udp);
            text(ui, tr!("Nom du serveur"), &mut r.server_name, "");
            text(ui, tr!("ID d'espace de travail"), &mut r.workspace_id, "");
            tri(ui, tr!("Utiliser le nom du serveur de redirection"), &mut r.redirection_server_name);
            text(ui, tr!("Autre adresse complète"), &mut r.alternate_address, "");
            text(ui, tr!("Info d'équilibrage de charge"), &mut r.load_balance_info, "");
        }),
        _ => {}
    }
}

/// « Taille du bureau » façon RDM : plein écran, fenêtre ajustée, résolutions
/// courantes ou personnalisée.
fn size_combo(ui: &mut egui::Ui, r: &mut RdpOptions, width: f32) {
    let current = if r.fullscreen {
        tr!("Plein écran").to_string()
    } else {
        match r.desktop_size {
            DesktopSize::Default => tr!("Par défaut").into(),
            DesktopSize::FitWindow => tr!("Ajuster à la fenêtre").into(),
            DesktopSize::Custom if SIZES.contains(&(r.desktop_width, r.desktop_height)) => {
                format!("{} × {}", r.desktop_width, r.desktop_height)
            }
            DesktopSize::Custom => tr!("Personnalisée").into(),
        }
    };
    let custom_default = (r.desktop_width == 0 || r.desktop_height == 0).then_some((1280, 800));
    egui::ComboBox::from_id_salt("rdp-size").selected_text(current).width(width).truncate().show_ui(ui, |ui| {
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
        set(ui, tr!("Par défaut"), false, DesktopSize::Default, None);
        set(ui, tr!("Plein écran"), true, DesktopSize::Default, None);
        set(ui, tr!("Ajuster à la fenêtre"), false, DesktopSize::FitWindow, None);
        for (w, h) in SIZES {
            set(ui, &format!("{w} × {h}"), false, DesktopSize::Custom, Some((w, h)));
        }
        set(ui, tr!("Personnalisée"), false, DesktopSize::Custom, custom_default);
    });
}

fn custom_size(ui: &mut egui::Ui, r: &mut RdpOptions) {
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut r.desktop_width).range(200..=8192));
        ui.label("×");
        ui.add(egui::DragValue::new(&mut r.desktop_height).range(200..=8192));
    });
}

fn zoom_label(z: u32) -> String {
    if z == 0 {
        tr!("Par défaut").to_string()
    } else {
        format!("{z} %")
    }
}

/// Une seule option, sans son libellé (modification de plusieurs fiches).
pub fn field_ui(ui: &mut egui::Ui, field: RdpField, r: &mut RdpOptions, width: f32) {
    fn pick<T: Copy + PartialEq>(ui: &mut egui::Ui, width: f32, v: &mut T, all: &[T], shown: fn(T) -> &'static str) {
        egui::ComboBox::from_id_salt("option").selected_text(shown(*v)).width(width).truncate().show_ui(ui, |ui| {
            for x in all {
                ui.selectable_value(v, *x, shown(*x));
            }
        });
    }
    let tri = |ui: &mut egui::Ui, v: &mut Tri| pick(ui, width, v, Tri::ALL, Tri::label);
    let check = |ui: &mut egui::Ui, v: &mut bool| {
        ui.horizontal(|ui| {
            ui.selectable_value(v, true, tr!("Oui"));
            ui.selectable_value(v, false, tr!("Non"));
        });
    };
    let text =
        |ui: &mut egui::Ui, v: &mut String, hint: &str| _ = ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(width));
    match field {
        RdpField::SmartSizing => tri(ui, &mut r.smart_sizing),
        RdpField::Size => {
            _ = ui.vertical(|ui| {
                size_combo(ui, r, width);
                if r.desktop_size == DesktopSize::Custom && !r.fullscreen {
                    custom_size(ui, r);
                }
            })
        }
        RdpField::Multimon => check(ui, &mut r.multimon),
        RdpField::Zoom => {
            _ = egui::ComboBox::from_id_salt("zoom").selected_text(zoom_label(r.desktop_scale)).width(width).show_ui(ui, |ui| {
                for z in ZOOMS {
                    ui.selectable_value(&mut r.desktop_scale, z, zoom_label(z));
                }
            })
        }
        RdpField::ColorDepth => pick(ui, width, &mut r.color_depth, ColorDepth::ALL, ColorDepth::label),
        RdpField::HideBar => check(ui, &mut r.hide_connection_bar),
        RdpField::PinBar => tri(ui, &mut r.pin_connection_bar),
        RdpField::Audio => pick(ui, width, &mut r.audio_mode, AudioMode::ALL, AudioMode::label),
        RdpField::AudioQuality => pick(ui, width, &mut r.audio_quality, AudioQuality::ALL, AudioQuality::label),
        RdpField::AudioCapture => tri(ui, &mut r.audio_capture),
        RdpField::KeyboardHook => pick(ui, width, &mut r.keyboard_hook, KeyboardHook::ALL, KeyboardHook::label),
        RdpField::KeyboardLayout => text(ui, &mut r.keyboard_layout, tr!("ex. 0000040C ; vide = par défaut")),
        RdpField::Clipboard => check(ui, &mut r.redirect_clipboard),
        RdpField::Printers => tri(ui, &mut r.redirect_printers),
        RdpField::ComPorts => tri(ui, &mut r.redirect_com_ports),
        RdpField::SmartCards => tri(ui, &mut r.redirect_smartcards),
        RdpField::Location => tri(ui, &mut r.redirect_location),
        RdpField::WebAuthn => tri(ui, &mut r.redirect_webauthn),
        RdpField::Cameras => check(ui, &mut r.redirect_cameras),
        RdpField::Devices => check(ui, &mut r.redirect_devices),
        RdpField::Drives => check(ui, &mut r.redirect_drives),
        RdpField::DriveList => text(ui, &mut r.drives, tr!("* = tous, ou C:;D: ; vide = selon la case")),
        RdpField::Usb => check(ui, &mut r.redirect_usb),
    }
}
