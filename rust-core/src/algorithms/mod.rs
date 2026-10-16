//! Ordered algorithm registry. Add identity, aliases, and engine implementations here.
//! Declaration order is preserved in the algorithm lists exposed to the UI.

mod registry;

#[cfg(test)]
mod registry_tests;

use crate::{live, pregen};
use registry::register_algorithms;

/// Pregen support metadata. An absent entry means the engine is unsupported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PregenAlgorithmMetadata {
    pub id: &'static str,
    pub max_array_size: Option<usize>,
}

register_algorithms! {
    Bubble {
        id: "bubble",
        aliases: ["bubblesort", "bubble_sort"],
        pregen: pregen::bubble_sort::BubbleSort,
        live: live::bubble_sort::BubbleSortStepper,
    },
    Selection {
        id: "selection",
        aliases: ["selectionsort", "selection_sort"],
        pregen: pregen::selection_sort::SelectionSort,
    },
    Insertion {
        id: "insertion",
        aliases: ["insertionsort", "insertion_sort"],
        pregen: pregen::insertion_sort::InsertionSort,
    },
    BinaryInsertion {
        id: "binary_insertion",
        aliases: ["binaryinsertion", "binary_insertion_sort"],
        pregen: pregen::binary_insertion_sort::BinaryInsertionSort,
    },
    Cocktail {
        id: "cocktail",
        aliases: ["cocktailsort", "cocktail_sort"],
        pregen: pregen::cocktail_sort::CocktailSort,
    },
    OddEven {
        id: "odd_even",
        aliases: ["oddeven", "odd_even_sort"],
        pregen: pregen::odd_even_sort::OddEvenSort,
    },
    Gnome {
        id: "gnome",
        aliases: ["gnomesort", "gnome_sort"],
        pregen: pregen::gnome_sort::GnomeSort,
    },
    Pancake {
        id: "pancake",
        aliases: ["pancakesort", "pancake_sort"],
        pregen: pregen::pancake_sort::PancakeSort,
    },
    Shell {
        id: "shell",
        aliases: ["shellsort", "shell_sort"],
        pregen: pregen::shell_sort::ShellSort,
    },
    Comb {
        id: "comb",
        aliases: ["combsort", "comb_sort"],
        pregen: pregen::comb_sort::CombSort,
    },
    Cycle {
        id: "cycle",
        aliases: ["cyclesort", "cycle_sort"],
        pregen: pregen::cycle_sort::CycleSort,
    },
    Stooge {
        id: "stooge",
        aliases: ["stoogesort", "stooge_sort"],
        pregen: pregen::stooge_sort::StoogeSort,
    },
    QuickSortLL {
        id: "quicksort_ll",
        aliases: ["quicksortll", "quick_sort_ll"],
        pregen: pregen::quicksort_ll::QuickSortLL,
        live: live::quicksort_ll::QuickSortLLStepper,
    },
    QuickSortLR {
        id: "quicksort_lr",
        aliases: ["quicksortlr", "quick_sort_lr"],
        pregen: pregen::quicksort_lr::QuickSortLR,
    },
    MergeSort {
        id: "merge",
        aliases: ["mergesort", "merge_sort"],
        pregen: pregen::merge_sort::MergeSort,
    },
    MergeSortHalfBuffer {
        id: "merge_half_buffer",
        aliases: ["merge_sort_half_buffer"],
        pregen: pregen::merge_sort_half_buffer::MergeSortHalfBuffer,
    },
    HeapSort {
        id: "heap",
        aliases: ["heapsort", "heap_sort"],
        pregen: pregen::heap_sort::HeapSort,
    },
    Timsort {
        id: "timsort",
        aliases: ["tim", "tim_sort"],
        pregen: pregen::timsort::Timsort,
    },
    IntroSort {
        id: "introsort",
        aliases: ["intro", "intro_sort"],
        pregen: pregen::introsort::Introsort,
    },
    RadixLsd {
        id: "radix_lsd",
        aliases: ["radixlsd", "radix_lsd_sort"],
        pregen: pregen::radix_lsd_sort::RadixLsdSort,
    },
    RadixMsd {
        id: "radix_msd",
        aliases: ["radixmsd", "radix_msd_sort"],
        pregen: pregen::radix_msd_sort::RadixMsdSort,
    },
    Bitonic {
        id: "bitonic",
        aliases: ["bitonicsort", "bitonic_sort"],
        pregen: pregen::bitonic_sort::BitonicSort,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::SortEvent;
    use crate::live::Stepper;
    use std::collections::HashSet;

    #[test]
    fn canonical_ids_and_aliases_are_unique_and_parse_case_insensitively() {
        let mut names = HashSet::new();
        for &algorithm in Algorithm::all() {
            for &name in std::iter::once(&algorithm.as_str()).chain(algorithm.aliases()) {
                let normalized = name.to_lowercase();
                assert_eq!(name, normalized, "Registry names must be lowercase");
                assert!(names.insert(normalized), "Duplicate registry name: {name}");
                assert_eq!(Algorithm::from_str(name), Some(algorithm));
                assert_eq!(Algorithm::from_str(&name.to_uppercase()), Some(algorithm));
            }
        }
        for unknown in ["", "unknown", " bubble", "quick_sort"] {
            assert_eq!(Algorithm::from_str(unknown), None);
        }
    }

    #[test]
    fn published_ids_order_and_legacy_aliases_remain_stable() {
        let ids: Vec<_> = Algorithm::pregen_algorithms()
            .map(|algorithm| algorithm.as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "bubble",
                "selection",
                "insertion",
                "binary_insertion",
                "cocktail",
                "odd_even",
                "gnome",
                "pancake",
                "shell",
                "comb",
                "cycle",
                "stooge",
                "quicksort_ll",
                "quicksort_lr",
                "merge",
                "merge_half_buffer",
                "heap",
                "timsort",
                "introsort",
                "radix_lsd",
                "radix_msd",
                "bitonic",
            ]
        );
        assert_eq!(Algorithm::from_str("tim"), Some(Algorithm::Timsort));
        assert_eq!(Algorithm::from_str("intro"), Some(Algorithm::IntroSort));
        let live_ids: Vec<_> = Algorithm::live_algorithms()
            .map(|algorithm| algorithm.as_str())
            .collect();
        assert_eq!(live_ids, ["bubble", "quicksort_ll"]);
        assert_eq!(
            Algorithm::Stooge.pregen_metadata().unwrap().max_array_size,
            Some(32)
        );
        assert!(Algorithm::Stooge.validate_array_size(32).is_ok());
        assert_eq!(
            Algorithm::Stooge.validate_array_size(33),
            Err("stooge supports at most 32 elements (received 33)".to_owned())
        );
    }

    #[test]
    fn every_pregen_registration_dispatches_to_a_working_sort() {
        for algorithm in Algorithm::pregen_algorithms() {
            let mut array = [4, 1, 3, 1, 0, 2];
            let events = crate::pregen::pregen_sort(algorithm, &mut array).unwrap();
            assert_eq!(array, [0, 1, 1, 2, 3, 4], "{}", algorithm.as_str());
            assert_eq!(events.last(), Some(&SortEvent::Done));
        }
    }

    #[test]
    fn live_registration_matches_capabilities_and_preserves_pregen_events() {
        let live_algorithms: Vec<_> = Algorithm::live_algorithms().collect();
        for &algorithm in Algorithm::all() {
            assert_eq!(
                algorithm.supports_live(),
                live_algorithms.contains(&algorithm)
            );
            for input in [vec![], vec![42], vec![4, 1, 3, 1, 0, 2]] {
                let mut array = input.clone();
                let stepper = algorithm.new_live_stepper(array.len());
                assert_eq!(stepper.is_some(), algorithm.supports_live());
                let Some(mut stepper) = stepper else { continue };
                let mut expected_array = input.clone();
                expected_array.sort();
                let expected_events = if algorithm.supports_pregen() {
                    let mut pregen_array = input;
                    Some(crate::pregen::pregen_sort(algorithm, &mut pregen_array).unwrap())
                } else {
                    None
                };
                let mut events = Vec::new();
                for _ in 0..=1000 {
                    if stepper.is_done() {
                        break;
                    }
                    let batch = stepper.step(&mut array, 1);
                    assert_eq!(batch.len(), 1);
                    events.extend(batch);
                }
                assert!(stepper.is_done());
                assert!(stepper.step(&mut array, 200).is_empty());
                assert_eq!(array, expected_array);
                assert_eq!(events.last(), Some(&SortEvent::Done));
                if let Some(expected_events) = expected_events {
                    assert_eq!(events, expected_events);
                }
            }
        }
    }
}
