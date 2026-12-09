//! Capacity-checked strings, ported from the Ada package
//! `Bounded_Dynamic_Strings` (an instance of `Bounded_Dynamic_Arrays` over
//! `Character`).
//!
//! A [`BoundedString`] wraps a `String` with a fixed capacity. Ada
//! characters are single bytes; here capacity, lengths and the one-based
//! positions used by the API are all measured in **UTF-8 bytes**. Operations
//! that would split a multi-byte character report an [`IndexError`] instead.
//! Equality compares the logical text only (capacity is ignored).

use std::fmt;
use std::hash::{Hash, Hasher};

use crate::bounded_dynamic_arrays::total_length;
use crate::errors::{AmendError, CapacityError, IndexError};

/// A string with a fixed byte capacity and a logical current length.
#[derive(Debug, Clone)]
pub struct BoundedString {
    capacity: usize,
    text: String,
}

impl BoundedString {
    /// Creates an empty string able to hold up to `capacity` bytes.
    pub const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            text: String::new(),
        }
    }

    /// Returns the empty, zero-capacity string (Ada `Null_Sequence`).
    pub const fn null_string() -> Self {
        Self::new(0)
    }

    /// Creates a string whose capacity equals the byte length of `content`
    /// (Ada `Instance (Content : List)`).
    pub fn instance(content: &str) -> Self {
        Self {
            capacity: content.len(),
            text: content.to_owned(),
        }
    }

    /// Creates a string of the given `capacity` holding `content` (Ada
    /// `Instance (Capacity, Content : List)`).
    ///
    /// Fails when `content` is longer than `capacity` bytes.
    pub fn instance_with_capacity(capacity: usize, content: &str) -> Result<Self, CapacityError> {
        if content.len() > capacity {
            return Err(CapacityError::new(content.len(), capacity));
        }
        Ok(Self {
            capacity,
            text: content.to_owned(),
        })
    }

    /// Creates a string of the given `capacity` holding the single
    /// character `content` (Ada `Instance (Capacity, Content : Component)`).
    ///
    /// Fails when the character does not fit in `capacity` bytes.
    pub fn instance_with_char(capacity: usize, content: char) -> Result<Self, CapacityError> {
        let width = content.len_utf8();
        if width > capacity {
            return Err(CapacityError::new(width, capacity));
        }
        Ok(Self {
            capacity,
            text: content.to_string(),
        })
    }

    /// Returns the maximum number of bytes this string can hold.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the logical length in bytes (Ada `Length`).
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Returns whether the logical length is zero (Ada `Empty`).
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Returns how many more bytes fit before capacity is reached.
    pub fn remaining(&self) -> usize {
        self.capacity.saturating_sub(self.text.len())
    }

    /// Returns the logical text (Ada `Value`).
    pub fn value(&self) -> &str {
        &self.text
    }

    /// Returns the character starting at the one-based byte `position`
    /// (Ada `Value (This, Position)`).
    pub fn value_at(&self, position: usize) -> Result<char, IndexError> {
        let offset = position.checked_sub(1);
        let rest = offset.and_then(|i| self.text.get(i..));
        match rest.and_then(|tail| tail.chars().next()) {
            Some(found) => Ok(found),
            None => Err(IndexError::new(position, self.text.len())),
        }
    }

    /// Removes all content, keeping the capacity (Ada `Clear`).
    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Replaces the content with that of `source` (Ada `Copy (Source :
    /// Sequence; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `source` does not fit.
    pub fn copy_from(&mut self, source: &Self) -> Result<(), CapacityError> {
        self.copy_from_str(&source.text)
    }

    /// Replaces the content with `source` (Ada `Copy (Source : List; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `source` does not fit.
    pub fn copy_from_str(&mut self, source: &str) -> Result<(), CapacityError> {
        if source.len() > self.capacity {
            return Err(CapacityError::new(source.len(), self.capacity));
        }
        self.text.clear();
        self.text.push_str(source);
        Ok(())
    }

    /// Replaces the content with the single character `source` (Ada
    /// `Copy (Source : Component; To)`).
    ///
    /// Fails, leaving `self` unchanged, when the character does not fit.
    pub fn copy_from_char(&mut self, source: char) -> Result<(), CapacityError> {
        let width = source.len_utf8();
        if width > self.capacity {
            return Err(CapacityError::new(width, self.capacity));
        }
        self.text.clear();
        self.text.push(source);
        Ok(())
    }

    /// Concatenates two strings into a new one whose capacity is exactly
    /// the combined length (Ada `"&" (Sequence, Sequence)`).
    pub fn concat(&self, right: &Self) -> Result<Self, CapacityError> {
        self.concat_str(&right.text)
    }

    /// Concatenates `self` followed by `right` (Ada `"&" (Sequence, List)`).
    pub fn concat_str(&self, right: &str) -> Result<Self, CapacityError> {
        let total = total_length(self.text.len(), right.len())?;
        let mut text = String::with_capacity(total);
        text.push_str(&self.text);
        text.push_str(right);
        Ok(Self {
            capacity: total,
            text,
        })
    }

    /// Concatenates `left` followed by `self` (Ada `"&" (List, Sequence)`).
    pub fn prepend_str(&self, left: &str) -> Result<Self, CapacityError> {
        let total = total_length(left.len(), self.text.len())?;
        let mut text = String::with_capacity(total);
        text.push_str(left);
        text.push_str(&self.text);
        Ok(Self {
            capacity: total,
            text,
        })
    }

    /// Concatenates `self` followed by one character (Ada `"&" (Sequence,
    /// Component)`).
    pub fn concat_char(&self, right: char) -> Result<Self, CapacityError> {
        let total = total_length(self.text.len(), right.len_utf8())?;
        let mut text = String::with_capacity(total);
        text.push_str(&self.text);
        text.push(right);
        Ok(Self {
            capacity: total,
            text,
        })
    }

    /// Concatenates one character followed by `self` (Ada `"&" (Component,
    /// Sequence)`).
    pub fn prepend_char(&self, left: char) -> Result<Self, CapacityError> {
        let total = total_length(left.len_utf8(), self.text.len())?;
        let mut text = String::with_capacity(total);
        text.push(left);
        text.push_str(&self.text);
        Ok(Self {
            capacity: total,
            text,
        })
    }

    /// Appends `tail` (Ada `Append (Tail : Sequence; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `tail` does not fit.
    pub fn append(&mut self, tail: &Self) -> Result<(), CapacityError> {
        self.append_str(&tail.text)
    }

    /// Appends `tail` (Ada `Append (Tail : List; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `tail` does not fit.
    pub fn append_str(&mut self, tail: &str) -> Result<(), CapacityError> {
        self.ensure_room(tail.len())?;
        self.text.push_str(tail);
        Ok(())
    }

    /// Appends one character (Ada `Append (Tail : Component; To)`).
    ///
    /// Fails, leaving `self` unchanged, when it does not fit.
    pub fn append_char(&mut self, tail: char) -> Result<(), CapacityError> {
        self.ensure_room(tail.len_utf8())?;
        self.text.push(tail);
        Ok(())
    }

    /// Overwrites the content with `by`, beginning at the one-based byte
    /// position `start` (Ada `Amend (This, By : Sequence, Start)`).
    pub fn amend(&mut self, by: &Self, start: usize) -> Result<(), AmendError> {
        self.amend_str(&by.text, start)
    }

    /// Overwrites the content with `by`, beginning at the one-based byte
    /// position `start` (Ada `Amend (This, By : List, Start)`).
    ///
    /// `start` must lie within the current content, and the amended region
    /// may extend the length but never past the capacity. Both ends of the
    /// overwritten region must fall on character boundaries, otherwise an
    /// index error is reported. The string is unchanged on error.
    ///
    /// Note that the Ada precondition literally reads
    /// `Start - 1 in 1 .. Capacity - By'Length`, which would reject
    /// `Start = 1`; this port implements the evident intent
    /// `Start - 1 + By'Length <= Capacity`.
    pub fn amend_str(&mut self, by: &str, start: usize) -> Result<(), AmendError> {
        let length = self.text.len();
        if start == 0 || start > length {
            return Err(IndexError::new(start, length).into());
        }
        let from = start - 1;
        let new_end = total_length(from, by.len())?;
        if new_end > self.capacity {
            let error = CapacityError::new(new_end, self.capacity);
            return Err(error.into());
        }
        let to = new_end.min(length);
        if !self.text.is_char_boundary(from) {
            return Err(IndexError::new(start, length).into());
        }
        if !self.text.is_char_boundary(to) {
            return Err(IndexError::new(to + 1, length).into());
        }
        self.text.replace_range(from..to, by);
        Ok(())
    }

    /// Replaces the character at the one-based byte position `start` with
    /// `by` (Ada `Amend (This, By : Component, Start)`).
    ///
    /// The byte length changes if the two characters differ in UTF-8
    /// width; the capacity is checked accordingly.
    pub fn amend_char(&mut self, by: char, start: usize) -> Result<(), AmendError> {
        let length = self.text.len();
        let existing = self.value_at(start)?;
        let from = start - 1;
        let new_length = length - existing.len_utf8() + by.len_utf8();
        if new_length > self.capacity {
            let error = CapacityError::new(new_length, self.capacity);
            return Err(error.into());
        }
        let mut buffer = [0_u8; 4];
        let replacement: &str = by.encode_utf8(&mut buffer);
        let to = from + existing.len_utf8();
        self.text.replace_range(from..to, replacement);
        Ok(())
    }

    /// Returns the one-based byte start of the first occurrence of the
    /// content of `fragment` (Ada `Location (Fragment : Sequence; Within)`),
    /// or `None`. An empty fragment is never found.
    pub fn location_of(&self, fragment: &Self) -> Option<usize> {
        self.location_of_str(&fragment.text)
    }

    /// Returns the one-based byte start of the first occurrence of
    /// `fragment` (Ada `Location (Fragment : List; Within)`), or `None`. An
    /// empty fragment is never found.
    pub fn location_of_str(&self, fragment: &str) -> Option<usize> {
        if fragment.is_empty() {
            return None;
        }
        let found = self.text.find(fragment);
        found.map(|zero_based| zero_based + 1)
    }

    /// Returns the one-based byte position of the first occurrence of
    /// `item` (Ada `Location (Fragment : Component; Within)`), or `None`.
    pub fn location_of_char(&self, item: char) -> Option<usize> {
        let found = self.text.find(item);
        found.map(|zero_based| zero_based + 1)
    }

    /// Returns whether `item` occurs in the text (Ada `Contains`).
    pub fn contains_char(&self, item: char) -> bool {
        self.text.contains(item)
    }

    /// Returns whether `fragment` occurs in the text. An empty fragment is
    /// always contained (Ada `Contains (Within, Fragment : List)`).
    pub fn contains_str(&self, fragment: &str) -> bool {
        self.text.contains(fragment)
    }

    /// Returns whether the text of `fragment` occurs in the text. An empty
    /// fragment is always contained.
    pub fn contains(&self, fragment: &Self) -> bool {
        self.contains_str(&fragment.text)
    }

    /// Returns whether `fragment` occurs starting exactly at the one-based
    /// byte position `start` (Ada `Contains_At`). An empty fragment is
    /// found at every position from 1 to `len() + 1`.
    pub fn contains_at_str(&self, start: usize, fragment: &str) -> bool {
        let Some(from) = start.checked_sub(1) else {
            return false;
        };
        let Some(to) = from.checked_add(fragment.len()) else {
            return false;
        };
        self.text.as_bytes().get(from..to) == Some(fragment.as_bytes())
    }

    /// Returns whether the text of `fragment` occurs starting exactly at
    /// the one-based byte position `start`.
    pub fn contains_at(&self, start: usize, fragment: &Self) -> bool {
        self.contains_at_str(start, &fragment.text)
    }

    /// Returns whether the character starting at the one-based byte
    /// `position` equals `item`.
    pub fn contains_at_char(&self, position: usize, item: char) -> bool {
        let Some(offset) = position.checked_sub(1) else {
            return false;
        };
        let rest = self.text.get(offset..);
        rest.is_some_and(|tail| tail.starts_with(item))
    }

    /// Returns whether the content is exactly the single character `item`
    /// (Ada `"=" (Sequence, Component)`).
    pub fn eq_char(&self, item: char) -> bool {
        let mut chars = self.text.chars();
        chars.next() == Some(item) && chars.next().is_none()
    }

    /// Returns whether `original` and `current` agree everywhere except in
    /// the slice of `slice_length` bytes starting at the one-based byte
    /// position `slice_start` (Ada ghost function `Unchanged`).
    ///
    /// Returns `false` when the Ada preconditions are not met: equal
    /// capacities, `slice_start` within the original content, and the slice
    /// fitting in the capacity.
    pub fn unchanged(
        original: &Self,
        current: &Self,
        slice_start: usize,
        slice_length: usize,
    ) -> bool {
        let same_capacity = original.capacity == current.capacity;
        let valid_start = (1..=original.text.len()).contains(&slice_start);
        if !same_capacity || !valid_start {
            return false;
        }
        let before = slice_start - 1;
        let Some(resume) = before.checked_add(slice_length) else {
            return false;
        };
        if resume > original.capacity {
            return false;
        }
        let end = original.text.len();
        let old = original.text.as_bytes();
        let new = current.text.as_bytes();
        let prefix_same = old.get(..before) == new.get(..before);
        let suffix_same = resume >= end || old.get(resume..end) == new.get(resume..end);
        prefix_same && suffix_same
    }

    /// Fails unless `extra` more bytes fit within the capacity.
    fn ensure_room(&self, extra: usize) -> Result<(), CapacityError> {
        match self.text.len().checked_add(extra) {
            Some(total) if total <= self.capacity => Ok(()),
            Some(total) => Err(CapacityError::new(total, self.capacity)),
            None => Err(CapacityError::new(usize::MAX, self.capacity)),
        }
    }
}

/// Slides a string into a fresh owned `String` (Ada `Normalized`).
///
/// Ada strings may have arbitrary bounds; Rust strings are always
/// zero-based, so this is simply an owned copy.
pub fn normalized(text: &str) -> String {
    text.to_owned()
}

impl Default for BoundedString {
    fn default() -> Self {
        Self::null_string()
    }
}

impl AsRef<str> for BoundedString {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for BoundedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq for BoundedString {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for BoundedString {}

impl PartialEq<str> for BoundedString {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for BoundedString {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<BoundedString> for str {
    fn eq(&self, other: &BoundedString) -> bool {
        self == other.text
    }
}

impl PartialEq<BoundedString> for &str {
    fn eq(&self, other: &BoundedString) -> bool {
        *self == other.text
    }
}

impl Hash for BoundedString {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Text = BoundedString;

    fn text(capacity: usize, content: &str) -> BoundedString {
        let result = BoundedString::instance_with_capacity(capacity, content);
        result.unwrap()
    }

    #[test]
    fn null_string_is_empty_with_zero_capacity() {
        let null = BoundedString::null_string();
        assert_eq!(null.capacity(), 0);
        assert!(null.is_empty());
        assert_eq!(null.value(), "");
        assert_eq!(null, BoundedString::default());
        assert_eq!(null.to_string(), "");
    }

    #[test]
    fn instance_variants() {
        let s = BoundedString::instance("abc");
        assert_eq!(s.capacity(), 3);
        assert_eq!(s.len(), 3);
        assert_eq!(s.remaining(), 0);
        let roomy = text(10, "abc");
        assert_eq!(roomy.capacity(), 10);
        assert_eq!(roomy.remaining(), 7);
        let exact = text(3, "abc");
        assert_eq!(exact, "abc");
        let result = BoundedString::instance_with_capacity(2, "abc");
        assert_eq!(result, Err(CapacityError::new(3, 2)));
    }

    #[test]
    fn instance_with_char_checks_utf8_width() {
        let s = BoundedString::instance_with_char(1, 'a').unwrap();
        assert_eq!(s, "a");
        assert!(BoundedString::instance_with_char(0, 'a').is_err());
        assert!(BoundedString::instance_with_char(1, 'é').is_err());
        assert!(BoundedString::instance_with_char(2, 'é').is_ok());
    }

    #[test]
    fn value_at_is_one_based() {
        let s = text(5, "abc");
        assert_eq!(s.value_at(1), Ok('a'));
        assert_eq!(s.value_at(3), Ok('c'));
        assert_eq!(s.value_at(0), Err(IndexError::new(0, 3)));
        assert_eq!(s.value_at(4), Err(IndexError::new(4, 3)));
        let multi = text(5, "aé");
        assert_eq!(multi.value_at(2), Ok('é'));
        assert!(multi.value_at(3).is_err());
    }

    #[test]
    fn clear_and_copy() {
        let mut s = text(4, "abcd");
        s.clear();
        assert!(s.is_empty());
        assert_eq!(s.capacity(), 4);
        s.copy_from(&text(9, "xyz")).unwrap();
        assert_eq!(s, "xyz");
        s.copy_from_str("hi").unwrap();
        assert_eq!(s, "hi");
        s.copy_from_char('q').unwrap();
        assert_eq!(s, "q");
    }

    #[test]
    fn copy_overflow_leaves_target_unchanged() {
        let mut s = text(2, "ab");
        let too_big = Err(CapacityError::new(3, 2));
        assert_eq!(s.copy_from_str("abc"), too_big);
        let source = text(5, "abc");
        assert_eq!(s.copy_from(&source), too_big);
        assert_eq!(s.copy_from_char('é'), Ok(()));
        assert_eq!(s, "é");
        let mut tiny = text(1, "a");
        let wide = Err(CapacityError::new(2, 1));
        assert_eq!(tiny.copy_from_char('é'), wide);
        assert_eq!(tiny, "a");
        let mut zero = BoundedString::new(0);
        assert!(zero.copy_from_char('a').is_err());
    }

    #[test]
    fn equality_ignores_capacity_and_compares_str() {
        let a = text(3, "abc");
        let b = text(30, "abc");
        assert_eq!(a, b);
        assert_ne!(a, text(3, "abd"));
        assert_eq!(a, "abc");
        assert!("abc" == a);
        let plain: &str = "abc";
        assert!(*plain == a);
        assert!(!a.eq_char('a'));
        assert!(text(1, "z").eq_char('z'));
        assert!(!BoundedString::new(1).eq_char('z'));
    }

    #[test]
    fn concat_variants() {
        let left = text(10, "ab");
        let right = text(10, "cd");
        let both = left.concat(&right).unwrap();
        assert_eq!(both, "abcd");
        assert_eq!(both.capacity(), 4);
        assert_eq!(left.concat_str("xyz").unwrap().capacity(), 5);
        assert_eq!(right.prepend_str("ab").unwrap(), "abcd");
        assert_eq!(left.concat_char('c').unwrap(), "abc");
        assert_eq!(left.prepend_char('z').unwrap(), "zab");
        assert_eq!(left.concat_char('é').unwrap().capacity(), 4);
        assert_eq!(left.prepend_char('é').unwrap().capacity(), 4);
    }

    #[test]
    fn concat_with_empty_operands() {
        let empty = BoundedString::null_string();
        let s = text(4, "a");
        assert_eq!(empty.concat(&s).unwrap(), "a");
        assert_eq!(s.concat(&empty).unwrap(), "a");
        assert!(empty.concat_str("").unwrap().is_empty());
    }

    #[test]
    fn append_boundaries() {
        let mut s = BoundedString::new(5);
        s.append_char('a').unwrap();
        s.append_str("bc").unwrap();
        s.append(&text(2, "de")).unwrap();
        assert_eq!(s, "abcde");
        assert_eq!(s.remaining(), 0);
        let one_over = Err(CapacityError::new(6, 5));
        assert_eq!(s.append_char('f'), one_over);
        assert_eq!(s.append_str("fg"), Err(CapacityError::new(7, 5)));
        let extra = text(1, "f");
        assert_eq!(s.append(&extra), one_over);
        assert_eq!(s, "abcde");
        s.append_str("").unwrap();
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn amend_overwrites_and_extends() {
        let mut s = text(6, "abcd");
        s.amend_str("XY", 2).unwrap();
        assert_eq!(s, "aXYd");
        s.amend(&text(1, "Q"), 1).unwrap();
        assert_eq!(s, "QXYd");
        s.amend_char('z', 4).unwrap();
        assert_eq!(s, "QXYz");
        s.amend_str("123", 4).unwrap();
        assert_eq!(s, "QXY123");
        assert_eq!(s.len(), 6);
    }

    #[test]
    fn amend_errors() {
        let mut s = text(4, "abc");
        let capacity = AmendError::Capacity(CapacityError::new(5, 4));
        assert_eq!(s.amend_str("xyz", 3), Err(capacity));
        let zero = AmendError::Index(IndexError::new(0, 3));
        assert_eq!(s.amend_str("x", 0), Err(zero));
        let beyond = AmendError::Index(IndexError::new(4, 3));
        assert_eq!(s.amend_str("x", 4), Err(beyond));
        assert_eq!(s.amend_char('x', 4), Err(beyond));
        assert_eq!(s.amend_char('x', 0), Err(zero));
        assert_eq!(s, "abc");
        s.amend_str("", 2).unwrap();
        assert_eq!(s, "abc");
    }

    #[test]
    fn amend_respects_char_boundaries() {
        let mut s = text(8, "aéb");
        assert!(s.amend_str("x", 3).is_err());
        assert!(s.amend_char('x', 3).is_err());
        assert!(s.amend_str("x", 2).is_err());
        assert_eq!(s, "aéb");
        s.amend_str("xyz", 2).unwrap();
        assert_eq!(s, "axyz");
        let mut wide = text(4, "abc");
        wide.amend_char('é', 2).unwrap();
        assert_eq!(wide, "aéc");
        assert!(wide.amend_char('€', 1).is_err());
        let mut full = text(3, "abc");
        assert!(full.amend_char('é', 1).is_err());
        assert_eq!(full, "abc");
    }

    #[test]
    fn location_is_one_based() {
        let s = text(9, "abcabc");
        assert_eq!(s.location_of_str("bc"), Some(2));
        assert_eq!(s.location_of_str("abc"), Some(1));
        assert_eq!(s.location_of_str("cab"), Some(3));
        assert_eq!(s.location_of(&text(2, "ca")), Some(3));
        assert_eq!(s.location_of_char('c'), Some(3));
        assert_eq!(s.location_of_str("abd"), None);
        assert_eq!(s.location_of_str(""), None);
        assert_eq!(s.location_of_str("abcabcabc"), None);
        assert_eq!(s.location_of_char('z'), None);
        assert_eq!(s.location_of(&BoundedString::new(3)), None);
    }

    #[test]
    fn contains_variants() {
        let s = text(9, "hello");
        assert!(s.contains_char('e'));
        assert!(!s.contains_char('z'));
        assert!(s.contains_str("ell"));
        assert!(s.contains_str(""));
        assert!(!s.contains_str("hello!"));
        assert!(s.contains(&text(2, "lo")));
        assert!(s.contains(&BoundedString::null_string()));
        assert!(BoundedString::null_string().contains_str(""));
    }

    #[test]
    fn contains_at_variants() {
        let s = text(9, "hello");
        assert!(s.contains_at_str(1, "he"));
        assert!(s.contains_at_str(4, "lo"));
        assert!(!s.contains_at_str(4, "lop"));
        assert!(!s.contains_at_str(0, "h"));
        assert!(s.contains_at(2, &text(1, "e")));
        assert!(s.contains_at_char(5, 'o'));
        assert!(!s.contains_at_char(6, 'o'));
        assert!(!s.contains_at_char(0, 'h'));
        assert!(!s.contains_at_char(1, 'e'));
    }

    #[test]
    fn contains_at_empty_fragment_boundaries() {
        let s = text(9, "abc");
        assert!(s.contains_at_str(1, ""));
        assert!(s.contains_at_str(4, ""));
        assert!(!s.contains_at_str(5, ""));
        assert!(!s.contains_at_str(0, ""));
        assert!(!s.contains_at_str(usize::MAX, "ab"));
        let multi = text(9, "aé");
        assert!(!multi.contains_at_char(3, 'é'));
        assert!(multi.contains_at_char(2, 'é'));
    }

    #[test]
    fn unchanged_after_amend() {
        let original = text(8, "abcdef");
        let mut current = original.clone();
        current.amend_str("XY", 2).unwrap();
        assert!(Text::unchanged(&original, &current, 2, 2));
        assert!(!Text::unchanged(&original, &current, 3, 2));
        assert!(!Text::unchanged(&original, &current, 1, 1));
    }

    #[test]
    fn unchanged_precondition_failures() {
        let original = text(6, "abc");
        let other = text(7, "abc");
        assert!(!Text::unchanged(&original, &other, 1, 1));
        assert!(!Text::unchanged(&original, &original, 0, 1));
        assert!(!Text::unchanged(&original, &original, 4, 1));
        assert!(!Text::unchanged(&original, &original, 1, 7));
        assert!(!Text::unchanged(&original, &original, 1, usize::MAX));
        assert!(Text::unchanged(&original, &original, 1, 3));
    }

    #[test]
    fn display_as_ref_hash_and_normalized() {
        use std::collections::hash_map::DefaultHasher;
        fn digest(s: &BoundedString) -> u64 {
            let mut hasher = DefaultHasher::new();
            s.hash(&mut hasher);
            hasher.finish()
        }
        let s = text(9, "abc");
        assert_eq!(format!("{s}"), "abc");
        assert_eq!(AsRef::<str>::as_ref(&s), "abc");
        assert_eq!(digest(&s), digest(&text(3, "abc")));
        assert_eq!(normalized("abc"), "abc".to_string());
    }
}
