//! The menus with the pages that a tab showed before and after the visible one.

use std::{collections::HashMap, sync::Arc};

use meow_ui_protocol::{Anchor, Menu, PageAddress, PageStep, PageSteps, TabId, UiEvent};
use tracing::error;

use super::Profile;
use crate::{
    WindowId, address,
    engine::{Engine, TabPage},
    history::Request,
    window::{MenuTopic, StepDirection},
};

/// Nobody counts further than that.
const MAX_PAGES: usize = 12;

type Icons = HashMap<String, Arc<str>>;

impl<E: Engine> Profile<E> {
    pub(super) fn open_steps(&mut self, id: WindowId, direction: StepDirection, anchor: Anchor) {
        if self.steps(id, direction).is_empty() {
            return;
        }
        let menu = match direction {
            StepDirection::Back => Menu::Back,
            StepDirection::Forward => Menu::Forward,
        };
        self.open_menu(id, menu, Some(MenuTopic::Steps(direction)), anchor);
    }

    /// Answers the page of the menu. The history may know icons that the tab does not have any more.
    pub(super) fn describe_steps(&self, id: WindowId) {
        let missing = self.send_steps(id, &Icons::new());
        if !missing.is_empty() {
            let request = Request::FindIcons {
                window: id,
                addresses: missing,
            };
            self.history.pages.send(request);
        }
    }

    /// Returns the addresses of pages without an icon.
    pub(super) fn send_steps(&self, id: WindowId, icons: &Icons) -> Vec<String> {
        let Some(window) = self.window(id) else {
            return Vec::new();
        };
        let tab = window.tabs.active().and_then(|tab| window.tabs.get(tab));
        let (Some(tab), Some(MenuTopic::Steps(direction))) = (tab, &window.menu) else {
            return Vec::new();
        };
        let mut missing = Vec::new();
        let site = address::site(&tab.shown.url);
        let pages = self.steps(id, *direction).into_iter();
        let pages = pages.map(|(position, page)| {
            let is_empty = self.is_empty_page(&page.address);
            let known = icons.get(&page.address).map(ToString::to_string);
            let same = || {
                tab.shown
                    .icon
                    .clone()
                    .filter(|_| address::site(&page.address) == site)
            };
            let icon = known.or_else(same);
            if icon.is_none() && !is_empty {
                missing.push(page.address.clone());
            }
            PageStep {
                position,
                url: PageAddress(if is_empty {
                    String::new()
                } else {
                    page.address
                }),
                title: if is_empty { String::new() } else { page.title },
                icon,
            }
        });
        let steps = PageSteps {
            appearance: self.appearance().clone(),
            tab: tab.id(),
            pages: pages.collect(),
        };
        match serde_json::to_string(&UiEvent::PageSteps {
            steps: steps.into(),
        }) {
            Ok(message) => self.engine().send_to_menu(id, &message),
            Err(cause) => error!(%cause, "cannot encode the pages of a tab"),
        }
        missing
    }

    /// The pages of the visible tab in this direction with their positions, the nearest first.
    fn steps(&self, id: WindowId, direction: StepDirection) -> Vec<(u32, TabPage)> {
        let active = self.window(id).and_then(|window| window.tabs.active());
        let pages = active.map_or_default(|tab| self.engine().tab_pages(tab));
        let current = pages.current;
        let pages = (0..).zip(pages.all);
        match direction {
            StepDirection::Back => {
                let before: Vec<_> = pages
                    .take_while(|(position, _)| *position < current)
                    .collect();
                before.into_iter().rev().take(MAX_PAGES).collect()
            }
            StepDirection::Forward => {
                let after = pages.skip_while(|(position, _)| *position <= current);
                after.take(MAX_PAGES).collect()
            }
        }
    }

    pub(super) fn go_to_step(&mut self, window: WindowId, tab: TabId, position: u32) {
        self.close_menu(window);
        if self.window_of(tab) == Some(window) {
            self.engine().go_to_page(tab, position);
        }
    }
}
