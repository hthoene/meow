//! Building blocks that make every public type extensible by construction.
//!
//! Types declared through these macros can gain fields, values and methods without breaking a module that
//! was written before they existed.

/// Declares a data type with required fields, then `;`, then fields that have a default.
///
/// The type can only be built through `new(required...)` and one setter per optional field, so further
/// optional fields can be added at any time. Its debug output is only its name, because the fields can hold
/// addresses and other personal data.
macro_rules! record {
    (
        @declare
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$required_meta:meta])* $required:ident: $required_type:ty, )*
            ;
            $( $(#[$optional_meta:meta])* $optional:ident: $optional_type:ty, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq)]
        #[non_exhaustive]
        pub struct $name {
            $( $(#[$required_meta])* pub $required: $required_type, )*
            $( $(#[$optional_meta])* pub $optional: $optional_type, )*
        }

        impl $name {
            /// Creates the value from its required parts. Everything else starts empty or off.
            pub fn new($( $required: impl Into<$required_type> ),*) -> Self {
                Self {
                    $( $required: $required.into(), )*
                    $( $optional: Default::default(), )*
                }
            }

            $(
                #[doc = concat!("Sets `", stringify!($optional), "`.")]
                #[must_use]
                pub fn $optional(mut self, value: impl Into<$optional_type>) -> Self {
                    self.$optional = value.into();
                    self
                }
            )*
        }
    };
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$required_meta:meta])* $required:ident: $required_type:ty, )*
            ;
            $( $(#[$optional_meta:meta])* $optional:ident: $optional_type:ty, )*
        }
    ) => {
        record! {
            @declare
            $(#[$meta])*
            pub struct $name {
                $( $(#[$required_meta])* $required: $required_type, )*
                ;
                $( $(#[$optional_meta])* $optional: $optional_type, )*
            }
        }
        redacted_debug!($name);
    };
}

/// Prints only the name of a type that can hold personal data, so that it cannot end up in logs.
macro_rules! redacted_debug {
    ($name:ty) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter
                    .debug_struct(stringify!($name))
                    .finish_non_exhaustive()
            }
        }
    };
}

/// A [`record!`] that is also part of the manifest file. Unknown and missing optional keys are accepted.
macro_rules! manifest_record {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$required_meta:meta])* $required:ident: $required_type:ty, )*
            ;
            $( $(#[$optional_meta:meta])* $optional:ident: $optional_type:ty, )*
        }
    ) => {
        record! {
            @declare
            $(#[$meta])*
            #[derive(Debug, serde::Serialize, serde::Deserialize)]
            #[serde(rename_all = "kebab-case")]
            pub struct $name {
                $( $(#[$required_meta])* $required: $required_type, )*
                ;
                $( $(#[$optional_meta])* #[serde(default)] $optional: $optional_type, )*
            }
        }
    };
}

/// Declares an open set of names: an enum that can grow, with one stable text form per value.
macro_rules! names {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$value_meta:meta])* $value:ident = $text:literal, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $( $(#[$value_meta])* $value, )*
        }

        impl $name {
            /// Every value this version of the interface knows.
            pub const ALL: &'static [Self] = &[$( Self::$value ),*];

            /// Stable name, as used in manifests and by external add-ons.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$value => $text, )*
                }
            }

            /// Finds the value with this name. `None` means a newer interface may know it.
            pub fn parse(name: &str) -> Option<Self> {
                match name {
                    $( $text => Some(Self::$value), )*
                    _ => None,
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let name = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
                Self::parse(&name).ok_or_else(|| {
                    serde::de::Error::custom(format_args!(
                        concat!("unknown ", stringify!($name), " `{}`"),
                        name
                    ))
                })
            }
        }
    };
}

/// Declares an opaque identifier handed out by the browser.
macro_rules! id {
    ($(#[$meta:meta])* pub struct $name:ident;) => {
        $(#[$meta])*
        ///
        /// Unique while Meow runs and never reused. Not stable across restarts.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            /// Wraps the number the browser assigned.
            pub const fn from_raw(raw: u64) -> Self {
                Self(raw)
            }

            /// The number the browser assigned.
            pub const fn raw(self) -> u64 {
                self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(formatter)
            }
        }
    };
}
