//! Notices when the page that the user looks at does not respond, and ends it if the user wants that.
//!
//! Chromium leaves that to CEF only for pages without a connection to its developer tools, which modules
//! use for their scripts. So Meow asks on its own as well: the process that shows the page answers as
//! soon as nothing keeps it busy. No other page is asked, because each one would have to wake up.

use std::mem::replace;

use cef::{
    CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame, ImplProcessMessage, ImplTaskManager,
    ProcessId, ProcessMessage, process_message_create, task_manager_get,
};
use meow_core::{PageAction, TabChange, TabEvent, TabId};

use crate::{
    chrome_keys::PRINT,
    state::{Job, State, post_delayed},
    tab::Tab,
};

const QUESTION: &str = "responds";
const ANSWER: &str = "responding";
const PAUSE_MILLISECONDS: i64 = 5000;
/// How many questions in a row stay without an answer before the user hears of it.
const PATIENCE: u32 = 3;
/// The same after the user decided to wait.
const LONG_PATIENCE: u32 = 12;

/// How a page reacts.
pub(crate) struct Pulse {
    unanswered: u32,
    patience: u32,
    /// Whether the user knows that the page does not respond.
    is_reported: bool,
    /// The process that showed the page ended.
    is_gone: bool,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            unanswered: 0,
            patience: PATIENCE,
            is_reported: false,
            is_gone: false,
        }
    }
}

impl State {
    /// A window got the focus, or a tab became visible in it.
    pub(crate) fn begin_watch(&self) {
        if !self.is_watching.replace(true) {
            post_delayed(Job::WatchPage, PAUSE_MILLISECONDS);
        }
    }

    /// Asks the visible page once more, as long as the user is there.
    pub(crate) fn watch_page(&self) {
        self.is_watching.set(false);
        let Some(tab) = self.focused_tab() else {
            return;
        };
        self.begin_watch();
        if self.is_held_up(tab) {
            self.with_pulse(tab, |pulse| pulse.unanswered = 0);
            return;
        }
        let is_late = self.with_pulse(tab, |pulse| {
            pulse.unanswered = pulse.unanswered.saturating_add(1);
            pulse.unanswered > pulse.patience && !pulse.is_reported && !pulse.is_gone
        });
        if is_late == Some(true) {
            self.page_hangs(tab);
        }
        let browser = self.tab_browser(tab);
        if let Some(frame) = browser.and_then(|browser| browser.main_frame()) {
            send(&frame, ProcessId::RENDERER, QUESTION);
        }
    }

    /// Whether the page waits for the user, for example because of a question or while it prints.
    fn is_held_up(&self, tab: TabId) -> bool {
        let host = self.tab_browser(tab).and_then(|browser| browser.host());
        if self.is_waiting_for_user(tab) {
            return true;
        }
        // Chrome only prints pages without a window above them.
        host.is_none_or(|host| {
            host.has_dev_tools() != 0 || host.can_execute_chrome_command(PRINT) == 0
        })
    }

    pub(crate) fn page_hangs(&self, tab: TabId) {
        let is_new = self.with_pulse(tab, |pulse| !replace(&mut pulse.is_reported, true));
        if is_new == Some(true) {
            self.report_response(tab, false);
        }
    }

    /// The page answered, or something else happens in the tab now.
    pub(crate) fn page_responds(&self, tab: TabId) {
        self.renew_pulse(tab, Pulse::default());
    }

    /// The process of the page ended.
    pub(crate) fn page_ended(&self, tab: TabId) {
        let pulse = Pulse {
            is_gone: true,
            ..Pulse::default()
        };
        self.renew_pulse(tab, pulse);
        let recording = TabChange::Recording {
            camera: false,
            microphone: false,
        };
        self.emit_for_tab(tab, TabEvent::Changed(recording));
    }

    pub(crate) fn control_page(&self, tab: TabId, action: PageAction) {
        match action {
            PageAction::Mute { muted } => self.mute(tab, muted),
            PageAction::Wait => self.wait_for_page(tab),
            PageAction::End => self.end_page(tab),
        }
    }

    fn wait_for_page(&self, tab: TabId) {
        let pulse = Pulse {
            patience: LONG_PATIENCE,
            ..Pulse::default()
        };
        self.renew_pulse(tab, pulse);
    }

    /// Ends the process of the page. Other tabs that it shows lose their pages as well.
    fn end_page(&self, tab: TabId) {
        if let (Some(browser), Some(tasks)) = (self.tab_browser(tab), task_manager_get()) {
            self.note_ended_page();
            tasks.kill_task(tasks.task_id_for_browser_id(browser.identifier()));
        }
    }

    fn renew_pulse(&self, tab: TabId, pulse: Pulse) {
        let before = self.with_pulse(tab, |known| replace(known, pulse));
        if before.is_some_and(|before| before.is_reported) {
            self.report_response(tab, true);
        }
    }

    fn with_pulse<T>(&self, tab: TabId, action: impl FnOnce(&mut Pulse) -> T) -> Option<T> {
        let mut tabs = self.tabs.borrow_mut();
        let tab: Option<&mut Tab> = tabs.iter_mut().find(|known| known.id == tab);
        tab.map(|tab| action(&mut tab.pulse))
    }

    fn report_response(&self, tab: TabId, responds: bool) {
        self.emit_for_tab(tab, TabEvent::Changed(TabChange::Responding(responds)));
    }
}

fn send(frame: &Frame, to: ProcessId, name: &str) {
    let mut message = process_message_create(Some(&CefString::from(name)));
    frame.send_process_message(to, message.as_mut());
}

fn is(message: Option<&ProcessMessage>, expected: &str) -> bool {
    message.is_some_and(|message| CefString::from(&message.name()).to_string() == expected)
}

/// Answers in the process that shows the page. Returns whether that was the question.
pub(crate) fn answer(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> bool {
    let frame = frame.filter(|_| is(message, QUESTION));
    if let Some(frame) = frame {
        send(frame, ProcessId::BROWSER, ANSWER);
    }
    frame.is_some()
}

pub(crate) fn is_answer(message: Option<&ProcessMessage>) -> bool {
    is(message, ANSWER)
}
