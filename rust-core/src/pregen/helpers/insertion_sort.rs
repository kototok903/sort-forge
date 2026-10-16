use crate::events::{ElementRef, SortEvent};
use crate::storage::SavedValue;

/// Sort the inclusive main-array range [lo, hi] using the caller's saved slot.
pub(in crate::pregen) fn insertion_sort_range(
    array: &mut [i32],
    lo: usize,
    hi: usize,
    saved: &mut SavedValue,
    events: &mut Vec<SortEvent>,
) {
    for i in (lo + 1)..=hi {
        let value = saved.save_from(array, i, events);
        let mut j = i;

        while j > lo {
            events.push(SortEvent::Compare {
                i: ElementRef::main(j - 1),
                j: saved.reference(),
            });

            if array[j - 1] > value {
                events.push(SortEvent::Copy {
                    src: ElementRef::main(j - 1),
                    dest: ElementRef::main(j),
                    old_val: Some(array[j]),
                    new_val: Some(array[j - 1]),
                });
                array[j] = array[j - 1];
                j -= 1;
            } else {
                break;
            }
        }

        if j != i {
            saved.write_to(array, j, events);
        }
        saved.consume(events);
    }
}
