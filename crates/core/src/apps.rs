//! Websites that the user installed as programs of their own.

mod entry;
mod manifest;
mod name;

use std::{
    hash::{BuildHasher, RandomState},
    io::ErrorKind,
};

use meow_ui_protocol::{AppId, InstalledApp};
use serde::{Deserialize, Serialize};
use tracing::warn;

#[cfg(test)]
pub(crate) use self::entry::TestEntries;
pub(crate) use self::entry::remove_entries;
pub use self::entry::{AppEntries, AppEntry, AppIcon, AppIcons, app_system_name};
pub(crate) use self::manifest::{Offer, manifest_address, read as read_manifest};
use crate::{WindowPlace, stored_file::StoredFile, website::website_name, writer::Writer};

/// An installed website.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct App {
    pub(crate) id: AppId,
    /// See [`Offer::identity`].
    identity: String,
    name: String,
    /// Where it starts.
    pub(crate) address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    /// Where its window was last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) place: Option<WindowPlace>,
}

impl App {
    pub(crate) fn new(offer: &Offer, icon: Option<String>) -> Self {
        Self {
            id: new_id(),
            identity: offer.identity.clone(),
            name: offer.name.clone(),
            address: offer.address.clone(),
            icon,
            place: None,
        }
    }

    /// None if the file was changed by hand.
    pub(crate) fn describe(&self) -> Option<InstalledApp> {
        Some(InstalledApp {
            id: self.id.clone(),
            name: self.name.clone(),
            website: website_name(&self.address)?,
            icon: self.icon.clone(),
        })
    }

    /// The name for the system, which does not show the website beside it.
    pub(crate) fn title(&self) -> String {
        let website = website_name(&self.address);
        website.map_or_default(|website| name::title(&self.name, &website))
    }
}

/// Nobody has to guess it, but it must not repeat, not even in another profile.
fn new_id() -> AppId {
    AppId(format!("{:016x}", RandomState::new().hash_one(())))
}

/// Whether this can be an identifier. It becomes a part of file names.
pub(crate) fn is_id(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The installed websites of a profile.
#[derive(Default)]
pub(crate) struct Apps {
    all: Vec<App>,
    /// Until something changes, because most starts change nothing. Also none if nothing is stored.
    file: Option<StoredFile>,
    writer: Option<Writer<Vec<App>>>,
}

impl Apps {
    pub(crate) fn open(file: StoredFile) -> Self {
        let (mut all, file) = match file.read::<Vec<App>>() {
            Ok(all) => (all.unwrap_or_default(), Some(file)),
            Err(cause) => {
                warn!(kind = ?cause.kind(), "cannot read the installed websites");
                let is_damaged = matches!(
                    cause.kind(),
                    ErrorKind::InvalidData | ErrorKind::UnexpectedEof
                );
                // Nothing may replace a file that is only unreachable at the moment.
                let is_free = is_damaged && file.set_aside().is_ok();
                (Vec::new(), is_free.then_some(file))
            }
        };
        all.retain(|app| is_id(&app.id.0));
        Self {
            all,
            file,
            writer: None,
        }
    }

    pub(crate) fn all(&self) -> &[App] {
        &self.all
    }

    pub(crate) fn get(&self, id: &AppId) -> Option<&App> {
        self.all.iter().find(|app| app.id == *id)
    }

    pub(crate) fn is_installed(&self, offer: &Offer) -> bool {
        self.all.iter().any(|app| app.identity == offer.identity)
    }

    pub(crate) fn add(&mut self, app: App) {
        self.all.push(app);
        self.save();
    }

    pub(crate) fn remove(&mut self, id: &AppId) -> Option<App> {
        let position = self.all.iter().position(|app| app.id == *id)?;
        let removed = self.all.remove(position);
        self.save();
        Some(removed)
    }

    pub(crate) fn set_place(&mut self, id: &AppId, place: &WindowPlace) {
        let app = self.all.iter_mut().find(|app| app.id == *id);
        if let Some(app) = app.filter(|app| app.place.as_ref() != Some(place)) {
            app.place = Some(place.clone());
            self.save();
        }
    }

    /// In the order of their names.
    pub(crate) fn describe(&self) -> Vec<InstalledApp> {
        let mut apps: Vec<_> = self.all.iter().filter_map(App::describe).collect();
        apps.sort_by_cached_key(|app| app.name.to_lowercase());
        apps
    }

    fn save(&mut self) {
        if let Some(file) = self.file.take() {
            self.writer = Some(Writer::new(file, "installed websites"));
        }
        if let Some(writer) = &self.writer {
            writer.save(self.all.clone());
        }
    }
}
