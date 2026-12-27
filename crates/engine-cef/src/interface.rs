//! Serves the files of the interface as `meow://ui` and the hosts of its pages, and the pages of modules
//! as `meow://<module>`.

use std::{path::Path, sync::Arc};

use cef::{
    Browser, BrowserView, CefString, Frame, ImplRequest, ImplRequestContext,
    ImplSchemeHandlerFactory, Request, RequestContext, ResourceHandler, ResourceType, RuntimeStyle,
    SchemeHandlerFactory, WrapSchemeHandlerFactory, rc::Rc, stream_reader_create_for_data,
    sys::cef_scheme_options_t, wrap_scheme_handler_factory,
    wrapper::stream_resource_handler::StreamResourceHandler,
};
use meow_core::{Menu, OwnPages, WindowContent};
use tracing::error;

use crate::{answer::Answer, client::Role, tab, window::BrowserWindow};

pub(crate) const SCHEME: &str = "meow";
const MAIN_PAGE: &str = "meow://ui/index.html";
const PROFILE_CHOICE: &str = "meow://ui/profile-choice.html";
const APP: &str = "meow://ui/app.html";
/// The pages that a tab can show, with their file.
const PAGES: [(&str, &str); 4] = [
    ("meow://history/", "history.html"),
    ("meow://private/", "private.html"),
    ("meow://settings/", "settings.html"),
    ("meow://warning/", "warning.html"),
];

/// Everything else belongs to modules.
const HOSTS: [&str; 5] = ["history", "private", "settings", "ui", "warning"];
/// Pages of modules find the files of the interface here, because fonts have to come from the same
/// place as the page.
const SHARED_FOLDER: &str = "meow/";

/// Chromium leaves pages with this status out of its history, and shows them all the same.
const NOT_IN_HISTORY: i32 = 404;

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

/// Whether a page of the interface itself is at this address, which may give orders to the core.
pub(crate) fn is_interface(address: &str) -> bool {
    host(address).is_some_and(|host| HOSTS.contains(&host))
}

pub(crate) fn is_module_page(address: &str) -> bool {
    is_own_address(address) && !is_interface(address)
}

/// Whether the page of a module may lead to this address. Any address can carry data away, which only
/// add-ons with the permission for that may do. So a website needs a click, and nothing else is possible,
/// because a page without an own address would not be recognised any more.
pub(crate) fn may_follow(address: &str, is_clicked: bool) -> bool {
    is_own_address(address) || (is_clicked && is_website(address))
}

pub(crate) fn is_website(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

/// The part after the scheme, which names the module for pages of modules.
pub(crate) fn host(address: &str) -> Option<&str> {
    let address = address.strip_prefix(SCHEME)?.strip_prefix("://")?;
    address.split(['/', '?', '#']).next()
}

pub(crate) fn serve(context: &RequestContext, files: Files, own_pages: Arc<OwnPages>) {
    if files.is_empty() {
        error!("this build contains no interface");
    }
    let mut factory = InterfaceFiles::new(files, own_pages);
    let scheme = CefString::from(SCHEME);
    if context.register_scheme_handler_factory(Some(&scheme), None, Some(&mut factory)) == 0 {
        error!("cannot serve the interface");
    }
}

/// The view that fills the main part of a window, mostly with the tab bar and the address bar.
pub(crate) fn create_view(window: &BrowserWindow) -> Option<BrowserView> {
    let role = Role::Interface(window.id);
    let page = match &window.content {
        WindowContent::Browser => MAIN_PAGE,
        WindowContent::ProfileChoice => PROFILE_CHOICE,
        WindowContent::App(_) => APP,
    };
    tab::create_view(&window.profile, role, page, RuntimeStyle::ALLOY)
}

pub(crate) fn menu_page(menu: Menu) -> &'static str {
    match menu {
        Menu::Main => "meow://ui/main-menu.html",
        Menu::Back => "meow://ui/steps-menu.html",
        Menu::Forward => "meow://ui/steps-menu.html#forward",
        Menu::Zoom => "meow://ui/zoom-card.html",
        Menu::Question => "meow://ui/question-card.html",
        Menu::Website => "meow://ui/website-card.html",
        Menu::Accounts => "meow://ui/account-card.html",
        Menu::Popups => "meow://ui/popup-card.html",
        Menu::Profiles => "meow://ui/profile-menu.html",
        Menu::Downloads => "meow://ui/downloads-menu.html",
        Menu::CloseWithDownloads => "meow://ui/downloads-menu.html#close",
        Menu::RestartWithDownloads => "meow://ui/downloads-menu.html#restart",
        Menu::InstallApp => "meow://ui/install-card.html",
        Menu::Update => "meow://ui/update-card.html",
        Menu::Tabs => "meow://ui/tab-menu.html",
        Menu::TabList => "meow://ui/tab-list.html",
        Menu::Bookmarks => "meow://ui/bookmarks-menu.html",
        Menu::BookmarkFolder => "meow://ui/bookmarks-menu.html#folder",
        Menu::BookmarkActions => "meow://ui/bookmark-actions.html",
    }
}

