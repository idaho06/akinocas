//! The translations of the interface: Fluent message catalogs, looked up with the language
//! as an argument.
//!
//! Each language owns one catalog, built once on first use from its embedded sources. The
//! language is an argument everywhere; no global or thread-local current locale exists.
//! [`format()`] falls back to the English catalog and then to the message id, so an unknown id
//! never panics, and a source that fails to parse loses its messages instead of aborting the
//! catalog.
//!
//! Text built in code is served by [`format_or()`] and [`format_count_or()`], which keep the
//! English their caller gave rather than falling back, and by [`prose()`], which looks a
//! sentence up by the id [`prose_id()`] derives from it.

mod text;

use std::sync::LazyLock;

use fluent_bundle::FluentArgs;
use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;
use fluent_syntax::ast::{Entry, Pattern};
use unic_langid::LanguageIdentifier;

pub use text::{Arg, Text};

/// The language of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    /// English, the fallback language of [`format()`].
    #[default]
    En,
    /// Spanish.
    Es,
}

impl Lang {
    /// The language for a system locale such as `es-MX`, `es_ES.UTF-8` or `en-US`.
    ///
    /// Spanish exactly when the subtag before the first `-`, `_`, `.` or `@` is `es`,
    /// compared ignoring ASCII case; anything else, `None` included, is English.
    pub fn from_locale(locale: Option<&str>) -> Lang {
        let subtag = locale
            .unwrap_or_default()
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default();
        if subtag.eq_ignore_ascii_case("es") {
            Lang::Es
        } else {
            Lang::En
        }
    }

    /// The catalog of the language.
    fn catalog(self) -> &'static Catalog {
        match self {
            Lang::En => &EN,
            Lang::Es => &ES,
        }
    }
}

/// Whether the catalog of `lang` has the message `id`.
pub fn has(lang: Lang, id: &str) -> bool {
    lang.catalog().bundle.has_message(id)
}

/// The value of the message `id` in the catalog of `lang`, formatted without arguments.
pub fn text(lang: Lang, id: &str) -> Option<String> {
    format_value(lang, id, None)
}

/// The attribute `name` of the message `id` in the catalog of `lang`, such as
/// `.description`.
pub fn attribute(lang: Lang, id: &str, name: &str) -> Option<String> {
    let catalog = lang.catalog();
    let attribute = catalog.bundle.get_message(id)?.get_attribute(name)?;
    Some(catalog.format_pattern(attribute.value(), None))
}

/// The value of the message `id` in the catalog of `lang`, else `english`.
pub fn text_or(lang: Lang, id: &str, english: &str) -> String {
    text(lang, id).unwrap_or_else(|| english.to_owned())
}

/// The message `id` of `lang` formatted with `args`: the catalog of `lang`, else the English
/// catalog, else the id itself. Argument values are strings and go in unchanged.
pub fn format(lang: Lang, id: &str, args: &[(&str, &str)]) -> String {
    let fluent_args: FluentArgs = args.iter().copied().collect();
    format_value(lang, id, Some(&fluent_args))
        .or_else(|| format_value(Lang::En, id, Some(&fluent_args)))
        .unwrap_or_else(|| id.to_owned())
}

/// The message `id` of `lang` formatted with `args`, else `english` unchanged: the English a
/// caller builds stands in for the message, so the English catalog is never consulted.
pub fn format_or(lang: Lang, id: &str, args: &[(&str, &str)], english: &str) -> String {
    let fluent_args: FluentArgs = args.iter().copied().collect();
    format_value(lang, id, Some(&fluent_args)).unwrap_or_else(|| english.to_owned())
}

/// The message `id` of `lang` formatted with `args` and `count` as the number `$count`, else
/// `english` unchanged: a numeric `$count` is what plural selectors such as `[one]` match.
pub fn format_count_or(
    lang: Lang,
    id: &str,
    count: usize,
    args: &[(&str, &str)],
    english: &str,
) -> String {
    let mut fluent_args: FluentArgs = args.iter().copied().collect();
    fluent_args.set("count", count);
    format_value(lang, id, Some(&fluent_args)).unwrap_or_else(|| english.to_owned())
}

/// Every message id of the catalog of `lang`. Terms and comments are not messages.
pub fn ids(lang: Lang) -> Vec<String> {
    lang.catalog().ids.clone()
}

/// The sentence `english` of prose in `lang`: the message [`prose_id()`] names, else
/// `english`.
pub fn prose(lang: Lang, prefix: &str, english: &str) -> String {
    // No sentence has an English message, so none is looked up.
    if lang == Lang::En {
        return english.to_owned();
    }
    text_or(lang, &prose_id(prefix, english), english)
}

