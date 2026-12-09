//! Capacity-checked sequences, ported from the Ada generic package
//! `Bounded_Dynamic_Arrays`.
//!
//! A [`BoundedSequence`] wraps a `Vec` together with a fixed capacity: the
//! maximum number of components it may ever hold. Only the logical content
//! (the first `len()` components) is observable. Operations whose Ada
//! preconditions concern capacity return [`CapacityError`] instead of
//! violating them; the container is left unchanged on error.
//!
//! As in the Ada original, positions given to and returned by the
//! sequence operations are **one-based**, and equality compares logical
//! content only (capacity is ignored).

use std::hash::{Hash, Hasher};

use crate::errors::{AmendError, CapacityError, IndexError};

/// Physical maximum for the length of any sequence (Ada `Maximum_Length`).
pub const MAXIMUM_LENGTH: usize = usize::MAX >> 1;

/// Adds two lengths, failing when the sum exceeds [`MAXIMUM_LENGTH`].
pub(crate) fn total_length(first: usize, second: usize) -> Result<usize, CapacityError> {
    match first.checked_add(second) {
        Some(total) if total <= MAXIMUM_LENGTH => Ok(total),
        Some(total) => Err(CapacityError::new(total, MAXIMUM_LENGTH)),
        None => Err(CapacityError::new(usize::MAX, MAXIMUM_LENGTH)),
    }
}

/// Fails unless `extra` more units fit within `capacity` on top of `current`.
pub(crate) fn check_fits(
    current: usize,
    extra: usize,
    capacity: usize,
) -> Result<(), CapacityError> {
    match current.checked_add(extra) {
        Some(total) if total <= capacity => Ok(()),
        Some(total) => Err(CapacityError::new(total, capacity)),
        None => Err(CapacityError::new(usize::MAX, capacity)),
    }
}

/// Slides a list into a fresh zero-based vector (Ada `Normalized`).
///
/// Ada arrays may have arbitrary bounds; Rust slices are always
/// zero-based, so this is simply an owned copy.
pub fn normalized<T: Clone>(list: &[T]) -> Vec<T> {
    list.to_vec()
}

/// A sequence of `T` with a fixed capacity and a logical current length.
#[derive(Debug, Clone)]
pub struct BoundedSequence<T> {
    capacity: usize,
    items: Vec<T>,
}

impl<T> BoundedSequence<T> {
    /// Creates an empty sequence able to hold up to `capacity` components.
    pub const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            items: Vec::new(),
        }
    }

    /// Returns the empty, zero-capacity sequence (Ada `Null_Sequence`).
    pub const fn null_sequence() -> Self {
        Self::new(0)
    }

    /// Creates a sequence of the given `capacity` holding the single
    /// component `content`.
    ///
    /// Fails when `capacity` is zero (Ada precondition `Capacity >= 1`).
    pub fn instance_with_item(capacity: usize, content: T) -> Result<Self, CapacityError> {
        if capacity == 0 {
            return Err(CapacityError::new(1, 0));
        }
        Ok(Self {
            capacity,
            items: vec![content],
        })
    }

    /// Returns the maximum number of components this sequence can hold.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the logical length (Ada `Length`).
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns whether the logical length is zero (Ada `Empty`).
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns how many more components fit before capacity is reached.
    pub fn remaining(&self) -> usize {
        self.capacity.saturating_sub(self.items.len())
    }

    /// Returns the logical content (Ada `Value`).
    pub fn value(&self) -> &[T] {
        &self.items
    }

    /// Returns an iterator over the logical content.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    /// Returns the component at the one-based `position` (Ada
    /// `Value (This, Position)`).
    pub fn value_at(&self, position: usize) -> Result<&T, IndexError> {
        let offset = position.checked_sub(1);
        match offset.and_then(|i| self.items.get(i)) {
            Some(item) => Ok(item),
            None => Err(IndexError::new(position, self.items.len())),
        }
    }

    /// Removes all content, keeping the capacity (Ada `Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Replaces the content with the single component `source` (Ada
    /// `Copy (Source : Component; To)`).
    ///
    /// Fails, leaving the sequence unchanged, when the capacity is zero.
    pub fn copy_from_item(&mut self, source: T) -> Result<(), CapacityError> {
        if self.capacity == 0 {
            return Err(CapacityError::new(1, 0));
        }
        self.items.clear();
        self.items.push(source);
        Ok(())
    }

    /// Appends one component (Ada `Append (Tail : Component; To)`).
    pub fn append_item(&mut self, tail: T) -> Result<(), CapacityError> {
        self.ensure_room(1)?;
        self.items.push(tail);
        Ok(())
    }

    /// Overwrites the component at the one-based position `start` (Ada
    /// `Amend (This, By : Component, Start)`). The length is unchanged.
    pub fn amend_item(&mut self, by: T, start: usize) -> Result<(), IndexError> {
        let length = self.items.len();
        let offset = start.checked_sub(1);
        let slot = offset.and_then(|i| self.items.get_mut(i));
        match slot {
            Some(target) => {
                *target = by;
                Ok(())
            }
            None => Err(IndexError::new(start, length)),
        }
    }

    /// Fails unless `extra` more components fit within the capacity.
    fn ensure_room(&self, extra: usize) -> Result<(), CapacityError> {
        check_fits(self.items.len(), extra, self.capacity)
    }
}

