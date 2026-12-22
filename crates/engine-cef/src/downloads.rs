//! Reports downloads and changes them.
//!
//! Chromium decides about name, folder and danger of a file on its own. CEF tells the rest, except
//! what only [`page`] can find out.

mod failure;
mod kept_tabs;
mod known;
mod page;
mod settings;

use std::{collections::HashMap, rc::Rc};

use cef::{
    BeforeDownloadCallback, Browser, CefString, DownloadHandler, DownloadItem,
    DownloadItemCallback, ImplBrowser, ImplBrowserHost, ImplDownloadHandler, ImplDownloadItem,
    ImplDownloadItemCallback, ImplFrame, WrapDownloadHandler, rc::Rc as _, wrap_download_handler,
};
use meow_core::{
    DownloadId, DownloadRequest, DownloadStatus, ProfileEvent, ProfileId, TabEvent, TabId,
};

pub(crate) use self::page::{Found, close as close_download_page};
use self::{
    known::{Known, has_ended, status, text},
    page::Page,
};
use crate::{
    client::Role,
    profile::Profile,
    state::{self, Job, State, post, post_delayed},
};

/// Where Chromium loads extensions from. The interface shows their installation in another way.
const EXTENSIONS: &str = "https://clients2.google.com/service/update2/crx";
/// How long Chromium usually needs at most to finish a file once all its data is there.
const PATIENCE_MILLISECONDS: i64 = 300;

/// The downloads of a profile that can still change.
#[derive(Default)]
pub(crate) struct Downloads {
    known: HashMap<DownloadId, Known>,
    page: Option<Page>,
}

impl Downloads {
    /// Whether CEF does not tell enough about one of them.
    fn needs_page(&self) -> bool {
        self.known.values().any(|known| {
            known.is_stuck || matches!(known.report.status, DownloadStatus::Dangerous(_))
        })
    }
}

impl State {
    fn download_updated(
        &self,
        role: Role,
        browser: &Browser,
        item: &DownloadItem,
        control: Option<&DownloadItemCallback>,
    ) {
        let Some(profile) = self.profile_of_browser(browser) else {
            return;
        };
        let id = DownloadId(item.id());
        let is_new = !profile.downloads.borrow().known.contains_key(&id);
        // Chromium still mentions those that have ended.
        if is_new && has_ended(status(item)) || text(&item.original_url()).starts_with(EXTENSIONS) {
            return;
        }
        let mut downloads = profile.downloads.borrow_mut();
        let tab = match role {
            Role::Tab(tab) => Some(tab),
            _ => None,
        };
        let known = downloads.known.entry(id);
        let known = known.or_insert_with(|| Known::new(id, tab, browser, item));
        known.control = control.cloned();
        let is_ready = known.update(item);
        if known.has_all_data() && !known.is_expected {
            known.is_expected = true;
            post_delayed(Job::ExpectDownload(profile.id, id), PATIENCE_MILLISECONDS);
        }
        // Nobody misses a file if the user did not want to choose a place for it.
        let is_unwanted = known.report.status == DownloadStatus::Cancelled && !known.is_reported;
        drop(downloads);
        if is_ready && !is_unwanted {
            self.report_download(&profile, id);
        } else if is_unwanted {
            let known = profile.downloads.borrow_mut().known.remove(&id);
            page::update(&profile);
            self.leave_empty_tab(known.and_then(|known| known.emptied_tab));
        }
    }

    fn leave_empty_tab(&self, tab: Option<TabId>) {
        if let Some(tab) = tab {
            self.emit_for_tab(tab, TabEvent::OnlyDownloaded);
        }
    }

    fn begin_download(
        &self,
        browser: &Browser,
        id: DownloadId,
        name: String,
        emptied_tab: Option<TabId>,
    ) {
        if let Some(profile) = self.profile_of_browser(browser)
            && let Some(known) = profile.downloads.borrow_mut().known.get_mut(&id)
        {
            known.suggested_name = name;
            known.emptied_tab = emptied_tab;
        }
    }

