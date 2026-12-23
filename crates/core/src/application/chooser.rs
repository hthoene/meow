//! The small window without tabs. The user chooses the first profile there, enters passwords, or waits
//! while a profile is converted.
//!
//! It must not show anything of a profile, so it uses a temporary one of its own in the engine.

use std::{mem::take, rc::Rc, sync::Arc, time::Duration};

use meow_files::Progress;
use meow_ui_protocol::{
    Password, PasswordAction, PasswordProblem, ProfileChoice, ProfileId, ProfileStep, UiCommand,
    UiEvent,
};
use tracing::{error, warn};
use zeroize::Zeroizing;

use super::Shared;
use crate::{
    Settings, WindowId,
    engine::{Engine, NewProfile, Reminder, WindowContent, WindowEvent},
};

/// How often the window shows the progress.
const PROGRESS: Duration = Duration::from_millis(200);

pub(super) struct Chooser<E: Engine> {
    shared: Rc<Shared<E>>,
    id: ProfileId,
    /// The window looks like the profile that was used last.
    look: Settings,
    /// None until the engine is ready.
    window: Option<WindowId>,
    is_shown: bool,
    is_closed: bool,
    /// What opens in the profile that the user chooses from the list, or none without a list.
    list: Option<Vec<String>>,
    /// The first one is visible.
    questions: Vec<Question>,
    /// Hides everything else.
    conversion: Option<ShownConversion>,
}

/// A profile that waits for its password.
pub(super) struct Question {
    pub(super) profile: ProfileId,
    /// What opens in it.
    pub(super) addresses: Vec<String>,
    pub(super) is_checking: bool,
    pub(super) problem: Option<PasswordProblem>,
}

pub(super) struct ShownConversion {
    pub(super) profile: ProfileId,
    pub(super) action: PasswordAction,
    pub(super) progress: Arc<Progress>,
    /// Why it failed.
    pub(super) problem: Option<PasswordProblem>,
}

/// What the user wants.
pub(super) enum Answer {
    Profile(ProfileId, Vec<String>),
    Password(ProfileId, Password),
    /// The user has confirmed it.
    Delete(ProfileId),
}

impl<E: Engine> Chooser<E> {
    /// Shows nothing until it gets something to ask.
    pub(super) fn open(shared: Rc<Shared<E>>, id: ProfileId) -> Self {
        shared.engine.open_profile(NewProfile {
            id,
            folders: None,
            hooks: Arc::default(),
            own_pages: Arc::default(),
        });
        // Not again later: these files cannot be read while they are converted.
        let look = {
            let settings = shared.settings.borrow();
            shared.environment.last_settings(settings.get())
        };
        Self {
            shared,
            id,
            look,
            window: None,
            is_shown: false,
            is_closed: false,
            list: None,
            questions: Vec::new(),
            conversion: None,
        }
    }

    pub(super) fn id(&self) -> ProfileId {
        self.id
    }

    pub(super) fn is_window(&self, window: WindowId) -> bool {
        self.window == Some(window)
    }

    pub(super) fn is_closed(&self) -> bool {
        self.is_closed
    }

    /// The user may have given up before.
    pub(super) fn ready(&mut self) {
        if !self.has_content() {
            self.is_closed = true;
            return;
        }
        let engine = &self.shared.engine;
        engine.set_dark(self.id, self.look.is_dark());
        self.is_shown = false;
        self.window = Some(engine.open_window(self.id, WindowContent::ProfileChoice));
    }

    pub(super) fn show_list(&mut self, addresses: Vec<String>) {
        self.list = Some(addresses);
        self.show_choice();
    }

    /// The question comes first, because the user wants this profile now.
    pub(super) fn ask_password(&mut self, mut question: Question) {
        let known = |known: &Question| known.profile == question.profile;
        if let Some(position) = self.questions.iter().position(known) {
            let mut known = self.questions.remove(position);
            known.addresses.append(&mut question.addresses);
            question = known;
        }
        self.questions.insert(0, question);
        self.show_choice();
        self.focus();
    }

    /// Returns false if nobody asked for this password, or it is being checked.
    pub(super) fn begin_check(&mut self, profile: ProfileId) -> bool {
        let Some(question) = self.question(profile).filter(|known| !known.is_checking) else {
            return false;
        };
        question.is_checking = true;
        question.problem = None;
        self.show_choice();
        true
    }

    pub(super) fn reject(&mut self, profile: ProfileId, problem: PasswordProblem) {
        if let Some(question) = self.question(profile) {
            question.is_checking = false;
            question.problem = Some(problem);
            self.show_choice();
        }
    }

    /// Returns what opens in the profile. The user has made their choice with that.
    pub(super) fn take_question(&mut self, profile: ProfileId) -> Option<Vec<String>> {
        let position = self.position(profile)?;
        let question = self.questions.remove(position);
        self.list = None;
        self.show_choice();
        Some(question.addresses)
    }

    /// The profile does not exist any more.
    pub(super) fn forget(&mut self, profile: ProfileId) {
        self.questions.retain(|known| known.profile != profile);
    }

    /// The profiles that wait for a password.
    pub(super) fn waiting(&self) -> impl Iterator<Item = ProfileId> {
        self.questions.iter().map(|question| question.profile)
    }

    pub(super) fn show_conversion(&mut self, conversion: ShownConversion) {
        self.conversion = Some(conversion);
        self.show_progress();
    }

    /// Without a problem, there is nothing to tell about it.
    pub(super) fn end_conversion(&mut self, problem: Option<PasswordProblem>) {
        match &mut self.conversion {
            Some(conversion) if problem.is_some() => conversion.problem = problem,
            conversion => *conversion = None,
        }
        self.show_choice();
    }