impl<T: Clone> BoundedSequence<T> {
    /// Creates a sequence whose capacity equals the length of `content`
    /// (Ada `Instance (Content : List)`).
    pub fn instance(content: &[T]) -> Self {
        Self {
            capacity: content.len(),
            items: content.to_vec(),
        }
    }

    /// Creates a sequence of the given `capacity` holding `content` (Ada
    /// `Instance (Capacity, Content : List)`).
    ///
    /// Fails when `content` is longer than `capacity`.
    pub fn instance_with_capacity(capacity: usize, content: &[T]) -> Result<Self, CapacityError> {
        if content.len() > capacity {
            return Err(CapacityError::new(content.len(), capacity));
        }
        Ok(Self {
            capacity,
            items: content.to_vec(),
        })
    }

    /// Replaces the content with that of `source` (Ada `Copy (Source :
    /// Sequence; To)`). Only the logical value is copied.
    ///
    /// Fails, leaving `self` unchanged, when `source` does not fit.
    pub fn copy_from(&mut self, source: &Self) -> Result<(), CapacityError> {
        self.copy_from_slice(&source.items)
    }

    /// Replaces the content with `source` (Ada `Copy (Source : List; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `source` does not fit.
    pub fn copy_from_slice(&mut self, source: &[T]) -> Result<(), CapacityError> {
        if source.len() > self.capacity {
            return Err(CapacityError::new(source.len(), self.capacity));
        }
        self.items.clear();
        self.items.extend_from_slice(source);
        Ok(())
    }

    /// Concatenates two sequences into a new one whose capacity is exactly
    /// the combined length (Ada `"&" (Sequence, Sequence)`).
    pub fn concat(&self, right: &Self) -> Result<Self, CapacityError> {
        self.concat_slice(&right.items)
    }

    /// Concatenates `self` followed by `right` (Ada `"&" (Sequence, List)`).
    pub fn concat_slice(&self, right: &[T]) -> Result<Self, CapacityError> {
        let total = total_length(self.items.len(), right.len())?;
        let mut items = Vec::with_capacity(total);
        items.extend_from_slice(&self.items);
        items.extend_from_slice(right);
        Ok(Self {
            capacity: total,
            items,
        })
    }

