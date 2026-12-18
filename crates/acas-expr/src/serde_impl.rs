//! `serde` support (feature `serde`): an [`Expr`] is stored as its canonical text, so
//! saved files stay readable and independent of the tree's internal layout. A [`Name`] is stored
//! as its text.
//!
//! The round trip goes through the canonical text in both directions: serializing writes
//! [`print_canonical`] of the tree, deserializing re-parses the stored text with
//! [`parse_canonical`]. A value therefore reloads as its canonical text reads, so an
//! engine-only node comes back in normal form — `Rational(3/4)` as the text `3/4` re-read as a
//! `Div`, an `Opaque` as a call — and saving a reloaded value writes the same text again.

use crate::{Expr, Name, is_valid_name, parse_canonical, print_canonical};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

impl Serialize for Expr {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&print_canonical(self))
    }
}

impl<'de> Deserialize<'de> for Expr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        parse_canonical(&text).map_err(D::Error::custom)
    }
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        if text.is_empty() {
            return Err(D::Error::custom("empty name"));
        }
        if !is_valid_name(&text) {
            return Err(D::Error::custom("invalid name"));
        }
        Ok(Name::new(text))
    }
}
