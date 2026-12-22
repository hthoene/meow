use std::{io, path::PathBuf, process::ExitCode};

use crate::theme::ThemeError;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("{0}")]
    Usage(&'static str),
    #[error("cannot start {program}: {source}. CONVENTIONS.md lists the required tools")]
    Start { program: String, source: io::Error },
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("unexpected content in {origin}: {source}")]
    Json {
        origin: String,
        source: serde_json::Error,
    },
    #[error("cannot write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("cannot read the documentation data: {0}")]
    PublicApi(#[from] public_api::Error),
    #[error("the module interface has no released version in {0}")]
    NoRelease(&'static str),
    #[error(
        "the module interface may only grow, but {} item(s) changed or disappeared. \
         COMPATIBILITY.md of module-api explains what to do instead:\n{}", .0.len(), .0.join("\n")
    )]
    Incompatible(Vec<String>),
    #[error("{command} failed:\n{output}")]
    Command { command: String, output: String },
    #[error("{} broken rule(s):\n{}", .0.len(), .0.join("\n"))]
    Rules(Vec<String>),
    #[error("failed: {}", .0.join(", "))]
    Checks(Vec<&'static str>),
    #[error(transparent)]
    Theme(#[from] ThemeError),
}

impl Error {
    /// An outdated theme gets its own code, so that scripts can tell it from a failure.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Theme(ThemeError::Outdated(_)) => ExitCode::from(2),
            _ => ExitCode::FAILURE,
        }
    }
}
