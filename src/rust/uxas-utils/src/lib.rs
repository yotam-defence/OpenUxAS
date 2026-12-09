//! Utility types and helpers shared across the UxAS Rust crates.

pub mod bounded_dynamic_arrays;
pub mod bounded_dynamic_strings;
pub mod bounded_stack;
pub mod dynamic_strings;
pub mod errors;
pub mod int64_parsing;
pub mod string_utils;
pub mod unit_conversion_utilities;

pub use bounded_dynamic_arrays::{BoundedSequence, MAXIMUM_LENGTH};
pub use bounded_dynamic_strings::BoundedString;
pub use bounded_stack::Stack;
pub use dynamic_strings::DynamicString;
pub use errors::{AmendError, CapacityError, IndexError};
pub use int64_parsing::{ParsingError, parse_int64, print_int64};
pub use string_utils::{int32_to_string, int64_to_string, uint32_to_string};
pub use unit_conversion_utilities::UnitConverter;
