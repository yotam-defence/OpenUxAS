//! Integer-to-string helpers, ported from the Ada package `String_Utils`.
//!
//! The Ada versions strip the leading blank that `'Image` adds to
//! non-negative numbers, so the results are plain decimal text with a
//! leading `-` only for negative values. Rust's `Display` already has this
//! form.

/// Returns the decimal text of a 32-bit signed integer (Ada
/// `To_String (Int32)`).
pub fn int32_to_string(input: i32) -> String {
    input.to_string()
}

/// Returns the decimal text of a 64-bit signed integer (Ada
/// `To_String (Int64)`).
pub fn int64_to_string(input: i64) -> String {
    input.to_string()
}

/// Returns the decimal text of a 32-bit unsigned integer (Ada
/// `To_String (UInt32)`).
pub fn uint32_to_string(input: u32) -> String {
    input.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int32_has_no_leading_blank() {
        assert_eq!(int32_to_string(0), "0");
        assert_eq!(int32_to_string(42), "42");
        assert_eq!(int32_to_string(-42), "-42");
        assert_eq!(int32_to_string(i32::MAX), "2147483647");
        assert_eq!(int32_to_string(i32::MIN), "-2147483648");
    }

    #[test]
    fn int64_has_no_leading_blank() {
        assert_eq!(int64_to_string(0), "0");
        assert_eq!(int64_to_string(7), "7");
        assert_eq!(int64_to_string(-7), "-7");
        assert_eq!(int64_to_string(i64::MAX), "9223372036854775807");
        assert_eq!(int64_to_string(i64::MIN), "-9223372036854775808");
    }

    #[test]
    fn uint32_has_no_leading_blank() {
        assert_eq!(uint32_to_string(0), "0");
        assert_eq!(uint32_to_string(1), "1");
        assert_eq!(uint32_to_string(u32::MAX), "4294967295");
    }
}