    /// Shows the progress from now on until the conversion ends.
    pub(super) fn show_progress(&self) {
        if self.is_converting() {
            self.show_choice();
            self.shared
                .engine
                .remind(self.id, Reminder::ShowProgress, PROGRESS);
        }
    }

    fn is_converting(&self) -> bool {
        let conversion = self.conversion.as_ref();
        conversion.is_some_and(|conversion| conversion.problem.is_none())
    }

    /// The user started Meow again instead of answering.
    pub(super) fn launch(&mut self, mut addresses: Vec<String>) {
        let question = self.questions.first_mut();
        let waiting = question.map(|question| &mut question.addresses);
        if let Some(waiting) = waiting.or(self.list.as_mut()) {
            waiting.append(&mut addresses);
        }
        self.focus();
    }

    pub(super) fn focus(&self) {
        if let Some(window) = self.window.filter(|_| self.is_shown) {
            self.shared.engine.focus_window(window);
        }
    }

    pub(super) fn window_event(&mut self, event: WindowEvent) -> Option<Answer> {
        match event {
            WindowEvent::InterfaceMessage(message) => {
                return self.interface_message(&Zeroizing::new(message));
            }
            WindowEvent::CloseRequested => self.dismiss(),
            // Something new may have arrived while the window closed.
            WindowEvent::Closed if self.has_content() => self.ready(),
            WindowEvent::Closed => self.is_closed = true,
            WindowEvent::TabRequested { .. }
            | WindowEvent::PanelMessage { .. }
            | WindowEvent::Shortcut(_)
            | WindowEvent::Changed(_) => {}
        }
        None
    }

    fn interface_message(&mut self, message: &str) -> Option<Answer> {
        match serde_json::from_str(message) {
            Ok(UiCommand::Ready) => self.show_choice(),
            // The page is drawn now, so the window never flashes empty.
            Ok(UiCommand::Resized { .. }) if !self.is_shown => {
                self.is_shown = true;
                if let Some(window) = self.window {
                    self.shared.engine.show_window(window);
                    self.shared.engine.focus_interface(window);
                }
            }
            Ok(UiCommand::SwitchProfile { id }) => {
                let addresses = self.list.as_mut().map(take)?;
                return Some(Answer::Profile(id, addresses));
            }
            Ok(UiCommand::UnlockProfile { id, password }) => {
                return Some(Answer::Password(id, password));
            }
            Ok(UiCommand::DeleteProfile { id }) if self.list.is_some() => {
                return Some(Answer::Delete(id));
            }
            Ok(UiCommand::LeaveQuestion) => self.leave_question(),
            Ok(UiCommand::CloseWindow) => self.dismiss(),
            Ok(_) => {}
            Err(_) => warn!("ignored an unknown message of the interface"),
        }
        None
    }

    /// The list replaces all questions, because the user may not know any of the passwords.
    fn leave_question(&mut self) {
        if self.questions.is_empty() {
            return;
        }
        let list = self.list.get_or_insert_default();
        for mut question in self.questions.drain(..) {
            list.append(&mut question.addresses);
        }
        self.show_choice();
    }

    /// The user closes the window.
    fn dismiss(&mut self) {
        if !self.is_converting() && self.conversion.take().is_some() && self.has_content() {
            // They have only read about a failure, and a profile still waits for its password.
            self.show_choice();
        } else {
            self.give_up();
        }
    }

    /// The window closes without an answer. Only a conversion goes on.
    pub(super) fn give_up(&mut self) {
        if !self.is_converting() {
            self.list = None;
            self.questions.clear();
            self.conversion = None;
            self.close();
        }
    }

    pub(super) fn has_content(&self) -> bool {
        self.list.is_some() || !self.questions.is_empty() || self.conversion.is_some()
    }

    /// Returns what opens in the profile that is used now. The list is not needed any more.
    pub(super) fn take_list(&mut self) -> Vec<String> {
        self.list.take().unwrap_or_default()
    }

    pub(super) fn close(&self) {
        if let Some(window) = self.window {
            self.shared.engine.close_window(window);
        }
    }

    fn position(&self, profile: ProfileId) -> Option<usize> {
        let mut questions = self.questions.iter();
        questions.position(|question| question.profile == profile)
    }

    fn question(&mut self, profile: ProfileId) -> Option<&mut Question> {
        let position = self.position(profile)?;
        self.questions.get_mut(position)
    }

    fn step(&self) -> ProfileStep {
        if let Some(conversion) = &self.conversion {
            let (profile, action) = (conversion.profile, conversion.action);
            return match conversion.problem {
                Some(problem) => ProfileStep::Failed {
                    profile,
                    action,
                    problem,
                },
                None => ProfileStep::Convert {
                    profile,
                    action,
                    percent: conversion.progress.percent(),
                },
            };
        }
        match self.questions.first() {
            Some(question) => ProfileStep::Password {
                profile: question.profile,
                is_checking: question.is_checking,
                problem: question.problem,
            },
            None => ProfileStep::Choose,
        }
    }

    pub(super) fn show_choice(&self) {
        let Some(window) = self.window.filter(|_| self.has_content()) else {
            return;
        };
        let suggested = self.shared.settings.borrow().get().last_profile();
        let profiles = self.shared.profiles(Some(suggested));
        let choice = ProfileChoice {
            profiles: profiles.all,
            protected: profiles.protected,
            suggested,
            appearance: self.look.appearance.clone(),
            step: self.step(),
        };
        match serde_json::to_string(&UiEvent::ProfileChoice { choice }) {
            Ok(message) => self.shared.engine.send_to_interface(window, &message),
            Err(cause) => error!(%cause, "cannot encode a message for the interface"),
        }
    }
}

impl<E: Engine> Drop for Chooser<E> {
    fn drop(&mut self) {
        self.shared.engine.close_profile(self.id);
    }
}
