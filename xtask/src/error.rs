use std::{io, path::PathBuf};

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
    #[error("{command} failed:\n{output}")]
    Command { command: String, output: String },
    #[error("{} broken rule(s):\n{}", .0.len(), .0.join("\n"))]
    Rules(Vec<String>),
    #[error("failed: {}", .0.join(", "))]
    Checks(Vec<&'static str>),
}
