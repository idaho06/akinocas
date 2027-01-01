//! The preferences:
//! The preferences file: read with per-key fallbacks and issues, written back, and fed into the
//! engine's time limit, the Approximate form's default and a new session.

use acas_commands::prefs::{CopyFormat, LanguagePref};
use acas_commands::{
    Action, AppState, CommandId, Effect, Lang, Preferences, Registry, Theme, update,
};
use acas_engine::{EngineOp, EngineRequest, EvalOrder};
use acas_expr::parser::{ImplicitMul, InputMode, parse};
use acas_session::{AngleUnit, Domain, Provenance, SessionSettings};

const FULL: &str = r#"
[session_defaults]
input_mode = "word"
implicit_mul = "tight"
domain = "complex"
angle_unit = "degree"

[command_defaults]
approximate_digits = 10
copy_format = "mathml"

[appearance]
math_font = "Latin Modern Math"
math_size = 28
theme = "dark"
language = "es-ES"

[engine]
time_limit_seconds = 5
evaluation_order = "innermost_first"

[plot]
simplify_first = true
"#;

fn full() -> Preferences {
    Preferences {
        session_defaults: SessionSettings {
            input_mode: InputMode::Word,
            implicit_mul: ImplicitMul::Tight,
            domain: Domain::Complex,
            angle_unit: AngleUnit::Degree,
            assumptions: vec![],
            ..Default::default()
        },
        approximate_digits: 10,
        copy_format: CopyFormat::MathMl,
        math_font: "Latin Modern Math".into(),
        math_size: 28,
        theme: Theme::Dark,
        language: LanguagePref::EsEs,
        time_limit_seconds: 5,
        evaluation_order: EvalOrder::InnermostFirst,
        simplify_first: true,
    }
}

// ---- reading ----

#[test]
fn the_defaults_are_the_documented_ones_and_the_apps() {
    let p = Preferences::default();
    assert_eq!(p.session_defaults, SessionSettings::default());
    assert_eq!(p.approximate_digits, 6);
    assert_eq!(p.copy_format, CopyFormat::Latex);
    assert_eq!(p.math_font, "STIX Two Math");
    assert_eq!(p.math_size, 22);
    assert_eq!(p.theme, Theme::System);
    assert_eq!(p.language, LanguagePref::Auto);
    assert_eq!(p.time_limit_seconds, 30);
    assert_eq!(p.evaluation_order, EvalOrder::InnermostFirst);
    assert!(!p.simplify_first);
}

#[test]
fn an_empty_file_gives_the_defaults_with_no_issue() {
    assert_eq!(Preferences::from_toml(""), (Preferences::default(), vec![]));
}

#[test]
fn every_key_is_read() {
    assert_eq!(Preferences::from_toml(FULL), (full(), vec![]));
}

#[test]
fn a_partial_file_keeps_the_other_defaults() {
    let (p, issues) = Preferences::from_toml("[engine]\ntime_limit_seconds = 7\n");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(
        p,
        Preferences {
            time_limit_seconds: 7,
            ..Preferences::default()
        }
    );
}

#[test]
fn unknown_keys_and_tables_are_ignored() {
    let (p, issues) = Preferences::from_toml("theme = \"dark\"\n[files]\nrecent = []\n");
    assert_eq!(p, Preferences::default());
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn text_that_is_not_toml_gives_the_defaults_and_one_issue() {
    let (p, issues) = Preferences::from_toml("this is [not toml");
    assert_eq!(p, Preferences::default());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].starts_with("preferences: "), "{issues:?}");
}

