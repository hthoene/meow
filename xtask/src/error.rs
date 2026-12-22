use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("{0}")]
    Usage(&'static str),
    #[error("cannot start {program}: {source}. CONVENTIONS.md lists the required tools")]
    Start { program: String, source: io::Error },
    #[error("cannot use {}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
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
    #[error(
        "CEF_PATH is not set. It names the folder for builds of CEF, best shared by all clones"
    )]
    CefPath,
    #[error("cef.toml lacks {0}")]
    Setting(String),
    #[error("{0} does not have the checksum from cef.toml")]
    Checksum(String),
    #[error("cannot listen for connections: {0}")]
    Network(io::Error),
    #[error("Meow did not reach this: {0}")]
    Smoke(String),
    #[error("the version in Cargo.toml is invalid")]
    Version,
    #[error(transparent)]
    Updater(#[from] meow_updater::Error),
    #[error("not possible for {0}")]
    Target(String),
}

impl Error {
    /// Adds the path to an error of a file operation.
    pub(crate) fn file(path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::File {
            path: path.to_owned(),
            source,
        }
    }
}
