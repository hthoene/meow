//! What pages ask the user. Each question belongs to its tab and disappears with the page. The interface
//! shows the first one of the visible tab in a card, and only what the user can read there gets an answer.

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{
    Menu, PageQuestion, QuestionAnswer, QuestionId, QuestionTopic, Rect, TabId, UiCommand,
    WebsiteName,
};

use super::Profile;
use crate::{
    WindowId,
    engine::{DialogId, Engine, PermissionRequest, PermissionRequestId},
    visits::{VisitAnswer, Visits},
    website::{is_same_origin, website_name},
    window::{MenuTopic, QuestionCard},
};

/// How long the card has to be visible before it can allow anything. Pages could otherwise make it appear
/// under a click that was meant for something else.
pub(super) const PROTECTION_MILLISECONDS: u64 = 500;

/// A question that waits for its answer.
#[derive(Clone)]
pub(crate) struct OpenQuestion {
    pub(crate) shown: PageQuestion,
    pub(super) asker: Asker,
    pub(super) asked_at: Timestamp,
}

/// What happens with the answer.
#[derive(Clone)]
pub(super) enum Asker {
    Permission(PermissionRequest),
    Program,
    /// Meow itself, about the accounts of a website.
    Account,
    Dialog {
        id: DialogId,
        /// Whether the tab closes if the user agrees.
        closes: bool,
    },
}

impl OpenQuestion {
    /// What holds up the whole page comes first.
    fn rank(&self) -> u8 {
        match self.shown.topic {
            QuestionTopic::Leave | QuestionTopic::SwitchAccount { .. } => 0,
            QuestionTopic::Message { .. } => 1,
            QuestionTopic::SignIn { .. } => 2,
            QuestionTopic::Permissions { .. } | QuestionTopic::Program { .. } => 3,
        }
    }

    /// Whether the answer has an effect that the user must not cause by accident.
    fn is_protected(&self, answer: &QuestionAnswer) -> bool {
        let is_refusal = matches!(
            answer,
            QuestionAnswer::Decline | QuestionAnswer::Permission { allow: false, .. }
        );
        // The user could miss it otherwise.
        !is_refusal || matches!(self.shown.topic, QuestionTopic::Message { .. })
    }
}

/// What a profile knows about the questions of its pages.
#[derive(Default)]
pub(super) struct Questions {
    last_id: u32,
    pub(super) visits: Visits,
}

impl<E: Engine> Profile<E> {
    pub(super) fn ask_for_permission(&mut self, tab: TabId, request: PermissionRequest) {
        let website = website_name(&request.site.origin);
        let around = website_name(&request.site.page);
        let topic = QuestionTopic::Permissions {
            permissions: request.permissions.clone(),
            can_remember: request.is_kept && !self.is_temporary(),
        };
        self.ask(tab, website, around, topic, Asker::Permission(request));
    }

    pub(super) fn ask(
        &mut self,
        tab: TabId,
        website: Option<WebsiteName>,
        around: Option<WebsiteName>,
        topic: QuestionTopic,
        asker: Asker,
    ) {
        self.questions.last_id = self.questions.last_id.wrapping_add(1);
        let shown = PageQuestion {
            id: QuestionId(self.questions.last_id),
            around: around.filter(|around| website.as_ref() != Some(around)),
            website,
            topic,
        };
        let question = OpenQuestion {
            shown,
            asker,
            asked_at: self.now(),
        };
        if let Some(tab) = self.tab_mut(tab) {
            let questions = &mut tab.questions;
            let place = questions.partition_point(|other| other.rank() <= question.rank());
            questions.insert(place, question);
        }
        self.show_first_question(tab);
    }

    /// The engine does not wait for the answer any more, for example because the page is gone.
    pub(super) fn withdraw_permission(&mut self, tab: TabId, request: PermissionRequestId) {
        self.keep_questions(
            tab,
            |question| !matches!(&question.asker, Asker::Permission(known) if known.id == request),
        );
    }

    pub(super) fn forget_program_question(&mut self, tab: TabId) {
        self.keep_questions(tab, |question| !matches!(question.asker, Asker::Program));
    }

    /// Another page took the place of the one before, or none if the tab is empty now. Nothing that was
    /// asked or allowed there applies to another website.
    pub(super) fn follow_visit(&mut self, tab: TabId, page: Option<&str>) {
        self.keep_questions(tab, |question| match (&question.asker, page) {
            (Asker::Permission(request), Some(page)) => is_same_origin(&request.site.page, page),
            // It is about more than this page.
            (Asker::Account, _) => true,
            _ => false,
        });
        let ended = self.questions.visits.follow(tab, page);
        self.take_back(&ended);
    }

