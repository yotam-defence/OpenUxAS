//! A last-in first-out stack, ported from the Ada generic package
//! `Bounded_Stack`.
//!
//! Despite its name the Ada stack is backed by an unbounded formal vector;
//! its only limits are the Ada `Count_Type` range, which a Rust `Vec`
//! enforces on its own (allocation failure aborts). Popping an empty stack,
//! an Ada precondition violation, yields `None` here.

/// A growable LIFO stack (Ada `Bounded_Stack.Stack`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stack<T> {
    elements: Vec<T>,
}

impl<T> Stack<T> {
    /// Creates an empty stack (Ada default initial condition `Size = 0`).
    pub const fn new() -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    /// Returns the number of elements (Ada `Size`).
    pub fn size(&self) -> usize {
        self.elements.len()
    }

    /// Returns whether the stack holds no elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Returns the element at the one-based position `index`, where 1 is
    /// the bottom of the stack (Ada ghost function `Get`).
    pub fn get(&self, index: usize) -> Option<&T> {
        let offset = index.checked_sub(1)?;
        self.elements.get(offset)
    }

    /// Returns the top element without removing it.
    pub fn peek(&self) -> Option<&T> {
        self.elements.last()
    }

    /// Pushes `element` on top of the stack (Ada `Push`).
    pub fn push(&mut self, element: T) {
        self.elements.push(element);
    }

    /// Removes and returns the top element (Ada `Pop`), or `None` when the
    /// stack is empty.
    pub fn pop(&mut self) -> Option<T> {
        self.elements.pop()
    }

    /// Removes all elements.
    pub fn clear(&mut self) {
        self.elements.clear();
    }
}

impl<T> Default for Stack<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_stack_is_empty() {
        let stack: Stack<i32> = Stack::new();
        assert_eq!(stack.size(), 0);
        assert!(stack.is_empty());
        assert_eq!(stack.peek(), None);
        let default_stack: Stack<i32> = Stack::default();
        assert_eq!(default_stack, stack);
    }

    #[test]
    fn push_then_pop_is_lifo() {
        let mut stack = Stack::new();
        stack.push(1);
        stack.push(2);
        stack.push(3);
        assert_eq!(stack.size(), 3);
        assert_eq!(stack.pop(), Some(3));
        assert_eq!(stack.pop(), Some(2));
        assert_eq!(stack.pop(), Some(1));
        assert_eq!(stack.pop(), None);
        assert!(stack.is_empty());
    }

    #[test]
    fn push_preserves_existing_elements() {
        let mut stack = Stack::new();
        stack.push('a');
        stack.push('b');
        assert_eq!(stack.get(1), Some(&'a'));
        assert_eq!(stack.get(2), Some(&'b'));
        stack.push('c');
        assert_eq!(stack.get(1), Some(&'a'));
        assert_eq!(stack.get(2), Some(&'b'));
        assert_eq!(stack.get(3), Some(&'c'));
        assert_eq!(stack.peek(), Some(&'c'));
    }

    #[test]
    fn get_bounds_are_one_based() {
        let mut stack = Stack::new();
        stack.push(10);
        assert_eq!(stack.get(0), None);
        assert_eq!(stack.get(1), Some(&10));
        assert_eq!(stack.get(2), None);
    }

    #[test]
    fn pop_on_empty_after_drain_is_none() {
        let mut stack = Stack::new();
        stack.push("x".to_string());
        assert_eq!(stack.pop().as_deref(), Some("x"));
        assert_eq!(stack.pop(), None);
        stack.push("y".to_string());
        stack.clear();
        assert!(stack.is_empty());
    }
}
