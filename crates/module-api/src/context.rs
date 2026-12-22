//! A module's access to the browser.

use std::{fmt, sync::Arc};

use crate::{
    downloads::Downloads,
    error::{Error, ErrorKind, Result},
    host::{Host, HostInfo, LogLevel, contain},
    manifest::Manifest,
    network::{Http, Network},
    notifications::Notifications,
    pages::Pages,
    permission::{Grants, Permission},
    settings::Settings,
    storage::Storage,
    system::Timers,
    tabs::{Tabs, Windows},
    theme::Themes,
    ui::Ui,
};

/// A module's access to the browser.
///
/// Every area has its own method, which fails if the module lacks the permission or this Meow does not
/// offer the area:
///
/// ```
/// # use meow_module_api::{Context, Result};
/// fn mute_all(context: &Context) -> Result<()> {
///     let tabs = context.tabs()?;
///     for tab in tabs.list(None)? {
///         tabs.set_muted(tab.id, true)?;
///     }
///     Ok(())
/// }
/// ```
///
/// Clones are cheap, refer to the same module and can be used from any thread.
#[derive(Clone)]
pub struct Context {
    manifest: Arc<Manifest>,
    grants: Grants,
    host: Arc<dyn Host>,
}

impl Context {
    /// Connects a module to a browser. Called by the browser and by tests.
    pub fn new(manifest: Arc<Manifest>, grants: Grants, host: Arc<dyn Host>) -> Self {
        Self {
            manifest,
            grants,
            host,
        }
    }

    /// The module's own manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Version, platform, language and features of this Meow.
    pub fn info(&self) -> &HostInfo {
        self.host.info()
    }

    /// Whether the module holds a permission right now.
    pub fn has_permission(&self, permission: Permission) -> bool {
        self.grants.allows(permission)
    }

    /// Asks the user for one of the manifest's optional permissions. If the user agrees,
    /// [`Event::PermissionChanged`](crate::Event::PermissionChanged) follows.
    pub fn request_permission(&self, permission: Permission) -> Result<()> {
        if self.has_permission(permission) {
            return Ok(());
        }
        if !self.manifest.mentions(permission) {
            return Err(denied(permission, "is not in the manifest"));
        }
        self.host.request_permission(permission)
    }

    /// Writes to Meow's log. Never log visited addresses or other personal data.
    pub fn log(&self, level: LogLevel, message: &str) {
        self.host.log(level, message);
    }

    /// Runs work in the background, for example to parse a large file while events go on.
    ///
    /// Only for modules built into Meow. A panic ends the work, not the browser.
    pub fn spawn(&self, work: impl FnOnce(&Self) + Send + 'static) -> Result<()> {
        let context = self.clone();
        self.host.spawn(Box::new(move || {
            if contain(|| work(&context)).is_none() {
                context.log(LogLevel::Error, "background work panicked");
            }
        }))
    }

    /// Tabs. Needs [`Permission::Tabs`].
    pub fn tabs(&self) -> Result<&dyn Tabs> {
        self.require(Permission::Tabs)?;
        self.host.tabs()
    }

    /// Windows. Needs [`Permission::Tabs`].
    pub fn windows(&self) -> Result<&dyn Windows> {
        self.require(Permission::Tabs)?;
        self.host.windows()
    }

    /// Requests of web pages. Needs [`Permission::Network`].
    pub fn network(&self) -> Result<&dyn Network> {
        self.require(Permission::Network)?;
        self.host.network()
    }

    /// Own requests. Needs [`Permission::Fetch`].
    pub fn http(&self) -> Result<&dyn Http> {
        self.require(Permission::Fetch)?;
        self.host.http()
    }

    /// Scripts and styles in web pages. Needs [`Permission::Pages`].
    pub fn pages(&self) -> Result<&dyn Pages> {
        self.require(Permission::Pages)?;
        self.host.pages()
    }

    /// Commands, menus, own pages and panels.
    pub fn ui(&self) -> Result<&dyn Ui> {
        self.host.ui()
    }

    /// The module's settings.
    pub fn settings(&self) -> Result<&dyn Settings> {
        self.host.settings()
    }

    /// The module's stored data.
    pub fn storage(&self) -> Result<&dyn Storage> {
        self.host.storage()
    }

    /// Timers.
    pub fn timers(&self) -> Result<&dyn Timers> {
        self.host.timers()
    }

    /// Downloads. Needs [`Permission::Downloads`].
    pub fn downloads(&self) -> Result<&dyn Downloads> {
        self.require(Permission::Downloads)?;
        self.host.downloads()
    }

    /// Notifications. Needs [`Permission::Notifications`].
    pub fn notifications(&self) -> Result<&dyn Notifications> {
        self.require(Permission::Notifications)?;
        self.host.notifications()
    }

    /// Themes. Needs [`Permission::Themes`].
    pub fn themes(&self) -> Result<&dyn Themes> {
        self.require(Permission::Themes)?;
        self.host.themes()
    }

    /// The text on the clipboard, if there is any. Needs [`Permission::ClipboardRead`].
    pub fn read_clipboard(&self) -> Result<Option<String>> {
        self.require(Permission::ClipboardRead)?;
        self.host.clipboard()?.read_text()
    }

    /// Replaces the clipboard's content. Needs [`Permission::ClipboardWrite`].
    pub fn write_clipboard(&self, text: &str) -> Result<()> {
        self.require(Permission::ClipboardWrite)?;
        self.host.clipboard()?.write_text(text)
    }

    fn require(&self, permission: Permission) -> Result<()> {
        if self.has_permission(permission) {
            Ok(())
        } else {
            Err(denied(permission, "is not granted"))
        }
    }
}

fn denied(permission: Permission, reason: &str) -> Error {
    Error::new(
        ErrorKind::PermissionDenied,
        format!("permission `{permission}` {reason}"),
    )
}

impl fmt::Debug for Context {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Context")
            .field("module", &self.manifest.id)
            .field("grants", &self.grants)
            .finish_non_exhaustive()
    }
}
