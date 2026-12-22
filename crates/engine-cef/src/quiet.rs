//! What Meow does to a page on its own. It never disturbs the user, and it leaves pages alone that are
//! still in use.

use std::time::Duration;

use cef::{
    Browser, CefString, CefStringList, DownloadHandler, DownloadItem, DownloadItemCallback,
    ImplBrowser, ImplDownloadHandler, ImplDownloadItem, ImplJsdialogCallback, ImplJsdialogHandler,
    JsdialogCallback, JsdialogHandler, WrapDownloadHandler, WrapJsdialogHandler, rc::Rc,
    wrap_download_handler, wrap_jsdialog_handler,
};
use meow_core::{TabEvent, TabId};

use crate::{
    client::Role,
    page_use,
    state::{self, Job, State, close_browser, post_delayed},
};

/// Pages in the background need a moment to answer.
const ANSWER_MILLISECONDS: i64 = 3000;
/// How long a page may take until it asks the user to stay.
const QUIET: Duration = Duration::from_secs(10);

/// What happens to a page that nobody uses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Only input counts as use then.
    Reload,
    /// The core decides.
    Tell,
}

/// A tab whose frames have to say whether they are in use.
pub(crate) struct Question {
    number: i32,
    tab: TabId,
    purpose: Purpose,
    missing_answers: usize,
}

/// A tab whose page Meow changes on its own.
pub(crate) struct QuietTab {
    tab: TabId,
    number: i32,
    closes: bool,
}

impl State {
    /// Asks all frames of the page. No answer in time counts as use.
    pub(crate) fn ask_if_unused(&self, tab: TabId, purpose: Purpose) {
        let browser = self.tab_browser(tab);
        let Some(browser) = browser.filter(|_| !self.has_download(tab, purpose)) else {
            self.finish_question(tab, purpose, true);
            return;
        };
        let mut names = CefStringList::new();
        browser.frame_identifiers(Some(&mut names));
        let names = names.into_iter();
        let frames: Vec<_> = names
            .filter_map(|name| browser.frame_by_identifier(Some(&CefString::from(name.as_str()))))
            .collect();
        let number = self.next_number();
        let counts_media = purpose == Purpose::Tell;
        self.questions.borrow_mut().push(Question {
            number,
            tab,
            purpose,
            missing_answers: frames.len() + usize::from(counts_media),
        });
        for frame in &frames {
            page_use::ask(frame, number, counts_media);
        }
        if counts_media {
            self.look_for_media(tab, &browser, number);
        }
        post_delayed(Job::DropQuestion(number), ANSWER_MILLISECONDS);
    }

    fn next_number(&self) -> i32 {
        let number = self.last_question.get().wrapping_add(1);
        self.last_question.set(number);
        number
    }

    fn has_download(&self, tab: TabId, purpose: Purpose) -> bool {
        let downloads = self.downloads.borrow();
        purpose == Purpose::Tell && downloads.iter().any(|(_, owner)| *owner == tab)
    }

    /// The question is over with the first answer that the page is in use, or with the last one.
    pub(crate) fn receive_answer(&self, number: i32, is_used: bool) {
        let question = {
            let mut questions = self.questions.borrow_mut();
            let position = questions
                .iter()
                .position(|question| question.number == number);
            let Some(position) = position else { return };
            let Some(question) = questions.get_mut(position) else {
                return;
            };
            question.missing_answers = question.missing_answers.saturating_sub(1);
            if !is_used && question.missing_answers > 0 {
                return;
            }
            questions.remove(position)
        };
        self.finish_question(question.tab, question.purpose, is_used);
    }

    fn finish_question(&self, tab: TabId, purpose: Purpose, is_used: bool) {
        match purpose {
            Purpose::Tell => self.emit_for_tab(tab, TabEvent::UseKnown { is_used }),
            Purpose::Reload if is_used => {}
            Purpose::Reload => {
                self.begin_quiet(tab, false);
                if let Some(browser) = self.tab_browser(tab) {
                    browser.reload();
                }
            }
        }
    }

    /// Closes a tab unless its page wants to ask the user about that.
    pub(crate) fn close_quietly(&self, tab: TabId) {
        match self.tab_browser(tab) {
            Some(browser) => {
                self.begin_quiet(tab, true);
                close_browser(&browser, false);
            }
            None => self.emit_for_tab(tab, TabEvent::Kept),
        }
    }

    fn begin_quiet(&self, tab: TabId, closes: bool) {
        self.end_quiet(tab);
        let number = self.next_number();
        let quiet = QuietTab {
            tab,
            number,
            closes,
        };
        self.quiet_tabs.borrow_mut().push(quiet);
        let limit = i64::try_from(QUIET.as_millis()).unwrap_or(i64::MAX);
        post_delayed(Job::EndQuiet(tab, number), limit);
    }

    /// The page did nothing for a long time, or something else happened to it since.
    pub(crate) fn expire_quiet(&self, tab: TabId, number: i32) {
        let is_same = |quiet: &QuietTab| quiet.number == number;
        let is_waiting = self.quiet_tabs.borrow().iter().any(is_same);
        if is_waiting {
            self.end_quiet(tab);
        }
    }

    /// Something else happens to the tab now. Returns whether it was quiet.
    pub(crate) fn end_quiet(&self, tab: TabId) -> bool {
        let ended = self.forget_quiet(tab);
        if ended.as_ref().is_some_and(|quiet| quiet.closes) {
            self.emit_for_tab(tab, TabEvent::Kept);
        }
        ended.is_some()
    }

    /// The tab is gone, or something else happens to it.
    pub(crate) fn forget_quiet(&self, tab: TabId) -> Option<QuietTab> {
        let mut quiet = self.quiet_tabs.borrow_mut();
        let position = quiet.iter().position(|quiet| quiet.tab == tab)?;
        Some(quiet.remove(position))
    }

    fn download_changed(&self, tab: TabId, download: &DownloadItem) {
        let id = download.id();
        let mut downloads = self.downloads.borrow_mut();
        downloads.retain(|(known, _)| *known != id);
        if download.is_in_progress() != 0 {
            downloads.push((id, tab));
        }
    }
}

// Leaves all dialogs to Chrome, except for the question whether to leave a page that Meow wants to
// change on its own. The answer is no then.
wrap_jsdialog_handler! {
    pub(crate) struct Dialogs {
        role: Role,
    }

    impl JsdialogHandler {
        fn on_before_unload_dialog(
            &self,
            _browser: Option<&mut Browser>,
            _text: Option<&CefString>,
            _is_reload: i32,
            callback: Option<&mut JsdialogCallback>,
        ) -> i32 {
            let Role::Tab(tab) = self.role else { return 0 };
            let stays = state::with(|state| state.end_quiet(tab)) == Some(true);
            if let Some(callback) = callback.filter(|_| stays) {
                callback.cont(0, None);
                return 1;
            }
            0
        }
    }
}

// Only watches. Chrome asks for the place and shows the progress.
wrap_download_handler! {
    pub(crate) struct Downloads {
        role: Role,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _address: Option<&CefString>,
            _method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download: Option<&mut DownloadItem>,
            _callback: Option<&mut DownloadItemCallback>,
        ) {
            if let (Role::Tab(tab), Some(download)) = (self.role, download) {
                state::with(|state| state.download_changed(tab, download));
            }
        }
    }
}
