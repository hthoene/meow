//! Tells when a page that nobody sees yet has drawn its content.
//!
//! A window that appears earlier is empty at first.

use cef::{
    CefString, Frame, ImplFrame, ImplListValue, ImplProcessMessage, ImplV8Context, ImplV8Handler,
    ImplV8Value, ProcessId, ProcessMessage, V8Context, V8Handler, V8Value, WrapV8Handler,
    process_message_create, rc::Rc, v8_context_get_current_context, v8_value_create_function,
    wrap_v8_handler,
};

const QUESTION: &str = "draw";
const ANSWER: &str = "drawn";
/// What follows the callback of a frame runs after that is drawn. Chromium sometimes lets pages that nobody
/// sees wait a second for a frame, which would be worse than an empty window.
const WAIT: &str = r"
((report) => {
  const limit = setTimeout(report, 50);
  requestAnimationFrame(() => {
    setTimeout(() => {
      clearTimeout(limit);
      report();
    });
  });
})";

/// Asks a page to answer with this number once it has drawn what it contains now.
pub(crate) fn ask(frame: &Frame, number: i32) {
    send(frame, ProcessId::RENDERER, QUESTION, number);
}

/// The number of the question, if this is an answer.
pub(crate) fn answered(message: Option<&ProcessMessage>) -> Option<i32> {
    number(message, ANSWER)
}

/// Answers in the process that shows the page. Returns whether that was the question.
pub(crate) fn answer(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> bool {
    let (Some(frame), Some(number)) = (frame, number(message, QUESTION)) else {
        return false;
    };
    let context = frame.v8_context().filter(|context| context.enter() != 0);
    let is_waiting = context.is_some_and(|context| {
        let is_waiting = wait(&context, number);
        context.exit();
        is_waiting
    });
    if !is_waiting {
        send(frame, ProcessId::BROWSER, ANSWER, number);
    }
    true
}

fn wait(context: &V8Context, number: i32) -> bool {
    let mut wait = None;
    context.eval(
        Some(&CefString::from(WAIT)),
        None,
        0,
        Some(&mut wait),
        Some(&mut None),
    );
    let report = v8_value_create_function(
        Some(&CefString::from("report")),
        Some(&mut Report::new(number)),
    );
    wait.and_then(|wait| wait.execute_function(None, Some(&[report])))
        .is_some()
}

fn send(frame: &Frame, to: ProcessId, name: &str, number: i32) {
    let mut message = process_message_create(Some(&CefString::from(name)));
    if let Some(list) = message.as_ref().and_then(ImplProcessMessage::argument_list) {
        list.set_int(0, number);
    }
    frame.send_process_message(to, message.as_mut());
}

fn number(message: Option<&ProcessMessage>, expected: &str) -> Option<i32> {
    let message = message?;
    let name = CefString::from(&message.name()).to_string();
    (name == expected).then(|| message.argument_list().map(|list| list.int(0)))?
}

wrap_v8_handler! {
    struct Report {
        number: i32,
    }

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
                send(&frame, ProcessId::BROWSER, ANSWER, self.number);
            }
            1
        }
    }
}
