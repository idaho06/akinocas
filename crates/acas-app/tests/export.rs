//! The plot pane's pictures (implementation-plan P8.4b; ADR 0029 §13–§14): Export plot writes
//! an SVG of the curves; the PNG route crops and encodes a screenshot. A screenshot needs a real
//! window, so the PNG export and Copy plot as image themselves are checked live by the owner.

mod common;

use std::fs;

use common::*;

use acas_app::app::AkinoApp;
use acas_app::config::ConfigDir;
use acas_app::export::png_of;
use acas_app::files::FakeChooser;
use acas_commands::Mode;
use eframe::egui::{Color32, ColorImage, Key, Rect, pos2};

/// The app with a fake chooser, `x^2` authored and plotted, back in Home mode.
fn plotted(chooser: &FakeChooser, dir: &std::path::Path) -> App {
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.join("config")))
            .with_chooser(chooser.clone()),
    );
    author(&mut h, "x^2");
    letter(&mut h, 'p');
    h.run_steps(3);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
    assert!(h.state().plot_rect().is_some(), "the pane is shown");
    h
}

/// File ▸ Export plot as SVG/PNG….
fn export_plot(h: &mut App) {
    alt_letter(h, 'f');
    letter(h, 'x');
    h.run_steps(5);
}

#[test]
fn export_plot_writes_an_svg_of_the_curves() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = plotted(&chooser, dir.path());
    let path = dir.path().join("p.svg");
    chooser.answer(Some(path.clone()));
    export_plot(&mut h);
    let svg = fs::read_to_string(&path).expect("the svg was written");
    assert!(svg.starts_with("<svg "), "{svg}");
    assert!(svg.contains("class=\"curve\""), "{svg}");
    assert!(svg.contains("class=\"legend\""), "{svg}");
    assert!(
        svg.contains("class=\"grid\""),
        "the default view has a grid"
    );
    assert_eq!(h.state().status_text(), "Exported p.svg");
}

#[test]
fn the_svg_has_the_panes_size_in_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = plotted(&chooser, dir.path());
    let rect = h.state().plot_rect().unwrap();
    let ppp = h.ctx.pixels_per_point();
    let (w, h_px) = (
        (rect.width() * ppp).round() as u32,
        (rect.height() * ppp).round() as u32,
    );
    let path = dir.path().join("size.svg");
    chooser.answer(Some(path.clone()));
    export_plot(&mut h);
    let svg = fs::read_to_string(&path).unwrap();
    assert!(
        svg.contains(&format!("viewBox=\"0 0 {w} {h_px}\"")),
        "{w}x{h_px}: {}",
        svg.lines().next().unwrap_or_default()
    );
}

#[test]
fn a_failed_svg_write_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = plotted(&chooser, dir.path());
    chooser.answer(Some(dir.path().join("missing").join("p.svg")));
    export_plot(&mut h);
    assert!(
        h.state().status_text().starts_with("Export plot: "),
        "{}",
        h.state().status_text()
    );
}

#[test]
fn png_of_crops_and_encodes() {
    let mut image = ColorImage::new([40, 30], vec![Color32::BLUE; 40 * 30]);
    for y in 10..20 {
        for x in 10..30 {
            image.pixels_mut()[y * 40 + x] = Color32::RED;
        }
    }
    let bytes = png_of(
        &image,
        Rect::from_min_max(pos2(5.0, 5.0), pos2(15.0, 10.0)),
        2.0,
    )
    .unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    // The IHDR chunk: width and height, big-endian, right after the signature and the chunk
    // header (length, "IHDR").
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!((width, height), (20, 10));
}
