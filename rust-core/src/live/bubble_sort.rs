//! Bubble Sort stepper for Live engine.

use super::Stepper;
use crate::events::{ElementRef, SortEvent};

#[derive(Clone, Copy)]
enum BubblePhase {
    Compare { left: usize },
    Swap { left: usize },
    Done,
    Finished,
}

pub struct BubbleSortStepper {
    // Rightmost index participating in the current pass.
    pass_end: usize,
    swapped: bool,
    phase: BubblePhase,
}

impl BubbleSortStepper {
    pub fn new(len: usize) -> Self {
        Self {
            pass_end: len.saturating_sub(1),
            swapped: false,
            phase: if len <= 1 {
                BubblePhase::Done
            } else {
                BubblePhase::Compare { left: 0 }
            },
        }
    }

    /// Advance by one semantic operation, applying only the returned mutation.
    /// Done is emitted once; subsequent calls return None.
    pub fn next_event(&mut self, arr: &mut [i32]) -> Option<SortEvent> {
        match self.phase {
            BubblePhase::Compare { left } => {
                if arr[left] > arr[left + 1] {
                    self.phase = BubblePhase::Swap { left };
                } else {
                    self.advance_pair(left);
                }
                Some(SortEvent::Compare {
                    i: ElementRef::main(left),
                    j: ElementRef::main(left + 1),
                })
            }
            BubblePhase::Swap { left } => {
                arr.swap(left, left + 1);
                self.swapped = true;
                self.advance_pair(left);
                Some(SortEvent::Swap {
                    i: ElementRef::main(left),
                    j: ElementRef::main(left + 1),
                })
            }
            BubblePhase::Done => {
                self.phase = BubblePhase::Finished;
                Some(SortEvent::Done)
            }
            BubblePhase::Finished => None,
        }
    }

    fn advance_pair(&mut self, left: usize) {
        if left + 1 < self.pass_end {
            self.phase = BubblePhase::Compare { left: left + 1 };
        } else if !self.swapped || self.pass_end == 1 {
            self.phase = BubblePhase::Done;
        } else {
            self.pass_end -= 1;
            self.swapped = false;
            self.phase = BubblePhase::Compare { left: 0 };
        }
    }
}

impl Stepper for BubbleSortStepper {
    fn step(&mut self, arr: &mut [i32], limit: usize) -> Vec<SortEvent> {
        std::iter::from_fn(|| self.next_event(arr))
            .take(limit)
            .collect()
    }

    fn is_done(&self) -> bool {
        matches!(self.phase, BubblePhase::Finished)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pregen::{bubble_sort::BubbleSort, PregenSort};

    #[test]
    fn comparisons_and_swaps_are_separate_operations() {
        let mut arr = [2, 1];
        let mut stepper = BubbleSortStepper::new(arr.len());
        assert_eq!(
            stepper.next_event(&mut arr),
            Some(SortEvent::Compare {
                i: ElementRef::main(0),
                j: ElementRef::main(1),
            })
        );
        assert_eq!(arr, [2, 1]);
        assert_eq!(
            stepper.next_event(&mut arr),
            Some(SortEvent::Swap {
                i: ElementRef::main(0),
                j: ElementRef::main(1),
            })
        );
        assert_eq!(arr, [1, 2]);
        assert!(!stepper.is_done());
        assert_eq!(stepper.next_event(&mut arr), Some(SortEvent::Done));
        assert!(stepper.is_done());
        assert_eq!(stepper.next_event(&mut arr), None);
        assert!(stepper.step(&mut arr, 10).is_empty());
    }

    #[test]
    fn zero_limit_preserves_initial_pending_swap_and_pending_done_states() {
        let mut arr = [2, 1];
        let mut stepper = BubbleSortStepper::new(arr.len());
        assert!(stepper.step(&mut arr, 0).is_empty());
        assert_eq!(stepper.step(&mut arr, 1).len(), 1);
        assert!(stepper.step(&mut arr, 0).is_empty());
        assert_eq!(arr, [2, 1]);
        assert!(matches!(
            stepper.step(&mut arr, 1)[0],
            SortEvent::Swap { .. }
        ));
        assert!(stepper.step(&mut arr, 0).is_empty());
        assert!(!stepper.is_done());
        assert_eq!(stepper.step(&mut arr, 1), vec![SortEvent::Done]);
        assert!(stepper.is_done());
    }

    #[test]
    fn empty_and_singleton_inputs_emit_done_once() {
        for mut arr in [vec![], vec![42]] {
            let mut stepper = BubbleSortStepper::new(arr.len());
            assert!(!stepper.is_done());
            assert!(stepper.step(&mut arr, 0).is_empty());
            assert_eq!(stepper.step(&mut arr, 1), vec![SortEvent::Done]);
            assert!(stepper.is_done());
            assert_eq!(stepper.next_event(&mut arr), None);
        }
    }

    #[test]
    fn batch_boundaries_preserve_the_stream_and_replay_at_every_event() {
        let inputs = [
            vec![],
            vec![0],
            vec![2, 1],
            vec![1, 2, 3, 4],
            vec![5, 4, 3, 2, 1],
            vec![3, -1, 0, 3, -1],
            vec![7; 8],
            (0..201).collect(),
        ];
        for input in inputs {
            let mut expected_array = input.clone();
            let expected_events = BubbleSort::sort(&mut expected_array);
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
                let mut stepper = BubbleSortStepper::new(arr.len());
                let mut events = Vec::new();
                let mut batches = 0;
                while !stepper.is_done() {
                    let limit = limits[batches % limits.len()];
                    let batch = stepper.step(&mut arr, limit);
                    assert!(!batch.is_empty());
                    assert!(batch.len() <= limit);
                    for event in &batch {
                        if let SortEvent::Swap { i, j } = event {
                            replay.swap(i.idx, j.idx);
                        }
                    }
                    assert_eq!(arr, replay);
                    events.extend(batch);
                    batches += 1;
                    assert!(batches <= expected_events.len());
                }
                assert_eq!(arr, expected_array);
                assert_eq!(events, expected_events);
                assert!(stepper.step(&mut arr, 1).is_empty());
            }
        }
    }

    #[test]
    fn completion_can_fall_on_either_side_of_a_batch_boundary() {
        for limit in [199, 200, 201, 202] {
            let mut arr: Vec<_> = (0..201).collect();
            let mut stepper = BubbleSortStepper::new(arr.len());
            let first = stepper.step(&mut arr, limit);
            assert_eq!(first.len(), limit.min(201));
            assert_eq!(stepper.is_done(), limit >= 201);
            let rest = stepper.step(&mut arr, 200);
            let all: Vec<_> = first.into_iter().chain(rest).collect();
            assert_eq!(all.len(), 201);
            assert_eq!(all.last(), Some(&SortEvent::Done));
            assert!(stepper.is_done());
        }
    }
}
