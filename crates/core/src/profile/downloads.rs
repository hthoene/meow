//! The downloads of a profile and what the user and modules do with them.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    time::SystemTime,
};

use meow_module_api::{Event, EventKind};
use meow_ui_protocol::{DownloadAction, DownloadId, DownloadSettings, Menu, UiCommand, UiEvent};

use super::Profile;
use crate::{
    DownloadReport, DownloadRequest, DownloadStatus, Engine, WindowId,
    downloads::{Change, Downloads, Known},
    file_opener::FileOpener,
    modules::download_to_module,
};

type FileAction = fn(&dyn FileOpener, PathBuf, Box<dyn FnOnce() + Send>);

pub(super) struct ProfileDownloads {
    pub(super) list: Downloads,
    /// Where files are saved.
    pub(super) folder: String,
    /// Files that were gone when the user wanted them.
    missing: (Sender<DownloadId>, Receiver<DownloadId>),
    /// What the user chose as the new folder.
    chosen: (Sender<Option<PathBuf>>, Receiver<Option<PathBuf>>),
    is_choosing: bool,
    /// Modules that wait for the download of an address.
    requested: Vec<(String, Sender<DownloadId>)>,
}

impl Default for ProfileDownloads {
    fn default() -> Self {
        Self {
            list: Downloads::default(),
            folder: String::new(),
            missing: channel(),
            chosen: channel(),
            is_choosing: false,
            requested: Vec::new(),
        }
    }
}

impl<E: Engine> Profile<E> {
    pub(super) fn download_command(&mut self, window: WindowId, command: UiCommand) {
        match command {
            UiCommand::ControlDownload { id, action } => self.control_download(id, action),
            UiCommand::ClearDownloads => {
                for id in self.downloads.list.ended() {
                    self.downloads.list.remove(id);
                }
                self.show_downloads();
            }
            UiCommand::SetDownloadSettings { settings } => self.set_download_settings(settings),
            UiCommand::ChooseDownloadFolder => self.choose_download_folder(),
            UiCommand::CancelDownloadsAndClose => {
                self.engine().close_popup(window);
                self.cancel_downloads();
                self.close_window(window);
            }
            _ => {}
        }
    }

    pub(super) fn control_download(&mut self, id: DownloadId, action: DownloadAction) {
        match action {
            DownloadAction::Pause => self.request_of_download(id, DownloadRequest::Pause),
            DownloadAction::Resume => self.request_of_download(id, DownloadRequest::Resume),
            DownloadAction::Cancel => self.request_of_download(id, DownloadRequest::Cancel),
            DownloadAction::Keep => self.request_of_download(id, DownloadRequest::Accept),
            DownloadAction::Discard => {
                self.request_of_download(id, DownloadRequest::Cancel);
                self.remove_download(id);
            }
            DownloadAction::Retry => self.retry_download(id),
            DownloadAction::Open => self.use_file(id, |opener, file, missing| {
                opener.open(file, missing);
            }),
            DownloadAction::Reveal => self.use_file(id, |opener, file, missing| {
                opener.reveal(file, missing);
            }),
            DownloadAction::Remove => {
                let known = self.downloads.list.get(id);
                if known.is_some_and(|known| !known.report.status.is_unfinished()) {
                    self.remove_download(id);
                }
            }
        }
    }

    fn request_of_download(&self, id: DownloadId, request: DownloadRequest) {
        self.engine().control_download(self.id(), id, request);
    }

    fn remove_download(&mut self, id: DownloadId) {
        self.downloads.list.remove(id);
        self.show_downloads();
    }

    /// Continues a download if Chromium can do that, and otherwise begins again.
    fn retry_download(&mut self, id: DownloadId) {
        let Some(known) = self.downloads.list.get(id) else {
            return;
        };
        match known.report.status {
            DownloadStatus::Failed {
                is_resumable: true, ..
            } => self.request_of_download(id, DownloadRequest::Resume),
            DownloadStatus::Failed { .. } | DownloadStatus::Cancelled => {
                let address = known.report.address.clone();
                if self.start_download(&address) {
                    self.remove_download(id);
                }
            }
            _ => {}
        }
    }

    /// Returns whether there is a tab that can do it.
    fn start_download(&self, address: &str) -> bool {
        let mut windows = self.windows.iter();
        let tab = windows.find_map(|window| window.tabs.active());
        if let Some(tab) = tab {
            self.engine().download(tab, address);
        }
        tab.is_some()
    }

    /// Without a tab, the module gets no answer and with that an error.
    pub(super) fn start_download_for_module(
        &mut self,
        address: String,
        started: Sender<DownloadId>,
    ) {
        if self.start_download(&address) {
            self.downloads.requested.push((address, started));
        }
    }

    pub(super) fn forget_downloads(&mut self, since: SystemTime) {
        for id in self.downloads.list.ended_since(since) {
            self.downloads.list.remove(id);
        }
        self.show_downloads();
    }

