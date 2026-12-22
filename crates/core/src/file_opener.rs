use std::{fmt::Debug, path::PathBuf};

type Chosen = Box<dyn FnOnce(Option<PathBuf>) + Send>;

/// Hands files to other programs. The methods return at once and call `missing` on another thread if
/// the file does not exist any more.
pub trait FileOpener: Debug + Sync {
    /// Opens a file with the program for its type.
    fn open(&self, file: PathBuf, missing: Box<dyn FnOnce() + Send>);
    /// Shows a file in its folder.
    fn reveal(&self, file: PathBuf, missing: Box<dyn FnOnce() + Send>);
    /// Lets the user choose a folder, beginning with `current`. Calls `chosen` on another thread, with
    /// none if they change their mind.
    fn choose_folder(&self, current: PathBuf, chosen: Chosen);
}

#[cfg(test)]
/// All files are gone, and the user chooses the folder `chosen`.
#[derive(Debug)]
pub(crate) struct NoFiles;

#[cfg(test)]
impl FileOpener for NoFiles {
    fn open(&self, _file: PathBuf, missing: Box<dyn FnOnce() + Send>) {
        missing();
    }
    fn reveal(&self, _file: PathBuf, missing: Box<dyn FnOnce() + Send>) {
        missing();
    }
    fn choose_folder(&self, current: PathBuf, chosen: Chosen) {
        chosen(Some(current.join("chosen")));
    }
}