    /// Concatenates `left` followed by `self` (Ada `"&" (List, Sequence)`).
    pub fn prepend_slice(&self, left: &[T]) -> Result<Self, CapacityError> {
        let total = total_length(left.len(), self.items.len())?;
        let mut items = Vec::with_capacity(total);
        items.extend_from_slice(left);
        items.extend_from_slice(&self.items);
        Ok(Self {
            capacity: total,
            items,
        })
    }

    /// Concatenates `self` followed by one component (Ada `"&" (Sequence,
    /// Component)`).
    pub fn concat_item(&self, right: T) -> Result<Self, CapacityError> {
        let total = total_length(self.items.len(), 1)?;
        let mut items = Vec::with_capacity(total);
        items.extend_from_slice(&self.items);
        items.push(right);
        Ok(Self {
            capacity: total,
            items,
        })
    }

    /// Concatenates one component followed by `self` (Ada `"&" (Component,
    /// Sequence)`).
    pub fn prepend_item(&self, left: T) -> Result<Self, CapacityError> {
        let total = total_length(1, self.items.len())?;
        let mut items = Vec::with_capacity(total);
        items.push(left);
        items.extend_from_slice(&self.items);
        Ok(Self {
            capacity: total,
            items,
        })
    }

    /// Appends `tail` (Ada `Append (Tail : Sequence; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `tail` does not fit.
    pub fn append(&mut self, tail: &Self) -> Result<(), CapacityError> {
        self.append_slice(&tail.items)
    }

    /// Appends `tail` (Ada `Append (Tail : List; To)`).
    ///
    /// Fails, leaving `self` unchanged, when `tail` does not fit.
    pub fn append_slice(&mut self, tail: &[T]) -> Result<(), CapacityError> {
        self.ensure_room(tail.len())?;
        self.items.extend_from_slice(tail);
        Ok(())
    }

    /// Overwrites the content with `by`, beginning at the one-based
    /// position `start` (Ada `Amend (This, By : Sequence, Start)`).
    pub fn amend(&mut self, by: &Self, start: usize) -> Result<(), AmendError> {
        self.amend_slice(&by.items, start)
    }

    /// Overwrites the content with `by`, beginning at the one-based
    /// position `start` (Ada `Amend (This, By : List, Start)`).
    ///
    /// `start` must lie within the current content, and the amended region
    /// may extend the length but never past the capacity. The sequence is
    /// unchanged on error.
    ///
    /// Note that the Ada precondition literally reads
    /// `Start - 1 in 1 .. Capacity - By'Length`, which would reject
    /// `Start = 1`; this port implements the evident intent
    /// `Start - 1 + By'Length <= Capacity`.
    pub fn amend_slice(&mut self, by: &[T], start: usize) -> Result<(), AmendError> {
        let length = self.items.len();
        if start == 0 || start > length {
            return Err(IndexError::new(start, length).into());
        }
        let from = start - 1;
        let new_end = total_length(from, by.len())?;
        if new_end > self.capacity {
            let error = CapacityError::new(new_end, self.capacity);
            return Err(error.into());
        }
        let overlap = by.len().min(length - from);
        let target = &mut self.items[from..from + overlap];
        target.clone_from_slice(&by[..overlap]);
        self.items.extend_from_slice(&by[overlap..]);
        Ok(())
    }
}

impl<T: PartialEq> BoundedSequence<T> {
    /// Returns whether the content is exactly the single component `item`
    /// (Ada `"=" (Sequence, Component)`).
    pub fn eq_item(&self, item: &T) -> bool {
        matches!(self.items.as_slice(), [only] if only == item)
    }

    /// Returns the one-based start of the first occurrence of the content
    /// of `fragment` within `self` (Ada `Location (Fragment : Sequence;
    /// Within)`), or `None`. An empty fragment is never found.
    pub fn location_of(&self, fragment: &Self) -> Option<usize> {
        self.location_of_slice(&fragment.items)
    }

