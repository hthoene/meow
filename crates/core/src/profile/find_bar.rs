//! Searches the page of a tab. Each tab has a find bar of its own.

use meow_module_api::tabs::Transition;
use meow_ui_protocol::{FindBar, FindCommand, FindInput, FindResult, TabId, UiEvent};

use super::Profile;
use crate::engine::{Engine, FindStep, NavigationStep};

impl<E: Engine> Profile<E> {
    /// Opens the find bar with the last text, or goes on with the search if it is open.
    pub(super) fn request_find(&mut self, id: TabId, step: FindStep) {
        let last = self.last_search.clone();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let search = &mut tab.search;
        let was_open = search.is_open;
        search.is_open = true;
        if search.input.text.0.is_empty() {
            search.input.text = last;
        }
        let is_ready = search.is_ready;
        let has_text = !search.input.text.0.is_empty();
        if !was_open {
            search.input.is_selected = true;
            let text = search.input.text.0.clone();
            self.engine().open_find_bar(id, &text);
        } else if step == FindStep::Stay || !has_text {
            if is_ready {
                self.engine().focus_find_bar(id);
                self.emit_find(id, &UiEvent::FindBarFocused { id });
            }
            return;
        }
        self.find(id, step);
    }

    /// The bar has no keyboard focus yet, but shows what the user types.
    pub(super) fn type_into_find_bar(&mut self, id: TabId, command: FindCommand) {
        self.find_command(id, command);
        if self.tab(id).is_some_and(|tab| tab.search.is_open) {
            self.describe_find_bar(id);
        }
    }

    pub(super) fn find_command(&mut self, id: TabId, command: FindCommand) {
        // A message can be late.
        let Some(tab) = self.tab_mut(id).filter(|tab| tab.search.is_open) else {
            return;
        };
        match command {
            FindCommand::Describe => self.describe_find_bar(id),
            FindCommand::Show { width, height } => self.engine().show_find_bar(id, width, height),
            FindCommand::Focus { input } => {
                if !tab.search.is_ready && tab.search.input == input {
                    tab.search.is_ready = true;
                    self.engine().focus_find_bar(id);
                }
            }
            FindCommand::Search { text } => {
                tab.search.input = FindInput {
                    text: text.clone(),
                    is_selected: false,
                };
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

    fn describe_find_bar(&self, id: TabId) {
        if let Some(tab) = self.tab(id) {
            let bar = Box::new(FindBar {
                id,
                appearance: self.appearance().clone(),
                input: tab.search.input.clone(),
                result: tab.search.result,
            });
            self.emit_find(id, &UiEvent::FindBar { bar });
        }
    }

    fn find(&self, id: TabId, step: FindStep) {
        if let Some(tab) = self.tab(id)
            && let text = &tab.search.input.text.0
            && !text.is_empty()
        {
            self.engine().find(id, text, step);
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
            tab.search.is_ready = false;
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
