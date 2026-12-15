//! The input-syntax argument type of the MCP tools. A tool argument that carries an expression
//! in the session's input syntax accepts a JSON string or a JSON number — a bare `4` is the
//! expression `4` — so `{"t_min": 0, "t_max": 4}` works like `{"t_min": "0", "t_max": "4"}`.

use std::borrow::Cow;
use std::fmt;

use rmcp::schemars::{JsonSchema, Schema, SchemaGenerator};
use rmcp::serde::{Deserialize, Deserializer, de::Visitor};
use serde_json::json;

/// One piece of input syntax as a tool argument: a JSON string, or a JSON number whose decimal
/// text is the expression. The handlers convert it to the `String` the commands take.
#[derive(Clone, Debug)]
pub(crate) struct InputText(String);

impl InputText {
    /// The text as an owned `String`.
    pub(crate) fn into_string(self) -> String {
        self.0
    }
}

impl From<InputText> for String {
    fn from(value: InputText) -> Self {
        value.0
    }
}

impl<'de> Deserialize<'de> for InputText {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(InputTextVisitor)
    }
}

/// Accepts a string as-is and every numeric JSON type as its decimal text; any other JSON value
/// (boolean, null, array, object) is refused with the `expecting` message below.
struct InputTextVisitor;

impl<'de> Visitor<'de> for InputTextVisitor {
    type Value = InputText;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an expression as a string or a number")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(InputText(value.to_owned()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(InputText(value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(InputText(value.to_string()))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Self::Value, E> {
        Ok(InputText(value.to_string()))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Self::Value, E> {
        Ok(InputText(value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
        Ok(InputText(value.to_string()))
    }
}

impl JsonSchema for InputText {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("InputText")
    }

    // Inlined into every argument's schema, so a property reads as the string-or-number schema
    // itself instead of a `$ref` to a definition.
    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        let mut object = serde_json::Map::new();
        object.insert("type".to_owned(), json!(["string", "number"]));
        Schema::from(object)
    }
}
