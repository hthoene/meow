//! Shows a document the way a module wants to, such as JSON.
//!
//! The process that shows the document asks for the view while the document is created, see
//! [`page_scheme`](crate::page_scheme). As soon as the text has arrived, it hands it to the script of the module.
//! Neither the main process nor the module ever gets the text. The main process learns that there is a view and
//! sends it what it otherwise asks Chromium for, which finds nothing in parts that are not drawn.

mod blocked;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use cef::{
    Browser, CefString, Frame, ImplBrowser, ImplFrame, ImplListValue, ImplProcessMessage,
    ImplV8Context, ImplV8Handler, ImplV8Value, ProcessId, ProcessMessage, Rect, V8Context,
    V8Handler, V8Value, WrapV8Handler, process_message_create, rc::Rc,
    v8_context_get_current_context, v8_value_create_function, v8_value_create_string,
    wrap_v8_handler,
};
use meow_core::{DocumentView, FindResult, FindStep, TabEvent, TabId};
use serde_json::{Value, json};

pub(crate) use self::blocked::{BESIDE, REPORT};

use crate::{documents::run, page_use::identifier, state::State, tab::pixels, xml_text, zoom};

const COMMAND: &str = "view-command";
const MESSAGE: &str = "view-report";

/// Gets what [`describe`] says, a function that creates the view, and one that reports to the main process.
/// Returns a function for the commands of the main process.
///
/// The text stays invisible until it is complete, but not for longer than a second, because it may never be.
const PREPARE: &str = r"
((page, create, report) => {
  const isXml = document instanceof XMLDocument;
  const root = isXml ? `:root[${page.mark}]` : ':root';
  let view = null;
  const show = () => {
    const former = isXml ? document.querySelector(`${root} > body`) : document.body;
    const source = former?.firstElementChild;
    if (source?.localName !== 'pre' || document.querySelector('parsererror')) return;
    const text = source.textContent;
    if (page.longest && text.length > page.longest) return;
    const style = new CSSStyleSheet();
    style.replaceSync(page.style);
    document.adoptedStyleSheets.push(style);
    const body = former.cloneNode(false);
    former.replaceWith(body);
    try {
      view = create({
        ...page.look,
        text,
        body,
        kind: page.kind,
        address: location.href,
        search: () => report('search'),
      });
    } finally {
      if (!view) {
        body.replaceWith(former);
        document.adoptedStyleSheets = document.adoptedStyleSheets.filter((sheet) => sheet !== style);
      }
    }
  };
  const finish = () => {
    show();
    if (view) report('shown');
  };
  const wait = () => {
    const cover = new CSSStyleSheet();
    cover.replaceSync(`${root} { background: ${page.background} } ${root} > body { display: none }`);
    document.adoptedStyleSheets.push(cover);
    const uncover = () => {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((sheet) => sheet !== cover);
    };
    const patience = setTimeout(uncover, 1000);
    document.addEventListener('DOMContentLoaded', () => {
      clearTimeout(patience);
      try {
        finish();
      } finally {
        uncover();
      }
    }, { once: true });
  };
  addEventListener('pageshow', (event) => {
    if (event.persisted && view) report('shown');
  });
  const find = (text, step) => {
    const { count, current, place } = view.find(text, step);
    const { x = 0, y = 0, width = 0, height = 0 } = place ?? {};
    report('found', count, current, x, y, width, height);
  };
  const commands = {
    'find-stay': (text) => find(text, 'stay'),
    'find-next': (text) => find(text, 'next'),
    'find-previous': (text) => find(text, 'previous'),
    'stop-finding': (kept) => view.stopFinding(kept !== ''),
    'make-room': (isNeeded) => view.makeRoom(isNeeded !== ''),
    look: (look) => {
      const { appearance, language } = JSON.parse(look);
      view.changeAppearance(appearance, language);
    },
  };
  if (document.readyState === 'complete') finish();
  else wait();
  return (name, value) => {
    if (view) commands[name](value);
  };
})";

