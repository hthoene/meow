//! A JSON file of Meow itself, encrypted if it belongs to a protected profile.

use std::io;

use meow_files::Files;
use serde::{Serialize, de::DeserializeOwned};

/// Where the file is. It need not exist.
#[derive(Debug, Clone)]
pub struct StoredFile {
    folder: Files,
    name: &'static str,
}

impl StoredFile {
    pub(crate) fn new(folder: Files, name: &'static str) -> Self {
        Self { folder, name }
    }

    /// Returns none if there is no file.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> io::Result<Option<T>> {
        match self.folder.read(self.name) {
            Ok(content) => Ok(Some(serde_json::from_slice(&content)?)),
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(cause) => Err(cause),
        }
    }

    /// Replaces the file in one step, so that a crash never leaves half of it.
    pub(crate) fn replace(&self, content: &impl Serialize) -> io::Result<()> {
        self.folder.create_folder("")?;
        let temporary = format!("{}.tmp", self.name);
        let content = serde_json::to_vec_pretty(content)?;
        self.folder.write(&temporary, &content)?;
        self.folder.rename(temporary, self.name)
    }
}
