//! Spike S3 window: `just spike s3-render`.
//!
//! `--timing [N]`: no window; times `formulary_list`/`latex_list` over the whole corpus with
//! every font (N iterations per formula and renderer, default 200).
//! `--geometry`: no window; prints whether highlights move glyphs and whether the extra `<mrow>`s
//! change spacing (`src/probe.rs`).

use eframe::egui;
use s3_render::FONTS;
use s3_render::corpus::CORPUS;
use s3_render::latex::latex_list;
use s3_render::layout::formulary_list;

/// Em size of all timed layouts.
const SIZE: f32 = 20.0;
/// Untimed calls before the timed loop, per formula and renderer.
const WARMUP: usize = 10;
/// Default iterations of `--timing`.
const DEFAULT_ITERATIONS: usize = 200;
/// Pass mark: a formula must lay out in under 2 ms = 2000 µs.
const PASS_MARK_US: f64 = 2000.0;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--timing") {
        let iterations = args
            .get(2)
            .and_then(|a| a.parse::<usize>().ok())
            .unwrap_or(DEFAULT_ITERATIONS);
        run_timing(iterations);
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--geometry") {
        if let Err(e) = s3_render::probe::run() {
            eprintln!("geometry probe failed: {e}");
        }
        return Ok(());
    }
    run_window()
}

fn run_window() -> eframe::Result {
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

// ---- --timing --------------------------------------------------------------------------------

/// One corpus formula with its inputs prepared outside the timed loop.
struct Prepared {
    name: &'static str,
    mathml_doc: String,
    latex: String,
}

/// One formula's timing row: mean/max over the timed iterations, per renderer, in µs.
struct Row {
    name: &'static str,
    fm_mean: f64,
    fm_max: f64,
    lx_mean: f64,
    lx_max: f64,
}

fn run_timing(iterations: usize) {
    if cfg!(debug_assertions) {
        println!("DEBUG build — numbers not meaningful");
    } else {
        println!("release build");
    }
    println!(
        "{iterations} timed iterations per formula and renderer ({WARMUP} warmup), size {SIZE}, pass mark {PASS_MARK_US:.0} µs per formula"
    );
    for (font_ix, (font_name, bytes)) in FONTS.into_iter().enumerate() {
        let fm = formulary::MathFont::new(bytes, 0).expect(font_name);
        let lx = latex_rust::MathFont::from_bytes(bytes).expect(font_name);
        let prepared: Vec<Prepared> = CORPUS
            .iter()
            .map(|f| Prepared {
                name: f.name,
                mathml_doc: f.mathml_doc(),
                latex: f.latex().expect(f.name),
            })
            .collect();
        let rows: Vec<Row> = prepared
            .iter()
            .map(|p| {
                let fm_us = time_us(iterations, || formulary_list(&fm, &p.mathml_doc, SIZE));
                let lx_us = time_us(iterations, || latex_list(&lx, &p.latex, SIZE));
                Row {
                    name: p.name,
                    fm_mean: mean(&fm_us),
                    fm_max: max(&fm_us),
                    lx_mean: mean(&lx_us),
                    lx_max: max(&lx_us),
                }
            })
            .collect();
        if font_ix == 0 {
            print_table(&rows);
        }
        print_summary(font_name, &rows);
    }
}

/// `n` individually timed calls of `call`, each result kept alive through `black_box`; returns
/// every call's duration in µs, after `WARMUP` untimed warmup calls.
fn time_us<T>(n: usize, mut call: impl FnMut() -> T) -> Vec<f64> {
    for _ in 0..WARMUP {
        std::hint::black_box(call());
    }
    (0..n)
        .map(|_| {
            let start = std::time::Instant::now();
            std::hint::black_box(call());
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect()
}

fn mean(us: &[f64]) -> f64 {
    if us.is_empty() {
        0.0
    } else {
        us.iter().sum::<f64>() / us.len() as f64
    }
}

fn max(us: &[f64]) -> f64 {
    us.iter().copied().fold(0.0, f64::max)
}

/// The per-formula table, printed for the first font only.
fn print_table(rows: &[Row]) {
    println!(
        "{:<28} {:>18} {:>16} {:>18} {:>16}",
        "formula",
        "formulary mean µs",
        "formulary max µs",
        "latex-rust mean µs",
        "latex-rust max µs"
    );
    for r in rows {
        println!(
            "{:<28} {:>18.1} {:>16.1} {:>18.1} {:>16.1}",
            r.name, r.fm_mean, r.fm_max, r.lx_mean, r.lx_max
        );
    }
}

/// The one-line per-font summary: both renderers' mean over formulas, worst formula mean, and
/// how many formulas miss the 2 ms pass mark.
fn print_summary(font_name: &str, rows: &[Row]) {
    let fm = renderer_summary(rows, |r| r.fm_mean);
    let lx = renderer_summary(rows, |r| r.lx_mean);
    println!("{font_name}: formulary {fm} | latex-rust {lx}");
}

/// `mean …, worst … (formula), N over 2000 µs` over the per-formula means picked by `mean_of`.
fn renderer_summary(rows: &[Row], mean_of: fn(&Row) -> f64) -> String {
    let means: Vec<f64> = rows.iter().map(mean_of).collect();
    let mean = mean(&means);
    let over = means.iter().filter(|m| **m > PASS_MARK_US).count();
    let (worst_val, worst_name) = rows
        .iter()
        .max_by(|a, b| mean_of(a).total_cmp(&mean_of(b)))
        .map_or((0.0, ""), |r| (mean_of(r), r.name));
    format!("mean {mean:.1} µs, worst {worst_val:.1} µs ({worst_name}), {over} over 2000 µs")
}
