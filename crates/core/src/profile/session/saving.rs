//! Stores the open tabs whenever something about them changes.

use std::time::Duration;

use crate::{
    engine::{Engine, Reminder},
    profile::Profile,
    session::{SavedTab, SavedWindow, Session},
    tabs::OpenTab,
    window::Window,
};

/// How long changes are collected before they are stored.
const DELAY: Duration = Duration::from_secs(3);

impl<E: Engine> Profile<E> {
    /// Stores the open tabs soon.
    pub(in crate::profile) fn remember_tabs(&mut self) {
        if self.memory.writer.is_some() && !self.memory.is_waiting {
            self.memory.is_waiting = true;
            self.engine().remind(self.id(), Reminder::SaveTabs, DELAY);
        }
    }

    pub(in crate::profile) fn save_tabs(&mut self) {
        self.memory.is_waiting = false;
        if self.is_deleted {
            return;
        }
        self.forget_old_tabs();
        self.save_app_places();
        let windows = match &self.memory.last_time {
            Some(session) => session.windows.clone(),
            None => self.describe_windows(),
        };
        let is_restarting = self.memory.is_restarting;
        let apps = self.windows.iter().filter_map(|window| window.app.as_ref());
        let apps = apps.chain(&self.memory.left_apps);
        let apps = apps.filter(|_| is_restarting).cloned().collect();
        if let Some(writer) = &self.memory.writer {
            writer.save(Session {
                is_restarting,
                windows,
                apps,
            });
        }
    }

    /// All windows with tabs that return with the next start.
    pub(super) fn describe_windows(&self) -> Vec<SavedWindow> {
        let open = self.browser_windows().map(|window| match &window.closing {
            Some(closing) => closing.clone(),
            None => self.describe_window(window),
        });
        let mut windows: Vec<_> = open.collect();
        let left = self.memory.left.iter().map(|(_, window)| window.clone());
        if self.memory.is_restarting {
            windows.extend(left);
        } else if windows.is_empty() {
            windows.extend(left.rev());
        }
        windows.extend(self.memory.restoring.iter().cloned());
        if windows.iter().all(|window| window.tabs.is_empty()) {
            // Only its place is worth keeping.
            windows.truncate(1);
        } else {
            windows.retain(|window| !window.tabs.is_empty());
        }
        windows
    }

    pub(super) fn describe_window(&self, window: &Window) -> SavedWindow {
        let now = self.now();
        let mut active = 0;
        let mut tabs = Vec::new();
        for tab in window.tabs.all() {
            let Some(mut saved) = self.describe_tab(tab) else {
                continue;
            };
            if window.tabs.active() == Some(tab.id()) {
                active = tabs.len();
                saved.last_used = now;
            }
            tabs.push(saved);
        }
        SavedWindow {
            tabs,
            active,
            place: window.place.clone(),
        }
    }

    /// A warning has to appear again instead of leading to nothing.
    pub(in crate::profile) fn describe_tab(&self, tab: &OpenTab) -> Option<SavedTab> {
        let mut saved = SavedTab::new(tab)?;
        if let Some(website) = self.warnings.website(&saved.url) {
            website.clone_into(&mut saved.url);
        }
        Some(saved)
    }
}
