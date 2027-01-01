//! The preferences: the defaults for new sessions and for command options, the math font
//! and size, the colour theme, the interface language, the engine's time limit and the plot's
//! simplify-first flag, read from and written to the preferences file.

use acas_i18n::{Lang, Text};
use std::ops::RangeInclusive;

use acas_engine::EvalOrder;
use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{
    AngleUnit, Domain, MAX_DIGITS, MIN_DIGITS, Precision, Session, SessionSettings,
};

/// The Approximate digits a preference may hold: the digits range a session may hold.
pub const DIGITS_RANGE: RangeInclusive<i64> = MIN_DIGITS as i64..=MAX_DIGITS as i64;
/// The math sizes a preference may hold, in points.
pub const MATH_SIZE_RANGE: RangeInclusive<i64> = 10..=48;
/// The engine time limits a preference may hold, in seconds.
pub const TIME_LIMIT_RANGE: RangeInclusive<i64> = 1..=3600;

/// The bundled math fonts' names, in the order the preferences form offers them; the app
/// checks that they are `acas_render::MathFont::bundled()`'s names.
pub const MATH_FONTS: [&str; 3] = [
    "STIX Two Math",
    "Latin Modern Math",
    "New Computer Modern Math",
];

/// The `input_mode` values as the preferences file and the session file spell them; the
/// preferences form offers them capitalized as labels (`character` → `Character`).
pub(crate) const INPUT_MODES: [(&str, InputMode); 2] = [
    ("character", InputMode::Character),
    ("word", InputMode::Word),
];
/// The `implicit_mul` values as the preferences file and the session file spell them; the
/// preferences form offers them capitalized as labels.
pub(crate) const IMPLICIT_MULS: [(&str, ImplicitMul); 2] = [
    ("normal", ImplicitMul::Normal),
    ("tight", ImplicitMul::Tight),
];
/// The `domain` values as the preferences file and the session file spell them; the preferences
/// form offers them capitalized as labels.
pub(crate) const DOMAINS: [(&str, Domain); 2] =
    [("real", Domain::Real), ("complex", Domain::Complex)];
/// The `angle_unit` values as the preferences file and the session file spell them; the
/// preferences form offers them capitalized as labels.
pub(crate) const ANGLE_UNITS: [(&str, AngleUnit); 2] =
    [("radian", AngleUnit::Radian), ("degree", AngleUnit::Degree)];
/// The `precision` values as the session file and the MCP `set_setting` spell them.
pub(crate) const PRECISIONS: [(&str, Precision); 3] = [
    ("exact", Precision::Exact),
    ("mixed", Precision::Mixed),
    ("approximate", Precision::Approximate),
];

/// The colour theme: the `[appearance] theme` key of the preferences file, cycled by
/// View ▸ Theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// Follow the operating system's light or dark setting.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Theme {
    /// The theme's display name: `System`, `Light`, `Dark` — View ▸ Theme's status message and
    /// the preferences form's label.
    pub fn name(self) -> &'static str {
        match self {
            Theme::System => "System",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    /// The next theme of View ▸ Theme's cycle: System → Light → Dark → System.
    pub fn next(self) -> Self {
        match self {
            Theme::System => Theme::Light,
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::System,
        }
    }
}

/// The interface language preference: the `[appearance] language` key of the preferences
/// file. `Auto` follows the operating system's language; a named language overrides it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguagePref {
    /// Follow the operating system's language.
    #[default]
    Auto,
    /// English (United States).
    EnUs,
    /// Spanish (Spain).
    EsEs,
}

impl LanguagePref {
    /// The language the preference resolves to against the system language `system`: `Auto`
    /// gives `system`, a named language gives itself.
    pub fn resolve(self, system: Lang) -> Lang {
        match self {
            LanguagePref::Auto => system,
            LanguagePref::EnUs => Lang::En,
            LanguagePref::EsEs => Lang::Es,
        }
    }
}

/// The `evaluation_order` values as the preferences file spells them; the preferences form
/// shows them as `Whole` and `Innermost first`.
pub(crate) const EVAL_ORDERS: [(&str, EvalOrder); 2] = [
    ("whole", EvalOrder::Whole),
    ("innermost_first", EvalOrder::InnermostFirst),
];

/// The `theme` values as the preferences file spells them; the preferences form offers them
/// capitalized as labels ([`Theme::name`]).
pub(crate) const THEMES: [(&str, Theme); 3] = [
    ("system", Theme::System),
    ("light", Theme::Light),
    ("dark", Theme::Dark),
];

