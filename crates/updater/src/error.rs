use std::{
    io,
    path::{Path, PathBuf},
};

use semver::Version;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot access {}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    /// The connection failed. Trying again later continues where it stopped.
    #[error("the download failed: {0}")]
    Connection(#[source] io::Error),
    #[error("the server answered with status {0}")]
    Status(u16),
    #[error("the key for updates is not a valid minisign key")]
    InvalidKey,
    #[error("the release is not signed with a trusted key")]
    UntrustedRelease,
    #[error("the release description is invalid: {0}")]
    InvalidRelease(&'static str),
    #[error("cannot read the release description: {0}")]
    Json(#[from] serde_json::Error),
    /// Something else has to happen first. The next attempt continues where this one stopped.
    #[error("the download was interrupted")]
    Interrupted,
    /// A file does not have the content that the signed release promises.
    #[error("{0} is damaged or was changed")]
    Damaged(String),
    #[error("version {0} is not installed")]
    NotInstalled(Version),
    #[error("cannot start version {version}: {source}")]
    Start { version: Version, source: io::Error },
    #[error("the browser does not become usable")]
    Hangs,
    #[error("cannot register Meow as a browser: {0}")]
    Registration(#[source] io::Error),
    #[error("the launcher does not understand its arguments")]
    Usage,
}

pub(crate) trait IoContext<T> {
    /// Names the file that an operation failed for.
    fn at(self, path: &Path) -> Result<T, Error>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T, Error> {
        self.map_err(|source| Error::File {
            path: path.to_owned(),
            source,
        })
    }
}