thread_local! {
    /// The functions of the documents in this process, by the identifiers of their frames.
    static VIEWS: RefCell<HashMap<String, (V8Context, V8Value)>> = RefCell::default();
    /// The document that forbids scripts and still loads: the identifier of its frame, and its type.
    static BLOCKED: Cell<Option<(String, String)>> = Cell::default();
}

/// What [`prepare`] needs, for the way through the document.
pub(crate) fn describe(shown: &DocumentView) -> Value {
    let look: Value = serde_json::from_str(&shown.look).unwrap_or_default();
    json!({
        "script": &*shown.view.script,
        "style": &*shown.view.style,
        "longest": shown.view.longest_text,
        "look": look,
        "background": format!("#{:06x}", shown.backdrop.color),
        "mark": xml_text::MARK,
    })
}

/// Shows a new document as soon as its text is there, in the process that shows it.
pub(crate) fn prepare(frame: &Frame, context: &mut V8Context, view: V8Value) {
    let identifier = identifier(frame);
    let text = |name| {
        let value = view.value_bykey(Some(&CefString::from(name)));
        value.map_or_default(|value| CefString::from(&value.string_value()).to_string())
    };
    let is_blocked = view.value_bykey(Some(&CefString::from("isBlocked")));
    if is_blocked.is_some_and(|value| value.bool_value() != 0) {
        BLOCKED.set(Some((identifier, text("kind"))));
        return;
    }
    // Chromium can keep a document while another one is visible, and still has its view then.
    let former =
        VIEWS.with_borrow(|views| views.get(&identifier).map(|(former, _)| former.clone()));
    if former.is_some_and(|former| former.is_same(Some(context)) != 0) {
        return;
    }
    let script = text("script");
    // The document itself may not turn text into code.
    let create = run(
        context,
        &CefString::from(&*format!("((page) => {{\n{script}\n}})")),
    );
    let report =
        v8_value_create_function(Some(&CefString::from("report")), Some(&mut Report::new()));
    let command = run(context, &CefString::from(PREPARE))
        .and_then(|prepare| prepare.execute_function(None, Some(&[Some(view), create, report])));
    if let Some(command) = command.filter(|command| command.is_function() != 0) {
        let known = (context.clone(), command);
        let former = VIEWS.with_borrow_mut(|views| views.insert(identifier, known));
        drop(former);
    }
}

/// A document has loaded in the process that shows it. The main process has to help if it forbids scripts.
pub(crate) fn finish(frame: &Frame) {
    let blocked = BLOCKED.take();
    let Some((_, kind)) = blocked.filter(|(blocked, _)| *blocked == identifier(frame)) else {
        return;
    };
    let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
    if let Some(list) = message.as_ref().and_then(ImplProcessMessage::argument_list) {
        list.set_string(0, Some(&CefString::from("blocked")));
        list.set_string(1, Some(&CefString::from(&*kind)));
    }
    frame.send_process_message(ProcessId::BROWSER, message.as_mut());
}

/// The document is gone. Another one may already have taken its place.
pub(crate) fn forget(frame: &Frame, context: &mut V8Context) {
    let identifier = identifier(frame);
    let former = VIEWS.with_borrow_mut(|views| {
        let (known, _) = views.get(&identifier)?;
        (known.is_same(Some(context)) != 0).then(|| views.remove(&identifier))
    });
    drop(former);
}

