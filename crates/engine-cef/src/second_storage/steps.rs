//! Takes the steps of an [`Exchange`], each as soon as the one before is done.

use std::rc::Rc;

use cef::{
    CompletionCallback, ImplCompletionCallback, ImplRequestContext, WrapCompletionCallback,
    rc::Rc as _, wrap_completion_callback,
};
use meow_core::{Extent, ProfileEvent, ProfileId, Storage};
use serde_json::{Value, json};
use tracing::error;

use super::{
    EMPTY_PAGE, cookies,
    exchange::{
        Answer, CookieUse, Exchange, Page, Script, Step, Subject, Task, checks, removals, visits,
    },
    is_empty_page,
    places::Place,
};
use crate::{
    hidden_page::Purpose,
    profile::Profile,
    state::{Job, State, close_browser, post},
    tab,
};

const READ: &str = include_str!("read.js");
const WRITE: &str = include_str!("write.js");
/// How much is left in a page.
const COUNT: &str = "indexedDB.databases().then((all) => all.length + localStorage.length)";

/// The exchange cannot go on.
struct Failed;

type Attempt = Result<(), Failed>;

/// Calls the function that a script consists of.
fn call(script: &str, argument: &str) -> String {
    let function = script.trim_end().trim_end_matches(';');
    format!("({function})({argument})")
}

wrap_completion_callback! {
    struct Disconnected {
        profile: ProfileId,
    }

    impl CompletionCallback {
        fn on_complete(&self) {
            post(Job::Disconnected(self.profile));
        }
    }
}

impl State {
    pub(super) fn begin_exchange(&self, profile: &Rc<Profile>, exchange: Exchange) {
        drop(profile.accounts.exchange.replace(Some(exchange)));
        self.take_steps(profile);
    }

    /// Goes on until something has to be waited for.
    fn take_steps(&self, profile: &Rc<Profile>) {
        loop {
            let step = {
                let mut exchange = profile.accounts.exchange.borrow_mut();
                let Some(exchange) = exchange.as_mut() else {
                    return;
                };
                if exchange.waits_for.is_some() {
                    return;
                }
                exchange.steps.pop_front()
            };
            let Some(step) = step else {
                return self.finish_exchange(profile, true);
            };
            if self.take_step(profile, step).is_err() {
                return self.finish_exchange(profile, false);
            }
        }
    }

    fn take_step(&self, profile: &Rc<Profile>, step: Step) -> Attempt {
        let accounts = &profile.accounts;
        error!(step = ?std::mem::discriminant(&step), "TRACE step");
        match step {
            Step::AllowExtensions => {
                accounts.wait_for(Answer::Extensions);
                self.call_from_page(profile, &Purpose::AllowExtensions);
            }
            Step::OpenWindow => {
                accounts.wait_for(Answer::Window);
                accounts.is_expected.set(true);
                self.call_from_page(profile, &Purpose::OpenSecondWindow);
            }
            Step::CloseTabs => {
                let kept = self.kept_browsers_in(profile, Storage::Accounts);
                if !kept.is_empty() {
                    accounts.wait_for(Answer::Tabs);
                }
                for browser in &kept {
                    close_browser(browser, true);
                }
            }
            Step::Disconnect => {
                accounts.wait_for(Answer::Connections);
                let mut callback = Disconnected::new(profile.id);
                let is_asked = accounts
                    .with_context(|context| context.close_all_connections(Some(&mut callback)));
                is_asked.ok_or(Failed)?;
            }
            Step::ListCookies(purpose) => {
                accounts.send(cookies::LIST, &json!({}), Subject::Cookies(purpose))?;
            }
            Step::Compare => self.compare(profile),
            Step::Command {
                method,
                parameters,
                is_important,
            } => accounts.send(method, &parameters, Subject::Command { is_important })?,
            Step::Visit { origin, script } => {
                if let Some(place) = Place::of_page(&origin) {
                    accounts.note(place);
                }
                let address = json!({ "url": format!("{origin}{EMPTY_PAGE}") });
                accounts.send("Page.navigate", &address, Subject::Visit { origin, script })?;
            }
            Step::Leave => {
                let address = json!({ "url": tab::EMPTY_PAGE });
                let subject = Subject::Command { is_important: true };
                accounts.send("Page.navigate", &address, subject)?;
            }
        }
        Ok(())
    }

