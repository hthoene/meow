use std::{
    io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use meow_updater::Version;

use crate::{cef::CefError, theme::ThemeError};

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
    #[error("cannot write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("cannot read the documentation data: {0}")]
    PublicApi(#[from] public_api::Error),
    #[error("the add-on cannot be used: {0}")]
    AddOn(#[from] meow_addon_file::FileError),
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
    #[error("there is no check with the name {0}")]
    Step(String),
    #[error(
        "CEF_PATH is not set. It names the folder for builds of CEF, best shared by all clones"
    )]
    CefPath,
    #[error("cef.toml lacks {0}")]
    Setting(String),
    #[error(
        "CEF calls {} function(s) that nobody has looked at. CONVENTIONS.md explains what to do:\n{}",
        .0.len(), .0.join("\n")
    )]
    UnknownImports(Vec<String>),
    #[error("cannot read the tables in {}: {source}", path.display())]
    Program {
        path: PathBuf,
        source: object::read::Error,
    },
    #[error("{0} does not have the checksum from cef.toml")]
    Checksum(String),
    #[error("cannot listen for connections: {0}")]
    Network(io::Error),
    #[error("Meow did not reach this: {0}")]
    Smoke(String),
    #[error("cannot render {}", .0.display())]
    Drawing(PathBuf),
    #[error("cannot change the icon and version details of {}: {cause}", path.display())]
    Branding { path: PathBuf, cause: String },
    #[error("the version in Cargo.toml is invalid")]
    Version,
    #[error("MEOW_UPDATE_SECRET_KEY is not set")]
    NoUpdateKey,
    #[error("cannot sign the release: {0}")]
    Signature(#[from] minisign::PError),
    #[error("{} does not fit its description", .0.display())]
    Archive(PathBuf),
    #[error("the description is for version {0}, but this is the source of {1}")]
    OtherVersion(Version, Version),
    #[error("version {0} is older than {1}, which the channel offers already")]
    OlderVersion(Version, Version),
    #[error(transparent)]
    Updater(#[from] meow_updater::Error),
    #[error("not possible for {0}")]
    Target(String),
    #[error(transparent)]
    Theme(#[from] ThemeError),
    #[error(transparent)]
    Cef(#[from] CefError),
}

impl Error {
    /// Adds the path to an error of a file operation.
    pub(crate) fn file(path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::File {
            path: path.to_owned(),
            source,
        }
    }

    /// An outdated theme or build of CEF gets its own code, so that scripts can tell it from a failure.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Theme(ThemeError::Outdated(_)) | Self::Cef(CefError::Outdated) => {
                ExitCode::from(2)
            }
            _ => ExitCode::FAILURE,
        }
    }
}
