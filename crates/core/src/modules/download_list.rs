//! The downloads as the threads of modules see them.

use std::{
    sync::{PoisonError, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use meow_module_api::{
    Error, Result,
    downloads::{DownloadId, DownloadInfo, DownloadState},
    tabs::Timestamp,
};
use meow_ui_protocol as protocol;

use super::tab_list;
use crate::{
    DownloadStatus,
    downloads::{Downloads, Known},
};

/// A copy that the UI thread keeps up to date, so that modules never wait for it. The newest first.
#[derive(Default)]
pub(crate) struct DownloadList(RwLock<Vec<DownloadInfo>>);

impl DownloadList {
    pub(crate) fn set(&self, downloads: &Downloads, is_private: bool) {
        let all = downloads.all().iter();
        let all = all
            .map(|known| describe(known).private(is_private))
            .collect();
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = all;
    }

    pub(crate) fn all(&self) -> Vec<DownloadInfo> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        all.clone()
    }

    pub(crate) fn get(&self, id: DownloadId) -> Result<DownloadInfo> {
        let all = self.0.read().unwrap_or_else(PoisonError::into_inner);
        let known = all.iter().find(|download| download.id == id);
        known
            .cloned()
            .ok_or_else(|| Error::not_found("the download"))
    }
}

fn describe(known: &Known) -> DownloadInfo {
    let report = &known.report;
    let (state, is_resumable, error) = match report.status {
        DownloadStatus::Running | DownloadStatus::Dangerous(_) => {
            (DownloadState::Running, false, None)
        }
        DownloadStatus::Paused => (DownloadState::Paused, true, None),
        DownloadStatus::Finished => (DownloadState::Finished, false, None),
        DownloadStatus::Cancelled => (DownloadState::Cancelled, false, None),
        DownloadStatus::Failed {
            error,
            is_resumable,
            ..
        } => (DownloadState::Failed, is_resumable, Some(error.to_owned())),
    };
    DownloadInfo::new(to_module(report.id), report.address.as_str())
        .state(state)
        .path(report.path.clone())
        .mime(report.mime.as_str())
        .received(report.received_bytes)
        .total(report.total_bytes)
        .speed(report.bytes_per_second)
        .started(timestamp(known.started))
        .ended(known.ended.map(timestamp))
        .resumable(is_resumable)
        .dangerous(matches!(report.status, DownloadStatus::Dangerous(_)))
        .tab(report.tab.map(tab_list::to_module))
        .error(error)
}

fn timestamp(time: SystemTime) -> Timestamp {
    let passed = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    Timestamp(u64::try_from(passed.as_millis()).unwrap_or(u64::MAX))
}

pub(crate) fn to_module(id: protocol::DownloadId) -> DownloadId {
    DownloadId::from_raw(id.0.into())
}
