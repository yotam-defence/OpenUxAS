//! Error types shared by the bounded containers.

use std::error::Error;
use std::fmt;

/// Returned when an operation would make a bounded container exceed its
/// capacity (the Ada precondition `Length <= Capacity` would be violated).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityError {
    /// Number of elements the operation would have required room for.
    pub required: usize,
    /// Capacity of the container (or the global maximum length).
    pub capacity: usize,
}

impl CapacityError {
    /// Creates a new error for `required` elements against `capacity`.
    pub const fn new(needed: usize, limit: usize) -> Self {
        Self {
            required: needed,
            capacity: limit,
        }
    }
}

impl fmt::Display for CapacityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let required = self.required;
        let capacity = self.capacity;
        write!(f, "capacity {capacity} exceeded, need {required}")
    }
}

impl Error for CapacityError {}

/// Returned when a one-based position lies outside the logical content of a
/// bounded container (the Ada precondition `Position in 1 .. Length`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexError {
    /// The offending one-based position.
    pub index: usize,
    /// Logical length of the container at the time of the call.
    pub length: usize,
}

impl IndexError {
    /// Creates a new error for `position` against a container of `size`.
    pub const fn new(position: usize, size: usize) -> Self {
        Self {
            index: position,
            length: size,
        }
    }
}

impl fmt::Display for IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let index = self.index;
        let length = self.length;
        write!(f, "position {index} not valid for length {length}")
    }
}

impl Error for IndexError {}

/// Error produced by the `amend` operations, which have both a position and
/// a capacity precondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmendError {
    /// The amendment would extend past the capacity.
    Capacity(CapacityError),
    /// The start position is not within the current content.
    Index(IndexError),
}

impl fmt::Display for AmendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capacity(inner) => fmt::Display::fmt(inner, f),
            Self::Index(inner) => fmt::Display::fmt(inner, f),
        }
    }
}

impl Error for AmendError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Capacity(inner) => Some(inner),
            Self::Index(inner) => Some(inner),
        }
    }
}

impl From<CapacityError> for AmendError {
    fn from(error: CapacityError) -> Self {
        Self::Capacity(error)
    }
}

impl From<IndexError> for AmendError {
    fn from(error: IndexError) -> Self {
        Self::Index(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_error_display_and_fields() {
        let error = CapacityError::new(5, 3);
        assert_eq!(error.required, 5);
        assert_eq!(error.capacity, 3);
        assert_eq!(error.to_string(), "capacity 3 exceeded, need 5");
    }

    #[test]
    fn index_error_display_and_fields() {
        let error = IndexError::new(0, 4);
        assert_eq!(error.index, 0);
        assert_eq!(error.length, 4);
        assert_eq!(error.to_string(), "position 0 not valid for length 4");
    }

    #[test]
    fn amend_error_conversions_and_source() {
        let capacity: AmendError = CapacityError::new(2, 1).into();
        let index: AmendError = IndexError::new(9, 1).into();
        assert!(matches!(capacity, AmendError::Capacity(_)));
        assert!(matches!(index, AmendError::Index(_)));
        assert!(capacity.source().is_some());
        assert!(index.source().is_some());
        assert_eq!(capacity.to_string(), "capacity 1 exceeded, need 2");
        assert_eq!(index.to_string(), "position 9 not valid for length 1");
    }
}
