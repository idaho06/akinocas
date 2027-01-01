//! Conversions between symplex's numbers and the ones of the syntax tree.
use num_bigint::BigInt;
use num_rational::BigRational;
use symplex::num::{Integer, Rational};

pub(crate) fn big(n: &Integer) -> BigInt {
    BigInt::from_signed_bytes_le(&n.to_signed_bytes_le())
}
pub(crate) fn int(n: &BigInt) -> Integer {
    Integer::from_signed_bytes_le(&n.to_signed_bytes_le())
}
pub(crate) fn big_rat(q: &Rational) -> BigRational {
    BigRational::new(big(q.numer()), big(q.denom()))
}