    fn report_download(&self, profile: &Rc<Profile>, id: DownloadId) {
        let (report, emptied_tab) = {
            let mut downloads = profile.downloads.borrow_mut();
            let Some(known) = downloads.known.get_mut(&id) else {
                return;
            };
            known.is_reported = true;
            let report = known.report.clone();
            let emptied_tab = known.emptied_tab.take();
            if has_ended(report.status) {
                downloads.known.remove(&id);
            }
            (report, emptied_tab)
        };
        page::update(profile);
        post(Job::ReleaseTabs(profile.id));
        self.emit_for_profile(profile.id, ProfileEvent::Download(report));
        self.leave_empty_tab(emptied_tab);
    }

    /// All data of the download was there a moment ago.
    pub(crate) fn expect_download(&self, profile: ProfileId, id: DownloadId) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        if let Some(known) = profile.downloads.borrow_mut().known.get_mut(&id) {
            known.is_stuck = known.has_all_data() && known.is_reported;
            // The user may still choose a place for it.
            known.is_expected = known.is_reported;
        }
        page::update(&profile);
    }

    /// Whether something ends with this browser.
    pub(crate) fn is_downloading(&self, browser: &Browser) -> bool {
        self.profile_of_browser(browser).is_some_and(|profile| {
            let downloads = profile.downloads.borrow();
            let mut known = downloads.known.values();
            known.any(|known| known.browser == browser.identifier() && known.is_unfinished())
        })
    }

    /// Pages can close themselves, and nobody continues a download without its browser.
    pub(crate) fn end_downloads_of(&self, browser: &Browser) {
        let profiles = self.profiles.borrow().clone();
        for profile in profiles {
            let ended: Vec<_> = {
                let mut downloads = profile.downloads.borrow_mut();
                let known = downloads.known.values_mut();
                let own = known.filter(|known| known.browser == browser.identifier());
                own.map(|known| {
                    known.is_stuck = false;
                    known.report.status = failure::without_browser(known.report.status);
                    known.report.id
                })
                .collect()
            };
            for id in ended {
                self.report_download(&profile, id);
            }
        }
    }

    pub(crate) fn control_download(
        &self,
        profile: ProfileId,
        id: DownloadId,
        request: DownloadRequest,
    ) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let control = {
            let downloads = profile.downloads.borrow();
            let known = downloads.known.get(&id);
            known.and_then(|known| known.control.clone())
        };
        let Some(control) = control else { return };
        match request {
            DownloadRequest::Pause => control.pause(),
            DownloadRequest::Resume => control.resume(),
            DownloadRequest::Accept => page::accept(&profile, id),
            DownloadRequest::Cancel => {
                control.cancel();
                if let Some(known) = profile.downloads.borrow_mut().known.get_mut(&id) {
                    known.report.status = DownloadStatus::Cancelled;
                }
                self.report_download(&profile, id);
            }
        }
    }

    pub(crate) fn download(&self, tab: TabId, address: &str) {
        let host = self.tab_browser(tab).and_then(|browser| browser.host());
        if let Some(host) = host {
            host.start_download(Some(&CefString::from(address)));
        }
    }
}

wrap_download_handler! {
    pub(crate) struct DownloadEvents {
        role: Role,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            _callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let (Some(browser), Some(item)) = (browser, item) else {
                return 0;
            };
            let id = DownloadId(item.id());
            let name = suggested_name.map_or_default(CefString::to_string);
            let frame = browser.main_frame();
            let is_empty = frame.is_some_and(|frame| text(&frame.url()).is_empty());
            let emptied_tab = match self.role {
                Role::Tab(tab) if is_empty => Some(tab),
                _ => None,
            };
            state::with(|state| state.begin_download(browser, id, name, emptied_tab));
            // If anyone else named the place, Chromium would not check whether the file is dangerous.
            0
        }

        fn on_download_updated(
            &self,
            browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            if let (Some(browser), Some(item)) = (browser, item) {
                let callback = callback.as_deref();
                state::with(|state| state.download_updated(self.role, browser, item, callback));
            }
        }
    }
}
