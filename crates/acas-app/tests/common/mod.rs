//! Helpers shared by the app's integration tests: a headless app harness, synthetic key presses,
//! the shapes of the last frame and glyph lookups. Each test file uses only some of them.
#![allow(dead_code)]

use acas_app::app::AkinoApp;
use acas_app::fonts::install_fonts;
use acas_engine::Engine;
use acas_render::MathFont;
use eframe::egui::{Event, Key, Mesh, Modifiers, Shape, TextureId};
use egui_kittest::Harness;
use skrifa::MetadataProvider;

/// The headless app.
pub type App<E = acas_symplex::SymplexEngine> = Harness<'static, AkinoApp<E>>;

/// A 900×600 harness over `app`, with the app's fonts.
pub fn harness<E: Engine + 'static>(app: AkinoApp<E>) -> App<E> {
    Harness::builder()
        .with_size([900.0, 600.0])
        .with_max_steps(40)
        .with_context_setup(install_fonts)
        .build_ui_state(|ui, app: &mut AkinoApp<E>| app.show(ui), app)
}

/// The app with the symplex engine.
pub fn app() -> App {
    harness(AkinoApp::new().expect("app"))
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// One key press with optional text (key down, `Text`, key up), then a few frames.
pub fn press_with<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key, text: Option<&str>) {
    h.event(key_event(key, true));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false));
    h.run_steps(3);
}

/// One key press with modifiers and no text (`Ctrl+Z`), then a few frames.
pub fn press_mods<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        });
    }
    h.run_steps(3);
}

/// One key press without text.
pub fn press<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key) {
    press_with(h, key, None);
}

/// A letter key as typed: the key and its text.
pub fn letter<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, c: char) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    press_with(h, key, Some(&c.to_string()));
}

/// Text as the text field receives it (one `Text` event per character).
pub fn type_text<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, s: &str) {
    for c in s.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(3);
}

/// `A`, the text, `Enter`.
pub fn author<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, input: &str) {
    letter(h, 'a');
    type_text(h, input);
    press(h, Key::Enter);
}

/// Every shape of the last frame, nested `Shape::Vec`s flattened.
pub fn shapes<S>(h: &Harness<'_, S>) -> Vec<Shape> {
    fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|s| flatten(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

/// The meshes drawn with one of our glyph textures (egui's own font texture is `Managed(0)`), in
/// paint order.
pub fn glyph_meshes<S>(h: &Harness<'_, S>) -> Vec<Mesh> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Mesh(m) if m.texture_id != TextureId::Managed(0) => Some((*m).clone()),
            _ => None,
        })
        .collect()
}

/// The glyph id of `c` in `font`.
pub fn glyph_id(font: &MathFont, c: char) -> u16 {
    let f = skrifa::FontRef::new(font.bytes).expect("font");
    let id = f.charmap().map(c).expect("mapped").to_u32();
    u16::try_from(id).expect("u16 id")
}
