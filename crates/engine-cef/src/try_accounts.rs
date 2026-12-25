//! Trial only, never part of the product: a second storage for websites in one profile.
#[cfg_attr(target_os = "linux", path = "try_accounts/linux.rs")]
#[cfg_attr(target_os = "windows", path = "try_accounts/windows.rs")]
#[cfg_attr(target_os = "macos", path = "try_accounts/macos.rs")]
mod hide;

use std::{cell::RefCell, io::Write as _};

use cef::{
    Browser, CompletionCallback, ImplBrowser, ImplBrowserHost, ImplCompletionCallback,
    ImplRequestContext, RequestContext, WrapCompletionCallback, rc::Rc as _,
    wrap_completion_callback,
};

wrap_completion_callback! {
    struct Cut;

    impl CompletionCallback {
        fn on_complete(&self) {
            say("cut");
        }
    }
}

/// The window of Chrome keeps the storage alive, so it closes last.
struct Side {
    context: Option<RequestContext>,
    anchor: Browser,
}

impl Drop for Side {
    fn drop(&mut self) {
        self.context = None;
        if let Some(host) = self.anchor.host() {
            host.close_browser(1);
        }
    }
}

thread_local! {
    static SIDE: RefCell<Option<Side>> = const { RefCell::new(None) };
}

pub(crate) fn is_on() -> bool {
    std::env::var_os("MEOW_TRY_ACCOUNTS").is_some()
}

fn say(text: &str) {
    let _ = writeln!(std::io::stderr(), "TRY {text}");
}

/// `#acct=side` opens a tab in the second storage. `#acct-end` gives it up.
pub(crate) fn context_for(address: &str) -> Option<RequestContext> {
    if !is_on() {
        return None;
    }
    if address.contains("#acct-end") {
        end();
    } else if address.contains("#acct-cut") {
        SIDE.with_borrow(|side| {
            if let Some(context) = side.as_ref().and_then(|side| side.context.as_ref()) {
                context.close_all_connections(Some(&mut Cut::new()));
            }
        });
    } else if address.contains("#acct=side") {
        let context = SIDE.with_borrow(|side| side.as_ref()?.context.clone());
        say(&format!("tab {}", context.is_some()));
        return context;
    }
    None
}

pub(crate) fn end() {
    let side = SIDE.take();
    say(&format!("end {}", side.is_some()));
}

/// Chrome shows its new window only after this.
pub(crate) fn note(browser: &Browser, is_known: bool) {
    if !is_on() || is_known || SIDE.with_borrow(Option::is_some) {
        return;
    }
    let Some(host) = browser.host() else { return };
    let how = std::env::var("MEOW_TRY_HIDE").unwrap_or_default();
    hide::hide(host.window_handle(), &how);
    let context = host.request_context();
    say(&format!(
        "second storage {} hidden {how}",
        context.is_some()
    ));
    SIDE.set(Some(Side {
        context,
        anchor: browser.clone(),
    }));
}

/// Something else than Meow closed the window, for example an extension.
pub(crate) fn closed(browser: &Browser) {
    let is_anchor = SIDE.with_borrow(|side| {
        side.as_ref()
            .is_some_and(|side| side.anchor.identifier() == browser.identifier())
    });
    if is_anchor {
        say("window of the second storage is gone");
        drop(SIDE.take());
    }
}
