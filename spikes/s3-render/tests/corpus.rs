//! S3.2: every corpus formula is usable by both renderers with every font.

use s3_render::FONTS;
use s3_render::corpus::{CORPUS, doc, selectable_count, with_highlight};

const SIZE: f32 = 20.0;

fn formulary_layout(font: &formulary::MathFont, mathml: &str) -> formulary::Layout {
    let tree = formulary::parse(mathml).unwrap_or_else(|e| panic!("{e:?}\n{mathml}"));
    assert!(tree.warnings.is_empty(), "{:?}\n{mathml}", tree.warnings);
    formulary::layout(&tree, font, &formulary::LayoutOptions { font_size: SIZE })
}

#[test]
fn corpus_has_about_thirty_formulas_with_unique_names() {
    assert!(CORPUS.len() >= 30, "{}", CORPUS.len());
    let mut names: Vec<_> = CORPUS.iter().map(|f| f.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CORPUS.len());
    assert!(CORPUS.iter().filter(|f| f.minimal.is_some()).count() >= 6);
}

#[test]
fn every_formula_lays_out_with_formulary_in_every_font() {
    for (font_name, bytes) in FONTS {
        let font = formulary::MathFont::new(bytes, 0).expect(font_name);
        for f in CORPUS {
            for body in std::iter::once(f.mathml).chain(f.minimal) {
                let laid = formulary_layout(&font, &doc(body));
                assert!(
                    laid.width > 0.0 && !laid.items.is_empty(),
                    "{font_name}: {}",
                    f.name
                );
            }
        }
    }
}

#[test]
fn every_input_prints_latex_that_latex_rust_lays_out_in_every_font() {
    for (font_name, bytes) in FONTS {
        let font = latex_rust::MathFont::from_bytes(bytes).expect(font_name);
        for f in CORPUS {
            let latex = f.latex().unwrap();
            let node = latex_rust::parse(&latex).unwrap_or_else(|e| panic!("{e:?}\n{latex}"));
            latex_rust::layout(&node, &font, latex_rust::MathStyle::Display)
                .unwrap_or_else(|e| panic!("{font_name}: {e:?}\n{latex}"));
        }
    }
}

#[test]
fn every_highlight_variant_is_valid_mathml() {
    let font = formulary::MathFont::new(FONTS[0].1, 0).unwrap();
    for f in CORPUS {
        let n = selectable_count(f.mathml);
        assert!(n >= 1, "{}", f.name);
        for k in 0..n {
            let body = with_highlight(f.mathml, k).unwrap();
            formulary_layout(&font, &doc(&body));
        }
        assert!(with_highlight(f.mathml, n).is_none());
    }
}

#[test]
fn highlight_marks_the_kth_selectable_element() {
    let body = "<mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow>";
    assert_eq!(selectable_count(body), 3);
    assert_eq!(
        with_highlight(body, 2).unwrap(),
        r##"<mrow><mi>x</mi><mo>+</mo><mn mathbackground="#3a5f9f55">1</mn></mrow>"##
    );
}
