//! Finds out whether the user started to fill something in on a page, or whether it is in use otherwise.
//!
//! The process that shows the page watches for input and keeps what it learns to itself until the main
//! process asks. A page that does not answer counts as one in use.

use std::{cell::RefCell, collections::HashMap};

use cef::{
    CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage, ImplV8Context, ImplV8Handler,
    ImplV8Value, ProcessId, ProcessMessage, V8Context, V8Handler, V8Value, WrapV8Handler,
    process_message_create, rc::Rc, v8_context_get_current_context, v8_value_create_bool,
    v8_value_create_function, wrap_v8_handler,
};

const QUESTION: &str = "is-used";
const ANSWER: &str = "used";
const SENT_FORM: &str = "sent-form";

/// Gets a function to call when a form opens a tab. Returns a function that tells whether the document has input,
/// or, before the page is left, also whether it plays something or wants to ask. Terms to search for
/// do not count, nor does what a form has sent and the page took out of its fields.
const WATCH: &str = r"
((reportSent) => {
  const SEARCH = '[type=search], [role=searchbox], [enterkeyhint=search], [inputmode=search], ' +
    '[name=q], [name=query], [name=search]';
  const CHOICES = ['checkbox', 'radio', 'range', 'color', 'file', 'select-one', 'select-multiple'];
  const edits = new Map();
  const known = new WeakMap();
  const isFilled = (element) => {
    if (CHOICES.includes(element.type)) return true;
    if (typeof element.value === 'string') return element.value.trim() !== '';
    // Of a closed part of the page, only its outside is visible.
    return !element.isContentEditable || element.innerText.trim() !== '';
  };
  addEventListener('input', (event) => {
    if (!event.isTrusted) return;
    const [element] = event.composedPath();
    if (!element?.closest || element.closest(SEARCH) || element.closest('[role=search], search')) {
      return;
    }
    if (!known.has(element)) known.set(element, new WeakRef(element));
    edits.set(known.get(element), { isFilled: isFilled(element), isSent: false });
  }, true);
  addEventListener('submit', (event) => {
    for (const [reference, edit] of edits) {
      const element = reference.deref();
      if (!element || element.form === event.target || event.target.contains(element)) {
        edit.isSent = true;
      }
    }
    const target = event.submitter?.formTarget || event.target.target;
    if (target && target !== '_self') reportSent();
  }, true);
  const hasInput = () => {
    for (const [reference, edit] of edits) {
      const element = reference.deref();
      if (element?.isConnected ? isFilled(element) : edit.isFilled && !edit.isSent) return true;
    }
    return false;
  };
  // Sound without an element is only found in the main frame, so a frame that was used may have some.
  let isTouched = false;
  if (window !== top) {
    const touch = (event) => {
      const isShortcut = event.ctrlKey || event.metaKey || event.altKey;
      isTouched ||= event.isTrusted && !isShortcut;
    };
    for (const type of ['pointerdown', 'keydown']) addEventListener(type, touch, true);
  }
  const plays = () => {
    const media = [...document.querySelectorAll('audio, video')];
    const isPlaying = (element) =>
      !element.paused && !element.ended && (element.srcObject || (!element.muted && element.volume));
    return media.some(isPlaying) || (isTouched && media.length === 0);
  };
  // Chromium lets a page ask before it is left only once the user did something there.
  const asksBeforeLeaving = () => {
    if (!navigator.userActivation.hasBeenActive) return false;
    const leave = document.createEvent('BeforeUnloadEvent');
    leave.initEvent('beforeunload', false, true);
    return !dispatchEvent(leave) || leave.returnValue !== '';
  };
  return (isLeaving) => hasInput() || (isLeaving && (plays() || asksBeforeLeaving()));
})";
/// For documents that nobody watched: whether there is anything to fill in.
const HAS_FIELDS: &str = "document.querySelector('input:not([type=hidden]), textarea, select, [contenteditable]') !== null";

thread_local! {
    /// The functions of the documents in this process, by the identifiers of their frames.
    static WATCHED: RefCell<HashMap<String, (V8Context, V8Value)>> = RefCell::default();
}

