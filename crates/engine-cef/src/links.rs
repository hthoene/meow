//! Links that open somewhere else than in their own tab.

use cef::{CefString, Frame, ImplFrame};
use meow_core::{TabId, host_of, is_third_party};

use crate::{interface, state};

/// Whether a link that the user clicked opens another tab, although the page did not ask for one.
pub(crate) fn leaves(tab: TabId, frame: &Frame, address: &str) -> bool {
    if !interface::is_website(address) {
        return false;
    }
    let page = CefString::from(&frame.url()).to_string();
    let leaves = state::with(|state| {
        let app = state
            .window_of(tab)
            .and_then(|window| Some(window.app()?.address.clone()));
        app.is_some_and(|app| leaves_app(&app, &page, address))
            || state.leaves_account(tab, &page, address)
    });
    leaves == Some(true)
}

/// Whether it leads from the website of an app to another one. That opens in a window with tabs.
/// Other pages, for example of a login, may lead on.
fn leaves_app(app: &str, page: &str, address: &str) -> bool {
    let is_foreign = |address: &str| is_third_party(host_of(address), host_of(app));
    is_foreign(address) && !is_foreign(page)
}
