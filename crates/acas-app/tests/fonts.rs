//! The bundled UI fonts. cargo-deny cannot check font licences, so these tests tie each
//! font file to its licence file, as acas-render's tests do for the math fonts.

use skrifa::MetadataProvider;
use skrifa::string::StringId;
use std::path::PathBuf;

const FONTS: [&str; 3] = [
    "NotoSans-Regular.ttf",
    "NotoSans-Bold.ttf",
    "NotoSansMono-Regular.ttf",
];

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts")
}

fn licences_md() -> String {
    std::fs::read_to_string(fonts_dir().join("LICENSES.md")).expect("LICENSES.md exists")
}

/// The licence file named in `file`'s row of the licences file (`see `X``).
fn licence_file(md: &str, file: &str) -> String {
    let row = md
        .lines()
        .find(|l| l.starts_with('|') && l.contains(&format!("`{file}`")))
        .unwrap_or_else(|| panic!("no LICENSES.md row for {file}"));
    row.split("see `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap_or_else(|| panic!("row for {file} names no licence file"))
        .to_string()
}

#[test]
fn every_font_has_its_licence_file() {
    let md = licences_md();
    for file in FONTS {
        let licence = licence_file(&md, file);
        assert!(fonts_dir().join(&licence).is_file(), "{licence} missing");
    }
}

#[test]
fn every_font_says_it_is_ofl_licensed() {
    for file in FONTS {
        let bytes = std::fs::read(fonts_dir().join(file)).expect("font file");
        let font = skrifa::FontRef::new(&bytes).expect("parses as OpenType");
        let description = font
            .localized_strings(StringId::LICENSE_DESCRIPTION)
            .english_or_first()
            .map(|s| s.to_string())
            .unwrap_or_default();
        assert!(
            description.contains("SIL Open Font License, Version 1.1"),
            "{file}: {description}"
        );
    }
}

#[test]
fn the_licence_file_is_the_ofl() {
    let md = licences_md();
    for file in FONTS {
        let text = std::fs::read_to_string(fonts_dir().join(licence_file(&md, file)))
            .expect("licence text");
        assert!(text.contains("SIL OPEN FONT LICENSE Version 1.1"), "{file}");
    }
}

#[test]
fn no_unlisted_files_in_the_fonts_dir() {
    let md = licences_md();
    for entry in std::fs::read_dir(fonts_dir()).expect("fonts dir") {
        let name = entry
            .expect("entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        assert!(
            name == "LICENSES.md" || md.contains(&format!("`{name}`")),
            "{name} is not listed in LICENSES.md"
        );
    }
}
