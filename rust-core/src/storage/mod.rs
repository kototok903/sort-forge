//! Shared auxiliary storage and semantic event recording for sorting engines.

mod saved_buffer;
mod saved_value;

pub(crate) use saved_buffer::SavedBuffer;
pub(crate) use saved_value::SavedValue;
