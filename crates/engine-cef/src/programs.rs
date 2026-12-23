//! Addresses that belong to other programs, for example to write a mail.

use cef::{Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame};
use meow_core::TabEvent;

use crate::{client::Role, interface, page_scheme, privacy, state};

/// What Chromium and Meow open themselves. Everything else is for other programs.
const OWN_SCHEMES: [&str; 20] = [
    "about",
    "blob",
    "chrome",
    "chrome-error",
    "chrome-extension",
    "chrome-native",
    "chrome-search",
    "chrome-untrusted",
    "data",
    "devtools",
    "file",
    "filesystem",
    "http",
    "https",
    "isolated-app",
    "javascript",
    interface::SCHEME,
    page_scheme::SCHEME,
    "uuid-in-package",
    "view-source",
];
/// Websites that open addresses with other schemes, for example mails. The user allowed each one.
const HANDLERS: &str = "custom_handlers.registered_protocol_handlers";

/// Lets the core ask the user if an address belongs to another program. Returns whether it does, and
/// nothing may load then.
pub(crate) fn ask(
    role: Role,
    browser: &Browser,
    frame: Option<&Frame>,
    address: &str,
    is_clicked: bool,
) -> bool {
    let Some(scheme) = foreign_scheme(address) else {
        return false;
    };
    let asked = state::with(|state| {
        let window = state.window_of_role(role)?;
        let tab = match role {
            Role::Tab(tab) => tab,
            _ => window.active.get()?,
        };
        if is_for_website(browser, &scheme) {
            return None;
        }
        let page = frame.map_or_default(page_of);
        let address = address.to_owned();
        state.emit_for_tab(
            tab,
            TabEvent::ProgramRequested {
                address,
                page,
                is_clicked,
            },
        );
        Some(())
    });
    asked.flatten().is_some()
}

/// The website that shows the frame, or the one around it if the frame has no address of its own.
fn page_of(frame: &Frame) -> String {
    let own = CefString::from(&frame.url()).to_string();
    if interface::is_website(&own) {
        own
    } else {
        page_scheme::main_frame_address(frame)
    }
}

fn foreign_scheme(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    (!OWN_SCHEMES.contains(&&*scheme)).then_some(scheme)
}

fn is_for_website(browser: &Browser, scheme: &str) -> bool {
    let context = browser.host().and_then(|host| host.request_context());
    let handlers = context.map(|context| privacy::read(&context, HANDLERS));
    let handlers = handlers.as_ref().and_then(|handlers| handlers.as_array());
    let mut handlers = handlers.into_iter().flatten();
    handlers.any(|handler| handler.get("protocol").is_some_and(|known| known == scheme))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unknown_schemes_are_for_other_programs() {
        for own in [
            "https://a.example/",
            "Chrome://history",
            "meow://ui/",
            "blob:https://a",
            "x",
        ] {
            assert_eq!(foreign_scheme(own), None, "{own}");
        }
        assert_eq!(
            foreign_scheme("mailto:a@b.example").as_deref(),
            Some("mailto")
        );
        assert_eq!(
            foreign_scheme("ZoomMtg://a.example").as_deref(),
            Some("zoommtg")
        );
    }
}
