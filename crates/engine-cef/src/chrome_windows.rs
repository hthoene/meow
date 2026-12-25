//! Windows that Chrome opens itself, for example if an extension asks for one. Meow shows their pages in its
//! own windows instead.

use cef::{
    Browser, ImplBrowser, ImplBrowserHost, WindowOpenDisposition,
    browser_host_get_browser_by_identifier,
};
use meow_core::{PagePlace, ProfileEvent};

use crate::{
    client::Role,
    commands, extensions,
    second_storage::Accounts,
    state::{self, Job, State, close_browser, post_delayed},
};

const NEW_TAB_PAGES: [&str; 2] = ["chrome://newtab/", "chrome://new-tab-page/"];
/// Chrome opens a window with a new tab for its notice about an installed extension, and it crashes
/// if that window is gone before the notice appears.
const NOTICE_MILLISECONDS: i64 = 1000;

/// Where Chrome would open a page. Meow has no other places, such as small windows.
pub(crate) fn place_of(disposition: WindowOpenDisposition) -> PagePlace {
    match disposition {
        WindowOpenDisposition::OFF_THE_RECORD => PagePlace::PrivateWindow,
        WindowOpenDisposition::NEW_WINDOW => PagePlace::Window,
        _ => PagePlace::Tab {
            foreground: disposition != WindowOpenDisposition::NEW_BACKGROUND_TAB,
        },
    }
}

/// Chrome shows a tab that an extension opens in a complete window of its own. Meow opens the same
/// address in a tab instead. Small windows without a tab bar stay, extensions use them for dialogs.
pub(crate) fn take_over(browser: &Browser, address: String) -> bool {
    let Some(host) = browser.host().filter(commands::has_tab_bar) else {
        return false;
    };
    if NEW_TAB_PAGES.contains(&address.as_str()) {
        post_delayed(
            Job::TakeOverNewTab(browser.identifier()),
            NOTICE_MILLISECONDS,
        );
        return true;
    }
    // Without the browser, nobody knows its profile any more.
    let place = PagePlace::Tab { foreground: true };
    state::with(|state| state.request_page(Role::Chrome, browser, address, place));
    host.close_browser(1);
    true
}

impl State {
    /// `browser` is in a window of Chrome.
    pub(crate) fn request_page_of_chrome(
        &self,
        browser: &Browser,
        address: String,
        place: PagePlace,
    ) {
        let known = self.profile_of_browser(browser);
        // Only private windows of Chrome use something else than a profile, for example if an extension
        // opens one. For the core it makes no difference which profile asks for something private. The second
        // storage of a profile is private for Chrome as well, and then the visible tab tells what is meant.
        let second = known.as_ref().map(|profile| &profile.accounts);
        let second = second.filter(|accounts| accounts.is_used_by(browser));
        let shows_account =
            || self.shows_account() || second.is_some_and(Accounts::has_just_opened);
        let is_private = known.is_none() || second.is_some() && !shows_account();
        let place = if is_private {
            PagePlace::PrivateWindow
        } else {
            place
        };
        let any = || self.profiles.borrow().first().cloned();
        if let Some(profile) = known.clone().or_else(any) {
            let event = ProfileEvent::PageRequested { address, place };
            self.emit_for_profile(profile.id, event);
        }
        // Opening the tab takes a while, too.
        if let Some(accounts) = second.filter(|_| !is_private) {
            accounts.note_opened();
        }
    }

    /// Closes a new tab in a window of Chrome. It moves to Meow, unless Chrome only opened it because
    /// of an installation.
    pub(crate) fn take_over_new_tab(&self, browser: i32) {
        let Some(browser) = &browser_host_get_browser_by_identifier(browser) else {
            return;
        };
        let profile = self.profile_of_browser(browser);
        if profile.is_none_or(|profile| !extensions::has_just_changed(&profile)) {
            let place = PagePlace::Tab { foreground: true };
            self.request_page_of_chrome(browser, String::new(), place);
        }
        close_browser(browser, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_open_where_the_user_wants_them() {
        let tab = |foreground| PagePlace::Tab { foreground };
        for (disposition, place) in [
            (
                WindowOpenDisposition::OFF_THE_RECORD,
                PagePlace::PrivateWindow,
            ),
            (WindowOpenDisposition::NEW_WINDOW, PagePlace::Window),
            (WindowOpenDisposition::NEW_BACKGROUND_TAB, tab(false)),
            (WindowOpenDisposition::NEW_FOREGROUND_TAB, tab(true)),
            (WindowOpenDisposition::NEW_POPUP, tab(true)),
        ] {
            assert_eq!(place_of(disposition), place);
        }
    }
}