#[test]
fn a_bad_value_keeps_that_keys_default_and_names_the_key() {
    let cases = [
        (
            "[session_defaults]\ninput_mode = \"sideways\"\n",
            "input_mode",
        ),
        ("[session_defaults]\nimplicit_mul = 3\n", "implicit_mul"),
        ("[session_defaults]\ndomain = \"quaternion\"\n", "domain"),
        (
            "[session_defaults]\nangle_unit = \"gradian\"\n",
            "angle_unit",
        ),
        (
            "[command_defaults]\napproximate_digits = 0\n",
            "approximate_digits",
        ),
        (
            "[command_defaults]\napproximate_digits = 101\n",
            "approximate_digits",
        ),
        (
            "[command_defaults]\napproximate_digits = \"six\"\n",
            "approximate_digits",
        ),
        ("[command_defaults]\ncopy_format = \"rtf\"\n", "copy_format"),
        ("[command_defaults]\ncopy_format = 1\n", "copy_format"),
        ("[appearance]\nmath_font = 12\n", "math_font"),
        ("[appearance]\nmath_size = 9\n", "math_size"),
        ("[appearance]\nmath_size = 49\n", "math_size"),
        ("[appearance]\ntheme = \"sepia\"\n", "theme"),
        ("[appearance]\ntheme = 1\n", "theme"),
        ("[appearance]\nlanguage = \"fr-FR\"\n", "language"),
        ("[appearance]\nlanguage = 1\n", "language"),
        ("[engine]\ntime_limit_seconds = 0\n", "time_limit_seconds"),
        (
            "[engine]\ntime_limit_seconds = 3601\n",
            "time_limit_seconds",
        ),
        ("[plot]\nsimplify_first = \"yes\"\n", "simplify_first"),
        (
            "[engine]\nevaluation_order = \"sideways\"\n",
            "evaluation_order",
        ),
        ("[engine]\nevaluation_order = 2\n", "evaluation_order"),
    ];
    for (text, key) in cases {
        let (p, issues) = Preferences::from_toml(text);
        assert_eq!(p, Preferences::default(), "{text}");
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        assert!(
            issues[0].starts_with(&format!("preferences: {key}: ")),
            "{text}: {issues:?}"
        );
    }
}

#[test]
fn one_bad_value_does_not_spoil_the_others() {
    let text = FULL.replace("math_size = 28", "math_size = 1000");
    let (p, issues) = Preferences::from_toml(&text);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(
        p,
        Preferences {
            math_size: 22,
            ..full()
        }
    );
}

#[test]
fn every_theme_is_read() {
    for (text, theme) in [
        ("system", Theme::System),
        ("light", Theme::Light),
        ("dark", Theme::Dark),
    ] {
        let (p, issues) = Preferences::from_toml(&format!("[appearance]\ntheme = \"{text}\"\n"));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(p.theme, theme, "{text}");
    }
}

#[test]
fn the_edges_of_the_ranges_are_accepted() {
    let text = "[command_defaults]\napproximate_digits = 100\n[appearance]\nmath_size = 10\n\
                [engine]\ntime_limit_seconds = 3600\n";
    let (p, issues) = Preferences::from_toml(text);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(
        (p.approximate_digits, p.math_size, p.time_limit_seconds),
        (100, 10, 3600)
    );
}

#[test]
fn each_copy_format_is_read_and_written() {
    for (text, format) in [
        ("latex", CopyFormat::Latex),
        ("mathml", CopyFormat::MathMl),
        ("text", CopyFormat::Text),
        ("libreoffice", CopyFormat::LibreOffice),
    ] {
        let toml = format!("[command_defaults]\ncopy_format = \"{text}\"\n");
        let (p, issues) = Preferences::from_toml(&toml);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(p.copy_format, format, "{text}");
        assert!(
            p.to_toml().contains(&format!("copy_format = \"{text}\"")),
            "{text}"
        );
    }
}

// ---- writing ----

#[test]
fn writing_then_reading_gives_the_same_preferences() {
    for p in [Preferences::default(), full()] {
        assert_eq!(Preferences::from_toml(&p.to_toml()), (p.clone(), vec![]));
    }
}

#[test]
fn the_written_file_has_the_documented_tables_in_order() {
    let text = Preferences::default().to_toml();
    let tables: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with('['))
        .map(str::trim)
        .collect();
    assert_eq!(
        tables,
        [
            "[session_defaults]",
            "[command_defaults]",
            "[appearance]",
            "[engine]",
            "[plot]"
        ]
    );
    assert!(text.contains("input_mode = \"character\""), "{text}");
    assert!(text.contains("approximate_digits = 6"), "{text}");
    assert!(text.contains("math_font = \"STIX Two Math\""), "{text}");
    assert!(text.contains("theme = \"system\""), "{text}");
    assert!(text.contains("language = \"auto\""), "{text}");
    assert!(!text.contains('\r'), "\\n line endings only");
}

// ---- the language ----

