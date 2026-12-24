//! What a page or its server waits for: messages, whether the user leaves, and who they are. No page can
//! keep its tab or window open that way.

use meow_ui_protocol::{PageText, QuestionAnswer, QuestionTopic, TabId};

use super::{
    Profile,
    questions::{Asker, OpenQuestion, PROTECTION_MILLISECONDS},
};
use crate::{
    WindowId,
    engine::{DialogId, DialogKind, DialogRequest, Engine},
    tabs::OpenTab,
    website::website_name,
};

/// Nobody reads more, and every window gets the text.
const MAX_CHARACTERS: usize = 10_000;

impl<E: Engine> Profile<E> {
    pub(super) fn open_dialog(&mut self, id: TabId, request: DialogRequest) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let page = website_name(&tab.shown.url);
        // The page that is still there has nothing to do with the server of the next one.
        let is_page_next = tab.route.is_loading();
        let mut closes = false;
        let (website, around, topic) = match request.kind {
            DialogKind::Message {
                origin,
                text,
                reply,
            } => {
                let text = PageText(text.0.chars().take(MAX_CHARACTERS).collect());
                let topic = QuestionTopic::Message { text, reply };
                (website_name(&origin), page, topic)
            }
            DialogKind::Leave { closes: is_closing } => {
                closes = is_closing;
                (page, None, QuestionTopic::Leave)
            }
            DialogKind::SignIn { origin, is_proxy } => {
                let around = page.filter(|_| !is_proxy && !is_page_next);
                (
                    website_name(&origin),
                    around,
                    QuestionTopic::SignIn { is_proxy },
                )
            }
        };
        let asker = Asker::Dialog {
            id: request.id,
            closes,
        };
        self.ask(id, website, around, topic, asker);
        if closes {
            self.show_asking(id);
        }
    }

    pub(super) fn withdraw_dialog(&mut self, tab: TabId, dialog: DialogId) {
        self.keep_questions(
            tab,
            |question| !matches!(question.asker, Asker::Dialog { id, .. } if id == dialog),
        );
    }

    pub(super) fn answer_dialog(
        &mut self,
        tab: TabId,
        dialog: DialogId,
        closes: bool,
        answer: &QuestionAnswer,
    ) {
        if closes
            && *answer == QuestionAnswer::Decline
            && let Some(window) = self.window_of(tab)
        {
            self.keep_window(window);
        }
        self.engine().answer_dialog(tab, dialog, answer);
    }

    /// The user wanted to close the tab and would not notice that it stays. Several tabs can ask when their
    /// window closes, one after the other.
    fn show_asking(&mut self, id: TabId) {
        let now = self.now();
        let Some(window) = self.window_of(id) else {
            return;
        };
        let active = self.window(window).and_then(|window| window.tabs.active());
        if active.is_some_and(|active| self.closing_question(active).is_some()) {
            return;
        }
        let known = self.window_mut(window);
        if known.is_some_and(|window| window.tabs.activate(id, now)) {
            self.show_active(window);
        }
    }

    fn closing_question(&self, tab: TabId) -> Option<&OpenQuestion> {
        let mut questions = self.tab(tab)?.questions.iter();
        questions.find(|question| matches!(question.asker, Asker::Dialog { closes: true, .. }))
    }

    /// Closing a tab again answers its question whether to stay. Returns whether there is one.
    pub(super) fn leave_anyway(&mut self, tab: TabId) -> bool {
        let Some(question) = self.closing_question(tab) else {
            return false;
        };
        let Asker::Dialog { id, .. } = question.asker else {
            return false;
        };
        let is_known = self.now().0.saturating_sub(question.asked_at.0) >= PROTECTION_MILLISECONDS;
        let window = self.window_of(tab).and_then(|window| self.window(window));
        if window.is_some_and(|window| window.tabs.active() != Some(tab)) {
            self.show_asking(tab);
        } else if is_known {
            self.withdraw_dialog(tab, id);
            self.engine()
                .answer_dialog(tab, id, &QuestionAnswer::Accept);
        }
        true
    }

    /// The same for a window that already closes.
    pub(super) fn leave_all_anyway(&mut self, id: WindowId) -> bool {
        let window = self.window(id).filter(|window| window.closing.is_some());
        let Some(window) = window else { return false };
        let active = window.tabs.active();
        let tabs: Vec<_> = window.tabs.all().iter().map(OpenTab::id).collect();
        let is_asking = active.is_some_and(|tab| self.leave_anyway(tab));
        for tab in tabs.into_iter().filter(|_| is_asking) {
            if let Some(Asker::Dialog { id, .. }) = self
                .closing_question(tab)
                .map(|question| question.asker.clone())
                && Some(tab) != active
            {
                self.withdraw_dialog(tab, id);
                self.engine()
                    .answer_dialog(tab, id, &QuestionAnswer::Accept);
            }
        }
        is_asking
    }
}
