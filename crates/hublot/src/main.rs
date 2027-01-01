// Pas de console derrière la fenêtre en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
extern crate hublot_core;

mod accounts_ui;
mod app;
mod awake;
mod backup_ui;
mod bench_ui;
mod broadcast;
mod bulk_ui;
mod bw_ui;
mod capture;
mod certs;
mod chrome;
mod client_ui;
mod clip;
mod closing;
mod copies_ui;
mod cursor;
mod dashboard_ui;
mod demo;
mod diag_ui;
mod discreet;
mod dock;
mod editor;
mod editor_rdp;
mod elevate;
mod former_ui;
mod groups;
mod health_ui;
mod hello_ui;
mod http;
mod hyper_ui;
mod icon_ui;
mod import_ui;
mod jiggler;
mod journal_ui;
mod lang_ui;
mod layout;
#[cfg(test)]
mod layout_audit;
mod line_ui;
mod live_ui;
mod log_ui;
mod logos;
mod netcard;
mod netprofile_ui;
mod netui;
mod notebook_ui;
mod openvpn_ui;
mod palette;
mod perf_ui;
mod quit;
mod rdm_steps;
mod rdm_ui;
mod rdp_embed;
mod regroup_ui;
mod report_ui;
mod restore_ui;
mod resume_ui;
mod scandiff_ui;
mod serial;
mod session;
mod settings_ui;
mod side_rows;
mod sidebar;
mod ssh_ui;
mod sysmon;
mod tabs;
mod term_embed;
mod theme;
mod toast;
mod tools_ui;
mod trace_ui;
mod tray;
mod tunnel_ui;
mod update_ui;
mod vault_ui;
mod veeam_ui;
mod vitals_ui;
mod vnc_ui;
mod vpn_run;
mod vpn_ui;
mod web_embed;
mod welcome;
mod wiki_ui;
mod winlock;
mod wmi;

/// Une fenêtre de fiches n'a pas besoin de la carte graphique dédiée, ni des gros
/// blocs de mémoire que wgpu réserve d'avance pour les jeux.
fn graphics(fast: bool) -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{wgpu, WgpuSetup};
    let mut config = eframe::egui_wgpu::WgpuConfiguration::default();
    if let WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
        setup.power_preference = wgpu::PowerPreference::from_env().unwrap_or(if fast {
            wgpu::PowerPreference::HighPerformance
        } else {
            wgpu::PowerPreference::LowPower
        });
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| {
            let gpu = adapter.get_info();
            hublot_core::applog::info(&format!("Affichage : {} ({:?}, pilote {})", gpu.name, gpu.backend, gpu.driver_info));
            wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..base(adapter) }
        });
    }
    config
}

/// Plus petite fenêtre, en points.
const MIN_SIZE: [f32; 2] = [760.0, 440.0];

fn main() {
    // Avant tout le reste : lancé avec les droits d'administrateur, Hublot n'ouvre ni fenêtre, ni carnet, ni journal.
    if let Some(code) = elevate::entry() {
        std::process::exit(code);
    }
    let args = capture::Args::parse();
    let abrupt = !args.demo && hublot_core::Database::default_path().is_ok_and(|p| log_ui::start(&p));
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png")).expect("icône PNG valide");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Hublot")
            .with_icon(icon)
            .with_inner_size(args.size.unwrap_or([1180.0, 740.0]))
            .with_min_inner_size(MIN_SIZE),
        wgpu_options: graphics(!args.demo && perf_ui::wants_fast_gpu()),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Hublot",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            if let Some(f) = args.scale {
                cc.egui_ctx.set_zoom_factor(f);
            }
            let mut app = app::HublotApp::load(&cc.egui_ctx, args);
            if abrupt {
                app.toasts
                    .warn(tr!("Hublot ne s'est pas fermé normalement la dernière fois : détails dans le menu, « Journal technique »"));
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = &result {
        hublot_core::applog::error(&format!("Fenêtre impossible à ouvrir : {e}"));
        eprintln!("{e}");
    }
    hublot_core::applog::stop();
    update_ui::restart_if_asked();
    quit::now(result.is_err().into())
}
