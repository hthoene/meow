//! What holds up a page until the user answers: its messages, whether they leave it, and logins. Chromium
//! would show windows of its own.

use cef::{
    AuthCallback, Browser, CefString, ImplAuthCallback, ImplBrowser, ImplBrowserHost,
    ImplJsdialogCallback, ImplJsdialogHandler, JsdialogCallback, JsdialogHandler, JsdialogType,
    WrapJsdialogHandler, rc::Rc, wrap_jsdialog_handler,
};
use meow_core::{
    DialogId, DialogKind, DialogRequest, MessageReply, PageText, QuestionAnswer, TabEvent, TabId,
};

use crate::{
    client::Role,
    state::{self, State},
    tab::End,
};

/// Something that waits for an answer.
pub(crate) struct Dialog {
    id: DialogId,
    waiting: Waiting,
}

enum Waiting {
    Message(JsdialogCallback),
    Leave(JsdialogCallback),
    /// All requests of the tab that need the same login.
    SignIn(Area, Vec<AuthCallback>),
}

/// Where one login is enough.
#[derive(Clone, PartialEq, Eq)]
struct Area {
    is_proxy: bool,
    server: String,
    realm: String,
    scheme: String,
}

/// A server that wants to know who the user is.
#[derive(Clone)]
pub(crate) struct SignIn {
    origin: String,
    area: Area,
    callback: AuthCallback,
}

impl SignIn {
    pub(crate) fn new(
        origin: Option<&CefString>,
        is_proxy: bool,
        (host, port): (Option<&CefString>, i32),
        (realm, scheme): (Option<&CefString>, Option<&CefString>),
        callback: &AuthCallback,
    ) -> Self {
        let server = format!("{}:{port}", host.map_or_default(CefString::to_string));
        Self {
            // The other one belongs to the website that Meow wanted to reach.
            origin: if is_proxy {
                format!("http://{server}")
            } else {
                origin.map_or_default(CefString::to_string)
            },
            area: Area {
                is_proxy,
                server,
                realm: realm.map_or_default(CefString::to_string),
                scheme: scheme.map_or_default(CefString::to_string),
            },
            callback: callback.clone(),
        }
    }
}

impl Dialog {
    /// Whether the page itself stands still.
    fn stops_page(&self) -> bool {
        !matches!(self.waiting, Waiting::SignIn(..))
    }

    fn is_about(&self, wanted: &Area) -> bool {
        matches!(&self.waiting, Waiting::SignIn(area, _) if area == wanted)
    }

    fn answer(self, answer: &QuestionAnswer) {
        match self.waiting {
            Waiting::Message(callback) => match answer {
                QuestionAnswer::Text { text } => {
                    callback.cont(1, Some(&CefString::from(&*text.0)));
                }
                _ => callback.cont((*answer == QuestionAnswer::Accept).into(), None),
            },
            Waiting::Leave(callback) => {
                callback.cont((*answer == QuestionAnswer::Accept).into(), None);
            }
            Waiting::SignIn(_, callbacks) => {
                for callback in callbacks {
                    if let QuestionAnswer::SignIn { name, password } = answer {
                        let name = CefString::from(&*name.0);
                        callback.cont(Some(&name), Some(&CefString::from(password.as_str())));
                    } else {
                        callback.cancel();
                    }
                }
            }
        }
    }
}

impl State {
    fn open_dialog(&self, tab: TabId, browser: &Browser, kind: DialogKind, waiting: Waiting) {
        let id = DialogId(self.last_prompt.get() + 1);
        self.last_prompt.set(id.0);
        self.with_tab(tab, |tab| tab.dialogs.push(Dialog { id, waiting }));
        // The user could not see who asks.
        if let Some(host) = browser.host()
            && host.is_fullscreen() != 0
        {
            host.exit_fullscreen(1);
        }
        // Some pages ask before the core knows their tab.
        self.report_unknown_tab(tab);
        self.emit_for_tab(tab, TabEvent::DialogRequested(DialogRequest { id, kind }));
    }

    pub(crate) fn ask_to_sign_in(&self, tab: TabId, sign_in: &SignIn) {
        let SignIn {
            origin,
            area,
            callback,
        } = sign_in.clone();
        let is_known = self.with_tab(tab, |tab| {
            let mut dialogs = tab.dialogs.iter_mut();
            let known = dialogs.find(|dialog| dialog.is_about(&area));
            if let Some(Waiting::SignIn(_, callbacks)) = known.map(|dialog| &mut dialog.waiting) {
                callbacks.push(callback.clone());
                return true;
            }
            false
        });
        if is_known == Some(false)
            && let Some(browser) = self.tab_browser(tab)
        {
            let is_proxy = area.is_proxy;
            let kind = DialogKind::SignIn { origin, is_proxy };
            self.open_dialog(tab, &browser, kind, Waiting::SignIn(area, vec![callback]));
        }
    }

    pub(crate) fn answer_dialog(&self, tab: TabId, id: DialogId, answer: &QuestionAnswer) {
        let answered = self.take_dialogs(tab, |dialog| dialog.id == id);
        let Some(dialog) = answered.into_iter().next() else {
            return;
        };
        if matches!(dialog.waiting, Waiting::Leave(_)) && *answer != QuestionAnswer::Accept {
            self.with_tab(tab, |tab| tab.end = None);
        }
        if let (Waiting::SignIn(area, _), QuestionAnswer::SignIn { .. }) = (&dialog.waiting, answer)
        {
            self.sign_in_elsewhere(tab, area, answer);
        }
        dialog.answer(answer);
    }

