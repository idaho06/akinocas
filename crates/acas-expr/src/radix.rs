//! Numbers written in another base 2..=36: digits
//! `0-9A-Z` in upper case, a leading `0` before a number that would start with a letter so it
//! still reads back as a number, and decimals written positionally — exactly when the fraction
//! terminates in the base, truncated to a digit count when it does not. Canonical text has no
//! base: it always writes base 10.

use num_bigint::{BigInt, Sign};

use crate::ast::Decimal;
use crate::print::{write_decimal_point, write_exp10_text};

/// The smallest base numbers are written in.
pub const MIN_RADIX: u32 = 2;
/// The largest base numbers are written in.
pub const MAX_RADIX: u32 = 36;

/// The largest `|exp10|` a decimal is written out digit by digit — positionally in another
/// base, or in decimal-point form in base 10; past it the compact `{mantissa}e{exp10}` text
/// is written instead, so a huge exponent never builds a huge string.
pub(crate) const MAX_POSITIONAL_EXP10: u32 = 1_000;

/// The base-10 radix: the base canonical text writes numbers in, and the one a session or a
/// context reads them in when it does not say otherwise.
pub const RADIX_TEN: u32 = 10;

/// Writes the integer `n` in `radix` (clamped into 2..=36): digits `0-9A-Z` in upper case, a
/// `-` for a negative, no padding — `255` in base 16 is `FF`.
pub fn integer_in_base(n: &BigInt, radix: u32) -> String {
    let radix = radix.clamp(MIN_RADIX, MAX_RADIX);
    let text = n.to_str_radix(radix);
    // Only a base above 10 has letter digits to upper-case; below it the text is digits.
    if radix > RADIX_TEN {
        text.to_uppercase()
    } else {
        text
    }
}

/// Writes the integer `n` in `radix` as [`integer_in_base`] does, plus a leading `0` when the
/// base is above 10 and the first character is a letter, so the text still reads back as a
/// number: `255` in base 16 is `0FF`, while `16` stays `10` and base 10 never changes.
pub fn written_integer(n: &BigInt, radix: u32) -> String {
    let radix = radix.clamp(MIN_RADIX, MAX_RADIX);
    let mut text = integer_in_base(n, radix);
    if radix > RADIX_TEN && text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        text.insert(0, '0');
    }
    text
}

