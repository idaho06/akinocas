//! Spike S3 window: `just spike s3-render`.

use eframe::egui;

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_title("S3 — math renderer comparison"),
        ..Default::default()
    };
    prefer_dx12_on_windows(&mut options);
    eframe::run_native("s3-render", options, Box::new(|_cc| Ok(Box::new(Empty))))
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

struct Empty;

impl eframe::App for Empty {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.label("S3 skeleton: the comparison window comes in S3.6.");
    }
}
