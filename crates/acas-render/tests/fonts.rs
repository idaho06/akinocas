//! The bundled math fonts (implementation-plan P2.6). cargo-deny cannot check font licences, so
//! these tests tie each embedded font to its licence file.

use acas_render::MathFont;
use skrifa::raw::{FontRef, TableProvider};
use std::path::PathBuf;

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts")
}

fn licences_md() -> String {
    std::fs::read_to_string(fonts_dir().join("LICENSES.md")).expect("LICENSES.md exists")
}

#[test]
fn three_fonts_with_stix_two_first() {
    let names: Vec<_> = MathFont::bundled().iter().map(|f| f.name).collect();
    assert_eq!(
        names,
        [
            "STIX Two Math",
            "Latin Modern Math",
            "New Computer Modern Math"
        ]
    );
}

#[test]
fn default_is_stix_two_math() {
    assert_eq!(MathFont::default(), MathFont::STIX_TWO_MATH);
    assert_eq!(MathFont::default(), MathFont::bundled()[0]);
}

#[test]
fn by_name_finds_every_bundled_font() {
    for font in MathFont::bundled() {
        assert_eq!(MathFont::by_name(font.name), Some(*font));
    }
    assert_eq!(MathFont::by_name("Comic Sans"), None);
    assert_eq!(MathFont::by_name(""), None);
}

#[test]
fn embedded_bytes_are_the_asset_files() {
    for font in MathFont::bundled() {
        let on_disk = std::fs::read(fonts_dir().join(font.file)).expect("asset exists");
        assert!(
            on_disk == font.bytes,
            "{} differs from its asset",
            font.name
        );
    }
}

#[test]
fn every_font_has_a_math_table() {
    for font in MathFont::bundled() {
        let face = FontRef::new(font.bytes).expect("parses as OpenType");
        assert!(face.math().is_ok(), "{} has no MATH table", font.name);
    }
}

/// Every font file has a row in LICENSES.md that names a licence file (`see `X``), and that
/// licence file is next to it.
#[test]
fn every_font_has_its_licence_file() {
    let md = licences_md();
    for font in MathFont::bundled() {
        let row = md
            .lines()
            .find(|l| l.starts_with('|') && l.contains(&format!("`{}`", font.file)))
            .unwrap_or_else(|| panic!("no LICENSES.md row for {}", font.file));
        let licence = row
            .split("see `")
            .nth(1)
            .and_then(|rest| rest.split('`').next())
            .unwrap_or_else(|| panic!("row for {} names no licence file", font.file));
        assert!(
            fonts_dir().join(licence).is_file(),
            "{licence} (licence of {}) is missing",
            font.file
        );
    }
}

/// Nothing in assets/fonts is unaccounted for: every file is a bundled font, a licence file
/// named in LICENSES.md, or LICENSES.md itself.
#[test]
fn no_unlisted_files_in_the_fonts_dir() {
    let md = licences_md();
    for entry in std::fs::read_dir(fonts_dir()).expect("fonts dir") {
        let name = entry.expect("dir entry").file_name();
        let name = name.to_string_lossy();
        let is_font = MathFont::bundled().iter().any(|f| f.file == name);
        let is_listed = name == "LICENSES.md" || md.contains(&format!("`{name}`"));
        assert!(is_font || is_listed, "{name} is not listed in LICENSES.md");
    }
}
