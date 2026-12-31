//! The [`text!`] macro, which builds the messages the engine answers with.

/// `text!(id, english, name, …)`: the message `id` whose English is `english`, a format
/// string, with each named local as the argument `$name` of the translation.
macro_rules! text {
    ($id:literal, $english:literal $(, $name:ident)*) => {
        acas_i18n::Text::new($id, format!($english))$(.arg(stringify!($name), $name.to_string()))*
    };
}
