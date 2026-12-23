//! The downloads of a profile since it opened.

use std::{collections::HashSet, path::PathBuf, time::SystemTime};

use meow_ui_protocol::{Download, DownloadId, DownloadState};

use crate::{DownloadReport, DownloadStatus};

/// Nothing of it is stored.
#[derive(Default)]
pub(crate) struct Downloads {
    /// The newest first.
    all: Vec<Known>,
    /// The engine may still mention them.
    removed: HashSet<DownloadId>,
}

/// A download in the list.
#[derive(Clone, PartialEq)]
pub(crate) struct Known {
    pub(crate) report: DownloadReport,
    pub(crate) started: SystemTime,
    pub(crate) ended: Option<SystemTime>,
    /// Someone deleted or moved the finished file.
    is_missing: bool,
}

/// What a report means for the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Created,
    Updated,
}

impl Downloads {
    /// Returns none if the report contains nothing new.
    pub(crate) fn update(&mut self, report: DownloadReport) -> Option<Change> {
        if self.removed.contains(&report.id) {
            return None;
        }
        let now = SystemTime::now();
        let has_ended = !report.status.is_unfinished();
        let Some(known) = self
            .all
            .iter_mut()
            .find(|known| known.report.id == report.id)
        else {
            let known = Known {
                report,
                started: now,
                ended: has_ended.then_some(now),
                is_missing: false,
            };
            self.all.insert(0, known);
            return Some(Change::Created);
        };
        if known.report == report {
            return None;
        }
        known.ended = has_ended.then(|| known.ended.unwrap_or(now));
        known.report = report;
        Some(Change::Updated)
    }

    /// The newest first.
    pub(crate) fn all(&self) -> &[Known] {
        &self.all
    }

    pub(crate) fn get(&self, id: DownloadId) -> Option<&Known> {
        self.all.iter().find(|known| known.report.id == id)
    }

    pub(crate) fn mark_missing(&mut self, id: DownloadId) {
        let mut all = self.all.iter_mut();
        if let Some(known) = all.find(|known| known.report.id == id) {
            known.is_missing = true;
        }
    }

    /// Takes a download out of the list, whatever its state is.
    pub(crate) fn remove(&mut self, id: DownloadId) {
        self.all.retain(|known| known.report.id != id);
        self.removed.insert(id);
    }

    /// Those that ended since then and need nothing more.
    pub(crate) fn ended_since(&self, since: SystemTime) -> Vec<DownloadId> {
        let ended = self.all.iter().filter(|known| {
            let ended = known.ended.is_some_and(|ended| ended >= since);
            ended && !known.report.status.is_unfinished()
        });
        ended.map(|known| known.report.id).collect()
    }

    /// Those that would be lost if the profile closed now.
    pub(crate) fn unfinished(&self) -> Vec<DownloadId> {
        self.ids(true)
    }

    /// Those that need nothing more.
    pub(crate) fn ended(&self) -> Vec<DownloadId> {
        self.ids(false)
    }

    fn ids(&self, is_unfinished: bool) -> Vec<DownloadId> {
        let all = self.all.iter().map(|known| &known.report);
        all.filter(|report| report.status.is_unfinished() == is_unfinished)
            .map(|report| report.id)
            .collect()
    }

    pub(crate) fn describe(&self) -> Vec<Download> {
        self.all.iter().map(Known::describe).collect()
    }
}

impl DownloadStatus {
    pub(crate) fn is_unfinished(self) -> bool {
        matches!(self, Self::Running | Self::Paused | Self::Dangerous(_))
    }
}

impl Known {
    /// The complete file, if it can be used.
    pub(crate) fn file(&self) -> Option<PathBuf> {
        let is_usable = self.report.status == DownloadStatus::Finished;
        self.report.path.clone().filter(|_| is_usable)
    }

    fn describe(&self) -> Download {
        let report = &self.report;
        let state = match report.status {
            DownloadStatus::Running => DownloadState::Running,
            DownloadStatus::Paused => DownloadState::Paused,
            DownloadStatus::Dangerous(danger) => DownloadState::Dangerous { danger },
            DownloadStatus::Finished if self.is_missing => DownloadState::Missing,
            DownloadStatus::Finished => DownloadState::Finished,
            DownloadStatus::Cancelled => DownloadState::Cancelled,
            DownloadStatus::Failed { cause, .. } => DownloadState::Failed { cause },
        };
        let left = report
            .total_bytes
            .filter(|_| state == DownloadState::Running)
            .map(|total| total.saturating_sub(report.received_bytes));
        Download {
            id: report.id,
            name: report.name.clone(),
            state,
            received_bytes: report.received_bytes,
            total_bytes: report.total_bytes,
            seconds_left: left.and_then(|left| left.checked_div(report.bytes_per_second)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(id: u32, status: DownloadStatus) -> DownloadReport {
        DownloadReport {
            id: DownloadId(id),
            address: "https://example.org/a".to_owned(),
            name: "a".to_owned(),
            mime: String::new(),
            path: None,
            received_bytes: 100,
            total_bytes: Some(1100),
            bytes_per_second: 0,
            status,
            tab: None,
        }
    }

    #[test]
    fn the_newest_download_comes_first_and_a_removed_one_never_returns() {
        let mut downloads = Downloads::default();
        let running = DownloadStatus::Running;
        assert_eq!(downloads.update(report(1, running)), Some(Change::Created));
        assert_eq!(downloads.update(report(2, running)), Some(Change::Created));
        assert_eq!(downloads.update(report(2, running)), None);
        let finished = report(1, DownloadStatus::Finished);
        assert_eq!(downloads.update(finished.clone()), Some(Change::Updated));
        let ids = |downloads: &Downloads| -> Vec<_> {
            let all = downloads.describe().into_iter();
            all.map(|download| download.id.0).collect()
        };
        assert_eq!(ids(&downloads), [2, 1]);
        assert_eq!(downloads.unfinished(), [DownloadId(2)]);
        assert_eq!(downloads.ended(), [DownloadId(1)]);

        downloads.remove(DownloadId(1));
        assert_eq!(downloads.update(finished), None);
        assert_eq!(ids(&downloads), [2]);
    }

    #[test]
    fn the_remaining_time_needs_a_speed() {
        let mut downloads = Downloads::default();
        let mut report = report(1, DownloadStatus::Running);
        downloads.update(report.clone());
        assert_eq!(downloads.describe()[0].seconds_left, None);
        report.bytes_per_second = 100;
        downloads.update(report);
        assert_eq!(downloads.describe()[0].seconds_left, Some(10));
    }

    #[test]
    fn a_dangerous_file_cannot_be_opened() {
        let mut downloads = Downloads::default();
        let dangerous = DownloadStatus::Dangerous(meow_ui_protocol::Danger::FileType);
        let mut report = report(1, dangerous);
        report.path = Some(PathBuf::from("/a"));
        downloads.update(report.clone());
        assert_eq!(downloads.get(DownloadId(1)).unwrap().file(), None);
        report.status = DownloadStatus::Finished;
        downloads.update(report);
        assert!(downloads.get(DownloadId(1)).unwrap().file().is_some());
    }
}