/// The message id of a sentence of prose: `{prefix}-{slug}-{hash}`, or `{prefix}-{hash}` when
/// the slug is empty.
///
/// Prose lives in code, not in a catalog, so the id is derived from the English text: the slug
/// is its runs of ASCII alphanumerics, lowercased, joined by single `-` and cut to keep the
/// whole id within 60 characters; the hash is the 32-bit FNV-1a of its UTF-8 bytes as 8
/// lowercase hex digits, which tells apart sentences with the same words.
pub fn prose_id(prefix: &str, english: &str) -> String {
    const MAX_LEN: usize = 60;
    const HASH_LEN: usize = 8;
    // `{prefix}-{slug}-{hash}` always spends two `-` and the hash digits around the slug.
    let budget = MAX_LEN.saturating_sub(prefix.len() + 2 + HASH_LEN);
    let hash = fnv1a(english);
    let slug = slugify(english, budget);
    if slug.is_empty() {
        format!("{prefix}-{hash}")
    } else {
        format!("{prefix}-{slug}-{hash}")
    }
}

/// The runs of ASCII alphanumerics of `english`, lowercased and joined by single `-`, cut to
/// `budget` bytes with any trailing `-` dropped.
fn slugify(english: &str, budget: usize) -> String {
    let mut slug = String::new();
    let mut in_word = false;
    for &byte in english.as_bytes() {
        if byte.is_ascii_alphanumeric() {
            if !in_word && !slug.is_empty() {
                slug.push('-');
            }
            slug.push(char::from(byte.to_ascii_lowercase()));
            in_word = true;
        } else {
            in_word = false;
        }
    }
    slug.truncate(budget);
    slug.trim_end_matches('-').to_owned()
}

/// The 32-bit FNV-1a of the UTF-8 bytes of `text`, as 8 lowercase hex digits.
fn fnv1a(text: &str) -> String {
    let mut hash = 0x811c9dc5u32;
    for &byte in text.as_bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x01000193);
    }
    format!("{hash:08x}")
}

/// The value of the message `id` of `lang` formatted with `args`, when the catalog holds the
/// message with a value.
fn format_value(lang: Lang, id: &str, args: Option<&FluentArgs>) -> Option<String> {
    let catalog = lang.catalog();
    let pattern = catalog.bundle.get_message(id)?.value()?;
    Some(catalog.format_pattern(pattern, args))
}

/// One language's catalog: the bundle with its messages and the ids of those messages.
struct Catalog {
    bundle: FluentBundle<FluentResource>,
    ids: Vec<String>,
}

impl Catalog {
    fn new(locale: &str, sources: &[&str]) -> Catalog {
        let language = locale.parse::<LanguageIdentifier>().unwrap_or_default();
        let mut bundle = FluentBundle::new_concurrent(vec![language]);
        // Interface strings sit inside surrounding text, so no isolation marks appear.
        bundle.set_use_isolating(false);
        let mut ids = Vec::new();
        for &source in sources {
            // A source that fails to parse is skipped: the catalog loses its messages
            // rather than panicking.
            let Ok(resource) = FluentResource::try_new(source.to_owned()) else {
                continue;
            };
            ids.extend(resource.entries().filter_map(|entry| match entry {
                Entry::Message(message) => Some(message.id.name.to_owned()),
                _ => None,
            }));
            // A repeated id keeps the first message in the bundle.
            let _ = bundle.add_resource(resource);
        }
        Catalog { bundle, ids }
    }

    /// The pattern formatted with `args`, formatting errors discarded.
    fn format_pattern(&self, pattern: &Pattern<&str>, args: Option<&FluentArgs>) -> String {
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(pattern, args, &mut errors)
            .into_owned()
    }
}

static EN: LazyLock<Catalog> =
    LazyLock::new(|| Catalog::new("en-US", &[include_str!("../locales/en-US/app.ftl")]));

static ES: LazyLock<Catalog> = LazyLock::new(|| {
    Catalog::new(
        "es-ES",
        &[
            include_str!("../locales/es-ES/app.ftl"),
            include_str!("../locales/es-ES/commands.ftl"),
            include_str!("../locales/es-ES/demos.ftl"),
            include_str!("../locales/es-ES/engine.ftl"),
            include_str!("../locales/es-ES/forms.ftl"),
            include_str!("../locales/es-ES/help.ftl"),
            include_str!("../locales/es-ES/library.ftl"),
            include_str!("../locales/es-ES/menu.ftl"),
            include_str!("../locales/es-ES/messages.ftl"),
            include_str!("../locales/es-ES/pages.ftl"),
        ],
    )
});
