//! Heap Sort implementation for V1 (Pregeneration) engine.
//!
//! Builds a max-heap and repeatedly extracts the maximum element.
//! In-place with O(n log n) time complexity.

use super::{helpers::heap_sort_range, PregenSort};
use crate::events::SortEvent;

pub struct HeapSort;

impl PregenSort for HeapSort {
    fn sort(array: &mut [i32]) -> Vec<SortEvent> {
        let mut events = Vec::new();
        let n = array.len();

        if n <= 1 {
            events.push(SortEvent::Done);
            return events;
        }

        heap_sort_range(array, 0, n - 1, &mut events);

        events.push(SortEvent::Done);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heap_sort_basic() {
        let mut array = vec![5, 3, 8, 4, 2];
        let events = HeapSort::sort(&mut array);

        assert_eq!(array, vec![2, 3, 4, 5, 8]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_heap_sort_already_sorted() {
        let mut array = vec![1, 2, 3, 4, 5];
        let events = HeapSort::sort(&mut array);

        assert_eq!(array, vec![1, 2, 3, 4, 5]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_heap_sort_reverse() {
        let mut array = vec![5, 4, 3, 2, 1];
        HeapSort::sort(&mut array);

        assert_eq!(array, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_heap_sort_empty() {
        let mut array: Vec<i32> = vec![];
        let events = HeapSort::sort(&mut array);

        assert!(array.is_empty());
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_heap_sort_single() {
        let mut array = vec![42];
        let events = HeapSort::sort(&mut array);

        assert_eq!(array, vec![42]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_heap_sort_duplicates() {
        let mut array = vec![3, 1, 3, 2, 1];
        let events = HeapSort::sort(&mut array);

        assert_eq!(array, vec![1, 1, 2, 3, 3]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_heap_sort_large() {
        let mut array = vec![10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
        HeapSort::sort(&mut array);

        assert_eq!(array, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    }
}