/// The `language` values as the preferences file spells them; the preferences form shows them
/// with the explicit labels `Auto`, `English US`, `Spanish ES`, which these spellings do not
/// derive.
pub(crate) const LANGUAGES: [(&str, LanguagePref); 3] = [
    ("auto", LanguagePref::Auto),
    ("en-US", LanguagePref::EnUs),
    ("es-ES", LanguagePref::EsEs),
];

/// The format Edit ▸ Copy entry writes: the `[command_defaults] copy_format` key of the
/// preferences file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyFormat {
    /// LaTeX.
    #[default]
    Latex,
    /// MathML.
    MathMl,
    /// Plain text, in the input syntax.
    Text,
    /// A LibreOffice (StarMath) formula.
    LibreOffice,
}

/// The `copy_format` values as the preferences file spells them; the preferences form shows
/// them with explicit labels, which these spellings do not derive.
pub(crate) const COPY_FORMATS: [(&str, CopyFormat); 4] = [
    ("latex", CopyFormat::Latex),
    ("mathml", CopyFormat::MathMl),
    ("text", CopyFormat::Text),
    ("libreoffice", CopyFormat::LibreOffice),
];

/// The user's preferences. [`Default`] gives the default values: the default
/// session settings, 6 digits, STIX Two Math at 22, the system theme, the Auto language, 30 s,
/// simplify-first off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// The settings of a new session (`[session_defaults]`); `assumptions` is always empty.
    pub session_defaults: SessionSettings,
    /// The Approximate form's default digits (`[command_defaults] approximate_digits`).
    pub approximate_digits: i64,
    /// The format Copy entry writes (`[command_defaults] copy_format`).
    pub copy_format: CopyFormat,
    /// The math font's name, one of the bundled MATH fonts (`[appearance] math_font`); the app
    /// checks the name.
    pub math_font: String,
    /// The math size in points at zoom step 0 (`[appearance] math_size`).
    pub math_size: i64,
    /// The colour theme.
    pub theme: Theme,
    /// The interface language (`[appearance] language`).
    pub language: LanguagePref,
    /// The engine's time limit in seconds (`[engine] time_limit_seconds`).
    pub time_limit_seconds: i64,
    /// How Simplify and Expand walk an expression (`[engine] evaluation_order`).
    pub evaluation_order: EvalOrder,
    /// Whether `P` simplifies with the engine before plotting (`[plot] simplify_first`).
    pub simplify_first: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            session_defaults: SessionSettings::default(),
            approximate_digits: 6,
            copy_format: CopyFormat::Latex,
            math_font: "STIX Two Math".to_string(),
            math_size: 22,
            theme: Theme::System,
            language: LanguagePref::Auto,
            time_limit_seconds: 30,
            evaluation_order: EvalOrder::InnermostFirst,
            simplify_first: false,
        }
    }
}

impl Preferences {
    /// Reads the preferences file. Every key is optional: a missing key, table or file keeps its
    /// default. A key whose value is the wrong type, an unknown name or out of its range keeps
    /// its default and adds one issue naming the key (`preferences: math_size: …`); text that
    /// is not TOML gives all the defaults and one issue. Unknown keys are ignored.
    pub fn from_toml(text: &str) -> (Preferences, Vec<String>) {
        let (prefs, issues) = Self::read_toml(text);
        (prefs, issues.into_iter().map(String::from).collect())
    }

