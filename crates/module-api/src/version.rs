//! Version of the interface and how versions relate.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::error::Error;

/// Version of the module interface, `major.minor`.
///
/// Every addition raises `minor`. `major` only exists for the case that a second interface is ever offered
/// next to this one. The first one stays available then, so `major` never means "old modules stop working".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ApiVersion {
    major: u16,
    minor: u16,
}

impl ApiVersion {
    /// The version this crate describes.
    pub const CURRENT: Self = Self::new(1, 0);

    /// Names a version.
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// Generation of the interface.
    pub const fn major(self) -> u16 {
        self.major
    }

    /// Number of extensions since the generation began.
    pub const fn minor(self) -> u16 {
        self.minor
    }

    /// Whether a browser with this version runs a module that was built for `needed`.
    pub const fn supports(self, needed: Self) -> bool {
        self.major == needed.major && self.minor >= needed.minor
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.major, self.minor)
    }
}

impl FromStr for ApiVersion {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        text.split_once('.')
            .and_then(|(major, minor)| Some(Self::new(major.parse().ok()?, minor.parse().ok()?)))
            .ok_or_else(|| Error::invalid("an interface version looks like `1.0`"))
    }
}

impl TryFrom<String> for ApiVersion {
    type Error = Error;

    fn try_from(text: String) -> Result<Self, Error> {
        text.parse()
    }
}

impl From<ApiVersion> for String {
    fn from(version: ApiVersion) -> Self {
        version.to_string()
    }
}