/// Writes the exact value `mantissa · 10^exp10` of `d` positionally in `radix` (clamped into
/// 2..=36), keeping `digits` significant digits — at least 1, clamped like
/// [`NumberStyle::new`] — when the fraction does not terminate in the base. The integer part
/// is written like [`written_integer`] and never truncated; a terminating fraction is
/// written exactly, with no trailing zeros (`1.5` is `1.1` in base 2, `0.25` is `0.01`); a
/// non-terminating one is written by repeated multiplication, truncated toward zero,
/// counting `digits` from the first non-zero digit of the whole value (leading zeros after
/// the point of a value below 1 do not count). When the value cannot be written positionally
/// — [`Decimal::value`] is `None` or `|exp10|` is above `MAX_POSITIONAL_EXP10` — the
/// decimal's own base-10 text is written instead.
pub fn decimal_in_base(d: &Decimal, radix: u32, digits: u32) -> String {
    let radix = radix.clamp(MIN_RADIX, MAX_RADIX);
    let digits = digits.max(1);
    if d.exp10.unsigned_abs() > MAX_POSITIONAL_EXP10 {
        return base_ten_text(d);
    }
    let Some(value) = d.value() else {
        return base_ten_text(d);
    };
    let radix_big = BigInt::from(radix);
    let negative = value.numer().sign() == Sign::Minus;
    let mut num = value.numer().clone();
    if negative {
        num = -num;
    }
    let den = value.denom().clone();
    let int_part = &num / &den;
    let mut rem = &num - &int_part * &den;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let int_text = written_integer(&int_part, radix);
    // The integer part's digit count for the significant-digit count below: the text's length
    // without the leading `0` a letter-first number in a base above 10 carries (see
    // [`written_integer`]).
    let int_digits = if int_part.sign() == Sign::NoSign {
        0
    } else {
        int_text.len() as u32 - u32::from(int_text.starts_with('0'))
    };
    out.push_str(&int_text);
    if rem.sign() == Sign::NoSign {
        return out;
    }
    // Whether the fraction rem/den terminates in this base: its denominator must divide a
    // power of the radix, that is, every prime factor of the denominator divides the radix.
    // Each step takes the gcd from the small remainder `rest % radix` first, so the huge
    // `rest` is never cloned.
    let one = BigInt::from(1u32);
    let mut rest = den.clone();
    let terminates = loop {
        if rest == one {
            break true;
        }
        let common = gcd(radix_big.clone(), &rest % &radix_big);
        if common == one {
            break false;
        }
        rest /= common;
    };
    let mut frac = String::new();
    if terminates {
        // Exact: the repeated multiplication reaches zero, and its last digit is non-zero
        // (a trailing zero would mean a shorter expansion).
        while rem.sign() != Sign::NoSign {
            rem *= &radix_big;
            let digit = &rem / &den;
            rem %= &den;
            frac.push_str(&digit.to_str_radix(radix).to_uppercase());
        }
    } else {
        // Truncated: keep `digits` significant digits, counted from the first non-zero digit
        // of the whole value — the integer part's digits when the value is at least 1,
        // otherwise from the first non-zero digit after the point.
        let mut significant = int_digits;
        while significant < digits {
            rem *= &radix_big;
            let digit = &rem / &den;
            rem %= &den;
            frac.push_str(&digit.to_str_radix(radix).to_uppercase());
            if significant > 0 || digit.sign() != Sign::NoSign {
                significant += 1;
            }
        }
    }
    if !frac.is_empty() {
        out.push('.');
        out.push_str(&frac);
    }
    out
}

/// The decimal digits an approximation needs so that `digits` digits written in `radix` are
/// right: `digits` itself in base 10, else `ceil(digits · log10(radix)) + 2` — two guard digits
/// on top of the exact conversion, saturating at `u32::MAX`.
pub fn working_digits(digits: u32, radix: u32) -> u32 {
    if radix == RADIX_TEN {
        return digits;
    }
    // The float-to-u32 cast saturates at u32::MAX, and the guard digits saturate with it.
    ((f64::from(digits) * f64::from(radix).log10()).ceil() as u32).saturating_add(2)
}

/// How the typeset forms (LaTeX, MathML, the window's formulas) write numbers: the base they
/// are written in and the significant digits a decimal keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NumberStyle {
    /// The base numbers are written in, 2..=36.
    pub radix: u32,
    /// The significant digits a non-terminating decimal keeps.
    pub digits: u32,
}

impl Default for NumberStyle {
    /// Base 10 with 6 digits.
    fn default() -> Self {
        Self {
            radix: RADIX_TEN,
            digits: 6,
        }
    }
}

impl NumberStyle {
    /// A style writing numbers in `radix` with `digits` significant digits, with the radix
    /// clamped into 2..=36 and the digits at least 1.
    pub fn new(radix: u32, digits: u32) -> Self {
        Self {
            radix: radix.clamp(MIN_RADIX, MAX_RADIX),
            digits: digits.max(1),
        }
    }
}

/// The decimal's own base-10 text — `{mantissa}e{exp10}` for a non-negative exponent or one
/// past [`MAX_POSITIONAL_EXP10`], decimal-point form for a negative one within the cap
/// (`1.50`, `0.0015`) — written when the value is not written positionally in another base.
pub(crate) fn base_ten_text(d: &Decimal) -> String {
    let mut out = String::new();
    if d.exp10 >= 0 {
        write_exp10_text(&mut out, &d.mantissa, d.exp10);
    } else {
        write_decimal_point(&mut out, &d.mantissa, d.exp10);
    }
    out
}

/// The greatest common divisor of two integers (Euclid's algorithm).
fn gcd(mut a: BigInt, mut b: BigInt) -> BigInt {
    while b.sign() != Sign::NoSign {
        let rest = a % &b;
        a = b;
        b = rest;
    }
    a
}