    /// Reads the websites that changed again, this time with their databases.
    fn compare(&self, profile: &Profile) {
        let accounts = &profile.accounts;
        let mut exchange = accounts.exchange.borrow_mut();
        let Some(exchange) = exchange.as_mut() else {
            return;
        };
        let Task::Read(reading) = &mut exchange.task else {
            return;
        };
        let mut databases = accounts.changed.borrow_mut();
        let mut digests = accounts.digests.borrow_mut();
        let changed = reading.keep_changed(&digests, &databases);
        // What changes from now on may be missing.
        digests.retain(|domain, _| !changed.contains(domain));
        let steps = visits(&accounts.places.borrow(), &changed, true);
        for step in &steps {
            if let Step::Visit { origin, .. } = step {
                databases.remove(origin);
            }
        }
        exchange.insert(steps);
        let tabs = self.tabs.borrow();
        let is_used = tabs
            .iter()
            .any(|tab| tab.storage == Storage::Accounts && tab.owner.profile.id == profile.id);
        if !is_used {
            // An open page keeps a process.
            exchange.steps.push_back(Step::Leave);
        }
    }

    fn finish_exchange(&self, profile: &Rc<Profile>, succeeded: bool) {
        let accounts = &profile.accounts;
        let Some(exchange) = accounts.exchange.take() else {
            return;
        };
        if !succeeded {
            error!("the data of an account could not be moved");
        }
        error!(succeeded, "TRACE exchange done");
        let event = match exchange.task {
            Task::Read(reading) => {
                if succeeded {
                    accounts.digests.borrow_mut().extend(reading.digests());
                }
                ProfileEvent::AccountsRead(succeeded.then(|| reading.into_data()))
            }
            Task::Replace { kept } => {
                let mut digests = accounts.digests.borrow_mut();
                digests.retain(|domain, _| kept.contains(domain));
                ProfileEvent::AccountsReplaced { succeeded }
            }
        };
        self.emit_for_profile(profile.id, event);
    }

    pub(super) fn finish_extensions(&self, profile: &Rc<Profile>) {
        let is_waiting = |answer: &Answer| matches!(answer, Answer::Extensions);
        if profile.accounts.stop_waiting(is_waiting).is_some() {
            self.take_steps(profile);
        }
    }

    pub(super) fn finish_window(&self, profile: &Rc<Profile>) {
        let is_waiting = |answer: &Answer| matches!(answer, Answer::Window);
        if profile.accounts.stop_waiting(is_waiting).is_none() {
            return;
        }
        if profile.accounts.is_open() {
            self.take_steps(profile);
        } else {
            self.finish_exchange(profile, false);
        }
    }

    /// Nothing is on its way to the second storage any more.
    pub(crate) fn finish_disconnecting(&self, profile: ProfileId) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let is_waiting = |answer: &Answer| matches!(answer, Answer::Connections);
        if profile.accounts.stop_waiting(is_waiting).is_some() {
            self.take_steps(&profile);
        }
    }

    /// A closed tab has ended that still downloaded something.
    pub(crate) fn miss_kept_tab(&self, profile: &Rc<Profile>) {
        let is_last = self.kept_browsers_in(profile, Storage::Accounts).is_empty();
        let is_waiting = |answer: &Answer| is_last && matches!(answer, Answer::Tabs);
        if profile.accounts.stop_waiting(is_waiting).is_some() {
            self.take_steps(profile);
        }
    }

    pub(super) fn receive_answer_of_window(
        &self,
        profile: &Rc<Profile>,
        id: i32,
        succeeded: bool,
        answer: &Value,
    ) {
        let is_waiting =
            |known: &Answer| matches!(known, Answer::Message { id: known, .. } if *known == id);
        let Some(Answer::Message { subject, .. }) = profile.accounts.stop_waiting(is_waiting)
        else {
            return;
        };
        let is_done = succeeded && answer.get("exceptionDetails").is_none();
        let result = match subject {
            Subject::Command { is_important } => {
                (is_done || !is_important).then_some(()).ok_or(Failed)
            }
            _ if !is_done => Err(Failed),
            Subject::Cookies(purpose) => use_cookies(profile, purpose, cookies::list(answer)),
            Subject::Visit { .. } if answer.get("errorText").is_some() => Err(Failed),
            // The page still has to open.
            subject @ Subject::Visit { .. } => {
                return profile.accounts.wait_for(Answer::Message { id, subject });
            }
            Subject::Script { origin, script } => {
                let result = answer.pointer("/result/value").unwrap_or(&Value::Null);
                use_result(profile, &origin, &script, result)
            }
        };
        match result {
            Ok(()) => self.take_steps(profile),
            Err(Failed) => self.finish_exchange(profile, false),
        }
    }

    pub(super) fn finish_visit(&self, profile: &Rc<Profile>, address: &str) {
        if !is_empty_page(address) {
            return;
        }
        let is_waiting = |answer: &Answer| {
            matches!(
                answer,
                Answer::Message {
                    subject: Subject::Visit { .. },
                    ..
                }
            )
        };
        let accounts = &profile.accounts;
        let Some(Answer::Message {
            subject: Subject::Visit { origin, script },
            ..
        }) = accounts.stop_waiting(is_waiting)
        else {
            return;
        };
        let is_right = address.strip_suffix(EMPTY_PAGE) == Some(&origin);
        let result = if is_right {
            let code = match &script {
                Script::Read { is_complete, .. } => call(READ, &is_complete.to_string()),
                Script::IsEmpty => COUNT.to_owned(),
                Script::Write(stored) => call(WRITE, stored),
            };
            let parameters = json!({
                "expression": code,
                "awaitPromise": true,
                "returnByValue": true,
            });
            let subject = Subject::Script { origin, script };
            accounts.send("Runtime.evaluate", &parameters, subject)
        } else {
            // Chromium prefers encryption, and what a website stored without it is out of reach then.
            if let Script::Read { domain, .. } = &script {
                accounts
                    .with_reading(|reading| reading.add_page(domain, Page::unreadable(&origin)));
            }
            Ok(())
        };
        match result {
            Ok(()) => self.take_steps(profile),
            Err(Failed) => self.finish_exchange(profile, false),
        }
    }
}

