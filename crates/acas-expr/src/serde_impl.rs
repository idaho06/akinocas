//! `serde` support (feature `serde`): an [`Expr`] is stored as its canonical text (C1–C4), so
//! saved files stay readable and independent of the tree's internal layout.

use crate::{Expr, parse_canonical, print_canonical};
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
