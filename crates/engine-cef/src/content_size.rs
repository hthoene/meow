//! How large the content of a menu is.
//!
//! Chromium can fit a window to its page itself, but rounds down several times on the way. With a fraction of
//! a pixel, which most scalings of a screen lead to, the last line of the page is outside the window then. The
//! page therefore tells the exact size, the window gets the next larger one, and the page learns how large
//! the window is in pixels.

use cef::{
    CefString, Frame, ImplDisplay, ImplFrame, ImplListValue, ImplProcessMessage, ImplV8Context,
    ImplV8Handler, ImplV8Value, ImplWindow, ProcessId, ProcessMessage, Rect, Size, V8Context,
    V8Handler, V8Value, WrapV8Handler, display_convert_screen_rect_to_pixels,
    process_message_create, rc::Rc, v8_context_get_current_context, v8_value_create_function,
    wrap_v8_handler,
};

use crate::{tab, window::BrowserWindow};

const QUESTION: &str = "measure";
const ANSWER: &str = "measured";

/// Nobody sees the page at first, and Chromium does not draw such pages. Changes are therefore measured
/// without waiting for a frame.
const WATCH: &str = r"
((report) => {
  let known;
  const measure = () => {
    const { width, height } = document.body.getBoundingClientRect();
    const size = `${width} ${height}`;
    if (size === known) return;
    known = size;
    report(width, height);
  };
  const start = () => {
    const root = document.documentElement;
    new MutationObserver(measure).observe(root, {
      attributes: true,
      characterData: true,
      childList: true,
      subtree: true,
    });
    new ResizeObserver(measure).observe(document.body);
    document.fonts.ready.then(measure);
  };
  if (document.body) start();
  else addEventListener('DOMContentLoaded', start);
})";

/// The content scrolls if it needs more than the space on the screen.
const TELL: &str = r"
((width, height, space) => {
  const { style } = document.documentElement;
  style.setProperty('--window-width', `${width / devicePixelRatio}px`);
  style.setProperty('--window-height', `${height / devicePixelRatio}px`);
  style.setProperty('--window-space', `${space}px`);
})";

/// Chromium lays out in steps of 1/64 pixel, so a whole number can be a bit larger.
const TOLERANCE: f64 = 0.05;

/// In units of the interface.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ContentSize {
    width: f64,
    height: f64,
}

impl ContentSize {
    /// The smallest window for all of it.
    pub(crate) fn window(self, min: &Size, max: &Size) -> Size {
        Size {
            width: whole(self.width).clamp(min.width, max.width),
            height: whole(self.height).clamp(min.height, max.height),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the result is limited to the size of a menu"
)]
fn whole(length: f64) -> i32 {
    (length - TOLERANCE).ceil() as i32
}

/// Asks a page to tell its size now and whenever it changes.
pub(crate) fn watch(frame: &Frame) {
    let mut message = process_message_create(Some(&CefString::from(QUESTION)));
    frame.send_process_message(ProcessId::RENDERER, message.as_mut());
}

/// How many pixels a window gets that belongs to this one. Windows also rounds the place, which can add one.
pub(crate) fn pixels(owner: &BrowserWindow, bounds: &Rect) -> Option<(i32, i32)> {
    if cfg!(target_os = "windows") {
        let pixels = display_convert_screen_rect_to_pixels(Some(bounds));
        return Some((pixels.width, pixels.height));
    }
    let scale = f64::from(owner.native()?.display()?.device_scale_factor());
    let pixels = |length| tab::pixels((f64::from(length) * scale).ceil());
    Some((pixels(bounds.width), pixels(bounds.height)))
}

/// Tells the page how many pixels its window has, and how high it can be.
pub(crate) fn tell(frame: &Frame, (width, height): (i32, i32), space: i32) {
    let code = format!("{TELL}({width}, {height}, {space})");
    frame.execute_java_script(Some(&CefString::from(code.as_str())), None, 0);
}

/// The size, if this is an answer.
pub(crate) fn measured(message: Option<&ProcessMessage>) -> Option<ContentSize> {
    let list = message
        .filter(|message| has_name(message, ANSWER))?
        .argument_list()?;
    Some(ContentSize {
        width: list.double(0),
        height: list.double(1),
    })
}

/// Starts to measure in the process that shows the page. Returns whether that was the question.
pub(crate) fn answer(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> bool {
    let Some(frame) = frame.filter(|_| message.is_some_and(|message| has_name(message, QUESTION)))
    else {
        return false;
    };
    if let Some(context) = frame.v8_context().filter(|context| context.enter() != 0) {
        start(&context);
        context.exit();
    }
    true
}

fn has_name(message: &ProcessMessage, name: &str) -> bool {
    CefString::from(&message.name()).to_string() == name
}

fn start(context: &V8Context) {
    let mut watch = None;
    context.eval(
        Some(&CefString::from(WATCH)),
        None,
        0,
        Some(&mut watch),
        Some(&mut None),
    );
    let report =
        v8_value_create_function(Some(&CefString::from("report")), Some(&mut Report::new()));
    if let Some(watch) = watch {
        watch.execute_function(None, Some(&[report]));
    }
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
            let mut message = process_message_create(Some(&CefString::from(ANSWER)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            if let (Some(frame), Some(list)) = (frame, list) {
                for (index, value) in arguments.into_iter().flatten().flatten().enumerate() {
                    list.set_double(index, value.double_value());
                }
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

#[cfg(test)]
mod tests;
