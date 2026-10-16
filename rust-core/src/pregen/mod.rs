//! V1 Engine: Pregeneration sorting algorithms.
//!
//! These are standard, recursive implementations that run to completion
//! and collect all events into a vector. Optimized for simplicity and
//! timeline scrubbing, but uses O(N²) memory for events.

mod helpers;

pub mod binary_insertion_sort;
pub mod bitonic_sort;
pub mod bubble_sort;
pub mod cocktail_sort;
pub mod comb_sort;
pub mod cycle_sort;
pub mod gnome_sort;
pub mod heap_sort;
pub mod insertion_sort;
pub mod introsort;
pub mod merge_sort;
pub mod merge_sort_half_buffer;
pub mod odd_even_sort;
pub mod pancake_sort;
pub mod quicksort_ll;
pub mod quicksort_lr;
pub mod radix_lsd_sort;
pub mod radix_msd_sort;
pub mod selection_sort;
pub mod shell_sort;
pub mod stooge_sort;
pub mod timsort;

use crate::events::{self, SortEvent};
use wasm_bindgen::prelude::*;

/// Trait for pregeneration sorting algorithms.
/// Algorithms run to completion and return all events.
pub trait PregenSort {
    /// Optional input limit for algorithms with expensive pregeneration.
    const MAX_ARRAY_SIZE: Option<usize> = None;

    /// Sort the array and return all events that occurred.
    /// The array is modified in place.
    fn sort(array: &mut [i32]) -> Vec<SortEvent>;
}

// Preserve the existing Rust API while identity lives in the shared registry.
pub use crate::algorithms::Algorithm;

/// Run a pregeneration sort on the given array and return its events.
pub fn sort(algorithm: Algorithm, array: &mut [i32]) -> Result<Vec<SortEvent>, String> {
    algorithm.validate_array_size(array.len())?;
    algorithm.sort_pregen(array)
}

/// Run a pregeneration sort on the given array.
///
/// # Arguments
/// * `algorithm` - Name of the sorting algorithm ("bubble", "quicksort_ll")
/// * `array` - JavaScript array of numbers to sort
///
/// # Returns
/// Array of SortEvents describing all operations performed
#[wasm_bindgen]
pub fn pregen_sort(algorithm: &str, array: JsValue) -> Result<JsValue, JsValue> {
    // Parse algorithm name
    let algo = Algorithm::from_str(algorithm)
        .ok_or_else(|| JsValue::from_str(&format!("Unknown algorithm: {}", algorithm)))?;

    // Convert JS array to Rust Vec
    let mut arr: Vec<i32> = events::js_to_array(array)?;

    // Run the sort
    let events = sort(algo, &mut arr).map_err(|message| JsValue::from_str(&message))?;

    // Convert events to JS
    events::events_to_js(&events)
}

/// Get the sorted array after running pregen_sort.
/// This is a convenience function to also get the final sorted result.
#[wasm_bindgen]
pub fn pregen_sort_with_result(algorithm: &str, array: JsValue) -> Result<JsValue, JsValue> {
    let algo = Algorithm::from_str(algorithm)
        .ok_or_else(|| JsValue::from_str(&format!("Unknown algorithm: {}", algorithm)))?;

    let mut arr: Vec<i32> = events::js_to_array(array)?;
    let events = sort(algo, &mut arr).map_err(|message| JsValue::from_str(&message))?;

    // Return both events and sorted array
    let result = PregenResult {
        events,
        sorted_array: arr,
    };

    serde::Serialize::serialize(
        &result,
        &serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true),
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Result of a pregeneration sort, including events and final array.
#[derive(serde::Serialize)]
struct PregenResult {
    events: Vec<SortEvent>,
    sorted_array: Vec<i32>,
}

/// Algorithm capabilities used to configure generation controls.
#[wasm_bindgen]
pub fn get_pregen_algorithm_metadata() -> JsValue {
    let metadata: Vec<_> = Algorithm::pregen_algorithms()
        .filter_map(|algorithm| algorithm.pregen_metadata())
        .collect();
    serde::Serialize::serialize(
        &metadata,
        &serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true),
    )
    .unwrap()
}

/// Get list of algorithms available in the Pregen engine.
// Retain the existing JavaScript export name for frontend compatibility.
#[wasm_bindgen(js_name = get_available_algorithms)]
pub fn get_pregen_algorithms() -> JsValue {
    let algorithms = Algorithm::pregen_algorithms()
        .map(|algorithm| algorithm.as_str())
        .collect::<Vec<_>>();
    serde_wasm_bindgen::to_value(&algorithms).unwrap()
}