    fn use_file(&self, id: DownloadId, action: FileAction) {
        let known = self.downloads.list.get(id);
        if let Some(file) = known.and_then(Known::file) {
            let missing = self.downloads.missing.0.clone();
            let wake = self.engine().waker(self.id());
            let report = Box::new(move || {
                // The profile may have closed.
                let _ = missing.send(id);
                wake();
            });
            action(self.shared.environment.file_opener, file, report);
        }
    }

    pub(super) fn find_missing_downloads(&mut self) {
        let missing: Vec<_> = self.downloads.missing.1.try_iter().collect();
        for id in &missing {
            self.downloads.list.mark_missing(*id);
        }
        if !missing.is_empty() {
            self.show_downloads();
        }
    }

    pub(super) fn change_download(&mut self, report: DownloadReport) {
        let id = report.id;
        let Some(change) = self.downloads.list.update(report) else {
            return;
        };
        self.show_downloads();
        if change == Change::Created {
            self.answer_modules(id);
        }
        let kind = match change {
            Change::Created => EventKind::DownloadCreated,
            Change::Updated => EventKind::DownloadUpdated,
        };
        if self.data.modules.wants(kind)
            && let Ok(info) = self.data.modules.downloads().get(download_to_module(id))
        {
            self.data.modules.publish(&match change {
                Change::Created => Event::DownloadCreated(info),
                Change::Updated => Event::DownloadUpdated(info),
            });
        }
    }

    fn answer_modules(&mut self, id: DownloadId) {
        let Some(known) = self.downloads.list.get(id) else {
            return;
        };
        let address = &known.report.address;
        // Chromium adds the path to an address without one.
        let is_same = |requested: &str| {
            address
                .strip_prefix(requested)
                .is_some_and(|rest| rest.is_empty() || rest == "/")
        };
        let mut requested = self.downloads.requested.iter();
        if let Some(position) = requested.position(|(address, _)| is_same(address)) {
            let (_, started) = self.downloads.requested.remove(position);
            // The module may have given up waiting. The download goes on.
            let _ = started.send(id);
        }
    }

    fn show_downloads(&self) {
        let modules = &self.data.modules;
        modules
            .downloads()
            .set(&self.downloads.list, self.is_temporary());
        let downloads = self.downloads.list.describe();
        self.emit_to_all(&UiEvent::DownloadsChanged { downloads });
    }

    fn set_download_settings(&mut self, settings: DownloadSettings) {
        self.engine().set_download_settings(self.id(), &settings);
        self.data
            .settings
            .update(|stored| stored.downloads = settings);
        self.show_download_settings();
    }

    fn choose_download_folder(&mut self) {
        if self.downloads.is_choosing {
            return;
        }
        self.downloads.is_choosing = true;
        let chosen = self.downloads.chosen.0.clone();
        let wake = self.engine().waker(self.id());
        let report = Box::new(move |folder| {
            // The profile may have closed.
            let _ = chosen.send(folder);
            wake();
        });
        let current = PathBuf::from(&self.downloads.folder);
        self.shared
            .environment
            .file_opener
            .choose_folder(current, report);
    }

    pub(super) fn use_chosen_folder(&mut self) {
        let Ok(folder) = self.downloads.chosen.1.try_recv() else {
            return;
        };
        self.downloads.is_choosing = false;
        let Some(folder) = folder.and_then(|folder| folder.into_os_string().into_string().ok())
        else {
            return;
        };
        let settings = DownloadSettings {
            folder: Some(folder),
            ..self.data.settings.get().downloads.clone()
        };
        self.set_download_settings(settings);
    }

    pub(super) fn change_download_folder(&mut self, folder: String) {
        self.downloads.folder = folder;
        self.show_download_settings();
    }

    fn show_download_settings(&self) {
        self.emit_to_all(&UiEvent::DownloadSettingsChanged {
            settings: self.data.settings.get().downloads.clone(),
            folder: self.downloads.folder.clone(),
        });
    }

    pub(crate) fn open_download_menu(&self, window: WindowId, menu: Menu) {
        self.emit(window, &UiEvent::DownloadMenuRequested { menu });
    }

    pub(crate) fn has_unfinished_downloads(&self) -> bool {
        !self.downloads.list.unfinished().is_empty()
    }

    /// Closes a window, unless the user first has to decide about downloads.
    pub(super) fn request_close(&mut self, id: WindowId) {
        if !self.asks_before_closing(id) {
            self.close_window(id);
        }
    }

    /// Asks the user if the profile closes with this window and loses downloads. Returns whether
    /// they have to answer first.
    pub(super) fn asks_before_closing(&self, id: WindowId) -> bool {
        let mut others = self.windows.iter().filter(|window| window.id != id);
        let asks = self.has_unfinished_downloads() && others.all(|window| window.closing.is_some());
        if asks {
            self.engine().focus_window(id);
            self.open_download_menu(id, Menu::CloseWithDownloads);
        }
        asks
    }

    pub(crate) fn cancel_downloads(&self) {
        for id in self.downloads.list.unfinished() {
            self.request_of_download(id, DownloadRequest::Cancel);
        }
    }
}
