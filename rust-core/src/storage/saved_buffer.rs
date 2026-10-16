//! Reusable multi-item array to be used as temporary storage.

use crate::events::{ArrayId, ElementRef, ElementValue, SortEvent};

pub(crate) struct SavedBuffer {
    arr_id: ArrayId,
    values: Vec<ElementValue>,
}

impl SavedBuffer {
    pub(crate) fn new(arr_id: ArrayId, length: usize, events: &mut Vec<SortEvent>) -> Self {
        events.push(SortEvent::AddArray { arr_id, length });
        Self {
            arr_id,
            values: vec![None; length],
        }
    }

    pub(crate) fn reference(&self, idx: usize) -> ElementRef {
        ElementRef {
            arr_id: self.arr_id,
            idx,
        }
    }

    pub(crate) fn value(&self, idx: usize) -> i32 {
        self.values[idx].expect("scratch slot must be initialized before reading")
    }

    pub(crate) fn copy_from(
        &mut self,
        array: &[i32],
        src: usize,
        dest: usize,
        events: &mut Vec<SortEvent>,
    ) {
        let value = array[src];
        events.push(SortEvent::Copy {
            src: ElementRef::main(src),
            dest: self.reference(dest),
            old_val: self.values[dest],
            new_val: Some(value),
        });
        self.values[dest] = Some(value);
    }

    pub(crate) fn copy_to(
        &self,
        array: &mut [i32],
        src: usize,
        dest: usize,
        events: &mut Vec<SortEvent>,
    ) {
        let value = self.value(src);
        events.push(SortEvent::Copy {
            src: self.reference(src),
            dest: ElementRef::main(dest),
            old_val: Some(array[dest]),
            new_val: Some(value),
        });
        array[dest] = value;
    }

    /// Record an inclusive active range [lo, hi].
    pub(crate) fn enter_range(&self, lo: usize, hi: usize, events: &mut Vec<SortEvent>) {
        assert!(lo <= hi && hi < self.values.len());
        events.push(SortEvent::EnterRange {
            arr_id: self.arr_id,
            lo,
            hi,
        });
    }

    pub(crate) fn exit_range(&self, lo: usize, hi: usize, events: &mut Vec<SortEvent>) {
        assert!(lo <= hi && hi < self.values.len());
        events.push(SortEvent::ExitRange {
            arr_id: self.arr_id,
            lo,
            hi,
        });
    }

    pub(crate) fn consume(&mut self, events: &mut Vec<SortEvent>) {
        events.push(SortEvent::ConsumeArray {
            arr_id: self.arr_id,
        });
    }

    pub(crate) fn remove(self, events: &mut Vec<SortEvent>) {
        events.push(SortEvent::RemoveArray {
            arr_id: self.arr_id,
        });
    }
}
