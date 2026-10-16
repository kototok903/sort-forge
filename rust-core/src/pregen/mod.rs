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

use crate::events::SortEvent;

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
pub fn pregen_sort(algorithm: Algorithm, array: &mut [i32]) -> Result<Vec<SortEvent>, String> {
    algorithm.validate_array_size(array.len())?;
    algorithm.sort_pregen(array)
}