    /// Other tabs of the profile can wait for the same login, above all for the one of a proxy.
    fn sign_in_elsewhere(&self, tab: TabId, area: &Area, answer: &QuestionAnswer) {
        let Some(profile) = self.window_of(tab).map(|window| window.profile.id) else {
            return;
        };
        let others: Vec<_> = {
            let tabs = self.tabs.borrow();
            let own = tabs.iter().filter(|tab| tab.owner.profile.id == profile);
            own.map(|tab| tab.id).collect()
        };
        for other in others {
            for dialog in self.take_dialogs(other, |dialog| dialog.is_about(area)) {
                self.emit_for_tab(other, TabEvent::DialogWithdrawn(dialog.id));
                dialog.answer(answer);
            }
        }
    }

    fn take_dialogs(&self, tab: TabId, is_meant: impl Fn(&Dialog) -> bool) -> Vec<Dialog> {
        let taken = self.with_tab(tab, |tab| {
            tab.dialogs
                .extract_if(.., |dialog| is_meant(dialog))
                .collect()
        });
        taken.unwrap_or_default()
    }

    fn dismiss(&self, tab: TabId, is_meant: impl Fn(&Dialog) -> bool) {
        for dialog in self.take_dialogs(tab, is_meant) {
            self.emit_for_tab(tab, TabEvent::DialogWithdrawn(dialog.id));
            dialog.answer(&QuestionAnswer::Decline);
        }
    }

    /// The page is gone, or something else happens to the tab.
    pub(crate) fn dismiss_dialogs(&self, tab: TabId) {
        self.dismiss(tab, |_| true);
    }

    /// The page can go on, for example because the user leaves it.
    pub(crate) fn dismiss_messages(&self, tab: TabId) {
        self.dismiss(tab, Dialog::stops_page);
    }

    /// The page that needed a login does not come.
    pub(crate) fn dismiss_logins(&self, tab: TabId) {
        self.dismiss(tab, |dialog| !dialog.stops_page());
    }

    /// Whether the page stands still because the user has to answer.
    pub(crate) fn is_waiting_for_user(&self, tab: TabId) -> bool {
        self.with_tab(tab, |tab| tab.dialogs.iter().any(Dialog::stops_page)) == Some(true)
    }

    /// Returns whether the page may ask.
    fn show_message(
        &self,
        tab: TabId,
        browser: &Browser,
        kind: DialogKind,
        callback: &JsdialogCallback,
    ) -> bool {
        // The page could keep the tab open with one message after the other.
        let is_closing = self.with_tab(tab, |tab| tab.end.is_some()) != Some(false);
        if !is_closing {
            self.open_dialog(tab, browser, kind, Waiting::Message(callback.clone()));
        }
        !is_closing
    }
}

wrap_jsdialog_handler! {
    pub(crate) struct Dialogs {
        role: Role,
    }

    impl JsdialogHandler {
        fn on_jsdialog(
            &self,
            browser: Option<&mut Browser>,
            origin_url: Option<&CefString>,
            dialog_type: JsdialogType,
            message_text: Option<&CefString>,
            default_prompt_text: Option<&CefString>,
            callback: Option<&mut JsdialogCallback>,
            suppress_message: Option<&mut i32>,
        ) -> i32 {
            let (Role::Tab(tab), Some(browser), Some(callback)) = (self.role, browser, callback)
            else {
                return 0;
            };
            let text = |text: Option<&CefString>| PageText(text.map_or_default(CefString::to_string));
            let kind = DialogKind::Message {
                origin: origin_url.map_or_default(CefString::to_string),
                text: text(message_text),
                reply: match dialog_type {
                    JsdialogType::CONFIRM => MessageReply::YesOrNo,
                    JsdialogType::PROMPT => MessageReply::Text {
                        suggestion: text(default_prompt_text),
                    },
                    _ => MessageReply::Nothing,
                },
            };
            let is_shown = state::with(|state| state.show_message(tab, browser, kind, callback));
            if is_shown == Some(true) {
                return 1;
            }
            if let Some(suppress_message) = suppress_message {
                *suppress_message = 1;
            }
            0
        }

        /// Pages that Meow changes on its own stay as they are then.
        fn on_before_unload_dialog(
            &self,
            browser: Option<&mut Browser>,
            _text: Option<&CefString>,
            _is_reload: i32,
            callback: Option<&mut JsdialogCallback>,
        ) -> i32 {
            let (Role::Tab(tab), Some(browser), Some(callback)) = (self.role, browser, callback)
            else {
                return 0;
            };
            let is_known = state::with(|state| {
                if state.end_quiet(tab) {
                    callback.cont(0, None);
                    return;
                }
                let end = state.with_tab(tab, |tab| tab.end).flatten();
                if end == Some(End::Unload) {
                    // The page goes in any case.
                    callback.cont(1, None);
                    return;
                }
                let closes = end.is_some();
                let waiting = Waiting::Leave(callback.clone());
                state.open_dialog(tab, browser, DialogKind::Leave { closes }, waiting);
            });
            is_known.is_some().into()
        }

        fn on_reset_dialog_state(&self, _browser: Option<&mut Browser>) {
            if let Role::Tab(tab) = self.role {
                state::with(|state| state.dismiss_messages(tab));
            }
        }
    }
}
