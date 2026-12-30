//! [`Text`]: a sentence made where the language is not known, such as in the engine's worker
//! process, and written in a language where it is shown.

use std::fmt;

use crate::{Lang, format_value};

/// English text with, optionally, the message that says it in another language.
///
/// It reads as its English ([`Display`](fmt::Display), `Deref` and `==` with a string), so
/// what does not care about languages treats it as a string: two texts are equal when their
/// English is. [`Text::render`] writes it in a language.
#[derive(Clone, Debug)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(from = "Wire", into = "Wire")
)]
pub struct Text {
    english: String,
    source: Source,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
enum Source {
    Plain,
    Message {
        id: String,
        args: Vec<(String, Arg)>,
        count: Option<usize>,
    },
    Joined {
        parts: Vec<Text>,
        separator: String,
    },
}

impl Default for Text {
    fn default() -> Text {
        Text::plain(String::new())
    }
}

/// The English text.
impl From<Text> for String {
    fn from(text: Text) -> String {
        text.english
    }
}

/// The argument of a message: a value that stays as it is, or a text of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum Arg {
    /// A name, a number or an expression, the same in every language.
    Value(String),
    /// A text, rendered in the message's language.
    Text(Text),
}

impl From<&str> for Arg {
    fn from(value: &str) -> Arg {
        Arg::Value(value.to_owned())
    }
}

impl From<String> for Arg {
    fn from(value: String) -> Arg {
        Arg::Value(value)
    }
}

impl From<&String> for Arg {
    fn from(value: &String) -> Arg {
        Arg::Value(value.clone())
    }
}

impl From<Text> for Arg {
    fn from(text: Text) -> Arg {
        Arg::Text(text)
    }
}

impl From<&str> for Text {
    fn from(english: &str) -> Text {
        Text::plain(english)
    }
}

impl From<String> for Text {
    fn from(english: String) -> Text {
        Text::plain(english)
    }
}

impl Text {
    /// The message `id`, which reads `english`.
    pub fn new(id: &str, english: impl Into<String>) -> Text {
        Text {
            english: english.into(),
            source: Source::Message {
                id: id.to_owned(),
                args: Vec::new(),
                count: None,
            },
        }
    }

    /// Text that no message says: the same in every language.
    pub fn plain(english: impl Into<String>) -> Text {
        Text {
            english: english.into(),
            source: Source::Plain,
        }
    }

    /// The message's argument `$name`. A text that is not a message has none.
    #[must_use]
    pub fn arg(mut self, name: &str, value: impl Into<Arg>) -> Text {
        if let Source::Message { args, .. } = &mut self.source {
            args.push((name.to_owned(), value.into()));
        }
        self
    }

    /// The message's number `$count`, which its plural selectors read.
    #[must_use]
    pub fn count(mut self, number: usize) -> Text {
        if let Source::Message { count, .. } = &mut self.source {
            *count = Some(number);
        }
        self
    }

    /// The texts one after another with `separator` between them; `None` when there are none.
    pub fn join(parts: impl IntoIterator<Item = Text>, separator: &str) -> Option<Text> {
        let mut parts: Vec<Text> = parts.into_iter().collect();
        if parts.len() < 2 {
            return parts.pop();
        }
        let english: Vec<&str> = parts.iter().map(|part| part.english.as_str()).collect();
        Some(Text {
            english: english.join(separator),
            source: Source::Joined {
                parts,
                separator: separator.to_owned(),
            },
        })
    }

    /// The English text.
    pub fn as_str(&self) -> &str {
        &self.english
    }

    /// The text in `lang`: the catalog's message, else the English. Parts and arguments are
    /// rendered in `lang` too.
    pub fn render(&self, lang: Lang) -> String {
        if lang == Lang::En {
            return self.english.clone();
        }
        match &self.source {
            Source::Plain => self.english.clone(),
            Source::Joined { parts, separator } => {
                let parts: Vec<String> = parts.iter().map(|part| part.render(lang)).collect();
                parts.join(separator)
            }
            Source::Message { id, args, count } => {
                let mut fluent_args = fluent_bundle::FluentArgs::new();
                for (name, value) in args {
                    let value = match value {
                        Arg::Value(value) => value.clone(),
                        Arg::Text(text) => text.render(lang),
                    };
                    fluent_args.set(name.clone(), value);
                }
                if let Some(count) = count {
                    fluent_args.set("count", *count);
                }
                format_value(lang, id, Some(&fluent_args)).unwrap_or_else(|| self.english.clone())
            }
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.english)
    }
}

impl std::ops::Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.english
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        self.english == other.english
    }
}

impl Eq for Text {}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.english == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.english == *other
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        &self.english == other
    }
}

/// How a text is written for another process: a plain one is just a string.
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum Wire {
    Plain(String),
    Made { english: String, source: Source },
}

#[cfg(feature = "serde")]
impl From<Wire> for Text {
    fn from(wire: Wire) -> Text {
        match wire {
            Wire::Plain(english) => Text::plain(english),
            Wire::Made { english, source } => Text { english, source },
        }
    }
}

#[cfg(feature = "serde")]
impl From<Text> for Wire {
    fn from(text: Text) -> Wire {
        match text.source {
            Source::Plain => Wire::Plain(text.english),
            source => Wire::Made {
                english: text.english,
                source,
            },
        }
    }
}