    /// Returns the one-based start of the first occurrence of `fragment`
    /// (Ada `Location (Fragment : List; Within)`), or `None`. An empty
    /// fragment is never found.
    pub fn location_of_slice(&self, fragment: &[T]) -> Option<usize> {
        let width = fragment.len();
        if width == 0 || width > self.items.len() {
            return None;
        }
        let mut windows = self.items.windows(width);
        let found = windows.position(|w| w == fragment);
        found.map(|zero_based| zero_based + 1)
    }

    /// Returns the one-based position of the first occurrence of `item`
    /// (Ada `Location (Fragment : Component; Within)`), or `None`.
    pub fn location_of_item(&self, item: &T) -> Option<usize> {
        let found = self.items.iter().position(|c| c == item);
        found.map(|zero_based| zero_based + 1)
    }

    /// Returns whether `item` occurs in the content (Ada `Contains`).
    pub fn contains_item(&self, item: &T) -> bool {
        self.items.contains(item)
    }

    /// Returns whether `fragment` occurs in the content. An empty fragment
    /// is always contained (Ada `Contains (Within, Fragment : List)`).
    pub fn contains_slice(&self, fragment: &[T]) -> bool {
        fragment.is_empty() || self.location_of_slice(fragment).is_some()
    }

    /// Returns whether the content of `fragment` occurs in the content. An
    /// empty fragment is always contained.
    pub fn contains(&self, fragment: &Self) -> bool {
        self.contains_slice(&fragment.items)
    }

    /// Returns whether `fragment` occurs starting exactly at the one-based
    /// position `start` (Ada `Contains_At`). An empty fragment is found at
    /// every position from 1 to `len() + 1`.
    pub fn contains_at_slice(&self, start: usize, fragment: &[T]) -> bool {
        let Some(from) = start.checked_sub(1) else {
            return false;
        };
        let Some(to) = from.checked_add(fragment.len()) else {
            return false;
        };
        self.items.get(from..to) == Some(fragment)
    }

    /// Returns whether the content of `fragment` occurs starting exactly at
    /// the one-based position `start`.
    pub fn contains_at(&self, start: usize, fragment: &Self) -> bool {
        self.contains_at_slice(start, &fragment.items)
    }

    /// Returns whether the component at the one-based `position` equals
    /// `item`.
    pub fn contains_at_item(&self, position: usize, item: &T) -> bool {
        let Some(offset) = position.checked_sub(1) else {
            return false;
        };
        self.items.get(offset) == Some(item)
    }

    /// Returns whether `original` and `current` agree everywhere except in
    /// the slice of `slice_length` components starting at the one-based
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
        let valid_start = (1..=original.items.len()).contains(&slice_start);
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
        let end = original.items.len();
        let prefix_same = original.items.get(..before) == current.items.get(..before);
        let tail_original = original.items.get(resume..end);
        let tail_current = current.items.get(resume..end);
        let suffix_same = resume >= end || tail_original == tail_current;
        prefix_same && suffix_same
    }
}

impl<T> Default for BoundedSequence<T> {
    fn default() -> Self {
        Self::null_sequence()
    }
}

impl<T> AsRef<[T]> for BoundedSequence<T> {
    fn as_ref(&self) -> &[T] {
        &self.items
    }
}

impl<'a, T> IntoIterator for &'a BoundedSequence<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<T: PartialEq> PartialEq for BoundedSequence<T> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<T: Eq> Eq for BoundedSequence<T> {}

impl<T: PartialEq> PartialEq<[T]> for BoundedSequence<T> {
    fn eq(&self, other: &[T]) -> bool {
        self.items.as_slice() == other
    }
}

impl<T: PartialEq, const N: usize> PartialEq<[T; N]> for BoundedSequence<T> {
    fn eq(&self, other: &[T; N]) -> bool {
        self.items.as_slice() == other.as_slice()
    }
}

impl<T: PartialEq> PartialEq<BoundedSequence<T>> for [T] {
    fn eq(&self, other: &BoundedSequence<T>) -> bool {
        self == other.items.as_slice()
    }
}

