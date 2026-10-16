//! Generate identity, metadata, and concrete dispatch from one ordered registry.

macro_rules! register_algorithms {
    (
        $(
            $variant:ident {
                id: $id:literal,
                aliases: [$($alias:literal),* $(,)?],
                $(pregen: $pregen:ty,)?
                $(live: $live:ty,)?
            }
        ),+ $(,)?
    ) => {
        $(register_algorithms!(@require_engine $id; [$($pregen)?] [$($live)?]);)+

        /// Sorting algorithms in registry order, shared by both engines.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Algorithm {
            $($variant),+
        }

        impl Algorithm {
            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => $id),+
                }
            }

            pub fn aliases(&self) -> &'static [&'static str] {
                match self {
                    $(Self::$variant => &[$($alias),*]),+
                }
            }

            /// Parse a canonical ID or alias, case-insensitively.
            pub fn from_str(name: &str) -> Option<Self> {
                match name.to_lowercase().as_str() {
                    $($id $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub fn all() -> &'static [Self] {
                &[$(Self::$variant),+]
            }

            /// None means Pregen is unsupported; Some metadata may have no size limit.
            pub fn pregen_metadata(&self) -> Option<crate::algorithms::PregenAlgorithmMetadata> {
                match self {
                    $(Self::$variant => register_algorithms!(@pregen_metadata $id $(, $pregen)?)),+
                }
            }

            pub fn supports_pregen(&self) -> bool {
                self.pregen_metadata().is_some()
            }

            /// Available Pregen algorithms retain their registry order.
            pub fn pregen_algorithms() -> impl Iterator<Item = Self> {
                Self::all().iter().copied().filter(Self::supports_pregen)
            }

            /// Validate Pregen availability and its implementation's input limit.
            pub fn validate_array_size(&self, size: usize) -> Result<(), String> {
                let metadata = self.pregen_metadata().ok_or_else(||
                    format!("{} does not support pregeneration", self.as_str())
                )?;
                if let Some(max) = metadata.max_array_size {
                    if size > max {
                        return Err(format!(
                            "{} supports at most {} elements (received {})",
                            self.as_str(), max, size
                        ));
                    }
                }
                Ok(())
            }

            pub fn supports_live(&self) -> bool {
                match self {
                    $(Self::$variant => register_algorithms!(@supports $($live)?)),+
                }
            }

            /// Available Live algorithms retain their registry order.
            pub fn live_algorithms() -> impl Iterator<Item = Self> {
                Self::all().iter().copied().filter(Self::supports_live)
            }

            pub(crate) fn sort_pregen(&self, _array: &mut [i32]) -> Result<Vec<crate::events::SortEvent>, String> {
                match self {
                    $(Self::$variant => register_algorithms!(@sort_pregen _array, $id $(, $pregen)?)),+
                }
            }

            pub(crate) fn new_live_stepper(&self, _len: usize) -> Option<StepperKind> {
                match self {
                    $(Self::$variant => register_algorithms!(@new_live $variant, _len $(, $live)?)),+
                }
            }
        }

        /// Concrete Live steppers; no trait-object allocation is needed.
        pub(crate) enum StepperKind {
            $($($variant($live),)?)+
        }

        impl crate::live::Stepper for StepperKind {
            fn next_event(&mut self, _array: &mut [i32]) -> Option<crate::events::SortEvent> {
                match *self {
                    $($(Self::$variant(ref mut stepper) => <$live as crate::live::Stepper>::next_event(stepper, _array),)?)+
                }
            }

            fn is_done(&self) -> bool {
                match *self {
                    $($(Self::$variant(ref stepper) => <$live as crate::live::Stepper>::is_done(stepper),)?)+
                }
            }
        }
    };
    (@require_engine $id:literal; [] []) => {
        compile_error!(concat!("Algorithm ", $id, " must provide pregen or live (or both)"));
    };
    (@require_engine $id:literal; [$pregen:ty] [$($live:ty)?]) => {};
    (@require_engine $id:literal; [] [$live:ty]) => {};
    (@supports $implementation:ty) => { true };
    (@supports) => { false };
    (@pregen_metadata $id:literal, $pregen:ty) => {
        Some(crate::algorithms::PregenAlgorithmMetadata {
            id: $id,
            max_array_size: <$pregen as crate::pregen::PregenSort>::MAX_ARRAY_SIZE,
        })
    };
    (@pregen_metadata $id:literal) => { None };
    (@sort_pregen $array:ident, $id:literal, $pregen:ty) => {
        Ok(<$pregen as crate::pregen::PregenSort>::sort($array))
    };
    (@sort_pregen $array:ident, $id:literal) => {
        Err(format!("{} does not support pregeneration", $id))
    };
    (@new_live $variant:ident, $len:ident, $live:ty) => {
        Some(StepperKind::$variant(<$live>::new($len)))
    };
    (@new_live $variant:ident, $len:ident) => { None };
}

pub(super) use register_algorithms;
