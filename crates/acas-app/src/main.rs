//! The AkinoCAS executable: a thin wrapper around the `acas_app` library.

use acas_app::app::AkinoApp;
use acas_app::config::ConfigDir;
use acas_app::files::RfdChooser;
use acas_app::fonts::install_fonts;
use eframe::egui;

fn main() -> eframe::Result {
    if acas_app::worker::requested(std::env::args()) {
        std::process::exit(acas_app::worker::run());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("AkinoCAS"),
        ..Default::default()
    };
    prefer_dx12_on_windows(&mut options);
    eframe::run_native(
        "akinocas",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(
                AkinoApp::with_worker()?
                    .with_config(ConfigDir::platform())
                    .with_chooser(RfdChooser::default()),
            ))
        }),
    )
}

/// ADR 0017 §9: the default wgpu backend draws a black window in the Windows VM; DX12 works.
/// `WGPU_BACKEND` still overrides it.
fn prefer_dx12_on_windows(options: &mut eframe::NativeOptions) {
    if cfg!(windows)
        && std::env::var_os("WGPU_BACKEND").is_none()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(create_new) =
            &mut options.wgpu_options.wgpu_setup
    {
        create_new.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
    }
}