    /// [`Preferences::from_toml`] with its issues still to be written in a language, which the
    /// file itself may be the one to choose.
    pub fn read_toml(text: &str) -> (Preferences, Vec<Text>) {
        let mut prefs = Preferences::default();
        let mut issues = Vec::new();
        let table: toml::Table = match toml::from_str(text) {
            Ok(table) => table,
            Err(error) => return (prefs, vec![preferences_issue(error.to_string())]),
        };
        if let Some(defaults) = sub_table(&table, "session_defaults", &mut issues) {
            let session = &mut prefs.session_defaults;
            if let Some(value) = choice(defaults, "input_mode", &INPUT_MODES, &mut issues) {
                session.input_mode = value;
            }
            if let Some(value) = choice(defaults, "implicit_mul", &IMPLICIT_MULS, &mut issues) {
                session.implicit_mul = value;
            }
            if let Some(value) = choice(defaults, "domain", &DOMAINS, &mut issues) {
                session.domain = value;
            }
            if let Some(value) = choice(defaults, "angle_unit", &ANGLE_UNITS, &mut issues) {
                session.angle_unit = value;
            }
        }
        if let Some(table) = sub_table(&table, "command_defaults", &mut issues) {
            if let Some(value) =
                bounded_int(table, "approximate_digits", &DIGITS_RANGE, &mut issues)
            {
                prefs.approximate_digits = value;
            }
            if let Some(value) = choice(table, "copy_format", &COPY_FORMATS, &mut issues) {
                prefs.copy_format = value;
            }
        }
        if let Some(table) = sub_table(&table, "appearance", &mut issues) {
            if let Some(value) = text_value(table, "math_font", &mut issues) {
                prefs.math_font = value;
            }
            if let Some(value) = bounded_int(table, "math_size", &MATH_SIZE_RANGE, &mut issues) {
                prefs.math_size = value;
            }
            if let Some(value) = choice(table, "theme", &THEMES, &mut issues) {
                prefs.theme = value;
            }
            if let Some(value) = choice(table, "language", &LANGUAGES, &mut issues) {
                prefs.language = value;
            }
        }
        if let Some(table) = sub_table(&table, "engine", &mut issues) {
            if let Some(value) =
                bounded_int(table, "time_limit_seconds", &TIME_LIMIT_RANGE, &mut issues)
            {
                prefs.time_limit_seconds = value;
            }
            if let Some(value) = choice(table, "evaluation_order", &EVAL_ORDERS, &mut issues) {
                prefs.evaluation_order = value;
            }
        }
        if let Some(table) = sub_table(&table, "plot", &mut issues)
            && let Some(value) = flag(table, "simplify_first", &mut issues)
        {
            prefs.simplify_first = value;
        }
        (prefs, issues)
    }

    /// Writes the preferences as TOML text, every key in its table;
    /// [`Preferences::from_toml`] reads it back unchanged, with no issue.
    pub fn to_toml(&self) -> String {
        let defaults = &self.session_defaults;
        format!(
            "[session_defaults]\n\
             input_mode = {:?}\n\
             implicit_mul = {:?}\n\
             domain = {:?}\n\
             angle_unit = {:?}\n\
             \n\
             [command_defaults]\n\
             approximate_digits = {}\n\
             copy_format = {:?}\n\
             \n\
             [appearance]\n\
             math_font = {}\n\
             math_size = {}\n\
             theme = {:?}\n\
             language = {:?}\n\
             \n\
             [engine]\n\
             time_limit_seconds = {}\n\
             evaluation_order = {:?}\n\
             \n\
             [plot]\n\
             simplify_first = {}\n",
            name_of(&INPUT_MODES, defaults.input_mode),
            name_of(&IMPLICIT_MULS, defaults.implicit_mul),
            name_of(&DOMAINS, defaults.domain),
            name_of(&ANGLE_UNITS, defaults.angle_unit),
            self.approximate_digits,
            name_of(&COPY_FORMATS, self.copy_format),
            toml::Value::String(self.math_font.clone()),
            self.math_size,
            name_of(&THEMES, self.theme),
            name_of(&LANGUAGES, self.language),
            self.time_limit_seconds,
            name_of(&EVAL_ORDERS, self.evaluation_order),
            self.simplify_first,
        )
    }

    /// The default this preference gives the argument `arg` of the command `command`'s form, if
    /// any: over the registry's static default. Only Approximate's digits.
    pub fn arg_default(&self, command: &str, arg: &str) -> Option<acas_session::ArgValue> {
        match (command, arg) {
            ("algebra.approximate", "digits") => {
                Some(acas_session::ArgValue::Int(self.approximate_digits))
            }
            _ => None,
        }
    }

    /// The engine time limit in milliseconds.
    pub fn time_limit_ms(&self) -> u64 {
        self.time_limit_seconds.max(0) as u64 * 1000
    }

    /// The window's own default digits: the `approximate_digits` preference clamped into the
    /// digits range a session may hold — the digits a surface uses when the session does not
    /// set its own.
    pub fn default_digits(&self) -> u32 {
        self.approximate_digits
            .clamp(*DIGITS_RANGE.start(), *DIGITS_RANGE.end()) as u32
    }

    /// An empty session with the preferred settings and no undo step, as New makes it.
    pub fn new_session(&self) -> Session {
        Session::with_settings(self.session_defaults.clone())
    }
}

// ---------------------------------------------------------------- reading helpers

