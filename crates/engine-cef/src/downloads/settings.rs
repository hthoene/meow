//! Where files are saved.

use meow_core::{DownloadSettings, ProfileEvent, ProfileId};
use serde_json::Value;

use crate::{
    privacy::{read, write},
    state::State,
};

const FOLDER: &str = "download.default_directory";

impl State {
    pub(crate) fn set_download_settings(&self, profile: ProfileId, settings: &DownloadSettings) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let context = profile.context();
        // Without a value, Chromium uses the folder of the system.
        let folder = settings.folder.clone().map_or(Value::Null, Value::from);
        let preferences = vec![
            (FOLDER, folder.clone()),
            // Where the question for a place begins.
            ("savefile.default_directory", folder),
            ("download.prompt_for_download", settings.ask.into()),
            // Chromium would show downloads itself, on top of the page.
            ("download_bubble.partial_view_enabled", false.into()),
        ];
        write(&context, preferences);
        if let Value::String(folder) = read(&context, FOLDER) {
            self.emit_for_profile(profile.id, ProfileEvent::DownloadFolder(folder));
        }
    }
}
