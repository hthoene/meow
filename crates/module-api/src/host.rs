//! The browser's side of the interface. Modules do not need it.
//!
//! The browser implements [`Host`] and the traits of the areas once per module, and drives the module
//! through a [`ModuleRunner`], which checks compatibility and permissions and contains failures.
//!
//! Every method added to one of these traits after version 1.0 has a body that returns
//! [`ErrorKind::Unsupported`](crate::ErrorKind::Unsupported), so existing implementations stay valid.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub use crate::runner::{Failure, ModuleRunner};
use crate::{
    downloads::Downloads,
    error::{Error, Result},
    manifest::{Incompatible, Manifest},
    navigation::{NavigationGuard, Visit, Warning},
    network::{Http, Network, Request, RequestAction, RequestFilter, Response, ResponseAction},
    notifications::Notifications,
    pages::{Document, DocumentHook, DocumentViewer, Injection, Pages, View},
    permission::Permission,
    settings::Settings,
    storage::Storage,
    system::{Clipboard, Timers},
    tabs::{Tabs, Windows},
    theme::Themes,
    ui::Ui,
    version::ApiVersion,
};

names! {
    /// Operating system Meow runs on.
    pub enum Platform {
        /// Windows.
        Windows = "windows",
        /// Linux.
        Linux = "linux",
        /// macOS.
        MacOs = "macos",
    }
}

names! {
    /// Importance of a log message.
    pub enum LogLevel {
        /// Something failed.
        Error = "error",
        /// Something is odd, but the module works.
        Warn = "warn",
        /// A notable step.
        Info = "info",
        /// Details for developers, not recorded by default.
        Debug = "debug",
    }
}

record! {
    /// What a Meow offers to modules.
    pub struct HostInfo {
        /// Interface version.
        api: ApiVersion,
        /// Version of Meow.
        version: String,
        /// Operating system.
        platform: Platform,
        ;
        /// Language of the user interface as a BCP 47 tag, such as `de-DE`.
        locale: String,
        /// Names from [`feature`](crate::feature) that work here.
        features: Vec<String>,
    }
}

impl HostInfo {
    /// Whether a feature works here.
    pub fn has_feature(&self, name: &str) -> bool {
        self.features.iter().any(|feature| feature == name)
    }

    /// Checks whether a module can run here.
    pub fn check(&self, manifest: &Manifest) -> Result<(), Incompatible> {
        if !self.api.supports(manifest.api) {
            return Err(Incompatible::NeedsApi {
                needed: manifest.api,
                offered: self.api,
            });
        }
        manifest.validate()?;
        match manifest
            .requires
            .iter()
            .find(|name| !self.has_feature(name))
        {
            Some(missing) => Err(Incompatible::NeedsFeature(missing.clone())),
            None => Ok(()),
        }
    }
}

macro_rules! areas {
    ( $( $(#[$meta:meta])* $name:ident: $area:ident, )* ) => {
        $(
            $(#[$meta])*
            fn $name(&self) -> Result<&dyn $area> {
                Err(Error::unsupported(stringify!($name)))
            }
        )*
    };
}

/// The browser as one module sees it.
///
/// An area that is not implemented reports itself as unsupported. Permissions are already checked when an
/// area is called. What the browser has to enforce itself is the module's site access
/// ([`Manifest::sites`]) and that it does not see private windows without the user's consent.
pub trait Host: Send + Sync {
    /// What this Meow offers.
    fn info(&self) -> &HostInfo;

    /// Records a message of the module.
    fn log(&self, level: LogLevel, message: &str);

    /// Asks the user for a permission.
    fn request_permission(&self, permission: Permission) -> Result<()> {
        let _ = permission;
        Err(Error::unsupported("asking for permissions"))
    }

    /// Runs work on a background thread.
    fn spawn(&self, work: Box<dyn FnOnce() + Send>) -> Result<()> {
        drop(work);
        Err(Error::unsupported("background work"))
    }

    areas! {
        /// Tabs.
        tabs: Tabs,
        /// Windows.
        windows: Windows,
        /// Requests of web pages.
        network: Network,
        /// Own requests.
        http: Http,
        /// Web pages.
        pages: Pages,
        /// Commands, menus and own surfaces.
        ui: Ui,
        /// The module's settings.
        settings: Settings,
        /// The module's stored data.
        storage: Storage,
        /// Timers.
        timers: Timers,
        /// Downloads.
        downloads: Downloads,
        /// Notifications.
        notifications: Notifications,
        /// Themes.
        themes: Themes,
        /// Clipboard.
        clipboard: Clipboard,
    }
}

/// Runs module code and stops a panic from spreading. `None` means it panicked.
pub(crate) fn contain<T>(code: impl FnOnce() -> T) -> Option<T> {
    // The caller drops or disables whatever the code may have left half-changed.
    catch_unwind(AssertUnwindSafe(code)).ok()
}

/// A module's hook that switches itself off when it panics, so that pages keep loading without it.
///
/// Wrap every filter, guard and document hook in it before calling them. An undisturbed call costs one relaxed
/// atomic read more.
#[derive(Debug)]
pub struct Guarded<T: ?Sized> {
    failed: AtomicBool,
    inner: Arc<T>,
}

impl<T: ?Sized> Guarded<T> {
    /// Wraps a hook.
    pub const fn new(inner: Arc<T>) -> Self {
        Self {
            failed: AtomicBool::new(false),
            inner,
        }
    }

    /// Whether it panicked and is switched off.
    pub fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    fn call<R: Default>(&self, code: impl FnOnce(&T) -> R) -> R {
        if self.has_failed() {
            return R::default();
        }
        contain(|| code(&self.inner)).unwrap_or_else(|| {
            self.failed.store(true, Ordering::Relaxed);
            R::default()
        })
    }
}

impl RequestFilter for Guarded<dyn RequestFilter> {
    fn on_request(&self, request: &Request<'_>) -> RequestAction {
        self.call(|filter| filter.on_request(request))
    }

    fn wants_responses(&self) -> bool {
        self.call(RequestFilter::wants_responses)
    }

    fn on_response(&self, response: &Response<'_>) -> ResponseAction {
        self.call(|filter| filter.on_response(response))
    }
}

impl NavigationGuard for Guarded<dyn NavigationGuard> {
    fn check(&self, visit: &Visit<'_>) -> Option<Warning> {
        self.call(|guard| guard.check(visit))
    }
}

impl DocumentHook for Guarded<dyn DocumentHook> {
    fn on_document(&self, document: &Document<'_>) -> Injection {
        self.call(|hook| hook.on_document(document))
    }
}

impl DocumentViewer for Guarded<dyn DocumentViewer> {
    fn view(&self, document: &Document<'_>) -> Option<View> {
        self.call(|viewer| viewer.view(document))
    }
}
