//! How bookmarks are stored.

use std::{io::ErrorKind, sync::Arc};

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::BookmarkId;
use serde::{Deserialize, Serialize, Serializer};
use tracing::error;

use super::{Entry, Page};
use crate::{icon_table::IconTable, stored_file::StoredFile};

/// Everything as it is written, on the thread that does it.
pub(super) struct BookmarkFile {
    entries: Vec<Entry>,
    last_id: u32,
}

/// The content of the file. New fields need a default.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Content {
    /// The highest number an entry ever had. Extensions and other programs may remember them.
    last_id: u32,
    entries: Vec<StoredEntry>,
    icons: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredEntry {
    id: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<u32>,
    #[serde(default)]
    name: String,
    /// In milliseconds since 1970.
    #[serde(default)]
    added: u64,
    /// Folders have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    /// Position in the list of icons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<usize>,
}

impl BookmarkFile {
    pub(super) fn new(entries: Vec<Entry>, last_id: u32) -> Self {
        Self { entries, last_id }
    }
}

impl Serialize for BookmarkFile {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut icons = IconTable::default();
        let entries = self.entries.iter().map(|entry| {
            let page = entry.page.as_ref();
            StoredEntry {
                id: entry.id.0,
                folder: entry.folder.map(|folder| folder.0),
                name: entry.name.clone(),
                added: entry.added.0,
                url: page.map(|page| page.url.clone()),
                icon: page
                    .and_then(|page| page.icon.as_ref())
                    .map(|icon| icons.add(icon)),
            }
        });
        let entries = entries.collect();
        Content {
            last_id: self.last_id,
            entries,
            icons: icons.into_icons(),
        }
        .serialize(serializer)
    }
}

/// What a file says about bookmarks.
#[derive(Default)]
pub(super) struct Loaded {
    pub(super) entries: Vec<Entry>,
    /// The highest number that an entry ever had.
    pub(super) last_id: u32,
}

/// Reads a file, which need not exist. None means that it must stay as it is, because its bookmarks may
/// be fine although nobody can read them now.
pub(super) fn load(file: &StoredFile) -> Option<Loaded> {
    let content = match file.read::<Content>() {
        Ok(content) => content.unwrap_or_default(),
        Err(cause) => {
            error!(kind = ?cause.kind(), "cannot read the bookmarks");
            let is_damaged = matches!(
                cause.kind(),
                ErrorKind::InvalidData | ErrorKind::UnexpectedEof
            );
            // The next change would replace what someone could still repair.
            return (is_damaged && file.set_aside().is_ok()).then(Loaded::default);
        }
    };
    let icons: Vec<Arc<str>> = content.icons.into_iter().map(Arc::from).collect();
    let entries = content.entries.into_iter().map(|entry| Entry {
        id: BookmarkId(entry.id),
        folder: entry.folder.map(BookmarkId),
        name: entry.name,
        added: Timestamp(entry.added),
        page: entry.url.map(|url| Page {
            url,
            icon: entry.icon.and_then(|icon| icons.get(icon).cloned()),
        }),
    });
    let entries: Vec<_> = entries.collect();
    let ids = entries.iter().map(|entry| entry.id.0);
    let last_id = ids.fold(content.last_id, u32::max);
    Some(Loaded { entries, last_id })
}
