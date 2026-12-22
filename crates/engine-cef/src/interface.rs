//! Serves the files of the interface as `meow://ui`, `meow://settings` and `meow://warning`.

use std::path::Path;

use cef::{
    Browser, BrowserView, CefString, Frame, ImplRequest, ImplRequestContext,
    ImplSchemeHandlerFactory, Request, RequestContext, ResourceHandler, RuntimeStyle,
    SchemeHandlerFactory, WrapSchemeHandlerFactory, rc::Rc, stream_reader_create_for_data,
    sys::cef_scheme_options_t, wrap_scheme_handler_factory,
    wrapper::stream_resource_handler::StreamResourceHandler,
};
use meow_core::{Menu, WindowContent};
use tracing::error;

use crate::{client::Role, tab, window::BrowserWindow};

pub(crate) const SCHEME: &str = "meow";
const MAIN_PAGE: &str = "meow://ui/index.html";
const PROFILE_CHOICE: &str = "meow://ui/profile-choice.html";
/// The pages that a tab can show, with their file.
const PAGES: [(&str, &str); 2] = [
    ("meow://settings/", "settings.html"),
    ("meow://warning/", "warning.html"),
];

/// Works like `https` for the pages themselves, but web pages cannot link to them or embed them.
pub(crate) const SCHEME_OPTIONS: i32 = cef_scheme_options_t::CEF_SCHEME_OPTION_STANDARD as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_SECURE as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_DISPLAY_ISOLATED as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_CORS_ENABLED as i32
    | cef_scheme_options_t::CEF_SCHEME_OPTION_FETCH_ENABLED as i32;

pub(crate) type Files = &'static [(&'static str, &'static [u8])];

pub(crate) fn is_own_address(address: &str) -> bool {
    address
        .strip_prefix(SCHEME)
        .is_some_and(|rest| rest.starts_with("://"))
}

pub(crate) fn serve(context: &RequestContext, files: Files) {
    if files.is_empty() {
        error!("this build contains no interface");
    }
    let mut factory = InterfaceFiles::new(files);
    let scheme = CefString::from(SCHEME);
    if context.register_scheme_handler_factory(Some(&scheme), None, Some(&mut factory)) == 0 {
        error!("cannot serve the interface");
    }
}

/// The view that fills the main part of a window, mostly with the tab bar and the address bar.
pub(crate) fn create_view(window: &BrowserWindow) -> Option<BrowserView> {
    let role = Role::Interface(window.id);
    let page = match window.content {
        WindowContent::Browser => MAIN_PAGE,
        WindowContent::ProfileChoice => PROFILE_CHOICE,
    };
    tab::create_view(&window.profile, role, page, RuntimeStyle::ALLOY)
}

pub(crate) fn menu_page(menu: Menu) -> &'static str {
    match menu {
        Menu::Profiles => "meow://ui/profile-menu.html",
        Menu::Update => "meow://ui/update-menu.html",
    }
}

wrap_scheme_handler_factory! {
    struct InterfaceFiles {
        files: Files,
    }

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let address = CefString::from(&request?.url()).to_string();
            let (path, content) = find(self.files, &address)?;
            // CEF copies the data.
            let stream = stream_reader_create_for_data(content.as_ptr().cast_mut(), content.len())?;
            let mime_type = mime_type(path).to_owned();
            Some(StreamResourceHandler::new_with_stream(mime_type, stream))
        }
    }
}

fn find(files: Files, address: &str) -> Option<(&'static str, &'static [u8])> {
    let address = address.split(['?', '#']).next()?;
    let path = match PAGES.iter().find(|(page, _)| *page == address) {
        Some((_, file)) => file,
        None => {
            address
                .strip_prefix(SCHEME)?
                .strip_prefix("://")?
                .split_once('/')?
                .1
        }
    };
    files.iter().copied().find(|(name, _)| *name == path)
}

fn mime_type(path: &str) -> &'static str {
    let extension = Path::new(path).extension().and_then(|name| name.to_str());
    match extension.unwrap_or_default() {
        "html" => "text/html",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => "text/plain",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_lead_to_files() {
        const FILES: Files = &[
            ("index.html", b"a"),
            ("settings.html", b"b"),
            ("x.css", b"c"),
            ("warning.html", b"d"),
        ];
        let content = |address: &str| find(FILES, address).map(|(_, content)| content);
        assert_eq!(content("meow://ui/index.html?x#y"), Some(b"a".as_slice()));
        assert_eq!(content("meow://settings/"), Some(b"b".as_slice()));
        assert_eq!(content("meow://settings/x.css"), Some(b"c".as_slice()));
        assert_eq!(content("meow://warning/?1"), Some(b"d".as_slice()));
        assert_eq!(content("meow://ui/../secret"), None);
        assert_eq!(content("https://ui/index.html"), None);
    }

    #[test]
    fn only_the_own_scheme_is_trusted() {
        assert!(is_own_address("meow://ui/index.html"));
        assert!(!is_own_address("meowx://ui/index.html"));
        assert!(!is_own_address("https://example.org/meow://ui"));
    }
}
