//! QuickSort (LL - Lomuto partition) stepper for Live engine.
//!
//! Uses an explicit stack and emits one semantic operation at a time.

use super::Stepper;
use crate::events::{ElementRef, SortEvent, MAIN_ARRAY_ID};

/// State shared by scanning and pending-swap phases of a partition.
#[derive(Clone, Copy)]
struct PartitionState {
    lo: usize,
    hi: usize,
    i: usize,
    j: usize,
    pivot: i32,
}

#[derive(Clone, Copy)]
enum QuickSortPhase {
    EnterRange {
        lo: usize,
        hi: usize,
    },
    Compare(PartitionState),
    Swap(PartitionState),
    PlacePivot(PartitionState),
    ExitRange {
        lo: usize,
        hi: usize,
        pivot_idx: usize,
    },
    Done,
    Finished,
}

pub struct QuickSortLLStepper {
    stack: Vec<(usize, usize)>,
    phase: QuickSortPhase,
}

impl QuickSortLLStepper {
    pub fn new(len: usize) -> Self {
        Self {
            stack: Vec::new(),
            phase: if len <= 1 {
                QuickSortPhase::Done
            } else {
                QuickSortPhase::EnterRange { lo: 0, hi: len - 1 }
            },
        }
    }

    /// Advance by one semantic operation, applying only the returned mutation.
    /// Done is emitted once; subsequent calls return None.
    pub fn next_event(&mut self, arr: &mut [i32]) -> Option<SortEvent> {
        match self.phase {
            QuickSortPhase::EnterRange { lo, hi } => {
                self.phase = QuickSortPhase::Compare(PartitionState {
                    lo,
                    hi,
                    i: lo,
                    j: lo,
                    pivot: arr[hi],
                });
                Some(SortEvent::EnterRange {
                    arr_id: MAIN_ARRAY_ID,
                    lo,
                    hi,
                })
            }
            QuickSortPhase::Compare(mut state) => {
                let event = SortEvent::Compare {
                    i: ElementRef::main(state.j),
                    j: ElementRef::main(state.hi),
                };
                if arr[state.j] <= state.pivot {
                    if state.i != state.j {
                        self.phase = QuickSortPhase::Swap(state);
                        return Some(event);
                    }
                    state.i += 1;
                }
                state.j += 1;
                self.phase = Self::scan_phase(state);
                Some(event)
            }
            QuickSortPhase::Swap(mut state) => {
                let event = SortEvent::Swap {
                    i: ElementRef::main(state.i),
                    j: ElementRef::main(state.j),
                };
                arr.swap(state.i, state.j);
                state.i += 1;
                state.j += 1;
                self.phase = Self::scan_phase(state);
                Some(event)
            }
            QuickSortPhase::PlacePivot(state) => {
                arr.swap(state.i, state.hi);
                self.phase = QuickSortPhase::ExitRange {
                    lo: state.lo,
                    hi: state.hi,
                    pivot_idx: state.i,
                };
                Some(SortEvent::Swap {
                    i: ElementRef::main(state.i),
                    j: ElementRef::main(state.hi),
                })
            }
            QuickSortPhase::ExitRange { lo, hi, pivot_idx } => {
                // Right first so the left partition is processed first. Trivial
                // ranges need no operations, just as in pregenerated quicksort.
                if pivot_idx + 1 < hi {
                    self.stack.push((pivot_idx + 1, hi));
                }
                if pivot_idx > lo + 1 {
                    self.stack.push((lo, pivot_idx - 1));
                }
                self.phase = match self.stack.pop() {
                    Some((lo, hi)) => QuickSortPhase::EnterRange { lo, hi },
                    None => QuickSortPhase::Done,
                };
                Some(SortEvent::ExitRange {
                    arr_id: MAIN_ARRAY_ID,
                    lo,
                    hi,
                })
            }
            QuickSortPhase::Done => {
                self.phase = QuickSortPhase::Finished;
                Some(SortEvent::Done)
            }
            QuickSortPhase::Finished => None,
        }
    }

    fn scan_phase(state: PartitionState) -> QuickSortPhase {
        if state.j < state.hi {
            QuickSortPhase::Compare(state)
        } else if state.i != state.hi {
            QuickSortPhase::PlacePivot(state)
        } else {
            QuickSortPhase::ExitRange {
                lo: state.lo,
                hi: state.hi,
                pivot_idx: state.i,
            }
        }
    }
}

impl Stepper for QuickSortLLStepper {
    fn step(&mut self, arr: &mut [i32], limit: usize) -> Vec<SortEvent> {
        std::iter::from_fn(|| self.next_event(arr))
            .take(limit)
            .collect()
    }

