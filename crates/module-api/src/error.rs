//! The one error type of the interface.
//!
//! Every call into the browser can fail, because the browser may not offer it, the module may lack the
//! permission, or the item may be gone by then. [`ErrorKind`] tells these cases apart.

/// Result of a call into the browser or into a module.
pub type Result<T, E = Error> = std::result::Result<T, E>;

names! {
    /// What went wrong, for code that reacts to it.
    pub enum ErrorKind {
        /// The module does not hold the permission this call needs.
        PermissionDenied = "permission-denied",
        /// This Meow, platform or kind of module does not offer the function.
        Unsupported = "unsupported",
        /// The tab, download, command or other item does not exist (any more).
        NotFound = "not-found",
        /// An argument is malformed or out of range.
        InvalidArgument = "invalid-argument",
        /// A size, count or rate limit was exceeded.
        LimitExceeded = "limit-exceeded",
        /// The operation was cancelled or took too long.
        Interrupted = "interrupted",
        /// Reading, writing or the network failed.
        Io = "io",
        /// The module cannot go on. If a module returns this, it is ended.
        Fatal = "fatal",
        /// Any other failure.
        Other = "other",
    }
}

/// Failure of a call into the browser or into a module.
///
/// The message is for developers. It must never contain visited addresses or other personal data, because
/// it ends up in logs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind}: {message}")]
pub struct Error {
    kind: ErrorKind,
    message: String,
}

impl Error {
    /// Creates an error with a message for developers.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The function called `what` is not offered here.
    pub fn unsupported(what: &str) -> Self {
        Self::new(
            ErrorKind::Unsupported,
            format!("{what} is not supported here"),
        )
    }

    /// The item called `what` does not exist.
    pub fn not_found(what: &str) -> Self {
        Self::new(ErrorKind::NotFound, format!("{what} does not exist"))
    }

    /// An argument is not acceptable.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidArgument, message)
    }

    /// What went wrong.
    pub const fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Explanation for developers.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        // The full text of an I/O error can contain paths with the user's name.
        Self::new(ErrorKind::Io, error.kind().to_string())
    }
}
