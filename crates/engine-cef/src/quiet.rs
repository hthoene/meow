//! What Meow does to a page on its own. It never disturbs the user, and it leaves pages alone that are
//! still in use.

use std::time::{Duration, Instant};

use cef::{
    Browser, CefString, CefStringList, Frame, FrameHandler, ImplBrowser, ImplFrame,
    ImplFrameHandler, WrapFrameHandler, rc::Rc, wrap_frame_handler,
};
use meow_core::{TabEvent, TabId};

use crate::{
    page_use,
    state::{self, Job, State, close_browser, post_delayed},
};

/// Pages in the background need a moment to answer.
const ANSWER_MILLISECONDS: i64 = 3000;
/// A tab that goes from page to page counts as one in use after this.
const PATIENCE: Duration = Duration::from_secs(10);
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
    /// The frames that did not answer yet.
    frames: Vec<String>,
    looks_for_media: bool,
    is_used: bool,
    /// When the tab was asked for the first time.
    since: Instant,
}

impl Question {
    /// The first answer that the page is in use is enough.
    fn is_answered(&self) -> bool {
        self.is_used || self.frames.is_empty() && !self.looks_for_media
    }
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
        self.ask_page(tab, purpose, Instant::now());
    }

    fn ask_page(&self, tab: TabId, purpose: Purpose, since: Instant) {
        let browser = self.tab_browser(tab);
        let is_unused =
            |browser: &Browser| purpose != Purpose::Tell || !self.is_downloading(browser);
        let is_in_time = since.elapsed() < PATIENCE;
        let Some(browser) = browser.filter(|browser| is_in_time && is_unused(browser)) else {
            self.finish_question(tab, purpose, true);
            return;
        };
        let mut names = CefStringList::new();
        browser.frame_identifiers(Some(&mut names));
        let names = names.into_iter();
        let frames: Vec<_> = names
            .filter_map(|name| browser.frame_by_identifier(Some(&CefString::from(name.as_str()))))
            .filter(|frame| frame.is_valid() != 0)
            .collect();
        let number = self.next_number();
        let is_leaving = purpose == Purpose::Tell;
        self.questions.borrow_mut().push(Question {
            number,
            tab,
            purpose,
            frames: frames.iter().map(page_use::identifier).collect(),
            looks_for_media: is_leaving,
            is_used: false,
            since,
        });
        for frame in &frames {
            page_use::ask(frame, number, is_leaving);
        }
        if is_leaving {
            self.look_for_media(tab, &browser, number);
        }
        post_delayed(Job::DropQuestion(number), ANSWER_MILLISECONDS);
    }

    fn next_number(&self) -> i32 {
        let number = self.last_question.get().wrapping_add(1);
        self.last_question.set(number);
        number
    }

    /// A document has replaced another one, whose answer may never arrive.
    pub(crate) fn ask_new_document(&self, tab: TabId, frame: &Frame) {
        if frame.is_main() != 0 {
            let is_about = |question: &mut Question| question.tab == tab;
            let mut questions = self.questions.borrow_mut();
            let open: Vec<_> = questions.extract_if(.., is_about).collect();
            drop(questions);
            for Question { purpose, since, .. } in open {
                self.ask_page(tab, purpose, since);
            }
            return;
        }
        let mut asked = Vec::new();
        for question in self.questions.borrow_mut().iter_mut() {
            if question.tab == tab {
                let identifier = page_use::identifier(frame);
                if !question.frames.contains(&identifier) {
                    question.frames.push(identifier);
                }
                asked.push((question.number, question.purpose));
            }
        }
        for (number, purpose) in asked {
            page_use::ask(frame, number, purpose == Purpose::Tell);
        }
    }

    pub(crate) fn receive_answer(&self, number: i32, frame: &Frame, is_used: bool) {
        self.change_questions(
            |question| question.number == number,
            |question| {
                let frame = page_use::identifier(frame);
                question.frames.retain(|known| *known != frame);
                question.is_used |= is_used;
            },
        );
    }

    pub(crate) fn receive_media(&self, number: i32, plays: bool) {
        self.change_questions(
            |question| question.number == number,
            |question| {
                question.looks_for_media = false;
                question.is_used |= plays;
            },
        );
    }

    pub(crate) fn drop_question(&self, number: i32) {
        self.change_questions(
            |question| question.number == number,
            |question| question.is_used |= !question.is_answered(),
        );
    }

    fn change_questions(
        &self,
        is_meant: impl Fn(&Question) -> bool,
        change: impl Fn(&mut Question),
    ) {
        let mut questions = self.questions.borrow_mut();
        for question in questions.iter_mut().filter(|question| is_meant(question)) {
            // CEF does not tell about every frame that goes.
            let browser = self.tab_browser(question.tab);
            question.frames.retain(|frame| {
                let frame = CefString::from(frame.as_str());
                let browser = browser.as_ref();
                browser.is_some_and(|browser| browser.frame_by_identifier(Some(&frame)).is_some())
            });
            change(question);
        }
        let answered = questions.extract_if(.., |question| question.is_answered());
        let answered: Vec<_> = answered.collect();
        drop(questions);
        for question in answered {
            self.finish_question(question.tab, question.purpose, question.is_used);
        }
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
}

wrap_frame_handler! {
    pub(crate) struct Frames {
        tab: TabId,
    }

    impl FrameHandler {
        /// Nobody can use it any more.
        fn on_frame_detached(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>) {
            let Some(frame) = frame else { return };
            state::with(|state| {
                state.change_questions(
                    |question| question.tab == self.tab,
                    |question| {
                        let frame = page_use::identifier(frame);
                        question.frames.retain(|known| *known != frame);
                    },
                );
            });
        }
    }
}
