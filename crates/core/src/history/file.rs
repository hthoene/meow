//! How the history is stored.
//!
//! The file has one JSON object per line. New visits are added at the end, so that nothing has to be
//! written again. A line that cannot be read, for example because Meow ended while it was written, only
//! loses what is in it.

use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
    io,
};

use meow_files::Files;
use serde::{Deserialize, Serialize};

const NAME: &str = "history.jsonl";
const NEW_NAME: &str = "history.jsonl.tmp";

/// A line of the file. New fields need a default.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Record<'a> {
    /// Empty if the line is about an icon, a search or a whole website.
    #[serde(borrow, skip_serializing_if = "str::is_empty")]
    pub(super) url: Cow<'a, str>,
    /// None if it stays as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) title: Option<Cow<'a, str>>,
    /// In milliseconds since 1970. They come on top of those before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) visits: Vec<u64>,
    /// None if it stays as it was. The line with the image comes first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) icon: Option<u64>,
    /// What the icon with this number looks like, as a `data:` address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) image: Option<Cow<'a, str>>,
    /// What the user searched for, with the times in `visits`. If there is an address, the page has the
    /// results of such a search.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) search: Option<Cow<'a, str>>,
    /// When the user last typed the address of the page. None if it stays as it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) typed: Option<u64>,
    /// The name of a website that the user removed from the suggestions, with the time in `visits`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ignored: Option<Cow<'a, str>>,
}

impl<'a> Record<'a> {
    pub(super) fn image(icon: u64, image: &'a str) -> Self {
        Self {
            icon: Some(icon),
            image: Some(Cow::Borrowed(image)),
            ..Self::default()
        }
    }

    pub(super) fn ignored(website: &'a str, until: u64) -> Self {
        Self {
            ignored: Some(Cow::Borrowed(website)),
            visits: vec![until],
            ..Self::default()
        }
    }

    /// Adds the line to `text`.
    pub(super) fn write(&self, text: &mut Vec<u8>) {
        let before = text.len();
        if serde_json::to_writer(&mut *text, self).is_err() {
            text.truncate(before);
        }
        text.push(b'\n');
    }
}

/// The same image always has the same number.
pub(super) fn icon_number(image: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    image.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn read(folder: &Files) -> io::Result<Vec<u8>> {
    match folder.read(NAME) {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        read => read,
    }
}

pub(super) fn lines(content: &[u8]) -> impl Iterator<Item = Option<Record<'_>>> {
    let lines = content.split(|byte| *byte == b'\n');
    let lines = lines.filter(|line| !line.is_empty());
    lines.map(|line| serde_json::from_slice(line).ok())
}

pub(super) fn append(folder: &Files, lines: &[u8]) -> io::Result<()> {
    folder.create_folder("")?;
    // The last line may be incomplete.
    folder.append(NAME, &[b"\n", lines].concat())
}

/// Replaces the file in one step.
pub(super) fn replace(folder: &Files, lines: &[u8]) -> io::Result<()> {
    folder.create_folder("")?;
    folder.write(NEW_NAME, lines)?;
    folder.rename(NEW_NAME, NAME)
}