    /// Has to happen before the first page loads.
    pub(super) fn end_last_visits(&mut self, left: Vec<VisitAnswer>) {
        self.take_back(&left);
        let file = self.data.folder.visits();
        self.questions.visits.begin_after(left, file);
    }

    fn take_back(&self, answers: &[VisitAnswer]) {
        for answer in answers {
            self.engine()
                .forget_permissions(self.id(), &answer.site, &answer.permissions);
        }
    }

    pub(super) fn keep_questions(
        &mut self,
        tab: TabId,
        is_kept: impl FnMut(&OpenQuestion) -> bool,
    ) {
        if let Some(tab) = self.tab_mut(tab) {
            tab.questions.retain(is_kept);
        }
        self.show_first_question(tab);
    }

    fn show_first_question(&mut self, id: TabId) {
        let questions = self.tab(id).map(|tab| &tab.questions);
        let first = questions.and_then(|questions| questions.first());
        let first = first.map(|question| question.shown.clone());
        if let Some(window) = self.window_of(id) {
            self.update_tab(id, |tab| tab.question = first);
            self.close_old_card(window);
        }
    }

    fn visible_question(&self, window: WindowId) -> Option<QuestionId> {
        let tabs = &self.window(window)?.tabs;
        let question = tabs.get(tabs.active()?)?.shown.question.as_ref()?;
        Some(question.id)
    }

    /// Closes the card if its question is over or belongs to a hidden tab.
    pub(super) fn close_old_card(&mut self, window: WindowId) {
        let visible = self.visible_question(window);
        let menu = self.window(window).and_then(|window| window.menu.as_ref());
        if let Some(MenuTopic::Question(card)) = menu
            && Some(card.id) != visible
        {
            self.close_menu(window);
        }
    }

    pub(super) fn question_command(&mut self, window: WindowId, command: &UiCommand) {
        match command {
            UiCommand::ShowQuestion { id, place, focus } => {
                self.show_question(window, *id, *place, *focus);
            }
            UiCommand::AnswerQuestion { id, answer } => self.answer_question(window, *id, answer),
            _ => {}
        }
    }

    fn show_question(&mut self, window: WindowId, id: QuestionId, place: Rect, focus: bool) {
        if self.visible_question(window) != Some(id) {
            return;
        }
        let menu = self.window(window).and_then(|window| window.menu.as_ref());
        let is_open = matches!(menu, Some(MenuTopic::Question(card)) if card.id == id);
        if !is_open {
            let card = QuestionCard { id, shown_at: None };
            self.replace_popup(window, Some(MenuTopic::Question(card)));
        }
        self.engine()
            .show_card(window, Menu::Question, place, focus);
    }

    fn answer_question(&mut self, window: WindowId, id: QuestionId, answer: &QuestionAnswer) {
        let now = self.now();
        let Some(known) = self.window(window) else {
            return;
        };
        let Some(MenuTopic::Question(card)) = &known.menu else {
            return;
        };
        let Some(shown_at) = card.shown_at.filter(|_| card.id == id) else {
            return;
        };
        let Some(tab) = known.tabs.active() else {
            return;
        };
        let Some(questions) = self.tab_mut(tab).map(|tab| &mut tab.questions) else {
            return;
        };
        let is_early = now.0.saturating_sub(shown_at.0) < PROTECTION_MILLISECONDS;
        let answered = questions.extract_if(.., |question| {
            question.shown.id == id && !(is_early && question.is_protected(answer))
        });
        let Some(question) = answered.last() else {
            return;
        };
        self.show_first_question(tab);
        match question.asker {
            Asker::Permission(request) => {
                let QuestionAnswer::Permission { allow, remember } = *answer else {
                    return self.decide_permission(tab, request, false, false);
                };
                self.decide_permission(tab, request, allow, remember);
            }
            Asker::Program if *answer == QuestionAnswer::Accept => {
                self.open_program(question.shown.topic);
            }
            Asker::Program => {}
            Asker::Account => self.decide_switch(*answer == QuestionAnswer::Accept),
            Asker::Dialog { id, closes } => self.answer_dialog(tab, id, closes, answer),
        }
    }

    fn decide_permission(
        &mut self,
        tab: TabId,
        request: PermissionRequest,
        allow: bool,
        remember: bool,
    ) {
        let answer = VisitAnswer {
            site: request.site,
            permissions: request.permissions,
        };
        let is_stored = !self.is_temporary();
        let visits = &mut self.questions.visits;
        if remember && is_stored {
            visits.forget(&answer);
        } else if request.is_kept {
            // Comes first, so that a crash cannot leave the permission behind.
            let file = is_stored.then(|| self.data.folder.visits());
            visits.add(tab, answer, file);
        }
        self.engine().answer_permission(tab, request.id, allow);
    }
}