/// Hands a command of the main process to the view. Returns whether it was one.
pub(crate) fn obey(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> bool {
    let (Some(frame), Some(list)) = (frame, content(message, COMMAND)) else {
        return false;
    };
    let view = VIEWS.with_borrow(|views| views.get(&identifier(frame)).cloned());
    if let Some((mut context, command)) = view {
        let text = |index| v8_value_create_string(Some(&CefString::from(&list.string(index))));
        let arguments = [text(0), text(1)];
        command.execute_function_with_context(Some(&mut context), None, Some(&arguments));
    }
    true
}

wrap_v8_handler! {
    struct Report;

    impl V8Handler {
        fn execute(
            &self,
            _name: Option<&CefString>,
            _object: Option<&mut V8Value>,
            arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            if let (Some(frame), Some(list)) = (frame, list) {
                for (index, value) in (0..).zip(arguments.unwrap_or_default().iter().flatten()) {
                    if value.is_string() != 0 {
                        list.set_string(index, Some(&CefString::from(&value.string_value())));
                    } else {
                        list.set_double(index, value.double_value());
                    }
                }
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// How the main process reaches the view of a document.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    /// It runs among the scripts of the document.
    Inside,
    /// It runs beside a document that forbids scripts, see [`blocked`].
    Beside,
}

/// What a view tells the main process.
pub(crate) enum ViewReport {
    /// A document of this type forbids scripts.
    Blocked(String),
    Shown(Access),
    /// The user wants to search.
    Search,
    /// The result and where the current match is, in the units of the page.
    Found(FindResult, [f64; 4]),
}

impl ViewReport {
    fn found(number: impl Fn(usize) -> f64) -> Self {
        let result = FindResult {
            count: whole(number(1)),
            current: whole(number(2)),
        };
        Self::Found(result, [3, 4, 5, 6].map(number))
    }
}

/// The report, if a message is one. A hijacked page could send it as well, but would only change its own search.
pub(crate) fn received(message: Option<&ProcessMessage>) -> Option<ViewReport> {
    let list = content(message, MESSAGE)?;
    let text = |index| CefString::from(&list.string(index)).to_string();
    Some(match &*text(0) {
        "blocked" => ViewReport::Blocked(text(1)),
        "shown" => ViewReport::Shown(Access::Inside),
        "search" => ViewReport::Search,
        _ => ViewReport::found(|index| list.double(index)),
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "such a cast stops at the limits"
)]
const fn whole(value: f64) -> u32 {
    value as u32
}

fn content(message: Option<&ProcessMessage>, expected: &str) -> Option<cef::ListValue> {
    let message = message?;
    let name = CefString::from(&message.name()).to_string();
    (name == expected).then(|| message.argument_list())?
}

impl State {
    /// Returns whether a view shows the page of the tab, which then does what the engine would do otherwise.
    pub(crate) fn command_view(&self, tab: TabId, name: &str, value: &str) -> bool {
        match self.with_tab(tab, |tab| tab.shown_by).flatten() {
            None => return false,
            Some(Access::Beside) => self.command_beside(tab, name, value),
            Some(Access::Inside) => {
                let frame = self.tab_browser(tab).and_then(|tab| tab.main_frame());
                let mut message = process_message_create(Some(&CefString::from(COMMAND)));
                let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
                if let (Some(frame), Some(list)) = (frame, list) {
                    list.set_string(0, Some(&CefString::from(name)));
                    list.set_string(1, Some(&CefString::from(value)));
                    frame.send_process_message(ProcessId::RENDERER, message.as_mut());
                }
            }
        }
        true
    }

    pub(crate) fn receive_from_view(&self, tab: TabId, browser: &Browser, report: &ViewReport) {
        match report {
            ViewReport::Blocked(kind) => self.show_beside(tab, browser, kind),
            ViewReport::Shown(access) => {
                let is_searched = self.with_tab(tab, |tab| {
                    tab.shown_by = Some(*access);
                    tab.find_bar.is_some()
                });
                if is_searched == Some(true) {
                    self.command_view(tab, "make-room", "yes");
                }
            }
            ViewReport::Search => self.emit_for_tab(tab, TabEvent::FindRequested(FindStep::Stay)),
            ViewReport::Found(result, place) => {
                let factor = zoom::factor(browser);
                let [x, y, width, height] = place.map(|length| pixels(length * factor));
                let place = Rect {
                    x,
                    y,
                    width,
                    height,
                };
                self.show_matches(tab, *result, Some(place));
            }
        }
    }
}
