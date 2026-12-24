//! Reads which version a database of Chromium has.

use std::{io, ops::ControlFlow, path::Path};

use meow_files::Files;
use meow_sqlite::{Database, Source, Value};

const START_BYTES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Schema {
    pub(super) version: i64,
    /// The oldest version of the schema whose Chromium still understands this one.
    pub(super) readable_from: i64,
}

struct ProfileFile<'a> {
    files: &'a Files,
    path: &'a Path,
}

impl Source for ProfileFile<'_> {
    fn read(&self, start: u64, length: usize) -> io::Result<Vec<u8>> {
        self.files.read_part(self.path, start, length)
    }
}

pub(super) fn is_database(files: &Files, path: &Path) -> bool {
    let start = files.read_part(path, 0, START_BYTES);
    start.is_ok_and(|start| meow_sqlite::is_database(&start))
}

impl Schema {
    /// Returns nothing if the file is damaged or has no version.
    pub(super) fn read(files: &Files, path: &Path) -> Option<Self> {
        let database = Database::open(ProfileFile { files, path }, Vec::new()).ok()?;
        let mut version = None;
        let mut readable_from = None;
        let read = database.read("meta", ["key", "value"], |[key, value]| {
            match key.text() {
                Some("version") => version = number(&value),
                Some("last_compatible_version") => readable_from = number(&value),
                _ => {}
            }
            ControlFlow::Continue(())
        });
        read.ok()?;
        Some(Self {
            version: version?,
            readable_from: readable_from?,
        })
    }
}

/// Chromium stores numbers as text.
fn number(value: &Value) -> Option<i64> {
    value.number().or_else(|| value.text()?.parse().ok())
}
