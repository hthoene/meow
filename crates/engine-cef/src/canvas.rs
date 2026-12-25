//! The colour behind pages that have no background of their own.
//!
//! CEF makes the pages in complete Chrome browsers transparent, regardless of the background colour
//! in its settings, and nothing but the colour of the theme is behind them. Black text on a dark
//! theme would be the result. The view behind the page therefore gets the colour that Chrome gives
//! such pages, which depends on the colour scheme they use. Only the page itself knows that one.
//!
//! Everything else in the windows gets the colour of Meow's own pages. It is visible until a page has drawn
//! for the first time, and in new tabs.

use cef::{
    CefString, ColorVariant, Frame, ImplFrame, ImplListValue, ImplProcessMessage,
    ImplRequestContext, ImplV8Context, ImplV8Handler, ImplV8Value, ImplView, ImplWindow, ProcessId,
    ProcessMessage, V8Context, V8Handler, V8Value, View, Window, WrapV8Handler,
    process_message_create, rc::Rc, sys::cef_color_id_t, v8_context_get_current_context,
    v8_value_create_function, wrap_v8_handler,
};
use meow_core::{Backdrop, TabId};

use crate::{profile::Profile, state::State, window::BrowserWindow};

const MESSAGE: &str = "canvas";

/// Reports the colour or else the colour scheme before the page appears for the first time, and whenever it
/// changes. The empty page of a new tab has none, so that it keeps the colour of the theme.
const WATCH: &str = r#"
((report) => {
  const prefersDark = matchMedia('(prefers-color-scheme: dark)');
  // This page and the next one appear on the colour behind them for a moment, so it is that of the page.
  const paintedColor = (root) => {
    for (const element of [root, document.body]) {
      const color = element && getComputedStyle(element).backgroundColor;
      const channels = color && /^rgb\((\d+), (\d+), (\d+)\)$/.exec(color);
      if (channels) return channels.slice(1).map((channel) => (+channel).toString(16).padStart(2, '0')).join('');
    }
  };
  const usesDarkScheme = (root) => {
    let schemes = getComputedStyle(root).colorScheme;
    if (schemes === 'normal') {
      schemes = document.querySelector('meta[name="color-scheme" i]')?.content ?? '';
    }
    const names = schemes.toLowerCase().split(/\s+/);
    return names.includes('dark') && (prefersDark.matches || !names.includes('light'));
  };
  let known;
  let isObserved = false;
  const update = () => {
    const root = document.documentElement;
    if (!root || document.prerendering) return;
    if (!document.body && document.readyState === 'loading') {
      // Its colours are not known yet, and nothing of it is visible.
      updateSoon();
      return;
    }
    if (!isObserved) {
      isObserved = true;
      new MutationObserver(updateSoon).observe(root, { attributes: true });
    }
    let scheme = '';
    if (location.href !== 'about:blank' || document.body?.hasChildNodes()) {
      scheme = paintedColor(root) ?? (usesDarkScheme(root) ? 'dark' : 'light');
    }
    if (scheme !== known) report((known = scheme));
  };
  const updateSoon = () => requestAnimationFrame(update);
  updateSoon();
  prefersDark.addEventListener('change', update);
  document.addEventListener('DOMContentLoaded', update);
  document.addEventListener('prerenderingchange', update);
  addEventListener('pageshow', () => {
    known = undefined;
    update();
  });
  if (location.href === 'about:blank') {
    new MutationObserver(updateSoon).observe(document, { childList: true, subtree: true });
  }
})"#;

/// What a page is painted on.
#[derive(Clone, Copy, Default)]
pub(crate) enum Canvas {
    /// The colour of the theme.
    #[default]
    Theme,
    Light,
    Dark,
    /// The one of the page, as `0xrrggbb`.
    Page(u32),
}

impl Canvas {
    fn from_name(name: &str) -> Self {
        match name {
            "light" => Self::Light,
            "dark" => Self::Dark,
            "" => Self::Theme,
            color => u32::from_str_radix(color, 16).map_or(Self::Theme, Self::Page),
        }
    }

    /// The colours of Chromium.
    const fn color(self) -> Option<u32> {
        match self {
            Self::Theme => None,
            Self::Light => Some(0xffff_ffff),
            Self::Dark => Some(0xff12_1212),
            Self::Page(color) => Some(opaque(color)),
        }
    }
}