    fn is_done(&self) -> bool {
        matches!(self.phase, QuickSortPhase::Finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pregen::{quicksort_ll::QuickSortLL, PregenSort};

    #[test]
    fn partition_swaps_pivot_placement_and_range_exit_are_separate_operations() {
        let mut arr = [3, 1, 2];
        let mut replay = arr;
        let mut stepper = QuickSortLLStepper::new(arr.len());
        let expected = [
            SortEvent::EnterRange {
                arr_id: 0,
                lo: 0,
                hi: 2,
            },
            SortEvent::Compare {
                i: ElementRef::main(0),
                j: ElementRef::main(2),
            },
            SortEvent::Compare {
                i: ElementRef::main(1),
                j: ElementRef::main(2),
            },
            SortEvent::Swap {
                i: ElementRef::main(0),
                j: ElementRef::main(1),
            },
            SortEvent::Swap {
                i: ElementRef::main(1),
                j: ElementRef::main(2),
            },
            SortEvent::ExitRange {
                arr_id: 0,
                lo: 0,
                hi: 2,
            },
            SortEvent::Done,
        ];
        for event in expected {
            // No phase, including pending swaps and completion, advances at zero.
            assert!(stepper.step(&mut arr, 0).is_empty());
            assert_eq!(arr, replay);
            assert!(!stepper.is_done());
            assert_eq!(stepper.next_event(&mut arr), Some(event.clone()));
            if let SortEvent::Swap { i, j } = event {
                replay.swap(i.idx, j.idx);
            }
            assert_eq!(arr, replay);
        }
        assert_eq!(arr, [1, 2, 3]);
        assert!(stepper.is_done());
        assert_eq!(stepper.next_event(&mut arr), None);
        assert!(stepper.step(&mut arr, 10).is_empty());
    }

    #[test]
    fn empty_and_singleton_inputs_emit_done_once() {
        for mut arr in [vec![], vec![42]] {
            let original = arr.clone();
            let mut stepper = QuickSortLLStepper::new(arr.len());
            assert!(!stepper.is_done());
            assert!(stepper.step(&mut arr, 0).is_empty());
            assert_eq!(stepper.step(&mut arr, 1), vec![SortEvent::Done]);
            assert!(stepper.is_done());
            assert_eq!(stepper.next_event(&mut arr), None);
            assert_eq!(arr, original);
        }
    }

    #[test]
    fn batch_boundaries_preserve_the_stream_mutations_and_balanced_ranges() {
        let mut inputs = vec![
            vec![],
            vec![0],
            vec![2, 1],
            vec![1, 2],
            vec![3, 1, 2],
            vec![5, 3, 8, 4, 2],
            vec![3, -1, 0, 3, -1],
            vec![7; 8],
            (0..25).collect(),
            (0..25).rev().collect(),
        ];
        // Exhaust small inputs to exercise pivot positions and equal-key branches.
        for length in 2..=5 {
            for mut digits in 0..3_usize.pow(length) {
                let mut input = Vec::new();
                for _ in 0..length {
                    input.push((digits % 3) as i32 - 1);
                    digits /= 3;
                }
                inputs.push(input);
            }
        }
        for input in inputs {
            let mut expected_array = input.clone();
            let expected_events = QuickSortLL::sort(&mut expected_array);
            for limits in [
                vec![1],
                vec![2],
                vec![3],
                vec![200],
                vec![1000],
                vec![1, 3, 2, 200],
            ] {
                let mut arr = input.clone();
                let mut replay = input.clone();
                let mut ranges = Vec::new();
                let mut stepper = QuickSortLLStepper::new(arr.len());
                let mut events = Vec::new();
                let mut batches = 0;
                while !stepper.is_done() {
                    let limit = limits[batches % limits.len()];
                    let batch = stepper.step(&mut arr, limit);
                    assert!(!batch.is_empty());
                    assert!(batch.len() <= limit);
                    for event in &batch {
                        match event {
                            SortEvent::Swap { i, j } => replay.swap(i.idx, j.idx),
                            SortEvent::EnterRange { lo, hi, .. } => {
                                assert!(lo < hi);
                                ranges.push((*lo, *hi));
                            }
                            SortEvent::ExitRange { lo, hi, .. } => {
                                assert_eq!(ranges.pop(), Some((*lo, *hi)))
                            }
                            SortEvent::Done => assert!(ranges.is_empty()),
                            _ => {}
                        }
                    }
                    assert_eq!(arr, replay);
                    events.extend(batch);
                    batches += 1;
                    assert!(batches <= expected_events.len());
                }
                assert_eq!(arr, expected_array);
                assert_eq!(events, expected_events);
                assert!(ranges.is_empty());
                assert!(stepper.step(&mut arr, 1).is_empty());
            }
        }
    }

    #[test]
    fn completion_can_fall_on_either_side_of_a_batch_boundary() {
        let input = vec![3, 1, 4, 2, 5];
        let mut expected_array = input.clone();
        let expected_events = QuickSortLL::sort(&mut expected_array);
        let count = expected_events.len();
        for limit in [count - 1, count, count + 1] {
            let mut arr = input.clone();
            let mut stepper = QuickSortLLStepper::new(arr.len());
            let first = stepper.step(&mut arr, limit);
            assert_eq!(first.len(), limit.min(count));
            assert_eq!(stepper.is_done(), limit >= count);
            let rest = stepper.step(&mut arr, count);
            let all: Vec<_> = first.into_iter().chain(rest).collect();
            assert_eq!(all, expected_events);
            assert_eq!(arr, expected_array);
            assert!(stepper.is_done());
        }
    }
}
