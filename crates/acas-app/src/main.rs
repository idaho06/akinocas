//! The AkinoCAS executable: a thin wrapper around the `acas_app` library.

// A GUI-subsystem program on Windows: the app opens no console window (spike S9: the engine
// worker child keeps its piped stdio, and a panic in it does not hang the app).
#![cfg_attr(windows, windows_subsystem = "windows")]

use acas_app::app::AkinoApp;
use acas_app::args::Cli;
use acas_app::config::ConfigDir;
use acas_app::files::RfdChooser;
use acas_app::fonts::install_fonts;
use eframe::egui;

fn main() -> eframe::Result {
    // The command line first (implementation-plan P9.3b; ADR 0031 §8): `--version`, `--help`
    // and a bad argument are clap's errors, printed with their exit code; the hidden
    // `--engine-worker` (P4.4) runs the engine worker instead of opening a window.
    let cli = Cli::from_args(std::env::args_os()).unwrap_or_else(|e| e.exit());
    if cli.engine_worker {
        std::process::exit(acas_app::worker::run());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("AkinoCAS")
            // The placeholder icon for the window and the taskbar (implementation-plan P9.3b).
            .with_icon(acas_app::icon::window_icon()),
        ..Default::default()
    };
    prefer_dx12_on_windows(&mut options);
    eframe::run_native(
        "akinocas",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            let app = AkinoApp::with_worker()?
                .with_config(ConfigDir::platform())
                .with_chooser(RfdChooser::default());
            // P9.3b (ADR 0031 §8): `akinocas file.acas` opens the file on the first frame;
            // ADR 0036: a bare `akinocas` shows the welcome screen instead.
            let app = match cli.file {
                Some(path) => app.with_open(path),
                None => app.with_welcome(),
            };
            Ok(Box::new(app))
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
