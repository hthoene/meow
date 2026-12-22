//! What a module hears about.
//!
//! Two sorts of events exist. Answers and direct requests, such as an invoked command or a finished
//! [`fetch`](crate::network::Http::fetch), always reach the module they concern. All others are only sent to
//! modules that list them in [`Manifest::events`](crate::Manifest::events), so an event nobody asked for
//! costs nothing.

use crate::{
    downloads::DownloadInfo,
    network::FetchResult,
    notifications::NotificationClick,
    pages::ScriptResult,
    permission::Permission,
    settings::SettingValue,
    tabs::{Navigation, TabId, TabInfo, Timestamp, WindowId, WindowInfo},
    theme::Theme,
    ui::{CommandInvocation, PageMessage, SuggestionQuery, SurfaceMessage},
};

record! {
    /// A tab changed.
    pub struct TabUpdate {
        /// Its state now.
        tab: TabInfo,
        /// What is different.
        changes: Vec<TabChange>,
        ;
    }
}

names! {
    /// A part of [`TabInfo`] that changed.
    pub enum TabChange {
        /// The address.
        Url = "url",
        /// The title.
        Title = "title",
        /// The page's icon.
        Favicon = "favicon",
        /// Whether it is loading.
        Loading = "loading",
        /// Whether it is pinned.
        Pinned = "pinned",
        /// Whether it plays sound or is muted.
        Sound = "sound",
        /// Whether it sleeps.
        Asleep = "asleep",
        /// Whether it uses camera, microphone or screen sharing.
        Capturing = "capturing",
        /// Whether it has unsaved input.
        UnsavedInput = "unsaved-input",
        /// Its window or position.
        Position = "position",
    }
}

record! {
    /// Another tab became the visible one of its window.
    pub struct TabActivation {
        /// The visible tab.
        tab: TabId,
        /// Its window.
        window: WindowId,
        ;
        /// The tab that was visible before, if it still exists.
        previous: Option<TabId>,
        /// The window is private.
        private: bool,
    }
}

record! {
    /// A tab or window was closed.
    pub struct Closing {
        /// The window. When a window closes, first its tabs are reported, then the window.
        window: WindowId,
        ;
        /// The tab, or nothing if this is about the window.
        tab: Option<TabId>,
        /// The whole window closes, not only this tab.
        window_closing: bool,
        /// The window is private.
        private: bool,
    }
}

record! {
    /// A setting of the module changed.
    pub struct SettingChange {
        /// Name of the setting.
        key: String,
        /// Its value now.
        value: SettingValue,
        ;
    }
}

names! {
    /// A sort of data the user can clear.
    pub enum BrowsingDataKind {
        /// Visited pages.
        History = "history",
        /// The list of downloads, not the files.
        Downloads = "downloads",
        /// Cookies and data stored by websites.
        SiteData = "site-data",
        /// Cached files.
        Cache = "cache",
    }
}

record! {
    /// The user cleared browsing data. Modules that keep such data must delete theirs.
    pub struct BrowsingDataCleared {
        /// What to delete.
        kinds: Vec<BrowsingDataKind>,
        ;
        /// Delete data from this moment on.
        from: Timestamp,
        /// Delete data up to this moment, or everything newer if missing.
        until: Option<Timestamp>,
    }
}

names! {
    /// How scarce memory is.
    pub enum MemoryPressure {
        /// Give up caches that are cheap to rebuild.
        Moderate = "moderate",
        /// Give up everything that can be loaded again.
        Critical = "critical",
    }
}

