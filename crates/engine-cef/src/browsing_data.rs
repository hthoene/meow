//! Clears what Chromium remembers of the user, which CEF has no interface for.
//!
//! Chromium answers its own pages once everything is gone, also from the disk.

use std::{io, path::PathBuf, rc::Rc, sync::Arc, thread};

use meow_core::{
    BrowsingData, EngineEvent, EngineFolders, ProfileEvent, ProfileId, TimeSpan, WindowId,
};
use meow_files::Files;
use meow_module_api::tabs::Timestamp;
use serde_json::json;
use tracing::error;

use crate::{
    databases,
    hidden_page::{Outcome, Purpose},
    profile::Profile,
    state::{Job, State, post},
};

/// The smallest file of the page that may clear data.
pub(crate) const PAGE: &str = "chrome://settings/strings.m.js";
/// The same for the page that may remove single visits.
pub(crate) const HISTORY_PAGE: &str = "chrome://history/strings.m.js";
/// Many websites take a while.
pub(crate) const TIMEOUT_MILLISECONDS: i64 = 180_000;
/// Where Chromium keeps the files of websites, and the code it made of their scripts.
const CACHES: [&str; 2] = ["Cache", "Code Cache"];

/// Where Chromium keeps the tabs of its windows.
const SESSIONS: &str = "Sessions";

/// A page that Chromium forgets for a day.
#[derive(Clone)]
pub(crate) struct ForgottenPage {
    address: String,
    day: Timestamp,
}

pub(crate) fn clear_script(span: TimeSpan, data: BrowsingData) -> String {
    let types = [
        (data.history, "browsing_history"),
        (data.cookies, "cookies"),
        (data.cache, "cache"),
        (data.downloads, "download_history"),
    ];
    let types: Vec<_> = types
        .iter()
        .filter(|(is_meant, _)| *is_meant)
        .map(|(_, name)| format!("browser.clear_data.{name}"))
        .collect();
    // The numbers are those of `browsing_data::TimePeriod`.
    let period = match span {
        TimeSpan::LastHour => 0,
        TimeSpan::LastDay => 1,
        TimeSpan::LastWeek => 2,
        TimeSpan::All => 4,
    };
    format!(
        "(async () => {{
          // Chromium ends if it did not expect the call or its arguments.
          const {{ sendWithPromise }} = await import('chrome://resources/js/cr.js');
          await sendWithPromise('initializeClearBrowsingData');
          await sendWithPromise('clearBrowsingData', {types:?}, {period});
        }})()"
    )
}

pub(crate) fn forget_script(pages: &[ForgottenPage]) -> String {
    let pages = pages
        .iter()
        .map(|page| json!({"url": page.address, "timestamps": [page.day.0]}));
    let pages = serde_json::Value::from_iter(pages);
    format!(
        "(async () => {{
          const {{ BrowserProxyImpl }} = await import('chrome://history/history.js');
          const {{ handler }} = BrowserProxyImpl.getInstance();
          // Chromium ends if nobody asked for visits before.
          await handler.queryHistory('', 1, null, true, true);
          await handler.removeVisits({pages});
        }})()"
    )
}

impl State {
    pub(crate) fn clear_data(&self, window: WindowId, span: TimeSpan, data: BrowsingData) {
        if let Some(owner) = self.window(window) {
            self.call_from_page(&owner.profile, &Purpose::ClearData { window, span, data });
        }
    }

    /// All pages that the user removes in a row share one call.
    pub(crate) fn forget_visits(&self, profile: ProfileId, address: &str, day: Timestamp) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let address = address.to_owned();
        let page = ForgottenPage { address, day };
        let purpose = Purpose::ForgetVisits(vec![page.clone()]);
        let is_added = self.extend_call(&profile, &purpose, |open| {
            if let Purpose::ForgetVisits(pages) = open {
                pages.push(page);
            }
        });
        if !is_added {
            self.call_from_page(&profile, &purpose);
        }
    }

    pub(crate) fn measure_cache(&self, profile: ProfileId) {
        let known = self.profile(profile);
        let folders = known.and_then(|profile| profile.folders.clone());
        let Some(folders) = folders else { return };
        thread::spawn(move || {
            let sizes = CACHES.iter().map(|cache| size(&folders.files, cache));
            let size_bytes = sizes.sum();
            emit(profile, move || ProfileEvent::CacheMeasured { size_bytes });
        });
    }
}