#[test]
fn each_language_is_read_and_written() {
    for (text, language) in [
        ("auto", LanguagePref::Auto),
        ("en-US", LanguagePref::EnUs),
        ("es-ES", LanguagePref::EsEs),
    ] {
        let (p, issues) = Preferences::from_toml(&format!("[appearance]\nlanguage = \"{text}\"\n"));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(p.language, language, "{text}");
        assert!(
            p.to_toml().contains(&format!("language = \"{text}\"")),
            "{text}"
        );
    }
}

#[test]
fn auto_follows_the_system_and_a_named_language_does_not() {
    for system in [Lang::En, Lang::Es] {
        assert_eq!(LanguagePref::Auto.resolve(system), system);
        assert_eq!(LanguagePref::EnUs.resolve(system), Lang::En);
        assert_eq!(LanguagePref::EsEs.resolve(system), Lang::Es);
    }
}

#[test]
fn the_state_resolves_the_preference_against_the_system_language() {
    let mut state = AppState::new();
    assert_eq!(state.system_lang, Lang::En);
    assert_eq!(state.lang(), Lang::En);
    state.system_lang = Lang::Es;
    assert_eq!(state.lang(), Lang::Es);
    state.prefs.language = LanguagePref::EnUs;
    assert_eq!(state.lang(), Lang::En);
}

// ---- derived values ----

#[test]
fn the_time_limit_is_in_milliseconds() {
    assert_eq!(Preferences::default().time_limit_ms(), 30_000);
    assert_eq!(full().time_limit_ms(), 5_000);
}

#[test]
fn a_new_session_takes_the_preferred_settings_and_is_empty() {
    let s = full().new_session();
    assert_eq!(s.settings(), &full().session_defaults);
    assert!(s.entries().is_empty());
    assert!(!s.can_undo());
}

// ---- the app state uses them ----

fn with_entry(prefs: Preferences, text: &str) -> AppState {
    let mut state = AppState::new();
    state.prefs = prefs;
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
    state
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn job(effects: Vec<Effect>) -> EngineRequest {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(_, request)]) => request,
        other => panic!("expected one engine job: {other:?}"),
    }
}

#[test]
fn engine_jobs_take_the_preferred_time_limit() {
    let mut state = with_entry(full(), "x + x");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    assert_eq!(request.time_limit_ms, 5_000);
}

#[test]
fn engine_jobs_take_the_preferred_evaluation_order() {
    let mut state = with_entry(full(), "x + x");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    assert_eq!(request.order, EvalOrder::InnermostFirst);

    let mut state = with_entry(Preferences::default(), "x + x");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    assert_eq!(request.order, EvalOrder::InnermostFirst);

    let whole = Preferences {
        evaluation_order: EvalOrder::Whole,
        ..Preferences::default()
    };
    let mut state = with_entry(whole, "x + x");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    assert_eq!(request.order, EvalOrder::Whole);
}

#[test]
fn each_evaluation_order_is_read() {
    for (text, order) in [
        ("whole", EvalOrder::Whole),
        ("innermost_first", EvalOrder::InnermostFirst),
    ] {
        let (p, issues) =
            Preferences::from_toml(&format!("[engine]\nevaluation_order = \"{text}\"\n"));
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(p.evaluation_order, order);
    }
}

#[test]
fn the_approximate_form_opens_with_the_preferred_digits() {
    let mut state = with_entry(full(), "2^(1/2)");
    run(&mut state, "algebra.approximate");
    let form = state.form.as_ref().expect("a form is open");
    let digits = form
        .fields
        .iter()
        .find(|f| f.name == "digits")
        .expect("a digits field");
    assert_eq!(digits.text, "10");
    match job(run(&mut state, "form.submit")).op {
        EngineOp::Approximate { digits, .. } => assert_eq!(digits, 10),
        other => panic!("not an Approximate: {other:?}"),
    }
}

#[test]
fn the_default_preferences_keep_six_digits() {
    let mut state = with_entry(Preferences::default(), "2^(1/2)");
    run(&mut state, "algebra.approximate");
    let form = state.form.as_ref().expect("a form is open");
    assert_eq!(form.fields[1].text, "6");
}

#[test]
fn an_odd_font_name_survives_writing_and_reading() {
    let p = Preferences {
        math_font: "Fünf \"Math\" \\ \u{1b}".into(),
        ..Preferences::default()
    };
    assert_eq!(Preferences::from_toml(&p.to_toml()), (p, vec![]));
}
