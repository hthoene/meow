use std::{fmt, io::Read, ops::Range};

use crate::error::Error;

/// Where releases come from. Everything it delivers is checked, so it need not be trusted.
pub trait Transport {
    /// Opens a published file, if possible only the given part of it.
    fn get(&self, path: &str, bytes: Option<Range<u64>>) -> Result<Body, Error>;
}

pub struct Body {
    /// Where the content really starts: at the requested part or at 0.
    pub offset_bytes: u64,
    pub content: Box<dyn Read>,
}

impl fmt::Debug for Body {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Body")
            .field("offset_bytes", &self.offset_bytes)
            .finish_non_exhaustive()
    }
}