/// Starts to report the colour scheme of a new document, in the process that shows it.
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
            arguments: Option<&[Option<V8Value>]>,
            _result: Option<&mut Option<V8Value>>,
            _exception: Option<&mut CefString>,
        ) -> i32 {
            let scheme = arguments
                .and_then(|arguments| arguments.first()?.as_ref())
                .map(|scheme| CefString::from(&scheme.string_value()));
            let frame = v8_context_get_current_context().and_then(|context| context.frame());
            let mut message = process_message_create(Some(&CefString::from(MESSAGE)));
            let list = message.as_ref().and_then(ImplProcessMessage::argument_list);
            if let (Some(scheme), Some(frame), Some(list)) = (scheme, frame, list) {
                list.set_string(0, Some(&scheme));
                frame.send_process_message(ProcessId::BROWSER, message.as_mut());
            }
            1
        }
    }
}

/// The content of a message, if it is about this.
pub(crate) fn received(frame: Option<&Frame>, message: Option<&ProcessMessage>) -> Option<Canvas> {
    let message = message.filter(|_| frame.is_some_and(|frame| frame.is_main() != 0))?;
    let name = CefString::from(&message.name()).to_string();
    let scheme = (name == MESSAGE).then(|| message.argument_list())??;
    let scheme = CefString::from(&scheme.string(0)).to_string();
    Some(Canvas::from_name(&scheme))
}

/// Gives a window its colour. Chrome has another one, to which CEF returns with every change of the theme.
pub(crate) fn color_window(owner: &BrowserWindow, window: &Window) {
    if let Some(backdrop) = owner.profile.backdrop.get() {
        let color = opaque(backdrop.color);
        window.set_theme_color(cef_color_id_t::CEF_ColorPrimaryBackground as i32, color);
    }
}

/// The system must not fill the window with another colour first.
pub(crate) fn show_window(window: &Window) {
    #[cfg(target_os = "linux")]
    crate::unfilled::leave_unfilled(window);
    window.show();
}

/// The same for a window that lies above the page. Chromium then puts it right above the window that appeared
/// last with the same parent. That can be a tab which is in another window of Meow by now, behind the page of
/// this one. A window without the focus even stays where it was before.
pub(crate) fn show_above_page(window: &Window) {
    show_window(window);
    if std::env::var_os("MEOW_TRY_OLD").is_none() { window.bring_to_top(); }
}

/// The same for a new window, or if only the colour of Meow has changed.
pub(crate) fn recolor_window(owner: &BrowserWindow, window: &Window) {
    color_window(owner, window);
    window.theme_changed();
}

pub(crate) const fn opaque(color: u32) -> u32 {
    0xff00_0000 | color
}

impl State {
    pub(crate) fn set_backdrop(&self, profile: &Profile, backdrop: Backdrop) {
        let previous = profile.backdrop.replace(Some(backdrop));
        if previous == Some(backdrop) {
            return;
        }
        if previous.is_none_or(|previous| previous.is_dark != backdrop.is_dark) {
            let variant = if backdrop.is_dark {
                ColorVariant::DARK
            } else {
                ColorVariant::LIGHT
            };
            profile.context().set_chrome_color_scheme(variant, 0);
        }
        for owner in &self.windows_of(profile.id) {
            for window in self.native_windows(owner) {
                recolor_window(owner, &window);
            }
        }
    }

    pub(crate) fn set_canvas(&self, id: TabId, canvas: Canvas) {
        let (view, window) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) else {
                return;
            };
            tab.canvas = canvas;
            (tab.view.clone(), tab.window.clone())
        };
        // A window always has the one of the theme.
        let theme = || window.map(|window| window.background_color());
        if let Some(color) = canvas.color().or_else(theme) {
            view.set_background_color(color);
        }
    }

    /// CEF resets the colour of a view together with its theme.
    pub(crate) fn restore_canvas(&self, view: &View) {
        let known: Vec<_> = {
            let tabs = self.tabs.borrow();
            let known = tabs
                .iter()
                .filter_map(|tab| Some((tab.view.clone(), tab.canvas.color()?)));
            known.collect()
        };
        let is_same = |known: &View| known.is_same(Some(&mut view.clone())) != 0;
        let mut known = known.into_iter();
        if let Some((_, color)) = known.find(|(known, _)| is_same(&View::from(known))) {
            view.set_background_color(color);
        }
    }
}
