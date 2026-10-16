//! Shared pregen sorting operations. Callers own storage lifetimes and completion.
//! 
//! Only for logic that's used more than once. 

mod heap_sort;
mod insertion_sort;

pub(super) use heap_sort::heap_sort_range;
pub(super) use insertion_sort::insertion_sort_range;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{SortEvent, MAIN_ARRAY_ID};
    use crate::storage::SavedValue;

    #[test]
    fn range_sorts_preserve_surroundings_and_record_absolute_main_indices() {
        for insertion in [false, true] {
            let mut array = [99, 5, -2, 5, 0, -99];
            let mut events = Vec::new();
            if insertion {
                let mut saved = SavedValue::new(7, &mut events);
                events.clear();
                insertion_sort_range(&mut array, 1, 4, &mut saved, &mut events);
            } else {
                heap_sort_range(&mut array, 1, 4, &mut events);
            }
            assert_eq!(array, [99, -2, 0, 5, 5, -99]);

            let mut replay = [99, 5, -2, 5, 0, -99];
            for event in events {
                let refs = match event {
                    SortEvent::Compare { i, j } => vec![i, j],
                    SortEvent::Swap { i, j } => {
                        replay.swap(i.idx, j.idx);
                        vec![i, j]
                    }
                    SortEvent::Copy { src, dest, old_val, new_val } => {
                        if dest.arr_id == MAIN_ARRAY_ID {
                            assert_eq!(Some(replay[dest.idx]), old_val);
                            replay[dest.idx] = new_val.unwrap();
                        }
                        vec![src, dest]
                    }
                    SortEvent::ConsumeArray { arr_id: 7 } => vec![],
                    other => panic!("Range helpers must leave storage lifetimes and completion to callers: {other:?}"),
                };
                for reference in refs {
                    if reference.arr_id == MAIN_ARRAY_ID {
                        assert!((1..=4).contains(&reference.idx));
                    }
                }
            }
            assert_eq!(replay, array);
        }
    }

    #[test]
    fn singleton_ranges_leave_storage_and_events_unchanged() {
        let mut array = [99, 5, -99];
        let mut events = Vec::new();
        let mut saved = SavedValue::new(7, &mut events);
        events.clear();
        insertion_sort_range(&mut array, 1, 1, &mut saved, &mut events);
        heap_sort_range(&mut array, 1, 1, &mut events);
        assert_eq!(array, [99, 5, -99]);
        assert!(events.is_empty());
    }
}