pub(crate) fn identifier(frame: &Frame) -> String {
    CefString::from(&frame.identifier()).to_string()
}

fn run(context: &V8Context, script: &str) -> Option<V8Value> {
    let mut result = None;
    let script = CefString::from(script);
    context.eval(Some(&script), None, 0, Some(&mut result), Some(&mut None));
    result
}

/// Starts to watch a new document, in the process that shows it.
pub(crate) fn watch(frame: &Frame, context: &V8Context) {
    let mut report = v8_value_create_function(
        Some(&CefString::from("report")),
        Some(&mut ReportSent::new()),
    );
    let watch = run(context, WATCH);
    let is_used = watch.and_then(|watch| watch.execute_function(None, Some(&[report.take()])));
    if let Some(is_used) = is_used {
        let watched = (context.clone(), is_used);
        let former = WATCHED.with_borrow_mut(|known| known.insert(identifier(frame), watched));
        drop(former);
    }
}

wrap_v8_handler! {
    struct ReportSent;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            _arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            if let Some(frame) = frame {
                let mut message = process_message_create(Some(&CefString::from(SENT_FORM)));
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// Whether a page tells that a form opens a tab.
pub(crate) fn is_sent_form(message: Option<&ProcessMessage>) -> bool {
    message.is_some_and(|message| CefString::from(&message.name()).to_string() == SENT_FORM)
}

/// The document is gone. Another one may already have taken its place.
pub(crate) fn forget(frame: &Frame, context: &mut V8Context) {
    let identifier = identifier(frame);
    let former = WATCHED.with_borrow_mut(|known| {
        let (watched, _) = known.get(&identifier)?;
        (watched.is_same(Some(context)) != 0).then(|| known.remove(&identifier))
    });
    drop(former);
}

fn is_used(frame: &Frame, is_leaving: bool) -> bool {
    let watched = WATCHED.with_borrow(|known| known.get(&identifier(frame)).cloned());
    let answer = match watched {
        Some((mut context, is_used)) => {
            let is_leaving = v8_value_create_bool(is_leaving.into());
            is_used.execute_function_with_context(Some(&mut context), None, Some(&[is_leaving]))
        }
        None => frame.v8_context().and_then(|context| {
            let entered = context.enter() != 0;
            let answer = entered.then(|| run(&context, HAS_FIELDS)).flatten();
            if entered {
                context.exit();
            }
            answer
        }),
    };
    answer.is_none_or(|answer| answer.is_bool() == 0 || answer.bool_value() != 0)
}

/// A question and its answer have the same form: a number and what is asked or found.
fn message(name: &str, number: i32, value: bool) -> Option<ProcessMessage> {
    let message = process_message_create(Some(&CefString::from(name)))?;
    let list = message.argument_list()?;
    list.set_int(0, number);
    list.set_bool(1, value.into());
    Some(message)
}

/// Asks the document in a frame whether it has input or, if the page is about to be left, plays something
/// or wants to ask. The answer comes with the same number.
pub(crate) fn ask(frame: &Frame, number: i32, is_leaving: bool) {
    let mut question = message(QUESTION, number, is_leaving);
    frame.send_process_message(ProcessId::RENDERER, question.as_mut());
}

/// Answers a question in the process that shows the page. Returns whether it was one.
pub(crate) fn answer(frame: Option<&Frame>, question: Option<&ProcessMessage>) -> bool {
    let (Some(frame), Some((number, is_leaving))) = (frame, content(question, QUESTION)) else {
        return false;
    };
    let mut answer = message(ANSWER, number, is_used(frame, is_leaving));
    frame.send_process_message(ProcessId::BROWSER, answer.as_mut());
    true
}

/// The number of the question and whether the document is in use, if a message is an answer.
pub(crate) fn received(message: Option<&ProcessMessage>) -> Option<(i32, bool)> {
    content(message, ANSWER)
}

fn content(message: Option<&ProcessMessage>, expected: &str) -> Option<(i32, bool)> {
    let message = message?;
    let name = CefString::from(&message.name()).to_string();
    let list = (name == expected).then(|| message.argument_list())??;
    Some((list.int(0), list.bool(1) != 0))
}
