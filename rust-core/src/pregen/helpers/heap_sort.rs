use crate::events::{ElementRef, SortEvent};

/// Sort the inclusive main-array range [lo, hi], preserving main-array indices.
pub(in crate::pregen) fn heap_sort_range(
    array: &mut [i32],
    lo: usize,
    hi: usize,
    events: &mut Vec<SortEvent>,
) {
    let n = hi - lo + 1;

    // Build max heap
    for i in (0..n / 2).rev() {
        sift_down(array, lo, i, n, events);
    }

    // Extract elements
    for end in (1..n).rev() {
        events.push(SortEvent::Swap {
            i: ElementRef::main(lo),
            j: ElementRef::main(lo + end),
        });
        array.swap(lo, lo + end);
        sift_down(array, lo, 0, end, events);
    }
}

/// Sift a heap with indices relative to base; end is exclusive.
fn sift_down(array: &mut [i32], base: usize, root: usize, end: usize, events: &mut Vec<SortEvent>) {
    let mut current = root;

    loop {
        let left = 2 * current + 1;
        let right = 2 * current + 2;
        let mut largest = current;

        if left < end {
            events.push(SortEvent::Compare {
                i: ElementRef::main(base + largest),
                j: ElementRef::main(base + left),
            });
            if array[base + left] > array[base + largest] {
                largest = left;
            }
        }

        if right < end {
            events.push(SortEvent::Compare {
                i: ElementRef::main(base + largest),
                j: ElementRef::main(base + right),
            });
            if array[base + right] > array[base + largest] {
                largest = right;
            }
        }

        if largest != current {
            events.push(SortEvent::Swap {
                i: ElementRef::main(base + current),
                j: ElementRef::main(base + largest),
            });
            array.swap(base + current, base + largest);
            current = largest;
        } else {
            break;
        }
    }
}
