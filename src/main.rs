#![windows_subsystem = "windows"]

mod chip;
mod elevation;
mod inventory;
mod model;
mod ui;
mod updates;

use eframe::egui;

fn main() {
    let mut args = std::env::args_os().skip(1);
    if let Some(mode) = args.next() {
        if mode == "--install"
            && let (Some(id), Some(revision), None) = (args.next(), args.next(), args.next())
            && let (Some(id), Some(revision)) =
                (id.to_str(), revision.to_str().and_then(|s| s.parse().ok()))
        {
            std::process::exit(elevation::worker(id, revision));
        }
        std::process::exit(2);
    }
    let icon = egui::IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 64,
        height: 64,
    };
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080., 760.])
            .with_min_inner_size([760., 510.])
            .with_icon(icon),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
        setup.power_preference = wgpu::PowerPreference::LowPower;
    }
    if eframe::run_native(
        "DriverDeck",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))),
    )
    .is_err()
    {
        elevation::alert(
            "DriverDeck could not open its window. Check that Windows has DirectX 12 support.",
        );
    }
}
