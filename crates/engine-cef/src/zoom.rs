//! The size of pages.
//!
//! CEF does not tell when it changes, which happens with keys, the mouse wheel or an extension, and for all
//! tabs of a website at once. The page notices it, because its window has another resolution then. The main
//! process looks up the size after that, and whenever another page or tab appears.

use cef::{
    Browser, CefString, ImplBrowser, ImplBrowserHost, ImplFrame, ImplProcessMessage, ImplV8Context,
    ImplV8Handler, ImplV8Value, ProcessId, ProcessMessage, V8Context, V8Handler, V8Value,
    WrapV8Handler, ZoomCommand, process_message_create, rc::Rc, v8_context_get_current_context,
    v8_value_create_function, wrap_v8_handler,
};
use meow_core::{TabChange, TabEvent, TabId, Zoom, ZoomStep};

use crate::state::State;

const MESSAGE: &str = "zoomed";

/// Moving the window to another screen can have the same effect, which does no harm.
const WATCH: &str = r"
((report) => {
  let known = devicePixelRatio;
  addEventListener('resize', () => {
    if (devicePixelRatio === known) return;
    known = devicePixelRatio;
    report();
  });
})";

/// Every step of Chromium's scale makes a page larger by this factor.
const FACTOR: f64 = 1.2;
/// The limits of Chromium in percent.
const SMALLEST: u32 = 25;
const LARGEST: u32 = 500;

/// Starts to watch a new document, in the process that shows it.
pub(crate) fn watch(context: &V8Context) {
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
            _arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            if let Some(frame) = frame {
                let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// Whether a page tells that its size may have changed.
pub(crate) fn is_change(message: Option<&ProcessMessage>) -> bool {
    message.is_some_and(|message| CefString::from(&message.name()).to_string() == MESSAGE)
}

/// Returns none for a browser that is about to end.
fn describe(browser: &Browser) -> Option<Zoom> {
    let host = browser.host()?;
    let percent = percent(host.zoom_level());
    Some(Zoom {
        percent,
        changed: percent != self::percent(host.default_zoom_level()),
        // `can_zoom` ends the browser for a window that a page just opened.
        can_enlarge: percent < LARGEST,
        can_shrink: percent > SMALLEST,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Chromium allows 25 to 500 percent"
)]
fn percent(level: f64) -> u32 {
    (FACTOR.powf(level) * 100.0).round() as u32
}

/// How much larger than usual a page is.
pub(crate) fn factor(browser: &Browser) -> f64 {
    let level = browser.host().map_or(0.0, |host| host.zoom_level());
    FACTOR.powf(level)
}

impl State {
    pub(crate) fn report_zoom(&self, tab: TabId) {
        let zoom = self.tab_browser(tab).and_then(|browser| describe(&browser));
        if let Some(zoom) = zoom {
            self.emit_for_tab(tab, TabEvent::Changed(TabChange::Zoom(zoom)));
        }
    }

    pub(crate) fn zoom(&self, tab: TabId, step: ZoomStep) {
        self.with_browser(tab, |browser| change(browser, step));
    }
}

fn change(browser: &Browser, step: ZoomStep) {
    let command = match step {
        ZoomStep::Enlarge => ZoomCommand::IN,
        ZoomStep::Shrink => ZoomCommand::OUT,
        ZoomStep::Reset => ZoomCommand::RESET,
    };
    if let Some(host) = browser.host() {
        host.zoom(command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_become_the_percentages_of_chromium() {
        assert_eq!(percent(0.0), 100);
        for expected in [SMALLEST, 67, 110, 125, LARGEST] {
            let level = (f64::from(expected) / 100.0).log(FACTOR);
            assert_eq!(percent(level), expected);
        }
    }
}