fn use_cookies(profile: &Profile, purpose: CookieUse, all: &[Value]) -> Attempt {
    let accounts = &profile.accounts;
    let mut places = accounts.places.borrow_mut();
    let mut exchange = accounts.exchange.borrow_mut();
    let exchange = exchange.as_mut().ok_or(Failed)?;
    let steps = match (&mut exchange.task, purpose) {
        (Task::Read(reading), _) => {
            reading.add_cookies(all);
            let is_complete = reading.extent == Extent::Everything;
            visits(&places, &reading.domains, is_complete)
        }
        (Task::Replace { kept }, CookieUse::Check) => {
            if all
                .iter()
                .any(|cookie| !kept.contains(&cookies::domain(cookie)))
            {
                return Err(Failed);
            }
            let steps = checks(&places, kept);
            places.retain(|place| kept.contains(&place.domain));
            steps
        }
        (Task::Replace { kept }, _) => removals(&places, all, kept),
    };
    exchange.insert(steps);
    Ok(())
}

fn use_result(profile: &Profile, origin: &str, script: &Script, result: &Value) -> Attempt {
    let is_right = match script {
        Script::Read { domain, .. } => {
            let page: Option<Page> = result
                .as_str()
                .and_then(|page| serde_json::from_str(page).ok());
            let page = page.ok_or(Failed)?;
            profile
                .accounts
                .with_reading(|reading| reading.add_page(domain, page));
            true
        }
        Script::IsEmpty => *result == 0,
        Script::Write(_) => *result == origin,
    };
    is_right.then_some(()).ok_or(Failed)
}

impl super::Accounts {
    fn wait_for(&self, answer: Answer) {
        if let Some(exchange) = self.exchange.borrow_mut().as_mut() {
            exchange.waits_for = Some(answer);
        }
    }

    /// Returns what the exchange waited for if that is right.
    fn stop_waiting(&self, is_right: impl FnOnce(&Answer) -> bool) -> Option<Answer> {
        let mut exchange = self.exchange.borrow_mut();
        exchange
            .as_mut()?
            .waits_for
            .take_if(|answer| is_right(answer))
    }

    /// The answer arrives later than this returns.
    fn send(&self, method: &str, parameters: &Value, subject: Subject) -> Attempt {
        let id = self.ask(method, parameters).ok_or(Failed)?;
        self.wait_for(Answer::Message { id, subject });
        Ok(())
    }

    fn with_reading(&self, action: impl FnOnce(&mut super::exchange::Reading)) {
        if let Some(exchange) = self.exchange.borrow_mut().as_mut()
            && let Task::Read(reading) = &mut exchange.task
        {
            action(reading);
        }
    }
}
