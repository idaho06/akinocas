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

/// Writes a session file of two entries, the second unreadable, to `dir/s.acas`.
pub fn write_unreadable(dir: &std::path::Path) -> std::path::PathBuf {
    let mut session = acas_session::Session::new();
    for name in ["x", "placeholder"] {
        let expr = acas_expr::build::sym(name);
        session.append(expr, None, acas_session::Provenance::Authored);
    }
    let text = session
        .to_json()
        .expect("serializes")
        .replace("\"placeholder\"", "\"trace(v) := v^2\"");
    let path = dir.join("s.acas");
    std::fs::write(&path, text).expect("writes");
    path
}

/// The headless app.
/// A config directory whose preferences send every expression to the engine whole, for a scripted
/// engine that answers one request per call. The preferences are read when the config is
/// attached, so the directory can go away afterwards.
pub fn whole_order_config() -> acas_app::config::ConfigDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        dir.path().join(acas_app::config::PREFERENCES),
        "[engine]\nevaluation_order = \"whole\"\n",
    )
    .expect("the preferences file");
    acas_app::config::ConfigDir::at(dir.keep())
}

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

fn key_event(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

/// How long [`settle`] waits for an engine job: a guard against a hung job, not a timing
/// requirement. Generous, because on the Windows VM the worker tests running in parallel queue
/// up behind each other's worker starts (one process start at a time, each scanned), and a
/// job waited more than five seconds there.
const SETTLE_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Runs frames until no engine job is running (the engine works on its own thread), for at
/// most [`SETTLE_LIMIT`]; panics if a job is still running then.
pub fn settle<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>) {
    let start = std::time::Instant::now();
    while h.state().busy() {
        assert!(
            start.elapsed() < SETTLE_LIMIT,
            "an engine job is still running"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
        h.step();
    }
    h.run_steps(2);
}

/// One key press with optional text (key down, `Text`, key up) and a few frames, without
/// waiting for an engine job it starts (see [`press_with`]).
pub fn tap<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key, text: Option<&str>) {
    h.event(key_event(key, true, Modifiers::NONE));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false, Modifiers::NONE));
    h.run_steps(3);
}

/// One key press with optional text (key down, `Text`, key up), then frames until the engine
/// job it may start is answered ([`settle`]).
pub fn press_with<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key, text: Option<&str>) {
    tap(h, key, text);
    settle(h);
}

/// One key press with modifiers and no text (`Ctrl+Z`), then a few frames.
pub fn press_mods<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, key: Key, modifiers: Modifiers) {
    h.event(key_event(key, true, modifiers));
    h.event(key_event(key, false, modifiers));
    h.run_steps(3);
    settle(h);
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

/// `Alt+letter`, as typed: Alt down, the letter (with its text), Alt up — a menu's mnemonic.
pub fn alt_letter<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, c: char) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    h.event(key_event(Key::AltLeft, true, Modifiers::ALT));
    h.event(key_event(key, true, Modifiers::ALT));
    h.event(Event::Text(c.to_string()));
    h.event(key_event(key, false, Modifiers::ALT));
    h.event(key_event(Key::AltLeft, false, Modifiers::NONE));
    h.run_steps(3);
}

/// Text as the text field receives it (one `Text` event per character).
pub fn type_text<E: Engine>(h: &mut Harness<'_, AkinoApp<E>>, s: &str) {
    for c in s.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(3);
    settle(h);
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

// ---------------------------------------------------------------- a slow engine

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use acas_engine::{
    CancelToken, Capabilities, EngineError, EngineOutput, EngineRequest, EngineResponse,
};
use acas_expr::build::{int, mul, sym};

/// An engine that answers `2*x` only once its gate is opened, and `Cancelled` when its cancel
/// token is set first: a stand-in for a long computation.
pub struct Gate {
    pub open: Arc<AtomicBool>,
}

impl Engine for Gate {
    fn capabilities(&self) -> Capabilities {
        Capabilities::all()
    }

    fn run(&mut self, _req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        let start = Instant::now();
        loop {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            if self.open.load(Ordering::SeqCst) {
                return Ok(EngineOutput {
                    results: vec![mul(vec![int(2), sym("x")])],
                    note: None,
                    warning: None,
                });
            }
            if start.elapsed() > Duration::from_secs(10) {
                return Err(EngineError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// An app over a closed [`Gate`] with `x+x` authored, and the gate's handle.
pub fn slow_app() -> (App<Gate>, Arc<AtomicBool>) {
    let open = Arc::new(AtomicBool::new(false));
    let gate = Gate { open: open.clone() };
    let mut h = harness(AkinoApp::with_engine(gate).expect("app"));
    author(&mut h, "x+x");
    (h, open)
}

/// Runs frames, without any input, until no job is running (at most five seconds).
pub fn frames_until_idle(h: &mut App<Gate>) {
    let start = Instant::now();
    while h.state().busy() {
        assert!(start.elapsed() < Duration::from_secs(5), "still busy");
        std::thread::sleep(Duration::from_millis(2));
        h.step();
    }
}
