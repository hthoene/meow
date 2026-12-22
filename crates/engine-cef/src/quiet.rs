//! What Meow does to a page on its own. It never disturbs the user, and it leaves pages alone in which
//! they started to fill something in.

use std::time::{Duration, Instant};

use cef::{
    Browser, CefString, ImplBrowser, ImplJsdialogCallback, ImplJsdialogHandler, JsdialogCallback,
    JsdialogHandler, WrapJsdialogHandler, rc::Rc, wrap_jsdialog_handler,
};
use meow_core::TabId;

use crate::{
    client::Role,
    edits,
    state::{self, Job, State, post_delayed},
};

/// Pages in the background need a moment to answer.
const ANSWER_MILLISECONDS: i64 = 3000;
/// How long a page may take until it asks the user to stay.
const QUIET: Duration = Duration::from_secs(10);

/// A tab whose frames have to say whether they have input.
pub(crate) struct Question {
    number: i32,
    tab: TabId,
    missing_answers: usize,
}

impl State {
    pub(crate) fn reload_unless_edited(&self, tab: TabId) {
        let Some(browser) = self.tab_browser(tab) else {
            return;
        };
        let mut names = cef::CefStringList::new();
        browser.frame_identifiers(Some(&mut names));
        let names = names.into_iter();
        let frames: Vec<_> = names
            .filter_map(|name| browser.frame_by_identifier(Some(&CefString::from(name.as_str()))))
            .collect();
        let number = self.last_question.get().wrapping_add(1);
        self.last_question.set(number);
        self.questions.borrow_mut().push(Question {
            number,
            tab,
            missing_answers: frames.len(),
        });
        for frame in &frames {
            edits::ask(frame, number);
        }
        post_delayed(Job::DropQuestion(number), ANSWER_MILLISECONDS);
    }

    pub(crate) fn drop_question(&self, number: i32) {
        let mut questions = self.questions.borrow_mut();
        questions.retain(|question| question.number != number);
    }

    /// The question is over with the first frame that has input or with the last one.
    pub(crate) fn receive_answer(&self, number: i32, is_edited: bool) {
        if is_edited {
            self.drop_question(number);
            return;
        }
        let complete = {
            let mut questions = self.questions.borrow_mut();
            let mut open = questions.iter_mut();
            let Some(question) = open.find(|question| question.number == number) else {
                return;
            };
            question.missing_answers = question.missing_answers.saturating_sub(1);
            (question.missing_answers == 0).then_some(question.tab)
        };
        if let Some(tab) = complete {
            self.drop_question(number);
            self.quiet_tabs.borrow_mut().insert(tab, Instant::now());
            if let Some(browser) = self.tab_browser(tab) {
                browser.reload();
            }
        }
    }

    /// Whether Meow and not the user made the page of this tab go.
    fn is_quiet(&self, tab: TabId) -> bool {
        let since = self.quiet_tabs.borrow_mut().remove(&tab);
        since.is_some_and(|since| since.elapsed() < QUIET)
    }

    /// The page of a tab is gone, or the user takes over.
    pub(crate) fn end_quiet(&self, tab: TabId) {
        self.quiet_tabs.borrow_mut().remove(&tab);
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
            let is_quiet = state::with(|state| state.is_quiet(tab)) == Some(true);
            if let Some(callback) = callback.filter(|_| is_quiet) {
                callback.cont(0, None);
                return 1;
            }
            0
        }
    }
}