macro_rules! events {
    ( $( $(#[$meta:meta])* $kind:ident($payload:ty) = $text:literal [$delivery:ident] $(needs $permission:ident)?, )* ) => {
        /// Something that happened.
        ///
        /// Match with a `_ => {}` arm: newer versions add events, and a module only ever receives those it
        /// asked for.
        #[derive(Debug, Clone, PartialEq)]
        #[non_exhaustive]
        pub enum Event {
            $( $(#[$meta])* $kind($payload), )*
        }

        names! {
            /// The sorts of [`Event`], named in [`Manifest::events`](crate::Manifest::events).
            pub enum EventKind {
                $( $(#[$meta])* $kind = $text, )*
            }
        }

        impl Event {
            /// Its sort.
            pub const fn kind(&self) -> EventKind {
                match self {
                    $( Self::$kind(_) => EventKind::$kind, )*
                }
            }
        }

        impl EventKind {
            /// The permission a module needs to receive it.
            pub const fn permission(self) -> Option<Permission> {
                match self {
                    $( Self::$kind => events!(@permission $($permission)?), )*
                }
            }

            /// Whether modules must ask for it in [`Manifest::events`](crate::Manifest::events). The
            /// others are answers and requests to one module and always reach it.
            pub const fn needs_subscription(self) -> bool {
                match self {
                    $( Self::$kind => events!(@needs_subscription $delivery), )*
                }
            }
        }
    };
    (@needs_subscription subscribed) => { true };
    (@needs_subscription always) => { false };
    (@permission) => { None };
    (@permission $permission:ident) => { Some(Permission::$permission) };
}

events! {
    /// A tab was opened.
    TabCreated(TabInfo) = "tab-created" [subscribed] needs Tabs,
    /// A tab changed.
    TabUpdated(TabUpdate) = "tab-updated" [subscribed] needs Tabs,
    /// Another tab became visible.
    TabActivated(TabActivation) = "tab-activated" [subscribed] needs Tabs,
    /// A tab was closed.
    TabClosed(Closing) = "tab-closed" [subscribed] needs Tabs,
    /// A window was opened.
    WindowCreated(WindowInfo) = "window-created" [subscribed] needs Tabs,
    /// A window got the keyboard focus, or its state or place changed.
    WindowUpdated(WindowInfo) = "window-updated" [subscribed] needs Tabs,
    /// A window was closed.
    WindowClosed(Closing) = "window-closed" [subscribed] needs Tabs,
    /// A tab begins to load another page.
    NavigationStarted(Navigation) = "navigation-started" [subscribed] needs Tabs,
    /// The new page replaces the old one. This is the moment a visit counts.
    NavigationCommitted(Navigation) = "navigation-committed" [subscribed] needs Tabs,
    /// The page has loaded.
    NavigationFinished(Navigation) = "navigation-finished" [subscribed] needs Tabs,
    /// The page could not be loaded.
    NavigationFailed(Navigation) = "navigation-failed" [subscribed] needs Tabs,
    /// A download began.
    DownloadCreated(DownloadInfo) = "download-created" [subscribed] needs Downloads,
    /// A download made progress or changed its state. Progress is reported at most twice a second.
    DownloadUpdated(DownloadInfo) = "download-updated" [subscribed] needs Downloads,
    /// The active theme changed.
    ThemeChanged(Theme) = "theme-changed" [subscribed] needs Themes,
    /// The user cleared browsing data.
    BrowsingDataCleared(BrowsingDataCleared) = "browsing-data-cleared" [subscribed] needs BrowsingData,
    /// Memory is scarce.
    MemoryPressure(MemoryPressure) = "memory-pressure" [subscribed],
    /// The user triggered a command of the module. Always sent.
    CommandInvoked(CommandInvocation) = "command-invoked" [always],
    /// An own page or panel sent a message. Always sent.
    SurfaceMessage(SurfaceMessage) = "surface-message" [always],
    /// An own script in a web page sent a message. Always sent.
    PageMessage(PageMessage) = "page-message" [always] needs Pages,
    /// The user types in the address bar. Sent if the module declares suggestions.
    SuggestionsRequested(SuggestionQuery) = "suggestions-requested" [always],
    /// One of the module's settings changed. Always sent.
    SettingChanged(SettingChange) = "setting-changed" [always],
    /// A permission was granted or revoked. Always sent.
    PermissionChanged(Permission) = "permission-changed" [always],
    /// A timer of the module fired. Always sent.
    TimerFired(String) = "timer-fired" [always],
    /// An own request finished. Always sent.
    FetchFinished(FetchResult) = "fetch-finished" [always],
    /// Code run in a page finished. Always sent.
    ScriptFinished(ScriptResult) = "script-finished" [always],
    /// The user clicked a notification of the module. Always sent.
    NotificationClicked(NotificationClick) = "notification-clicked" [always],
    /// The user does something in Meow outside of web pages, or returns to it. Sent at most once a minute.
    UserActive(Timestamp) = "user-active" [subscribed],
}

impl Event {
    /// Whether it reveals something about a private window.
    pub const fn is_private(&self) -> bool {
        match self {
            Self::TabCreated(tab) => tab.private,
            Self::TabUpdated(update) => update.tab.private,
            Self::TabActivated(activation) => activation.private,
            Self::TabClosed(closing) | Self::WindowClosed(closing) => closing.private,
            Self::WindowCreated(window) | Self::WindowUpdated(window) => window.private,
            Self::NavigationStarted(navigation)
            | Self::NavigationCommitted(navigation)
            | Self::NavigationFinished(navigation)
            | Self::NavigationFailed(navigation) => navigation.private,
            Self::DownloadCreated(download) | Self::DownloadUpdated(download) => download.private,
            Self::SuggestionsRequested(query) => query.private,
            _ => false,
        }
    }
}
