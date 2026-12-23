//! Notices when messages have reached the pages of modules.
//!
//! What is sent to a page that is busy waits in this process. An add-on whose page never has time could fill
//! the memory that way, so every message counts for its add-on until the page has taken it.

use std::{collections::HashMap, sync::Arc};

use cef::{
    CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage, ProcessId, ProcessMessage,
    process_message_create,
};
use meow_core::Kept;

const SENT: &str = "sent";
const TAKEN: &str = "taken";

#[derive(Default)]
pub(crate) struct Deliveries {
    last: i32,
    waiting: HashMap<i32, Delivery>,
}

struct Delivery {
    /// Identifier of the browser that shows the page.
    browser: i32,
    _kept: Arc<Kept>,
}

impl Deliveries {
    /// Remembers a message to the page in this browser. Returns the number to [`ask`] with.
    pub(crate) fn add(&mut self, browser: i32, kept: Arc<Kept>) -> i32 {
        self.last = self.last.wrapping_add(1);
        let delivery = Delivery {
            browser,
            _kept: kept,
        };
        self.waiting.insert(self.last, delivery);
        self.last
    }

    pub(crate) fn finish(&mut self, browser: i32, number: i32) {
        let delivery = self.waiting.get(&number);
        if delivery.is_some_and(|delivery| delivery.browser == browser) {
            self.waiting.remove(&number);
        }
    }

    /// The page is gone, and nothing waits for it any more.
    pub(crate) fn forget(&mut self, browser: i32) {
        self.waiting
            .retain(|_, delivery| delivery.browser != browser);
    }
}

/// Asks a page to confirm the message before this one. It takes everything in order.
pub(crate) fn ask(frame: &Frame, number: i32) {
    frame.send_process_message(ProcessId::RENDERER, message(SENT, number).as_mut());
}

/// Confirms a message in the process that shows the page. Returns whether it was one to confirm.
pub(crate) fn confirm(frame: Option<&Frame>, sent: Option<&ProcessMessage>) -> bool {
    let (Some(frame), Some(number)) = (frame, number(sent, SENT)) else {
        return false;
    };
    frame.send_process_message(ProcessId::BROWSER, message(TAKEN, number).as_mut());
    true
}

/// The number of a message that a page has taken, if this tells about one.
pub(crate) fn confirmed(message: Option<&ProcessMessage>) -> Option<i32> {
    number(message, TAKEN)
}

fn message(name: &str, number: i32) -> Option<ProcessMessage> {
    let message = process_message_create(Some(&CefString::from(name)))?;
    message.argument_list()?.set_int(0, number);
    Some(message)
}

fn number(message: Option<&ProcessMessage>, expected: &str) -> Option<i32> {
    let message = message?;
    let name = CefString::from(&message.name()).to_string();
    (name == expected).then(|| message.argument_list().map(|list| list.int(0)))?
}
