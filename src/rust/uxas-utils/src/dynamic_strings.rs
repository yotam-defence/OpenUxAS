//! Dynamic strings, ported from the Ada package `Dynamic_Strings`, which
//! declares `Dynamic_String` as a type derived from
//! `Bounded_Dynamic_Strings.Sequence`.
//!
//! [`DynamicString`] is a distinct newtype over [`BoundedString`] that
//! dereferences to it, so every bounded-string operation is available.

use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::bounded_dynamic_strings::BoundedString;
use crate::errors::CapacityError;

/// A bounded string with its own distinct type (Ada `Dynamic_String`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct DynamicString(BoundedString);

impl DynamicString {
    /// Creates an empty dynamic string with the given byte `capacity`.
    pub const fn new(capacity: usize) -> Self {
        Self(BoundedString::new(capacity))
    }

    /// Creates a dynamic string whose capacity equals the byte length of
    /// `content`.
    pub fn instance(content: &str) -> Self {
        Self(BoundedString::instance(content))
    }

    /// Creates a dynamic string of the given `capacity` holding `content`.
    ///
    /// Fails when `content` is longer than `capacity` bytes.
    pub fn instance_with_capacity(capacity: usize, content: &str) -> Result<Self, CapacityError> {
        let inner = BoundedString::instance_with_capacity(capacity, content)?;
        Ok(Self(inner))
    }

    /// Consumes the wrapper and returns the underlying bounded string.
    pub fn into_inner(self) -> BoundedString {
        self.0
    }
}

impl Deref for DynamicString {
    type Target = BoundedString;

    fn deref(&self) -> &BoundedString {
        &self.0
    }
}

impl DerefMut for DynamicString {
    fn deref_mut(&mut self) -> &mut BoundedString {
        &mut self.0
    }
}

impl From<BoundedString> for DynamicString {
    fn from(value: BoundedString) -> Self {
        Self(value)
    }
}

impl From<DynamicString> for BoundedString {
    fn from(value: DynamicString) -> Self {
        value.0
    }
}

impl fmt::Display for DynamicString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construction_and_delegation() {
        let mut s = DynamicString::new(5);
        assert!(s.is_empty());
        assert_eq!(s.capacity(), 5);
        s.append_str("abc").unwrap();
        assert_eq!(s.value(), "abc");
        assert_eq!(s.to_string(), "abc");
        assert_eq!(s.location_of_char('c'), Some(3));
    }

    #[test]
    fn capacity_is_enforced_through_deref() {
        let mut s = DynamicString::instance("ab");
        assert_eq!(s.capacity(), 2);
        assert!(s.append_char('c').is_err());
        assert_eq!(s.value(), "ab");
        let result = DynamicString::instance_with_capacity(1, "ab");
        assert_eq!(result, Err(CapacityError::new(2, 1)));
    }

    #[test]
    fn conversions_round_trip() {
        let bounded = BoundedString::instance("xyz");
        let dynamic = DynamicString::from(bounded.clone());
        assert_eq!(dynamic.clone().into_inner(), bounded);
        assert_eq!(BoundedString::from(dynamic.clone()), bounded);
        assert_eq!(dynamic, DynamicString::instance("xyz"));
        assert_eq!(DynamicString::default().capacity(), 0);
    }
}
