//! Parsing and printing of 64-bit integers, ported from the Ada package
//! `Int64_Parsing`.
//!
//! The port reproduces the behaviour of the Ada `Parse_Int64` exactly,
//! including its lenient corners:
//!
//! * an optional leading `-` selects a negative value (there is no `+`);
//! * an empty string, or a lone `-`, parses as `0`;
//! * only the last 19 characters after the sign are interpreted as digits;
//!   anything before them must be `'0'`, otherwise parsing fails;
//! * parsing stops silently at the first non-digit character and the value
//!   accumulated so far is returned (so `"12abc"` is `12` and `"abc"` is
//!   `0`), provided the overall length rule above is respected;
//! * values outside `i64::MIN ..= i64::MAX` fail with [`ParsingError`].

use std::error::Error;
use std::fmt;

/// The error raised for malformed or out-of-range input (Ada
/// `Common.Parsing_Error`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsingError;

impl fmt::Display for ParsingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid or out-of-range 64-bit integer")
    }
}

impl Error for ParsingError {}

/// Number of digits needed to write `i64::MAX` (and `i64::MIN`'s magnitude).
const MAX_DIGITS: usize = 19;

/// Parses `text` as a signed 64-bit integer (Ada `Parse_Int64`).
///
/// See the [module documentation](self) for the exact (lenient) grammar.
/// All arithmetic is checked, so the boundary values `i64::MIN` and
/// `i64::MAX` are accepted and anything beyond them is rejected.
pub fn parse_int64(text: &str) -> Result<i64, ParsingError> {
    let bytes = text.as_bytes();
    let negative = bytes.first() == Some(&b'-');
    let first_digit = usize::from(negative);
    if first_digit >= bytes.len() {
        return Ok(0);
    }
    let last = bytes.len() - 1;
    let window_start = first_digit.max(last.saturating_sub(MAX_DIGITS - 1));

    let prefix = &bytes[first_digit..window_start];
    if prefix.iter().any(|&b| b != b'0') {
        return Err(ParsingError);
    }

    let mut value: i64 = 0;
    for &byte in &bytes[window_start..] {
        if !byte.is_ascii_digit() {
            return Ok(value);
        }
        let digit = i64::from(byte - b'0');
        let scaled = value.checked_mul(10).ok_or(ParsingError)?;
        let next = if negative {
            scaled.checked_sub(digit)
        } else {
            scaled.checked_add(digit)
        };
        value = next.ok_or(ParsingError)?;
    }
    Ok(value)
}