/// `preferences: {reason}`, the status line's issue about the preferences file.
pub fn preferences_issue(reason: impl Into<Text>) -> Text {
    let reason = reason.into();
    Text::new("msg-preferences-failed", format!("preferences: {reason}")).arg("reason", reason)
}

/// The issue that `detail` is wrong with `key`: `preferences: {key}: {detail}`.
pub fn key_issue(key: &str, detail: Text) -> Text {
    let reason = Text::join([Text::plain(key), detail], ": ").unwrap_or_default();
    preferences_issue(reason)
}

/// That `value` is not what `reason` says, as the message `id`.
fn wrong(id: &str, value: impl std::fmt::Display, reason: &str) -> Text {
    let value = value.to_string();
    Text::new(id, format!("{value} {reason}")).arg("value", value)
}

/// The value of `key` in `table` as `parse` reads it: the value when the key is present and
/// parses, one issue naming `key` with `parse`'s error text when it does not, and `None` with no
/// issue when the key is missing.
fn read<'a, T>(
    table: &'a toml::Table,
    key: &str,
    parse: impl FnOnce(&'a toml::Value) -> Result<T, Text>,
    issues: &mut Vec<Text>,
) -> Option<T> {
    let value = table.get(key)?;
    match parse(value) {
        Ok(parsed) => Some(parsed),
        Err(detail) => {
            issues.push(key_issue(key, detail));
            None
        }
    }
}

/// The table `key` in `table`: `None` when the key is missing, one issue naming `key` when its
/// value is not a table.
fn sub_table<'a>(
    table: &'a toml::Table,
    key: &str,
    issues: &mut Vec<Text>,
) -> Option<&'a toml::Table> {
    read(
        table,
        key,
        |value| {
            value
                .as_table()
                .ok_or_else(|| wrong("msg-pref-not-table", value, "is not a table"))
        },
        issues,
    )
}

/// The string choice `key` in `table` as one of `options`' (name, value) pairs: the value when
/// the text is a known name, one issue naming `key` when it is another string or not a string.
fn choice<T: Copy>(
    table: &toml::Table,
    key: &str,
    options: &[(&str, T)],
    issues: &mut Vec<Text>,
) -> Option<T> {
    read(
        table,
        key,
        |value| match value.as_str() {
            Some(text) => options
                .iter()
                .find(|(name, _)| *name == text)
                .map(|(_, value)| *value)
                .ok_or_else(|| {
                    wrong(
                        "msg-pref-unknown-name",
                        format!("{text:?}"),
                        "is not a known name",
                    )
                }),
            None => Err(wrong("msg-pref-not-string", value, "is not a string")),
        },
        issues,
    )
}

/// The string `key` in `table`: its text, or one issue naming `key` when it is not a string.
fn text_value(table: &toml::Table, key: &str, issues: &mut Vec<Text>) -> Option<String> {
    read(
        table,
        key,
        |value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| wrong("msg-pref-not-string", value, "is not a string"))
        },
        issues,
    )
}

/// The integer `key` in `table` within `range`: the value, or one issue naming `key` when it is
/// out of range or not an integer.
fn bounded_int(
    table: &toml::Table,
    key: &str,
    range: &RangeInclusive<i64>,
    issues: &mut Vec<Text>,
) -> Option<i64> {
    read(
        table,
        key,
        |value| match value.as_integer() {
            Some(number) if range.contains(&number) => Ok(number),
            // RangeInclusive has no Display, so spell the range out.
            Some(number) => {
                let (min, max) = (range.start(), range.end());
                let english = format!("{number} is not in {min}..={max}");
                Err(Text::new("msg-pref-out-of-range", english)
                    .arg("value", number.to_string())
                    .arg("min", min.to_string())
                    .arg("max", max.to_string()))
            }
            None => Err(wrong("msg-pref-not-integer", value, "is not an integer")),
        },
        issues,
    )
}

/// The boolean `key` in `table`: its value, or one issue naming `key` when it is not a boolean.
fn flag(table: &toml::Table, key: &str, issues: &mut Vec<Text>) -> Option<bool> {
    read(
        table,
        key,
        |value| {
            value
                .as_bool()
                .ok_or_else(|| wrong("msg-pref-not-boolean", value, "is not a boolean"))
        },
        issues,
    )
}

// ---------------------------------------------------------------- writing helpers

/// The name of `value` among `options`' (name, value) pairs, as the files spell it.
pub(crate) fn name_of<T: Copy + PartialEq>(
    options: &[(&'static str, T)],
    value: T,
) -> &'static str {
    options
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("?", |(name, _)| *name)
}
