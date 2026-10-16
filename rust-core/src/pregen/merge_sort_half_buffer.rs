//! Merge Sort (Half Buffer) implementation for V1 (Pregeneration) engine.
//!
//! Classic divide-and-conquer algorithm with O(n log n) time complexity.
//! Uses EnterRange/ExitRange events to visualize the recursive structure.

use super::PregenSort;
use crate::events::{ArrayId, ElementRef, SortEvent, MAIN_ARRAY_ID};
use crate::storage::SavedBuffer;

const AUX_ARRAY_ID: ArrayId = 1;

pub struct MergeSortHalfBuffer;

impl PregenSort for MergeSortHalfBuffer {
    fn sort(array: &mut [i32]) -> Vec<SortEvent> {
        let mut events = Vec::new();
        let n = array.len();

        if n <= 1 {
            events.push(SortEvent::Done);
            return events;
        }

        // Reuse one buffer; each slot starts empty until copied into.
        let mut aux = SavedBuffer::new(AUX_ARRAY_ID, n.div_ceil(2), &mut events);
        merge_sort_recursive(array, &mut aux, 0, n - 1, &mut events);

        aux.remove(&mut events);
        events.push(SortEvent::Done);
        events
    }
}

fn merge_sort_recursive(
    array: &mut [i32],
    aux: &mut SavedBuffer,
    lo: usize,
    hi: usize,
    events: &mut Vec<SortEvent>,
) {
    if lo >= hi {
        return;
    }

    events.push(SortEvent::EnterRange {
        arr_id: MAIN_ARRAY_ID,
        lo,
        hi,
    });

    let mid = lo + (hi - lo) / 2;

    // Sort left half
    merge_sort_recursive(array, aux, lo, mid, events);

    // Sort right half
    merge_sort_recursive(array, aux, mid + 1, hi, events);

    // Merge the two halves
    merge(array, aux, lo, mid, hi, events);

    events.push(SortEvent::ExitRange {
        arr_id: MAIN_ARRAY_ID,
        lo,
        hi,
    });
}

fn merge(
    array: &mut [i32],
    aux: &mut SavedBuffer,
    lo: usize,
    mid: usize,
    hi: usize,
    events: &mut Vec<SortEvent>,
) {
    let left_len = mid - lo + 1;
    aux.enter_range(0, left_len - 1, events);
    for idx in 0..left_len {
        aux.copy_from(array, lo + idx, idx, events);
    }

    let mut i = 0;
    let mut j = mid + 1;
    let mut k = lo;
    while i < left_len {
        if j <= hi {
            events.push(SortEvent::Compare {
                i: aux.reference(i),
                j: ElementRef::main(j),
            });
        }
        // Equal-value transfers are still real writes. Ties choose left for stability.
        if j > hi || aux.value(i) <= array[j] {
            aux.copy_to(array, i, k, events);
            i += 1;
        } else {
            // With left values remaining, writes cannot overtake unread right values.
            debug_assert!(k < j);
            events.push(SortEvent::Copy {
                src: ElementRef::main(j),
                dest: ElementRef::main(k),
                old_val: Some(array[k]),
                new_val: Some(array[j]),
            });
            array[k] = array[j];
            j += 1;
        }
        k += 1;
    }
    // Once left is exhausted, the right tail is already in its final position.
    aux.consume(events);
    aux.exit_range(0, left_len - 1, events);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_buffer_handles_uneven_lengths_and_duplicate_values() {
        for n in 2usize..=65 {
            let mut array: Vec<i32> = (0..n)
                .map(|idx| ((idx * 17 + n * 3) % 11) as i32 - 5)
                .collect();
            let mut expected = array.clone();
            expected.sort();
            let events = MergeSortHalfBuffer::sort(&mut array);
            assert_eq!(array, expected);
            assert_eq!(
                events.first(),
                Some(&SortEvent::AddArray {
                    arr_id: AUX_ARRAY_ID,
                    length: n.div_ceil(2)
                })
            );
            for event in events {
                if let SortEvent::Copy { src, dest, .. } = event {
                    for reference in [src, dest] {
                        if reference.arr_id == AUX_ARRAY_ID {
                            assert!(reference.idx < n.div_ceil(2));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn buffer_lifetime_and_equal_value_copies_are_recorded() {
        let mut array = [1, 1];
        let events = MergeSortHalfBuffer::sort(&mut array);
        assert_eq!(
            events.first(),
            Some(&SortEvent::AddArray {
                arr_id: AUX_ARRAY_ID,
                length: 1
            })
        );
        assert_eq!(
            events[events.len() - 2],
            SortEvent::RemoveArray {
                arr_id: AUX_ARRAY_ID
            }
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, SortEvent::Copy { .. }))
                .count(),
            2
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(
                    e,
                    SortEvent::Copy {
                        old_val: Some(1),
                        new_val: Some(1),
                        ..
                    }
                ))
                .count(),
            1
        );
        assert!(events.iter().any(|e| matches!(e, SortEvent::Compare { i, j } if i.arr_id == AUX_ARRAY_ID && j.arr_id == MAIN_ARRAY_ID)));
        assert!(!events
            .iter()
            .any(|e| matches!(e, SortEvent::Overwrite { .. })));
        for input in [vec![], vec![1]] {
            assert_eq!(
                MergeSortHalfBuffer::sort(&mut input.clone()),
                vec![SortEvent::Done]
            );
        }
    }

    #[test]
    fn test_merge_sort_basic() {
        let mut array = vec![5, 3, 8, 4, 2];
        let events = MergeSortHalfBuffer::sort(&mut array);

        assert_eq!(array, vec![2, 3, 4, 5, 8]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_merge_sort_already_sorted() {
        let mut array = vec![1, 2, 3, 4, 5];
        MergeSortHalfBuffer::sort(&mut array);

        assert_eq!(array, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_merge_sort_reverse() {
        let mut array = vec![5, 4, 3, 2, 1];
        MergeSortHalfBuffer::sort(&mut array);

        assert_eq!(array, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_merge_sort_empty() {
        let mut array: Vec<i32> = vec![];
        let events = MergeSortHalfBuffer::sort(&mut array);

        assert!(array.is_empty());
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_merge_sort_single() {
        let mut array = vec![42];
        let events = MergeSortHalfBuffer::sort(&mut array);

        assert_eq!(array, vec![42]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }

    #[test]
    fn test_merge_sort_emits_range_events() {
        let mut array = vec![3, 1, 4, 1, 5];
        let events = MergeSortHalfBuffer::sort(&mut array);

        let enter_count = events
            .iter()
            .filter(|e| matches!(e, SortEvent::EnterRange { .. }))
            .count();
        let exit_count = events
            .iter()
            .filter(|e| matches!(e, SortEvent::ExitRange { .. }))
            .count();

        assert!(enter_count > 0);
        assert_eq!(enter_count, exit_count);
    }

    #[test]
    fn test_merge_sort_duplicates() {
        let mut array = vec![3, 1, 3, 2, 1];
        let events = MergeSortHalfBuffer::sort(&mut array);

        assert_eq!(array, vec![1, 1, 2, 3, 3]);
        assert!(matches!(events.last(), Some(SortEvent::Done)));
    }
}