/// Returns the decimal representation of `value` (Ada `Print_Int64`):
/// no padding, no `+` sign, and a leading `-` only for negative values.
pub fn print_int64(value: i64) -> String {
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_values() {
        assert_eq!(parse_int64("0"), Ok(0));
        assert_eq!(parse_int64("7"), Ok(7));
        assert_eq!(parse_int64("-7"), Ok(-7));
        assert_eq!(parse_int64("1234567890"), Ok(1_234_567_890));
        assert_eq!(parse_int64("-0"), Ok(0));
    }

    #[test]
    fn empty_and_sign_only_parse_as_zero() {
        assert_eq!(parse_int64(""), Ok(0));
        assert_eq!(parse_int64("-"), Ok(0));
    }

    #[test]
    fn accepts_exact_boundaries() {
        assert_eq!(parse_int64("9223372036854775807"), Ok(i64::MAX));
        assert_eq!(parse_int64("-9223372036854775808"), Ok(i64::MIN));
        assert_eq!(parse_int64("-9223372036854775807"), Ok(i64::MIN + 1));
        assert_eq!(parse_int64("9223372036854775806"), Ok(i64::MAX - 1));
    }

    #[test]
    fn rejects_values_just_past_boundaries() {
        assert_eq!(parse_int64("9223372036854775808"), Err(ParsingError));
        assert_eq!(parse_int64("-9223372036854775809"), Err(ParsingError));
        assert_eq!(parse_int64("9999999999999999999"), Err(ParsingError));
        assert_eq!(parse_int64("-9999999999999999999"), Err(ParsingError));
        assert_eq!(parse_int64("9300000000000000000"), Err(ParsingError));
    }

    #[test]
    fn nineteen_digit_values_below_the_limit_parse() {
        let quintillion: i64 = 1_000_000_000_000_000_000;
        assert_eq!(parse_int64("1000000000000000000"), Ok(quintillion));
        assert_eq!(parse_int64("-1000000000000000000"), Ok(-quintillion));
        assert_eq!(parse_int64("9223372036854775800"), Ok(i64::MAX - 7));
    }

    #[test]
    fn leading_zeros_beyond_nineteen_digits_are_allowed() {
        let padded_max = format!("{}9223372036854775807", "0".repeat(30));
        assert_eq!(parse_int64(&padded_max), Ok(i64::MAX));
        let padded_min = format!("-{}9223372036854775808", "0".repeat(30));
        assert_eq!(parse_int64(&padded_min), Ok(i64::MIN));
        assert_eq!(parse_int64("00000000000000000000000"), Ok(0));
        assert_eq!(parse_int64("0000000000000000000042"), Ok(42));
    }

    #[test]
    fn nonzero_prefix_before_last_nineteen_digits_is_rejected() {
        assert_eq!(parse_int64("10000000000000000000"), Err(ParsingError));
        assert_eq!(parse_int64("-10000000000000000000"), Err(ParsingError));
        assert_eq!(parse_int64("99999999999999999999"), Err(ParsingError));
        assert_eq!(parse_int64("9223372036854775807x"), Err(ParsingError));
    }

    #[test]
    fn stops_at_first_non_digit_returning_partial_value() {
        assert_eq!(parse_int64("12abc"), Ok(12));
        assert_eq!(parse_int64("-12abc"), Ok(-12));
        assert_eq!(parse_int64("abc"), Ok(0));
        assert_eq!(parse_int64("1 2"), Ok(1));
        assert_eq!(parse_int64("+5"), Ok(0));
        assert_eq!(parse_int64("--5"), Ok(0));
        assert_eq!(parse_int64("5-"), Ok(5));
    }

    #[test]
    fn non_ascii_input_is_not_a_digit() {
        assert_eq!(parse_int64("12é"), Ok(12));
        assert_eq!(parse_int64("é"), Ok(0));
        assert_eq!(parse_int64("٣"), Ok(0));
    }

    #[test]
    fn overflow_is_detected_on_the_nineteenth_digit_only() {
        let eighteen: i64 = 922_337_203_685_477_580;
        assert_eq!(parse_int64("922337203685477580"), Ok(eighteen));
        assert_eq!(parse_int64("9223372036854775800"), Ok(i64::MAX - 7));
        assert_eq!(parse_int64("9223372036854775810"), Err(ParsingError));
        assert_eq!(parse_int64("-9223372036854775810"), Err(ParsingError));
    }

    #[test]
    fn prints_values() {
        assert_eq!(print_int64(0), "0");
        assert_eq!(print_int64(5), "5");
        assert_eq!(print_int64(-5), "-5");
        assert_eq!(print_int64(1_000), "1000");
        assert_eq!(print_int64(i64::MAX), "9223372036854775807");
        assert_eq!(print_int64(i64::MIN), "-9223372036854775808");
    }

    #[test]
    fn print_then_parse_round_trips() {
        let samples = [0, 1, -1, 10, -10, 999, i64::MAX, i64::MIN];
        for sample in samples {
            assert_eq!(parse_int64(&print_int64(sample)), Ok(sample));
        }
    }

    #[test]
    fn error_display() {
        let message = ParsingError.to_string();
        assert_eq!(message, "invalid or out-of-range 64-bit integer");
    }
}
