//! Turns what the engine reports about loading pages into the events of modules.

use std::collections::HashMap;

use meow_module_api::{
    Event,
    tabs::{Navigation, NavigationId, Transition},
};
use meow_ui_protocol::TabId;

use super::tab_list::to_module;
use crate::NavigationStep;

/// The running navigation of each tab.
#[derive(Default)]
pub(crate) struct Navigations {
    running: HashMap<TabId, Navigation>,
    last_id: u64,
}

impl Navigations {
    pub(crate) fn step(&mut self, tab: TabId, step: NavigationStep, title: &str) -> Vec<Event> {
        match step {
            NavigationStep::Started {
                address,
                is_redirect,
            } => {
                if is_redirect && let Some(running) = self.running.get_mut(&tab) {
                    running.url = address;
                    return Vec::new();
                }
                let navigation = self.create(tab, address);
                self.running.insert(tab, navigation.clone());
                vec![Event::NavigationStarted(navigation)]
            }
            NavigationStep::Committed {
                address,
                transition,
            } => {
                let Some(running) = self.running.get_mut(&tab) else {
                    return Vec::new();
                };
                running.url = address;
                running.transition = transition;
                vec![Event::NavigationCommitted(running.clone())]
            }
            NavigationStep::Finished { status } => {
                let finished = self.running.remove(&tab);
                let finished = finished.map(|navigation| navigation.status(status).title(title));
                finished
                    .map(Event::NavigationFinished)
                    .into_iter()
                    .collect()
            }
            NavigationStep::Failed { address, error } => {
                let failed = self.running.remove(&tab);
                let failed = failed.unwrap_or_else(|| self.create(tab, address));
                vec![Event::NavigationFailed(failed.error(error))]
            }
        }
    }

    /// The address of a tab is another one. Without a running navigation, the page changed it alone.
    pub(crate) fn address_changed(&mut self, tab: TabId, address: &str, title: &str) -> Vec<Event> {
        if self.running.contains_key(&tab) {
            return Vec::new();
        }
        let navigation = self.create(tab, address.to_owned());
        let navigation = navigation.transition(Transition::SameDocument).title(title);
        vec![
            Event::NavigationCommitted(navigation.clone()),
            Event::NavigationFinished(navigation),
        ]
    }

    pub(crate) fn forget(&mut self, tab: TabId) {
        self.running.remove(&tab);
    }

    fn create(&mut self, tab: TabId, address: String) -> Navigation {
        self.last_id += 1;
        Navigation::new(
            NavigationId::from_raw(self.last_id),
            to_module(tab),
            address,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: TabId = TabId(1);

    fn started(address: &str, is_redirect: bool) -> NavigationStep {
        NavigationStep::Started {
            address: address.to_owned(),
            is_redirect,
        }
    }

    #[test]
    fn redirects_belong_to_the_same_navigation() {
        let mut navigations = Navigations::default();
        assert_eq!(
            navigations.step(TAB, started("http://a/", false), "").len(),
            1
        );
        assert!(
            navigations
                .step(TAB, started("https://a/", true), "")
                .is_empty()
        );
        assert!(
            navigations
                .address_changed(TAB, "https://a/", "")
                .is_empty()
        );

        let finished = NavigationStep::Finished { status: Some(200) };
        let events = navigations.step(TAB, finished, "A");
        let [Event::NavigationFinished(navigation)] = events.as_slice() else {
            panic!("the navigation did not finish");
        };
        assert_eq!(navigation.id, NavigationId::from_raw(1));
        assert_eq!(navigation.url, "https://a/");
        assert_eq!(navigation.title, "A");
        assert_eq!(navigation.status, Some(200));
    }

    #[test]
    fn a_page_that_changes_its_address_navigates_without_loading() {
        let events = Navigations::default().address_changed(TAB, "https://a/#b", "");
        let [
            Event::NavigationCommitted(navigation),
            Event::NavigationFinished(_),
        ] = events.as_slice()
        else {
            panic!("the address change is no navigation");
        };
        assert_eq!(navigation.transition, Transition::SameDocument);
    }
}
