//! Downloads for modules.

use std::{sync::mpsc::channel, time::Duration};

use meow_module_api::{
    Error, ErrorKind, Result,
    downloads::{DownloadId, DownloadInfo, DownloadState, Downloads, FileConflict, NewDownload},
};
use meow_ui_protocol::{self as protocol, DownloadAction};

use super::{download_list::to_module, host::ModuleHost, mailbox::Task};

/// The website has to answer before the download exists.
const START_LIMIT: Duration = Duration::from_secs(30);

impl ModuleHost {
    fn control(
        &self,
        id: DownloadId,
        action: DownloadAction,
        is_possible: impl FnOnce(&DownloadInfo) -> bool,
    ) -> Result<()> {
        let download = self.shared.downloads.get(id)?;
        if !is_possible(&download) {
            return Err(Error::invalid(
                "the state of the download does not allow this",
            ));
        }
        let id = u32::try_from(id.raw()).map(protocol::DownloadId);
        let id = id.map_err(|_| Error::not_found("the download"))?;
        self.shared.mailbox.post(Task::ControlDownload(id, action));
        Ok(())
    }
}

impl Downloads for ModuleHost {
    fn list(&self) -> Result<Vec<DownloadInfo>> {
        Ok(self.shared.downloads.all())
    }

    fn get(&self, download: DownloadId) -> Result<DownloadInfo> {
        self.shared.downloads.get(download)
    }

    fn start(&self, download: NewDownload) -> Result<DownloadId> {
        if !download.url.starts_with("http://") && !download.url.starts_with("https://") {
            return Err(Error::invalid("only web addresses can be downloaded"));
        }
        if download.file_name.is_some() || download.ask || download.conflict != FileConflict::Rename
        {
            return Err(Error::unsupported(
                "choosing the name or place of a download",
            ));
        }
        let (started, id) = channel();
        self.shared.mailbox.post(Task::StartDownload {
            address: download.url,
            started,
        });
        let id = id.recv_timeout(START_LIMIT);
        id.map(to_module)
            .map_err(|_| Error::new(ErrorKind::Interrupted, "the download did not start in time"))
    }

    fn pause(&self, download: DownloadId) -> Result<()> {
        self.control(download, DownloadAction::Pause, |download| {
            download.state == DownloadState::Running && !download.dangerous
        })
    }

    fn resume(&self, download: DownloadId) -> Result<()> {
        let is_paused = self.shared.downloads.get(download)?.state == DownloadState::Paused;
        let action = if is_paused {
            DownloadAction::Resume
        } else {
            DownloadAction::Retry
        };
        self.control(download, action, |download| download.resumable)
    }

    fn cancel(&self, download: DownloadId) -> Result<()> {
        self.control(download, DownloadAction::Cancel, |download| {
            matches!(
                download.state,
                DownloadState::Running | DownloadState::Paused
            )
        })
    }

    fn open(&self, download: DownloadId) -> Result<()> {
        self.control(download, DownloadAction::Open, is_finished)
    }

    fn reveal(&self, download: DownloadId) -> Result<()> {
        self.control(download, DownloadAction::Reveal, is_finished)
    }
}

/// Dangerous files stay unfinished until the user accepts them.
fn is_finished(download: &DownloadInfo) -> bool {
    download.state == DownloadState::Finished
}
