use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

pub type ArrayId = usize;
pub type ElementValue = Option<i32>;
pub const MAIN_ARRAY_ID: ArrayId = 0;

/// A position in an identified array, independent of the value stored there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementRef {
    pub arr_id: ArrayId,
    pub idx: usize,
}

impl ElementRef {
    pub const fn main(idx: usize) -> Self {
        Self {
            arr_id: MAIN_ARRAY_ID,
            idx,
        }
    }
}

/// Semantic operations shared by pregeneration and Live engines.
/// Nullable values represent empty slots; zero remains a numeric value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SortEvent {
    /// Atomic exchange, including between different arrays.
    Swap {
        i: ElementRef,
        j: ElementRef,
    },
    /// Assignment without tracked source.
    Overwrite {
        dest: ElementRef,
        old_val: ElementValue,
        new_val: ElementValue,
    },
    /// Assignment with tracked source.
    Copy {
        src: ElementRef,
        dest: ElementRef,
        old_val: ElementValue,
        new_val: ElementValue,
    },
    Compare {
        i: ElementRef,
        j: ElementRef,
    },
    EnterRange {
        #[serde(rename = "arrId")]
        arr_id: ArrayId,
        lo: usize,
        hi: usize,
    },
    ExitRange {
        #[serde(rename = "arrId")]
        arr_id: ArrayId,
        lo: usize,
        hi: usize,
    },
    /// Create empty slots. Every added array has a unique ID.
    AddArray {
        #[serde(rename = "arrId")]
        arr_id: ArrayId,
        length: usize,
    },
    RemoveArray {
        #[serde(rename = "arrId")]
        arr_id: ArrayId,
    },
    /// Dim all populated slots; writes reactivate only their destinations.
    /// Undo uses usage history retained in the playback workspace.
    ConsumeArray {
        #[serde(rename = "arrId")]
        arr_id: ArrayId,
    },
    Done,
}

/// Serialize empty slots as JavaScript null (not undefined), matching ElementValue.
pub fn events_to_js(events: &[SortEvent]) -> Result<JsValue, JsValue> {
    events
        .serialize(&serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true))
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

pub fn js_to_array(js_array: JsValue) -> Result<Vec<i32>, JsValue> {
    serde_wasm_bindgen::from_value(js_array).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use js_sys::{Array, Reflect};
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn javascript_protocol_round_trips_all_events_and_uses_null_slots() {
        let auxiliary = ElementRef { arr_id: 1, idx: 0 };
        let events = vec![
            SortEvent::AddArray {
                arr_id: 1,
                length: 2,
            },
            SortEvent::Compare {
                i: auxiliary,
                j: ElementRef::main(0),
            },
            SortEvent::Swap {
                i: auxiliary,
                j: ElementRef::main(0),
            },
            SortEvent::Copy {
                src: auxiliary,
                dest: ElementRef::main(0),
                old_val: None,
                new_val: Some(0),
            },
            SortEvent::Overwrite {
                dest: auxiliary,
                old_val: Some(0),
                new_val: None,
            },
            SortEvent::EnterRange {
                arr_id: 1,
                lo: 0,
                hi: 1,
            },
            SortEvent::ExitRange {
                arr_id: 1,
                lo: 0,
                hi: 1,
            },
            SortEvent::ConsumeArray { arr_id: 1 },
            SortEvent::RemoveArray { arr_id: 1 },
            SortEvent::Done,
        ];
        let js = events_to_js(&events).unwrap();
        let get =
            |object: &JsValue, key: &str| Reflect::get(object, &JsValue::from_str(key)).unwrap();
        let array = Array::from(&js);
        assert_eq!(get(&array.get(0), "length").as_f64(), Some(2.0));
        assert!(get(&array.get(0), "values").is_undefined());
        for idx in [0, 5, 6, 7, 8] {
            assert_eq!(get(&array.get(idx), "arrId").as_f64(), Some(1.0));
            assert!(get(&array.get(idx), "arr_id").is_undefined());
        }
        let reference = get(&array.get(1), "i");
        assert_eq!(get(&reference, "arrId").as_f64(), Some(1.0));
        assert_eq!(get(&reference, "idx").as_f64(), Some(0.0));
        assert!(get(&array.get(3), "old_val").is_null());
        assert!(get(&array.get(4), "new_val").is_null());
        let decoded: Vec<SortEvent> = serde_wasm_bindgen::from_value(js).unwrap();
        assert_eq!(decoded, events);
    }
}
