//! Searches the page of a tab. Each tab has a find bar of its own.

use meow_module_api::tabs::Transition;
use meow_ui_protocol::{FindBar, FindCommand, FindResult, TabId, UiEvent};

use super::Profile;
use crate::engine::{Engine, FindStep, NavigationStep};

impl<E: Engine> Profile<E> {
    /// Opens the find bar with the last text, or goes on with the search if it is open.
    pub(super) fn request_find(&mut self, id: TabId, step: FindStep) {
        let last = self.last_search.clone();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let was_open = tab.search.is_open;
        tab.search.is_open = true;
        if tab.search.text.0.is_empty() {
            tab.search.text = last;
        }
        let has_text = !tab.search.text.0.is_empty();
        if !was_open {
            self.engine().open_find_bar(id);
        } else if step == FindStep::Stay || !has_text {
            self.engine().focus_find_bar(id);
            self.emit_find(id, &UiEvent::FindBarFocused { id });
            return;
        }
        self.find(id, step);
    }

    pub(super) fn find_command(&mut self, id: TabId, command: FindCommand) {
        let appearance = self.appearance().clone();
        // A message can be late.
        let Some(tab) = self.tab_mut(id).filter(|tab| tab.search.is_open) else {
            return;
        };
        match command {
            FindCommand::Describe => {
                let bar = Box::new(FindBar {
                    id,
                    appearance,
                    text: tab.search.text.clone(),
                    result: tab.search.result,
                });
                self.emit_find(id, &UiEvent::FindBar { bar });
            }
            FindCommand::Show { width, height } => self.engine().show_find_bar(id, width, height),
            FindCommand::Search { text } => {
                tab.search.text = text.clone();
                if text.0.is_empty() {
                    self.engine().stop_finding(id);
                    self.show_find_result(id, None);
                } else {
                    self.last_search = text;
                    self.find(id, FindStep::Next);
                }
            }
            FindCommand::Next => self.find(id, FindStep::Next),
            FindCommand::Previous => self.find(id, FindStep::Previous),
            FindCommand::Close => self.close_find_bar(id),
        }
    }

    fn find(&self, id: TabId, step: FindStep) {
        if let Some(tab) = self.tab(id).filter(|tab| !tab.search.text.0.is_empty()) {
            self.engine().find(id, &tab.search.text.0, step);
        }
    }

    pub(super) fn show_find_result(&mut self, id: TabId, result: Option<FindResult>) {
        if let Some(tab) = self.tab_mut(id).filter(|tab| tab.search.is_open) {
            tab.search.result = result;
            self.emit_find(id, &UiEvent::FindResultChanged { id, result });
        }
    }

    /// Another page has nothing to do with the search. The same one is searched again after it loaded.
    pub(super) fn renew_search(&mut self, id: TabId, step: &NavigationStep) {
        let Some(tab) = self.tab(id).filter(|tab| tab.search.is_open) else {
            return;
        };
        match step {
            NavigationStep::Committed {
                transition: Transition::Reload,
                ..
            } => {
                self.engine().stop_finding(id);
                self.show_find_result(id, None);
            }
            NavigationStep::Committed { .. } => self.close_find_bar(id),
            NavigationStep::Finished { .. } if tab.search.result.is_none() => {
                self.find(id, FindStep::Stay);
            }
            _ => {}
        }
    }

    fn close_find_bar(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.search.is_open = false;
            tab.search.result = None;
        }
        self.engine().close_find_bar(id);
    }

    fn emit_find(&self, id: TabId, event: &UiEvent) {
        if let Some(window) = self.window_of(id) {
            self.emit(window, event);
        }
    }
}
