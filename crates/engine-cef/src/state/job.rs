//! Work for the UI thread that has to wait until CEF is done with the current call.

use std::{sync::Arc, time::Duration};

use cef::{
    ImplTask, ImplWindow, Task, ThreadId, Window, WrapTask, post_delayed_task, rc::Rc, wrap_task,
};
use meow_core::{
    DownloadId, EngineEvent, EngineTool, Extension, ProfileEvent, ProfileId, Reminder, TabId,
    WindowId,
};

use super::{State, with};
use crate::{
    background_page::Subject, dialogs::SignIn, early_typing::EarlyTyping, extensions,
    find_bar::FindBar, hidden_page, popup, release::Released, second_storage::News, suggestions,
    window::BrowserWindow,
};

#[derive(Clone)]
pub(crate) enum Job {
    BeginProfile(ProfileId),
    Layout(WindowId),
    HideBackground,
    ReportWindow(WindowId),
    ShowPopup(WindowId, i32),
    ClosePopup(WindowId),
    /// If the suggestions were needed only so often.
    ReleaseSuggestions(WindowId, u32),
    Activate(Window),
    /// Even if it seems to be active.
    ActivateAgain(WindowId),
    AcceptFocus(WindowId, Window),
    RemoveFindBar(TabId, FindBar),
    EndEarlyTyping(EarlyTyping),
    FindExtensions(ProfileId),
    ReportExtensions(ProfileId, Vec<Extension>),
    /// With the number of the browser, which may be gone by then.
    TakeOverNewTab(i32),
    FinishCall(u32, hidden_page::Outcome),
    ExpireCall(u32),
    DropQuestion(i32),
    EndQuiet(TabId, i32),
    ReportOpened(TabId),
    StartTool(TabId, EngineTool),
    CloseWindow {
        id: WindowId,
        force: bool,
    },
    ReleaseTabs(ProfileId),
    ExpectDownload(ProfileId, DownloadId),
    /// JSON of the script in a page that never appears.
    ReceiveReport(ProfileId, Subject, Arc<str>),
    ReceiveNews(ProfileId, Arc<News>),
    ContinueExchange(ProfileId),
    ReplaceCrashed(TabId),
    AskToSignIn(TabId, SignIn),
    WatchSound,
    WatchPage,
    EndRelease(Released),
    KeepFirstProfile,
    /// Reports what happened on another thread.
    Emit(Arc<dyn Fn() -> EngineEvent>),
}

impl Job {
    pub(crate) fn close_window(id: WindowId, force: bool) -> Self {
        Self::CloseWindow { id, force }
    }

    /// Reports what happened to a profile.
    pub(crate) fn report(profile: ProfileId, event: impl Fn() -> ProfileEvent + 'static) -> Self {
        Self::Emit(Arc::new(move || EngineEvent::Profile {
            profile,
            event: event(),
        }))
    }
}

pub(crate) fn post(job: Job) {
    post_delayed(job, 0);
}

/// Reports to the profile after this time.
pub(crate) fn remind(profile: ProfileId, reminder: Reminder, delay: Duration) {
    let job = Job::report(profile, move || ProfileEvent::Reminded(reminder));
    post_delayed(job, i64::try_from(delay.as_millis()).unwrap_or(i64::MAX));
}

/// Can be called on every thread.
pub(crate) fn post_delayed(job: Job, delay_milliseconds: i64) {
    post_delayed_task(
        ThreadId::UI,
        Some(&mut RunJob::new(job)),
        delay_milliseconds,
    );
}

impl State {
    /// What it is for may be gone by now.
    fn run(&self, job: &Job) {
        let for_window = |id: &WindowId, action: fn(&Self, &BrowserWindow)| {
            if let Some(window) = self.window(*id) {
                action(self, &window);
            }
        };
        match job {
            Job::BeginProfile(id) => self.begin_profile(*id),
            Job::Layout(id) => for_window(id, Self::layout),
            Job::HideBackground => self.hide_background(),
            Job::ReportWindow(id) => for_window(id, Self::report_window),
            Job::ShowPopup(id, picture) => {
                if let Some(window) = self.window(*id) {
                    popup::show(&window, *picture);
                }
            }
            Job::ClosePopup(id) => for_window(id, |_, window| popup::close(window)),
            Job::ReleaseSuggestions(id, use_count) => {
                if let Some(window) = self.window(*id) {
                    suggestions::release(&window, *use_count);
                }
            }
            Job::Activate(window) => window.activate(),
            Job::ActivateAgain(id) => for_window(id, |_, window| window.activate_again()),
            Job::AcceptFocus(id, popup) => self.accept_focus(*id, popup),
            Job::RemoveFindBar(tab, bar) => self.remove_find_bar(*tab, bar),
            Job::EndEarlyTyping(early) => early.end(),
            Job::FindExtensions(id) => {
                if let Some(profile) = self.profile(*id) {
                    extensions::find(&profile);
                }
            }
            Job::ReportExtensions(id, extensions) => self.report_extensions(*id, extensions),
            Job::TakeOverNewTab(browser) => self.take_over_new_tab(*browser),
            Job::FinishCall(number, outcome) => self.finish_call(*number, outcome),
            Job::ExpireCall(number) => self.expire_call(*number),
            Job::DropQuestion(number) => self.drop_question(*number),
            Job::EndQuiet(tab, number) => self.expire_quiet(*tab, *number),
            Job::ReportOpened(id) => self.report_unknown_tab(*id),
            Job::StartTool(tab, tool) => self.start_tool(*tab, *tool),
            Job::CloseWindow { id, force } => {
                if let Some(window) = self.window(*id) {
                    self.close_window(&window, *force);
                }
            }
            Job::ReleaseTabs(profile) => self.release_tabs(*profile),
            Job::ExpectDownload(profile, id) => self.expect_download(*profile, *id),
            Job::ReceiveReport(profile, subject, report) => {
                self.receive_report(*profile, *subject, report);
            }
            Job::ReceiveNews(profile, news) => self.receive_news(*profile, news),
            Job::ContinueExchange(profile) => self.continue_exchange(*profile),
            Job::ReplaceCrashed(tab) => self.replace_crashed(*tab),
            Job::AskToSignIn(tab, sign_in) => self.ask_to_sign_in(*tab, sign_in),
            Job::WatchSound => self.watch_sound(),
            Job::WatchPage => self.watch_page(),
            Job::EndRelease(released) => self.end_release(released),
            Job::KeepFirstProfile => self.first_profile.keep(),
            Job::Emit(event) => self.emit(event()),
        }
    }
}

wrap_task! {
    struct RunJob {
        job: Job,
    }

    impl Task {
        fn execute(&self) {
            with(|state| state.run(&self.job));
        }
    }
}
