//! An open profile. Each one is a request context of CEF, a profile of Chrome with files of its own.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    path::Path,
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use cef::{
    Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplRequestContext,
    ImplRequestContextHandler, Registration, Request, RequestContext, RequestContextHandler,
    RequestContextSettings, ResourceRequestHandler, Urlrequest, WrapRequestContextHandler,
    rc::Rc as _, request_context_create_context, wrap_request_context_handler,
};
use meow_core::{Backdrop, EngineFolders, NewProfile, OwnPages, ProfileEvent, ProfileId, Storage};
use meow_module_api::network::FetchId;
use tracing::error;

use crate::{
    background_page::{self, Page, Subject},
    databases,
    downloads::Downloads,
    extensions,
    hooks::Hooks,
    interface, redirect,
    second_storage::Accounts,
    sessions,
    state::{Job, State, close_browser, post},
    web_requests,
};

pub(crate) fn folder_name(folder: &Path) -> Option<&str> {
    folder.file_name()?.to_str()
}

pub(crate) struct Profile {
    pub(crate) id: ProfileId,
    pub(crate) hooks: Hooks,
    own_pages: Arc<OwnPages>,
    /// None if nothing is stored.
    pub(crate) folders: Option<EngineFolders>,
    /// None until the core has told it.
    pub(crate) backdrop: Cell<Option<Backdrop>>,
    /// Chromium closes the files of the profile soon after the last browser and this are gone.
    context: RequestContext,
    /// Running requests of modules.
    pub(crate) fetches: RefCell<HashMap<FetchId, Urlrequest>>,
    /// Windows that Chrome opened on its own.
    pub(crate) chrome_windows: RefCell<Vec<Browser>>,
    /// CEF reports to the observer as long as this exists.
    pub(crate) extensions: Cell<Option<Registration>>,
    pub(crate) extensions_expected: Cell<bool>,
    pub(crate) extensions_changed: Cell<Option<Instant>>,
    pub(crate) downloads: RefCell<Downloads>,
    pub(crate) background_pages: RefCell<Vec<Page>>,
    pub(crate) accounts: Accounts,
}

impl Profile {
    /// Functions of CEF want to change their arguments, so everyone gets a reference of their own.
    pub(crate) fn context(&self) -> RequestContext {
        self.context.clone()
    }

    pub(crate) fn own_pages(&self) -> Arc<OwnPages> {
        Arc::clone(&self.own_pages)
    }

    /// Chromium crashes if anything but the profile itself opens its pages about what that stores.
    pub(crate) fn can_show(&self, storage: Storage, address: &str) -> bool {
        self.folders.is_some() && storage == Storage::Profile || !is_about_stored_data(address)
    }
}

/// Chromium opens its pages under several names.
fn is_about_stored_data(address: &str) -> bool {
    // The first two list all pages with links to them.
    const PAGES: [&str; 7] = [
        "about",
        "chrome-urls",
        "extensions",
        "help",
        "history",
        "password-manager",
        "settings",
    ];
    let address = address.to_ascii_lowercase();
    let mut schemes = ["chrome:", "about:"].into_iter();
    let page = schemes.find_map(|scheme| address.strip_prefix(scheme));
    let mut parts = page.unwrap_or_default().split(['/', '?', '#']);
    let name = parts.find(|part| !part.is_empty() && *part != "chrome");
    name.is_some_and(|name| PAGES.contains(&name))
}

impl State {
    pub(crate) fn open_profile(&self, new: NewProfile) {
        let NewProfile {
            id,
            folders,
            hooks,
            own_pages,
        } = new;
        if let Some(folders) = &folders {
            if let Err(cause) = self.unlock(folders) {
                error!(%cause, "a protected profile does not open");
                self.quit_if_unused();
                return;
            }
            databases::protect(folders, cef::sys::CHROME_VERSION_MAJOR);
            if let Err(cause) = sessions::prevent(&folders.files) {
                error!(%cause, "Chromium writes down the tabs");
            }
        }
        let path = folders
            .as_ref()
            .map_or_default(|folders| folders.data.to_string_lossy());
        let settings = RequestContextSettings {
            cache_path: CefString::from(&*path),
            ..RequestContextSettings::default()
        };
        let hooks = Hooks::new(hooks);
        let mut handler = ContextEvents::new(id, hooks.clone());
        let Some(context) = request_context_create_context(Some(&settings), Some(&mut handler))
        else {
            error!("CEF did not open the profile");
            self.quit_if_unused();
            return;
        };
        self.profiles.borrow_mut().push(Rc::new(Profile {
            id,
            hooks,
            own_pages,
            folders,
            backdrop: Cell::default(),
            context,
            fetches: RefCell::default(),
            chrome_windows: RefCell::default(),
            extensions: Cell::default(),
            extensions_expected: Cell::default(),
            extensions_changed: Cell::default(),
            downloads: RefCell::default(),
            background_pages: RefCell::default(),
            accounts: Accounts::default(),
        }));
    }