pub(crate) fn report_cleared(profile: &Rc<Profile>, data: BrowsingData, outcome: &Outcome) {
    let is_cleared = matches!(outcome, Outcome::Done(_));
    if !is_cleared {
        error!("Chromium did not clear its data");
    }
    let id = profile.id;
    let folders = profile.folders.clone();
    thread::spawn(move || {
        let mut is_complete = is_cleared;
        if data.history || data.cookies {
            is_complete &= is_done(folders.as_ref(), |folders| {
                databases::forget_visited(&folders.own)
            });
        }
        if data.history {
            is_complete &= is_done(folders.as_ref(), |folders| {
                forget_former_sessions(&folders.files)
            });
        }
        emit(id, move || ProfileEvent::DataCleared { is_complete });
    });
}

pub(crate) fn report_forgotten(profile: &Profile, outcome: &Outcome) {
    if !matches!(outcome, Outcome::Done(_)) {
        error!("Chromium did not forget a page");
    }
    let folders = profile.folders.clone();
    thread::spawn(move || {
        is_done(folders.as_ref(), |folders| {
            databases::forget_visited(&folders.own)
        })
    });
}

fn is_done(
    folders: Option<&EngineFolders>,
    action: impl FnOnce(&EngineFolders) -> io::Result<()>,
) -> bool {
    let result = folders.map_or(Ok(()), action);
    if let Err(cause) = &result {
        error!(%cause, "a copy still contains what was cleared");
    }
    result.is_ok()
}

/// Chromium has just begun new files, which only name the open tabs. It would keep those before until the
/// next start.
fn forget_former_sessions(files: &Files) -> io::Result<()> {
    let sessions = files.folder(SESSIONS);
    let mut names: Vec<_> = match sessions.entries("") {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?.into_iter().map(|entry| entry.name).collect(),
    };
    // The names end with the time.
    names.sort();
    for kind in ["Session_", "Tabs_"] {
        let mut own = names.iter().rev().filter(|name| name.starts_with(kind));
        let _current = own.next();
        for name in own {
            match sessions.remove_file(name) {
                Err(cause) if cause.kind() != io::ErrorKind::NotFound => return Err(cause),
                _ => {}
            }
        }
    }
    Ok(())
}

fn emit(profile: ProfileId, event: impl Fn() -> ProfileEvent + 'static) {
    post(Job::Emit(Arc::new(move || EngineEvent::Profile {
        profile,
        event: event(),
    })));
}

/// Files that disappear meanwhile do not matter.
fn size(files: &Files, folder: &str) -> u64 {
    let mut open = vec![PathBuf::from(folder)];
    let mut sum = 0;
    while let Some(parent) = open.pop() {
        for entry in files.entries(&parent).unwrap_or_default() {
            let path = parent.join(entry.name);
            if entry.is_folder {
                open.push(path);
            } else {
                sum += files.size(&path).unwrap_or_default();
            }
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn an_address_cannot_add_to_the_script() {
        let page = ForgottenPage {
            address: "https://a.example/\"}]);alert('".to_owned(),
            day: Timestamp(5),
        };
        let expected =
            r#"removeVisits([{"timestamps":[5],"url":"https://a.example/\"}]);alert('"}])"#;
        assert!(forget_script(&[page]).contains(expected));
    }

    #[test]
    fn only_what_is_meant_is_cleared() {
        let data = BrowsingData {
            history: true,
            downloads: true,
            ..BrowsingData::default()
        };
        let script = clear_script(TimeSpan::All, data);
        assert!(script.contains(
            r#"["browser.clear_data.browsing_history", "browser.clear_data.download_history"], 4)"#
        ));
    }

    #[test]
    fn only_the_current_session_stays() {
        let folder = tempfile::tempdir().unwrap();
        let files = Files::readable(folder.path().to_owned());
        forget_former_sessions(&files).unwrap();
        files.create_folder(SESSIONS).unwrap();
        for name in ["Session_134", "Session_135", "Tabs_133", "Tabs_136"] {
            files.write(Path::new(SESSIONS).join(name), b"").unwrap();
        }
        forget_former_sessions(&files).unwrap();
        let mut left = files.entries(SESSIONS).unwrap();
        left.sort_by(|one, other| one.name.cmp(&other.name));
        let left: Vec<_> = left.into_iter().map(|entry| entry.name).collect();
        assert_eq!(left, ["Session_135", "Tabs_136"]);
    }
}
