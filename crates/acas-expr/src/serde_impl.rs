//! `serde` support (feature `serde`): an [`Expr`] is stored as its canonical text (C1–C4), so
//! saved files stay readable and independent of the tree's internal layout.

use crate::Expr;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

impl Serialize for Expr {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        todo!()
    }
}

impl<'de> Deserialize<'de> for Expr {
    fn deserialize<D: Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        todo!()
    }
}
