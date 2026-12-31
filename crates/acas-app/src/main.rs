//! The AkinoCAS executable: a thin wrapper around the `acas_app` library.

// A GUI-subsystem program on Windows: the app opens no console window (the engine
// worker child keeps its piped stdio, and a panic in it does not hang the app).
#![cfg_attr(windows, windows_subsystem = "windows")]

use acas_app::app::AkinoApp;
use acas_app::args::Cli;
use acas_app::config::ConfigDir;
use acas_app::files::RfdChooser;
use acas_app::fonts::install_fonts;
use eframe::egui;

fn main() -> eframe::Result {
    // The subscriber first, before any branch: the worker and the MCP server log to stderr
    // only, because their stdout is protocol.
    acas_app::logging::init();
    // The command line first: `--version`, `--help`
    // and a bad argument are clap's errors, printed with their exit code; the hidden
    // `--engine-worker` runs the engine worker instead of opening a window.
    let cli = Cli::from_args(std::env::args_os()).unwrap_or_else(|e| e.exit());
    if cli.engine_worker {
        std::process::exit(acas_app::worker::run());
    }
    // `--mcp` serves the MCP server on stdio: windowless when forced with `--headless` or when
    // no display is available, otherwise the window opens below and the server runs on a
    // thread against the window's session.
    let windowed_mcp = cli.mcp && !cli.headless && acas_app::mcp::display_available();
    if cli.mcp && !windowed_mcp {
        std::process::exit(acas_mcp::serve_stdio(cli.file));
    }
    if let Some(expr) = &cli.eval {
        std::process::exit(acas_app::eval::run(expr));
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("AkinoCAS")
            // The placeholder icon for the window and the taskbar.
            .with_icon(acas_app::icon::window_icon()),
        ..Default::default()
    };
    prefer_dx12_on_windows(&mut options);
    let result = eframe::run_native(
        "akinocas",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            let app = AkinoApp::with_worker()?
                .with_system_locale(sys_locale::get_locale().as_deref())
                .with_config(ConfigDir::platform())
                .with_chooser(RfdChooser::default());
            // `akinocas file.acas` opens the file as the app starts;
            // a bare `akinocas` shows the welcome screen instead.
            let app = match cli.file {
                Some(path) => app.with_open(path),
                None => app.with_welcome(),
            };
            // The windowed `--mcp` mode: the server runs on a thread against the window's
            // session; its requests reach the app on a channel, drained by `poll`, also while
            // the window is hidden, and the app pings it on every session change for the update
            // notifications.
            let app = if windowed_mcp {
                let (requests, notify) = acas_app::mcp::spawn_windowed_server(cc.egui_ctx.clone());
                app.with_mcp_requests(requests).with_mcp_notify(notify)
            } else {
                app
            };
            Ok(Box::new(app))
        }),
    );
    // The windowed `--mcp` mode ends with its window; the server thread dies with the process.
    if windowed_mcp {
        std::process::exit(0);
    }
    result
}

/// The default wgpu backend draws a black window in the Windows VM; DX12 works.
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