impl<T: Hash> Hash for BoundedSequence<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.items.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Seq = BoundedSequence<i32>;

    fn seq(capacity: usize, content: &[i32]) -> Seq {
        Seq::instance_with_capacity(capacity, content).unwrap()
    }

    #[test]
    fn null_sequence_is_empty_with_zero_capacity() {
        let null = Seq::null_sequence();
        assert_eq!(null.capacity(), 0);
        assert_eq!(null.len(), 0);
        assert!(null.is_empty());
        assert_eq!(null, Seq::default());
        assert!(null.value().is_empty());
    }

    #[test]
    fn new_is_empty_with_requested_capacity() {
        let s = Seq::new(4);
        assert!(s.is_empty());
        assert_eq!(s.capacity(), 4);
        assert_eq!(s.remaining(), 4);
    }

    #[test]
    fn instance_uses_content_length_as_capacity() {
        let s = Seq::instance(&[1, 2, 3]);
        assert_eq!(s.capacity(), 3);
        assert_eq!(s.len(), 3);
        assert_eq!(s.value(), &[1, 2, 3]);
        let empty = Seq::instance(&[]);
        assert_eq!(empty.capacity(), 0);
        assert!(empty.is_empty());
    }

    #[test]
    fn instance_with_capacity_boundaries() {
        let exact = seq(3, &[1, 2, 3]);
        assert_eq!(exact.remaining(), 0);
        let roomy = seq(10, &[1, 2, 3]);
        assert_eq!(roomy.capacity(), 10);
        assert_eq!(roomy.len(), 3);
        let err = Seq::instance_with_capacity(2, &[1, 2, 3]).unwrap_err();
        assert_eq!(err, CapacityError::new(3, 2));
    }

    #[test]
    fn instance_with_item_requires_capacity() {
        let s = Seq::instance_with_item(3, 7).unwrap();
        assert_eq!(s.value(), &[7]);
        assert_eq!(s.capacity(), 3);
        assert!(s.eq_item(&7));
        let err = Seq::instance_with_item(0, 7).unwrap_err();
        assert_eq!(err, CapacityError::new(1, 0));
    }

    #[test]
    fn value_at_is_one_based() {
        let s = seq(5, &[10, 20, 30]);
        assert_eq!(s.value_at(1), Ok(&10));
        assert_eq!(s.value_at(3), Ok(&30));
        assert_eq!(s.value_at(0), Err(IndexError::new(0, 3)));
        assert_eq!(s.value_at(4), Err(IndexError::new(4, 3)));
    }

    #[test]
    fn clear_keeps_capacity() {
        let mut s = seq(5, &[1, 2]);
        s.clear();
        assert!(s.is_empty());
        assert_eq!(s.capacity(), 5);
    }

    #[test]
    fn copy_from_variants() {
        let source = seq(9, &[1, 2, 3]);
        let mut target = Seq::new(3);
        target.copy_from(&source).unwrap();
        assert_eq!(target, source);
        assert_eq!(target.capacity(), 3);

        target.copy_from_slice(&[8, 9]).unwrap();
        assert_eq!(target.value(), &[8, 9]);

        target.copy_from_item(5).unwrap();
        assert_eq!(target.value(), &[5]);
    }

    #[test]
    fn copy_overflow_leaves_target_unchanged() {
        let mut target = seq(2, &[1, 2]);
        let err = target.copy_from_slice(&[1, 2, 3]).unwrap_err();
        assert_eq!(err, CapacityError::new(3, 2));
        assert_eq!(target.value(), &[1, 2]);
        let big = seq(5, &[1, 2, 3]);
        assert!(target.copy_from(&big).is_err());
        assert_eq!(target.value(), &[1, 2]);
        let mut zero = Seq::new(0);
        assert!(zero.copy_from_item(1).is_err());
        assert!(zero.is_empty());
    }

    #[test]
    fn equality_ignores_capacity() {
        let a = seq(3, &[1, 2, 3]);
        let b = seq(100, &[1, 2, 3]);
        assert_eq!(a, b);
        assert_ne!(a, seq(3, &[1, 2, 4]));
        assert_eq!(a, [1, 2, 3]);
        assert!(a == *[1, 2, 3].as_slice());
        assert!(*[1, 2, 3].as_slice() == a);
        assert!(!a.eq_item(&1));
        assert_eq!(Seq::new(0), Seq::new(7));
    }

    #[test]
    fn eq_item_requires_length_one() {
        let single = seq(4, &[5]);
        assert!(single.eq_item(&5));
        assert!(!single.eq_item(&6));
        assert!(!Seq::new(1).eq_item(&5));
    }

    #[test]
    fn normalized_copies() {
        assert_eq!(normalized(&[3, 4]), vec![3, 4]);
    }

    #[test]
    fn concat_capacity_is_combined_length() {
        let left = seq(10, &[1, 2]);
        let right = seq(10, &[3]);
        let both = left.concat(&right).unwrap();
        assert_eq!(both.value(), &[1, 2, 3]);
        assert_eq!(both.capacity(), 3);

        let with_slice = left.concat_slice(&[7, 8]).unwrap();
        assert_eq!(with_slice.value(), &[1, 2, 7, 8]);
        assert_eq!(with_slice.capacity(), 4);

        let prefixed = right.prepend_slice(&[0, 0]).unwrap();
        assert_eq!(prefixed.value(), &[0, 0, 3]);
        assert_eq!(prefixed.capacity(), 3);

        let tail = left.concat_item(9).unwrap();
        assert_eq!(tail.value(), &[1, 2, 9]);
        assert_eq!(tail.capacity(), 3);

        let head = left.prepend_item(9).unwrap();
        assert_eq!(head.value(), &[9, 1, 2]);
        assert_eq!(head.capacity(), 3);
    }

    #[test]
    fn concat_with_empty_operands() {
        let empty = Seq::null_sequence();
        let s = seq(4, &[1]);
        assert_eq!(empty.concat(&s).unwrap().value(), &[1]);
        assert_eq!(s.concat(&empty).unwrap().value(), &[1]);
        assert!(empty.concat_slice(&[]).unwrap().is_empty());
    }

    #[test]
    fn concat_overflow_of_maximum_length() {
        let s = seq(2, &[1, 2]);
        let max = MAXIMUM_LENGTH;
        let err = total_length(max, 1).unwrap_err();
        assert_eq!(err, CapacityError::new(max + 1, max));
        let wrapped = total_length(usize::MAX, 1).unwrap_err();
        assert_eq!(wrapped.required, usize::MAX);
        assert_eq!(total_length(max - 2, 2), Ok(max));
        assert!(s.concat_item(3).is_ok());
    }

    #[test]
    fn append_within_capacity() {
        let mut s = Seq::new(5);
        s.append_item(1).unwrap();
        s.append_slice(&[2, 3]).unwrap();
        s.append(&seq(2, &[4, 5])).unwrap();
        assert_eq!(s.value(), &[1, 2, 3, 4, 5]);
        assert_eq!(s.remaining(), 0);
    }

    #[test]
    fn append_overflow_is_rejected_and_harmless() {
        let mut s = seq(3, &[1, 2]);
        let expected = Err(CapacityError::new(4, 3));
        assert_eq!(s.append_slice(&[3, 4]), expected);
        let pair = seq(2, &[3, 4]);
        assert_eq!(s.append(&pair), expected);
        assert_eq!(s.value(), &[1, 2]);
        s.append_item(3).unwrap();
        assert_eq!(s.append_item(4), expected);
        assert_eq!(s.value(), &[1, 2, 3]);
        s.append_slice(&[]).unwrap();
        assert_eq!(s.len(), 3);
    }

    #[test]
    fn amend_overwrites_in_place() {
        let mut s = seq(6, &[1, 2, 3, 4]);
        s.amend_slice(&[9, 9], 2).unwrap();
        assert_eq!(s.value(), &[1, 9, 9, 4]);
        s.amend(&seq(2, &[7]), 1).unwrap();
        assert_eq!(s.value(), &[7, 9, 9, 4]);
        s.amend_item(0, 4).unwrap();
        assert_eq!(s.value(), &[7, 9, 9, 0]);
    }

    #[test]
    fn amend_may_extend_length_up_to_capacity() {
        let mut s = seq(5, &[1, 2, 3]);
        s.amend_slice(&[8, 8, 8], 3).unwrap();
        assert_eq!(s.value(), &[1, 2, 8, 8, 8]);
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn amend_errors() {
        let mut s = seq(4, &[1, 2, 3]);
        let past_capacity = s.amend_slice(&[0, 0, 0], 3);
        let expected = AmendError::Capacity(CapacityError::new(5, 4));
        assert_eq!(past_capacity, Err(expected));
        let zero = s.amend_slice(&[0], 0);
        assert_eq!(zero, Err(AmendError::Index(IndexError::new(0, 3))));
        let beyond = s.amend_slice(&[0], 4);
        assert_eq!(beyond, Err(AmendError::Index(IndexError::new(4, 3))));
        assert_eq!(s.amend_item(0, 4), Err(IndexError::new(4, 3)));
        assert_eq!(s.amend_item(0, 0), Err(IndexError::new(0, 3)));
        assert_eq!(s.value(), &[1, 2, 3]);
    }

    #[test]
    fn amend_with_empty_list_is_a_no_op() {
        let mut s = seq(4, &[1, 2, 3]);
        s.amend_slice(&[], 2).unwrap();
        assert_eq!(s.value(), &[1, 2, 3]);
    }

    #[test]
    fn location_is_one_based_and_first_match() {
        let s = seq(8, &[1, 2, 3, 1, 2]);
        assert_eq!(s.location_of_slice(&[1, 2]), Some(1));
        assert_eq!(s.location_of_slice(&[2, 3]), Some(2));
        assert_eq!(s.location_of_slice(&[2]), Some(2));
        assert_eq!(s.location_of_slice(&[3, 1, 2]), Some(3));
        assert_eq!(s.location_of(&seq(2, &[1, 2])), Some(1));
        assert_eq!(s.location_of_item(&3), Some(3));
        assert_eq!(s.location_of_item(&1), Some(1));
    }

    #[test]
    fn location_not_found_cases() {
        let s = seq(8, &[1, 2, 3]);
        assert_eq!(s.location_of_slice(&[3, 4]), None);
        assert_eq!(s.location_of_slice(&[1, 2, 3, 4]), None);
        assert_eq!(s.location_of_slice(&[]), None);
        assert_eq!(s.location_of_item(&9), None);
        assert_eq!(Seq::null_sequence().location_of_item(&1), None);
        assert_eq!(s.location_of(&Seq::new(2)), None);
    }

    #[test]
    fn location_does_not_see_past_logical_length() {
        let mut s = seq(5, &[1, 2, 3, 4]);
        s.clear();
        s.append_slice(&[1, 2]).unwrap();
        assert_eq!(s.location_of_item(&3), None);
        assert_eq!(s.location_of_slice(&[2, 3]), None);
    }

    #[test]
    fn contains_variants() {
        let s = seq(6, &[1, 2, 3]);
        assert!(s.contains_item(&2));
        assert!(!s.contains_item(&4));
        assert!(s.contains_slice(&[2, 3]));
        assert!(!s.contains_slice(&[3, 4]));
        assert!(!s.contains_slice(&[1, 2, 3, 4]));
        assert!(s.contains_slice(&[]));
        assert!(Seq::null_sequence().contains_slice(&[]));
        assert!(s.contains(&seq(2, &[1, 2])));
        assert!(s.contains(&Seq::null_sequence()));
        assert!(!s.contains(&seq(2, &[4, 5])));
    }

    #[test]
    fn contains_at_variants() {
        let s = seq(6, &[1, 2, 3]);
        assert!(s.contains_at_slice(1, &[1, 2]));
        assert!(s.contains_at_slice(2, &[2, 3]));
        assert!(!s.contains_at_slice(2, &[1, 2]));
        assert!(!s.contains_at_slice(3, &[3, 4]));
        assert!(!s.contains_at_slice(0, &[1]));
        assert!(s.contains_at(2, &seq(1, &[2])));
        assert!(s.contains_at_item(3, &3));
        assert!(!s.contains_at_item(4, &3));
        assert!(!s.contains_at_item(0, &1));
    }

    #[test]
    fn contains_at_empty_fragment_boundaries() {
        let s = seq(6, &[1, 2, 3]);
        assert!(s.contains_at_slice(1, &[]));
        assert!(s.contains_at_slice(4, &[]));
        assert!(!s.contains_at_slice(5, &[]));
        assert!(!s.contains_at_slice(0, &[]));
        assert!(Seq::null_sequence().contains_at_slice(1, &[]));
        assert!(!s.contains_at_slice(usize::MAX, &[1, 2]));
    }

    #[test]
    fn unchanged_after_amend() {
        let original = seq(6, &[1, 2, 3, 4]);
        let mut current = original.clone();
        current.amend_slice(&[9, 9], 2).unwrap();
        assert!(Seq::unchanged(&original, &current, 2, 2));
        assert!(!Seq::unchanged(&original, &current, 3, 2));
        assert!(!Seq::unchanged(&original, &current, 1, 1));
    }

    #[test]
    fn unchanged_precondition_failures() {
        let original = seq(6, &[1, 2, 3]);
        let other_capacity = seq(7, &[1, 2, 3]);
        assert!(!Seq::unchanged(&original, &other_capacity, 1, 1));
        assert!(!Seq::unchanged(&original, &original, 0, 1));
        assert!(!Seq::unchanged(&original, &original, 4, 1));
        assert!(!Seq::unchanged(&original, &original, 1, 7));
        assert!(!Seq::unchanged(&original, &original, 1, usize::MAX));
        assert!(Seq::unchanged(&original, &original, 1, 3));
    }

    #[test]
    fn unchanged_detects_extension_beyond_original() {
        let original = seq(6, &[1, 2, 3]);
        let mut current = original.clone();
        current.amend_slice(&[7, 7, 7], 3).unwrap();
        assert!(Seq::unchanged(&original, &current, 3, 3));
        assert!(!Seq::unchanged(&original, &current, 2, 1));
    }

    #[test]
    fn iteration_and_as_ref() {
        let s = seq(5, &[1, 2, 3]);
        let total: i32 = s.iter().sum();
        assert_eq!(total, 6);
        let mut looped = 0;
        for item in &s {
            looped += item;
        }
        assert_eq!(looped, 6);
        assert_eq!(AsRef::<[i32]>::as_ref(&s), &[1, 2, 3]);
    }

    #[test]
    fn hash_matches_content_equality() {
        use std::collections::hash_map::DefaultHasher;
        fn digest(s: &Seq) -> u64 {
            let mut hasher = DefaultHasher::new();
            s.hash(&mut hasher);
            hasher.finish()
        }
        assert_eq!(digest(&seq(3, &[1, 2])), digest(&seq(9, &[1, 2])));
    }

    #[test]
    fn works_with_non_copy_components() {
        let mut s: BoundedSequence<String> = BoundedSequence::new(2);
        s.append_item("a".to_string()).unwrap();
        s.append_item("b".to_string()).unwrap();
        assert!(s.append_item("c".to_string()).is_err());
        assert_eq!(s.location_of_item(&"b".to_string()), Some(2));
    }
}
