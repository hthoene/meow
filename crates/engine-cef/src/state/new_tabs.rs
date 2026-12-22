//! Tabs that pages open on their own. CEF announces them and then creates the view.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use cef::{Browser, CefString, Frame, ImplFrame, WindowOpenDisposition};
use meow_core::{NewTab, ProfileEvent, TabEvent, TabId, WindowEvent};

use super::{Job, State, close_browser, post_delayed};
use crate::{client::Role, extensions, window::BrowserWindow};

/// A new page mostly begins to load at once.
const LINK_MILLISECONDS: i64 = 2000;
/// How long after a form was sent a new tab may show its result.
const FORM_TIME: Duration = Duration::from_secs(2);

pub(crate) struct ExpectedTab {
    popup_id: i32,
    opener: TabId,
    pub(crate) owner: Rc<BrowserWindow>,
    pub(crate) tab: NewTab,
    /// What the page opens, if that may be a link.
    link: Option<Link>,
}

/// A link that opens a new tab, unless it turns out to be something else.
pub(crate) struct Link {
    address: String,
    /// The process of the page it is on.
    process: String,
}

impl Link {
    /// None if the page does not simply load an address from somewhere.
    pub(crate) fn new(
        target: Option<&CefString>,
        disposition: WindowOpenDisposition,
        frame: Option<&Frame>,
    ) -> Option<Self> {
        let address = target?.to_string();
        let mut sources = ["http://", "https://", "file://"].into_iter();
        let is_link = disposition == WindowOpenDisposition::NEW_FOREGROUND_TAB
            && sources.any(|source| address.starts_with(source));
        let process = process_of(frame.filter(|_| is_link)?)?;
        Some(Self { address, process })
    }
}

/// The identifier of a frame starts with the process that shows it.
fn process_of(frame: &Frame) -> Option<String> {
    let identifier = CefString::from(&frame.identifier()).to_string();
    let (process, _) = identifier.split_once('-')?;
    Some(process.to_owned())
}

/// A tab that the core does not know yet, because nobody knows what it is for.
pub(crate) struct UnknownTab {
    opener: TabId,
    tab: NewTab,
    link: Link,
}

impl State {
    pub(crate) fn next_tab_id(&self) -> TabId {
        let id = self.last_tab_id.get() + 1;
        self.last_tab_id.set(id);
        TabId(id)
    }

    pub(crate) fn expect_tab(
        &self,
        popup_id: i32,
        opener: TabId,
        foreground: bool,
        link: Option<Link>,
    ) -> Option<TabId> {
        let owner = self.window_of(opener)?;
        let id = self.next_tab_id();
        let tab = NewTab {
            id,
            foreground,
            link: None,
        };
        self.expected_tabs.borrow_mut().push(ExpectedTab {
            popup_id,
            opener,
            owner,
            tab,
            link,
        });
        Some(id)
    }

    pub(crate) fn forget_expected_tab(&self, popup_id: i32) {
        self.expected_tabs
            .borrow_mut()
            .retain(|expected| expected.popup_id != popup_id);
    }

    /// The tab for the view that CEF just created. It does so right after the announcement, or
    /// reports that it will not.
    pub(crate) fn take_expected_tab(&self) -> Option<ExpectedTab> {
        self.expected_tabs.borrow_mut().pop()
    }

    /// Tells the core about a new tab, at once or when it is known whether it shows a link.
    pub(crate) fn report_opened(&self, expected: ExpectedTab) {
        let ExpectedTab { opener, tab, .. } = expected;
        let Some(link) = expected.link else {
            self.emit_for_tab(opener, TabEvent::Opened(tab));
            return;
        };
        let id = tab.id;
        let unknown = UnknownTab { opener, tab, link };
        self.unknown_tabs.borrow_mut().push(unknown);
        post_delayed(Job::ReportOpened(id), LINK_MILLISECONDS);
    }

    /// The first page of a new tab begins to load in `frame`. `is_plain` says that it is requested
    /// like a link and not like a form.
    pub(crate) fn begin_first_page(&self, id: TabId, frame: &Frame, is_plain: bool) {
        let Some(UnknownTab { opener, tab, link }) = self.take_unknown_tab(id) else {
            return;
        };
        // Pages that are connected share a process.
        let is_connected = process_of(frame).is_none_or(|process| process == link.process);
        let is_link = is_plain && !is_connected && !self.has_sent_form(opener);
        let link = is_link.then_some(link.address);
        self.emit_for_tab(opener, TabEvent::Opened(NewTab { link, ..tab }));
    }

    /// The tab loads nothing, or it took too long to find out what it is for.
    pub(super) fn report_unknown_tab(&self, id: TabId) {
        if let Some(UnknownTab { opener, tab, .. }) = self.take_unknown_tab(id) {
            self.emit_for_tab(opener, TabEvent::Opened(tab));
        }
    }

    pub(super) fn take_unknown_tab(&self, id: TabId) -> Option<UnknownTab> {
        let mut unknown = self.unknown_tabs.borrow_mut();
        let position = unknown.iter().position(|unknown| unknown.tab.id == id)?;
        Some(unknown.remove(position))
    }

    /// The page of this tab sent a form whose result appears in another tab.
    pub(crate) fn form_sent(&self, tab: TabId) {
        self.last_form.set(Some((tab, Instant::now())));
    }

    fn has_sent_form(&self, tab: TabId) -> bool {
        let last = self.last_form.get();
        last.is_some_and(|(sender, at)| sender == tab && at.elapsed() < FORM_TIME)
    }

    /// Asks the core for a new tab next to what `browser` shows.
    pub(crate) fn request_tab(
        &self,
        role: Role,
        browser: &Browser,
        address: String,
        foreground: bool,
    ) {
        if let Some(window) = self.window_of_role(role) {
            let event = WindowEvent::TabRequested {
                address,
                foreground,
            };
            self.emit_for_window(window.id, event);
        } else if let Some(profile) = self.profile_of_browser(browser) {
            let event = ProfileEvent::TabRequested {
                address,
                foreground,
            };
            self.emit_for_profile(profile.id, event);
        }
    }

    /// Closes a new tab in a window of Chrome. It moves to Meow, unless Chrome only opened it because
    /// of an installation.
    pub(super) fn take_over_new_tab(&self, browser: &Browser) {
        let profile = self.profile_of_browser(browser);
        close_browser(browser, true);
        if let Some(profile) = profile.filter(|profile| !extensions::has_just_changed(profile)) {
            let event = ProfileEvent::TabRequested {
                address: String::new(),
                foreground: true,
            };
            self.emit_for_profile(profile.id, event);
        }
    }
}
