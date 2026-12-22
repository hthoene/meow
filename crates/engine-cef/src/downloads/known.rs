//! What CEF tells about one download.

use std::path::{Path, PathBuf};

use cef::{
    Browser, CefString, DownloadItem, DownloadItemCallback, ImplBrowser, ImplDownloadItem,
    UriUnescapeRule, uridecode,
};
use meow_core::{DownloadId, DownloadReport, DownloadStatus, TabId};

use super::failure;

/// The end of the name while a file is not complete.
const UNFINISHED: &str = "crdownload";

pub(super) struct Known {
    pub(super) report: DownloadReport,
    /// What Chromium wants to call the file if nothing is in the way.
    pub(super) suggested_name: String,
    pub(super) control: Option<DownloadItemCallback>,
    /// The browser that loads it.
    pub(super) browser: i32,
    pub(super) is_reported: bool,
    /// The tab only opened for this download.
    pub(super) emptied_tab: Option<TabId>,
    /// Whether somebody looks after it once all its data is there.
    pub(super) is_expected: bool,
    /// All data is there and still it does not finish.
    pub(super) is_stuck: bool,
}

pub(super) fn text(value: &cef::CefStringUserfree) -> String {
    CefString::from(value).to_string()
}

fn count(value: i64) -> u64 {
    u64::try_from(value).unwrap_or_default()
}

/// `path` is where the data arrives. Its name says nothing if Chromium holds the file back.
fn name(path: &Path, suggested: &str, is_complete: bool) -> String {
    let file = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    };
    if is_complete {
        return file(path).unwrap_or_else(|| suggested.to_owned());
    }
    let is_unfinished = path.extension().is_some_and(|end| end == UNFINISHED);
    let path = if is_unfinished {
        path.with_extension("")
    } else {
        path.to_owned()
    };
    let suggested = Path::new(suggested);
    let is_similar = path.extension() == suggested.extension()
        && (path.extension().is_some() || path.file_name() == suggested.file_name());
    let path = if is_similar { &path } else { suggested };
    file(path).unwrap_or_default()
}

/// What a file without a name is called: the end of its address.
fn name_in(address: &str) -> &str {
    let address = address.split(['?', '#']).next().unwrap_or(address);
    let address = address.trim_end_matches('/');
    address.rsplit('/').next().unwrap_or(address)
}

pub(super) fn status(item: &DownloadItem) -> DownloadStatus {
    if item.is_complete() != 0 {
        DownloadStatus::Finished
    } else if item.is_canceled() != 0 {
        DownloadStatus::Cancelled
    } else if item.is_interrupted() != 0 {
        failure::describe(item.interrupt_reason())
    } else if item.is_paused() != 0 {
        DownloadStatus::Paused
    } else {
        DownloadStatus::Running
    }
}

pub(super) fn has_ended(status: DownloadStatus) -> bool {
    matches!(status, DownloadStatus::Finished | DownloadStatus::Cancelled)
}

impl Known {
    pub(super) fn new(
        id: DownloadId,
        tab: Option<TabId>,
        browser: &Browser,
        item: &DownloadItem,
    ) -> Self {
        Self {
            report: DownloadReport {
                id,
                address: text(&item.original_url()),
                name: String::new(),
                mime: String::new(),
                path: None,
                received_bytes: 0,
                total_bytes: None,
                bytes_per_second: 0,
                status: DownloadStatus::Running,
                tab,
            },
            suggested_name: text(&item.suggested_file_name()),
            control: None,
            browser: browser.identifier(),
            is_reported: false,
            emptied_tab: None,
            is_expected: false,
            is_stuck: false,
        }
    }

    /// Returns whether the download has a place and a name by now.
    pub(super) fn update(&mut self, item: &DownloadItem) -> bool {
        let path = PathBuf::from(text(&item.full_path()));
        let status = status(item);
        let report = &mut self.report;
        let total = count(item.total_bytes());
        report.mime = text(&item.mime_type());
        report.received_bytes = count(item.received_bytes());
        report.total_bytes = (total > 0).then_some(total);
        report.bytes_per_second = count(item.current_speed());
        let is_complete = status == DownloadStatus::Finished;
        report.name = name(&path, &self.suggested_name, is_complete);
        // It failed before the website answered.
        if report.name.is_empty() {
            let name = CefString::from(name_in(&report.address));
            report.name = text(&uridecode(Some(&name), 1, UriUnescapeRule::SPACES));
        }
        // CEF does not know that Chromium holds a file back.
        let is_held = matches!(report.status, DownloadStatus::Dangerous(_));
        if !(is_held && status == DownloadStatus::Running) {
            report.status = status;
            self.is_stuck &= status == DownloadStatus::Running;
        }
        let has_place = !path.as_os_str().is_empty();
        report.path = is_complete.then_some(path);
        has_place || status != DownloadStatus::Running
    }

    pub(super) fn is_unfinished(&self) -> bool {
        !has_ended(self.report.status)
            && !matches!(self.report.status, DownloadStatus::Failed { .. })
    }

    pub(super) fn has_all_data(&self) -> bool {
        self.report.status == DownloadStatus::Running
            && self.report.total_bytes == Some(self.report.received_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_its_final_name_from_the_start() {
        let name = |path: &str, suggested: &str| name(Path::new(path), suggested, false);
        assert_eq!(name("/d/a (1).pdf.crdownload", "a.pdf"), "a (1).pdf");
        assert_eq!(name("/d/Unconfirmed 12.crdownload", "a.exe"), "a.exe");
        assert_eq!(name("/d/Unconfirmed 12.crdownload", "README"), "README");
        assert_eq!(name("/d/README.crdownload", "README"), "README");
        assert_eq!(name("", "a.pdf"), "a.pdf");
    }

    #[test]
    fn a_file_without_a_name_is_called_like_its_address() {
        assert_eq!(name_in("https://example.com/d/a.zip?b=/c"), "a.zip");
        assert_eq!(name_in("https://example.com/"), "example.com");
    }
}
