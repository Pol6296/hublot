// Pas de console derrière la fenêtre en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backup_ui;
mod bench_ui;
mod bw_ui;
mod capture;
mod chrome;
mod demo;
mod dock;
mod editor;
mod editor_rdp;
mod icon_ui;
mod import_ui;
mod jiggler;
mod layout;
mod netui;
mod palette;
mod rdm_ui;
mod rdp_embed;
mod session;
mod sidebar;
mod ssh_ui;
mod sysmon;
mod tabs;
mod term_embed;
mod theme;
mod toast;
mod tools_ui;
mod vault_ui;
mod vnc_ui;
mod web_embed;

fn main() -> eframe::Result<()> {
    let args = capture::Args::parse();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png")).expect("icône PNG valide");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Hublot")
            .with_icon(icon)
            .with_inner_size(args.size.unwrap_or([1180.0, 740.0]))
            .with_min_inner_size([760.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Hublot",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            if let Some(f) = args.scale {
                cc.egui_ctx.set_zoom_factor(f);
            }
            Ok(Box::new(app::HublotApp::load(&cc.egui_ctx, args)))
        }),
    )
}
