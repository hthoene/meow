//! Notifications.

use crate::error::Result;

names! {
    /// Where a notification appears.
    #[derive(Default)]
    pub enum NotificationStyle {
        /// Briefly inside the browser window.
        #[default]
        InApp = "in-app",
        /// Through the operating system, visible outside Meow too.
        System = "system",
    }
}

record! {
    /// A button of a notification.
    pub struct NotificationAction {
        /// Name, reported when the user presses it.
        id: String,
        /// Label shown to the user.
        title: String,
        ;
    }
}

record! {
    /// A message to the user.
    pub struct Notification {
        /// Name, unique within the module. A new notification replaces one with the same name.
        id: String,
        /// First line.
        title: String,
        ;
        /// Further text.
        body: String,
        /// Icon, as in [`contribute`](crate::contribute).
        icon: Option<String>,
        /// Where it appears.
        style: NotificationStyle,
        /// Buttons.
        actions: Vec<NotificationAction>,
    }
}

record! {
    /// The user clicked a notification.
    pub struct NotificationClick {
        /// Name of the notification.
        id: String,
        ;
        /// The button, or nothing for the notification itself.
        action: Option<String>,
    }
}

/// Shows notifications. Needs [`Permission::Notifications`](crate::Permission::Notifications).
///
/// Clicks arrive as [`Event::NotificationClicked`](crate::Event::NotificationClicked).
pub trait Notifications {
    /// Shows a notification.
    fn show(&self, notification: Notification) -> Result<()>;

    /// Removes a notification. Does nothing if it is gone already.
    fn dismiss(&self, id: &str) -> Result<()>;
}
