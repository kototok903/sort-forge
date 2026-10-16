//! Small registries prove the macro supports independent engine capabilities.

use crate::events::SortEvent;
use crate::live::Stepper;

#[allow(dead_code)]
mod mixed {
    use super::super::registry::register_algorithms;

    register_algorithms! {
        LiveOnly {
            id: "live_only",
            aliases: ["live_alias"],
            live: crate::live::bubble_sort::BubbleSortStepper,
        },
        Both {
            id: "both",
            aliases: [],
            pregen: crate::pregen::bubble_sort::BubbleSort,
            live: crate::live::bubble_sort::BubbleSortStepper,
        },
        PregenOnly {
            id: "pregen_only",
            aliases: [],
            pregen: crate::pregen::heap_sort::HeapSort,
        },
        Limited {
            id: "limited",
            aliases: [],
            pregen: crate::pregen::stooge_sort::StoogeSort,
        },
    }
}

#[allow(dead_code)]
mod pregen_only {
    use super::super::registry::register_algorithms;

    register_algorithms! {
        PregenOnly {
            id: "pregen_only",
            aliases: [],
            pregen: crate::pregen::bubble_sort::BubbleSort,
        },
    }
}

#[allow(dead_code)]
mod live_only {
    use super::super::registry::register_algorithms;

    register_algorithms! {
        LiveOnly {
            id: "live_only",
            aliases: [],
            live: crate::live::bubble_sort::BubbleSortStepper,
        },
    }
}

#[test]
fn engine_lists_filter_independently_and_preserve_registry_order() {
    use mixed::Algorithm;
    assert_eq!(
        Algorithm::all(),
        &[
            Algorithm::LiveOnly,
            Algorithm::Both,
            Algorithm::PregenOnly,
            Algorithm::Limited,
        ]
    );
    assert_eq!(
        Algorithm::pregen_algorithms().collect::<Vec<_>>(),
        [Algorithm::Both, Algorithm::PregenOnly, Algorithm::Limited,]
    );
    assert_eq!(
        Algorithm::live_algorithms().collect::<Vec<_>>(),
        [Algorithm::LiveOnly, Algorithm::Both,]
    );
    assert_eq!(Algorithm::from_str("LIVE_ALIAS"), Some(Algorithm::LiveOnly));
    assert!(Algorithm::LiveOnly.supports_live());
    assert!(!Algorithm::LiveOnly.supports_pregen());
    assert!(Algorithm::Both.supports_pregen());
    assert!(Algorithm::Both.supports_live());
}

#[test]
fn unsupported_pregen_is_distinct_from_unlimited_or_limited_pregen() {
    use mixed::Algorithm;
    assert_eq!(Algorithm::LiveOnly.pregen_metadata(), None);
    assert_eq!(
        Algorithm::PregenOnly
            .pregen_metadata()
            .unwrap()
            .max_array_size,
        None
    );
    assert_eq!(
        Algorithm::Limited.pregen_metadata().unwrap().max_array_size,
        Some(32)
    );
    assert!(Algorithm::PregenOnly.validate_array_size(100).is_ok());
    assert!(Algorithm::Limited.validate_array_size(33).is_err());
    assert_eq!(
        Algorithm::LiveOnly.validate_array_size(0),
        Err("live_only does not support pregeneration".to_owned())
    );
    let mut input = [3, 1, 2];
    assert_eq!(
        Algorithm::LiveOnly.sort_pregen(&mut input),
        Err("live_only does not support pregeneration".to_owned())
    );
    assert_eq!(input, [3, 1, 2]);
    assert!(Algorithm::PregenOnly.new_live_stepper(3).is_none());
    for algorithm in Algorithm::pregen_algorithms() {
        let mut input = [3, 1, 2];
        let events = algorithm.sort_pregen(&mut input).unwrap();
        assert_eq!(input, [1, 2, 3]);
        assert_eq!(events.last(), Some(&SortEvent::Done));
    }
}

#[test]
fn live_only_algorithms_construct_and_complete_without_pregen() {
    for algorithm in mixed::Algorithm::live_algorithms() {
        let mut input = [3, 1, 2];
        let mut stepper = algorithm.new_live_stepper(input.len()).unwrap();
        let mut events = Vec::new();
        for _ in 0..20 {
            if stepper.is_done() {
                break;
            }
            events.extend(stepper.step(&mut input, 1));
        }
        assert!(stepper.is_done());
        assert_eq!(input, [1, 2, 3]);
        assert_eq!(events.last(), Some(&SortEvent::Done));
    }
}

#[test]
fn registries_can_have_no_algorithms_for_one_engine() {
    assert_eq!(pregen_only::Algorithm::live_algorithms().count(), 0);
    assert_eq!(pregen_only::Algorithm::pregen_algorithms().count(), 1);
    assert!(pregen_only::Algorithm::PregenOnly
        .new_live_stepper(0)
        .is_none());
    assert_eq!(live_only::Algorithm::pregen_algorithms().count(), 0);
    assert_eq!(live_only::Algorithm::live_algorithms().count(), 1);
    assert_eq!(live_only::Algorithm::LiveOnly.pregen_metadata(), None);
}