wrap_scheme_handler_factory! {
    struct InterfaceFiles {
        files: Files,
        own_pages: Arc<OwnPages>,
    }

    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let request = request?;
            let is_page = request.resource_type() == ResourceType::MAIN_FRAME;
            let status = if is_page { NOT_IN_HISTORY } else { 200 };
            let address = CefString::from(&request.url()).to_string();
            let Some((path, content)) = find(self.files, &address) else {
                let file = self.own_pages.answer(&address)?;
                // The toolbar shows icons of modules.
                let resource = Arc::new(file.resource);
                let kept = Arc::new(file.kept);
                let answer = Answer::create(status, resource, Some(MAIN_PAGE), file.policy, kept);
                return Some(answer);
            };
            let page = str::from_utf8(content).ok().filter(|_| is_page);
            let page = page.map(|page| self.own_pages.interface_page(page));
            let content = page.as_ref().map_or(content, String::as_bytes);
            // CEF copies the data.
            let stream = stream_reader_create_for_data(content.as_ptr().cast_mut(), content.len())?;
            let mime_type = mime_type(path).to_owned();
            let handler =
                StreamResourceHandler::new(status, "OK".to_owned(), mime_type, None, Some(stream));
            Some(handler)
        }
    }
}

fn find(files: Files, address: &str) -> Option<(&'static str, &'static [u8])> {
    let address = address.split(['?', '#']).next()?;
    let known = PAGES.iter().find(|(page, _)| *page == address);
    let path = if let Some((_, file)) = known {
        file
    } else {
        let path = address.strip_prefix(SCHEME)?.strip_prefix("://")?;
        let path = path.split_once('/')?.1;
        if is_interface(address) {
            path
        } else {
            path.strip_prefix(SHARED_FOLDER)?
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
        assert_eq!(content("meow://shelf/x.css"), None);
        assert_eq!(content("meow://shelf/meow/x.css"), Some(b"c".as_slice()));
    }

    #[test]
    fn only_the_own_scheme_is_trusted() {
        assert!(is_own_address("meow://ui/index.html"));
        assert!(!is_own_address("meowx://ui/index.html"));
        assert!(!is_own_address("https://example.org/meow://ui"));
        assert!(is_interface("meow://settings/#privacy"));
        assert!(!is_interface("meow://shelf/index?meow://ui/"));
        assert!(!is_interface("meow://ui.shelf/"));
        assert!(is_module_page("meow://ui.shelf/"));
        assert!(!is_module_page("https://example.org/"));
    }

    #[test]
    fn pages_of_modules_lead_to_websites_only_with_a_click() {
        assert!(may_follow("meow://shelf/index", false));
        assert!(!may_follow("https://example.org/?data", false));
        assert!(may_follow("https://example.org/", true));
        assert!(!may_follow("about:blank", true));
        assert!(!may_follow("blob:meow://shelf/1", true));
    }
}