    /// Lets Chromium use the files of a profile.
    fn unlock(&self, folders: &EngineFolders) -> io::Result<()> {
        let name = folder_name(&folders.data).ok_or(io::ErrorKind::InvalidFilename)?;
        self.keep_key(name);
        if let Some(encryption) = folders.files.encryption() {
            return redirect::unlock(name, &encryption.key);
        }
        // Its password may just be gone. With the key, its paths would still lead to encrypted files.
        redirect::lock(name);
        Ok(())
    }

    /// Chromium still needs the key until it has closed everything.
    fn lock(&self, folders: &EngineFolders) {
        if let Some(encryption) = folders.files.encryption()
            && let Some(name) = folder_name(&folders.data)
        {
            self.forget_key(name.to_owned(), encryption.folder.path());
        }
    }

    pub(crate) fn begin_profile(&self, id: ProfileId) {
        let Some(profile) = self.profile(id) else {
            return;
        };
        interface::serve(&profile.context, self.interface_files, profile.own_pages());
        // Chromium would remember for days which unsafe websites the user opened all the same.
        profile.context().clear_certificate_exceptions(None);
        if profile.folders.is_some() {
            profile.extensions.set(extensions::watch(&profile));
        }
        if self.has_sound.get() {
            background_page::open(&profile, Subject::Sound);
        }
        self.emit_for_profile(id, ProfileEvent::Ready);
    }

    pub(crate) fn close_profile(&self, id: ProfileId) {
        let profile = {
            let mut profiles = self.profiles.borrow_mut();
            let position = profiles.iter().position(|profile| profile.id == id);
            position.map(|position| profiles.remove(position))
        };
        if let Some(profile) = profile {
            let fetches = profile.fetches.take();
            for fetch in fetches.values() {
                cef::ImplUrlrequest::cancel(fetch);
            }
            self.abandon_calls(&profile);
            background_page::close_all(&profile);
            profile.accounts.end();
            for browser in self.kept_browsers(id) {
                close_browser(&browser, true);
            }
            for browser in profile.chrome_windows.take() {
                close_browser(&browser, true);
            }
            if let Some(folders) = &profile.folders {
                self.lock(folders);
            }
        }
        self.quit_if_unused();
    }

    pub(crate) fn profile(&self, id: ProfileId) -> Option<Rc<Profile>> {
        let profiles = self.profiles.borrow();
        profiles.iter().find(|profile| profile.id == id).cloned()
    }

    pub(crate) fn profile_of_browser(&self, browser: &Browser) -> Option<Rc<Profile>> {
        let context = browser.host()?.request_context()?;
        let profiles = self.profiles.borrow().clone();
        profiles.into_iter().find(|profile| {
            context.is_same(Some(&mut profile.context())) != 0 || profile.accounts.has(&context)
        })
    }
}

wrap_request_context_handler! {
    struct ContextEvents {
        profile: ProfileId,
        hooks: Hooks,
    }

    impl RequestContextHandler {
        /// Happens before the context is returned if Chromium still knows the profile.
        fn on_request_context_initialized(&self, _context: Option<&mut RequestContext>) {
            post(Job::BeginProfile(self.profile));
        }

        /// Requests that belong to no tab: service workers, and what Meow itself loads.
        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _is_navigation: i32,
            _is_download: i32,
            initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            // Requests with a browser are already handled by its client.
            let request = request.filter(|_| browser.is_none())?;
            web_requests::worker_handler(&self.hooks, frame.as_deref(), request, initiator)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_windows_have_no_pages_about_stored_data() {
        for address in [
            "chrome://history",
            "chrome://settings/clearBrowserData",
            "about:settings?x",
            "Chrome://Extensions/#a",
            "chrome://chrome/history",
            "chrome://about",
        ] {
            assert!(is_about_stored_data(address), "{address}");
        }
        for address in [
            "about:blank",
            "chrome://version/settings",
            "https://history/",
            "meow://settings/",
            "view-source:chrome://settings",
        ] {
            assert!(!is_about_stored_data(address), "{address}");
        }
    }
}
