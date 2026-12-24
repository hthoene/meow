//! What the browser does for modules, and what it tells them.

use std::{collections::HashMap, iter, sync::mpsc::Sender};

use meow_module_api::{
    Event, EventKind,
    event::{Closing, SettingChange, TabActivation, TabChange, TabUpdate},
    pages::ScriptResult,
    tabs::{NewTab, TabInfo},
    ui::PageMessage,
};
use meow_ui_protocol::{ModuleSettings, SettingValue, Tab, TabId, UiCommand, UiEvent};
use tracing::warn;

use super::Profile;
use crate::{
    Engine, Kept, ModulePlace, NavigationStep, PageCommand, WindowId,
    modules::{
        TabAction, Task, from_protocol, no_access, to_module, window_from_module, window_to_module,
    },
    tabs::{OpenTab, Place},
};

fn sound(tab: &Tab) -> (bool, bool) {
    (tab.media.audible, tab.media.muted)
}

fn records(tab: &Tab) -> bool {
    tab.media.camera || tab.media.microphone
}

const NAVIGATION_EVENTS: [EventKind; 4] = [
    EventKind::NavigationStarted,
    EventKind::NavigationCommitted,
    EventKind::NavigationFinished,
    EventKind::NavigationFailed,
];

impl<E: Engine> Profile<E> {
    /// Has to happen before the first page loads.
    pub(super) fn connect_modules(&self) {
        self.data.modules.wait_for_start();
        self.data.modules.connect(self.engine().waker(self.id()));
    }

    pub(super) fn run_module_tasks(&mut self) {
        for task in self.data.modules.take_tasks() {
            match task {
                Task::OpenTab { tab, opened } => self.open_tab_for_module(&tab, &opened),
                Task::ChangeTab(tab, action) => self.change_tab_for_module(tab, action),
                Task::CloseUnused {
                    tabs,
                    notice_minutes,
                } => self.close_unused(&tabs, notice_minutes),
                Task::RunInPage {
                    module,
                    tab,
                    command,
                    kept,
                } => self.run_in_page(module, tab, command, kept),
                Task::UpdatePageScripts => self.engine().update_isolated_scripts(self.id()),
                Task::SetCommandState {
                    module,
                    command,
                    tab,
                    state,
                    kept,
                } => {
                    let state = state.map(|state| (state, kept));
                    self.change_command_state(module, command, tab, state);
                }
                Task::ModuleEnded { module } => {
                    self.data.modules.remove_buttons(module);
                    self.engine().update_isolated_scripts(self.id());
                    self.show_add_ons();
                }
                Task::SaveSettings { module } => self.save_module_settings(module),
                Task::Fetch {
                    module,
                    id,
                    request,
                    kept,
                } => {
                    self.data.modules.expect_fetch(id, module);
                    let sites = self.data.modules.sites(module);
                    self.engine().fetch(self.id(), id, request, sites, kept);
                }
                Task::StartDownload { address, started } => {
                    self.start_download_for_module(address, started);
                }
                Task::ControlDownload(id, action) => self.control_download(id, action),
                Task::CancelFetch(id) => self.engine().cancel_fetch(self.id(), id),
                task => self.run_interface_task(task),
            }
        }
        self.update_all_module_buttons();
    }

    /// Without a window, the module gets no answer and with that an error.
    fn open_tab_for_module(&mut self, tab: &NewTab, answer: &Sender<TabId>) {
        let named = tab.window.map(window_from_module);
        let named = named.filter(|window| !self.is_app_window(*window));
        let window = named.or_else(|| self.window_beside_apps());
        let Some(window) = window.filter(|window| self.has_window(*window)) else {
            return;
        };
        let opener = tab
            .opener
            .and_then(|id| self.data.modules.tabs().resolve(id).ok());
        let place = opener.map_or(Place::End, Place::After);
        let id = self.open_tab(window, &tab.url, place, !tab.background);
        // The module may have given up waiting. The tab stays.
        let _ = answer.send(id);
    }

    fn change_tab_for_module(&mut self, tab: TabId, action: TabAction) {
        match action {
            TabAction::Close => self.close_tab(tab),
            TabAction::Activate => self.activate(tab),
            TabAction::Move(index) => self.move_to(tab, index),
            TabAction::Pin(pinned) => self.pin(tab, pinned),
            TabAction::Sleep => self.sleep(tab),
            TabAction::Wake => self.load(tab),
            TabAction::Navigate(address) => self.navigate(tab, &address),
            TabAction::Reload => self.reload(tab),
            TabAction::Stop => self.engine().stop(tab),
            TabAction::Back => self.engine().go_back(tab),
            TabAction::Forward => self.engine().go_forward(tab),
        }
    }

    fn move_to(&mut self, tab: TabId, index: u32) {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        let window = self.window_of(tab).and_then(|window| self.window(window));
        let Some(window) = window else { return };
        let before = window.tabs.ids().filter(|other| *other != tab).nth(index);
        self.move_before(tab, before);
    }

    fn run_in_page(&mut self, module: usize, tab: TabId, command: PageCommand, kept: Kept) {
        let address = self.tab(tab).map(|tab| tab.shown.url.as_str());
        let is_allowed = address.is_some_and(|address| self.data.modules.may_see(module, address));
        let run = match &command {
            PageCommand::Run { id, .. } => Some(*id),
            _ => None,
        };
        if let Some(run) = run {
            self.data.modules.expect_script(run, module);
        }
        if !is_allowed {
            if let Some(run) = run {
                let result = ScriptResult::new(run, Err(no_access()));
                self.data.modules.finish_script(result);
            } else {
                // The page changed while the module still answered the previous one.
                warn!("ignored a change of a page that the module has no access to");
            }
        } else if let Some((id, _)) = self.data.modules.stored_values(module) {
            let sites = self.data.modules.sites(module);
            self.engine().run_in_page(tab, &id, sites, command, kept);
        }
    }

    pub(super) fn receive_message(&self, module: &str, message: PageMessage) {
        if let Some(module) = self.data.modules.find(module)
            && self.data.modules.may_see(module, &message.url)
        {
            self.data.modules.send(module, Event::PageMessage(message));
        }
    }

    pub(super) fn describe_modules(&self) -> Vec<ModuleSettings> {
        let choices = &self.data.settings.get().module_buttons;
        self.data.modules.describe(choices)
    }

    pub(super) fn show_modules(&self) {
        let modules = self.describe_modules();
        self.emit_to_all(&UiEvent::ModulesChanged { modules });
    }

    /// What the user does with modules.
    pub(super) fn module_command(&mut self, window: WindowId, command: UiCommand) {
        match command {
            UiCommand::SetModuleSetting { module, key, value } => {
                self.change_options(&module, &[key], Some(value));
            }
            UiCommand::ResetModuleSettings { module } => self.reset_module_settings(&module),
            UiCommand::PressModuleButton {
                module,
                command,
                anchor,
            } => self.press_module_button(window, &module, &command, anchor),
            UiCommand::ShowModuleButton {
                module,
                command,
                shown,
            } => self.show_module_button(&module, &command, shown),
            _ => {}
        }
    }

    fn reset_module_settings(&mut self, module: &str) {
        let index = self.data.modules.find(module);
        let options = index.and_then(|module| self.data.modules.options(module));
        let keys: Vec<_> = options.map_or_else(Vec::new, |options| {
            options.keys().map(str::to_owned).collect()
        });
        self.data
            .settings
            .update(|settings| settings.module_buttons.reset(module));
        self.update_all_module_buttons();
        self.change_options(module, &keys, None);
    }

    /// Sets these settings of a module to a value or to their defaults, as the user wishes.
    fn change_options(&mut self, module: &str, keys: &[String], value: Option<SettingValue>) {
        let Some(module) = self.data.modules.find(module) else {
            return;
        };
        let value = value.map(from_protocol);
        for key in keys {
            let Some(options) = self.data.modules.options(module) else {
                return;
            };
            let changed = match value.clone() {
                Some(value) => options.set(key, value),
                None => options.reset(key),
            };
            match changed.and_then(|changed| Ok(changed.then_some(options.get(key)?))) {
                Ok(Some(value)) => {
                    let change = SettingChange::new(key.as_str(), value);
                    self.data
                        .modules
                        .send(module, Event::SettingChanged(change));
                }
                Ok(None) => {}
                Err(cause) => warn!(%cause, "the interface sent an invalid setting"),
            }
        }
        self.save_module_settings(module);
    }

    fn save_module_settings(&mut self, module: usize) {
        if let Some((id, values)) = self.data.modules.stored_values(module) {
            self.data.settings.update(|settings| {
                if values.is_empty() {
                    settings.modules.remove(&id);
                } else {
                    settings.modules.insert(id, values);
                }
            });
        }
        self.show_modules();
    }

    pub(super) fn tell_modules_opened(&self, window: WindowId, index: usize, tab: &OpenTab) {
        // They already know a tab that comes from another window.
        let is_known = self.data.modules.tabs().remove(tab.id());
        self.data.modules.tabs().insert(window, index, tab.clone());
        if is_known {
            self.tell_position(tab.id());
        } else {
            self.publish_tab(EventKind::TabCreated, tab.id(), Event::TabCreated);
        }
    }

    pub(super) fn tell_modules_updated(&mut self, before: &OpenTab, tab: &OpenTab) {
        self.data.modules.tabs().update(tab);
        let (before, tab) = (&before.shown, &tab.shown);
        let changes = [
            (TabChange::Url, before.url != tab.url),
            (TabChange::Title, before.title != tab.title),
            (TabChange::Favicon, before.icon != tab.icon),
            (TabChange::Loading, before.loading != tab.loading),
            (TabChange::Pinned, before.pinned != tab.pinned),
            (TabChange::Asleep, before.asleep != tab.asleep),
            (TabChange::Sound, sound(before) != sound(tab)),
            (TabChange::Capturing, records(before) != records(tab)),
        ];
        let changes = changes.into_iter().filter(|(_, is_changed)| *is_changed);
        let changes: Vec<_> = changes.map(|(change, _)| change).collect();
        if !changes.is_empty() {
            self.publish_tab(EventKind::TabUpdated, tab.id, |info| {
                Event::TabUpdated(TabUpdate::new(info, changes))
            });
        }
        if before.url != tab.url {
            self.data.modules.update_surface(tab.id, &tab.url);
        }
        if before.url != tab.url && self.wants_navigations() {
            let events = self
                .navigations
                .address_changed(tab.id, &tab.url, &tab.title);
            self.publish(&events);
        }
    }

    pub(super) fn tell_modules_moved(&self, tab: TabId, index: usize) {
        self.data.modules.tabs().move_to(tab, index);
        self.tell_position(tab);
    }

    fn tell_position(&self, tab: TabId) {
        self.publish_tab(EventKind::TabUpdated, tab, |info| {
            Event::TabUpdated(TabUpdate::new(info, vec![TabChange::Position]))
        });
    }

    /// Tells about those that have another neighbour on their left than `before`.
    pub(super) fn tell_modules_arranged(
        &self,
        window: WindowId,
        before: &[TabId],
        tabs: &[OpenTab],
    ) {
        self.data.modules.tabs().arrange(window, tabs);
        let neighbours = |ids: &[TabId]| -> HashMap<TabId, Option<TabId>> {
            let left = iter::once(None).chain(ids.iter().copied().map(Some));
            ids.iter().copied().zip(left).collect()
        };
        let before = neighbours(before);
        let after: Vec<_> = tabs.iter().map(OpenTab::id).collect();
        for (tab, left) in neighbours(&after) {
            if before.get(&tab) != Some(&left) {
                self.tell_position(tab);
            }
        }
    }

    pub(super) fn tell_modules_activated(&self, window: WindowId, tab: TabId) {
        let previous = self.data.modules.tabs().activate(tab, self.now());
        if previous != Some(tab) {
            let activation = TabActivation::new(to_module(tab), window_to_module(window));
            let activation = activation.previous(previous.map(to_module));
            self.data.modules.publish(&Event::TabActivated(activation));
        }
    }

    pub(super) fn tell_modules_closed(&mut self, window: WindowId, tab: TabId, closing: bool) {
        self.data.modules.tabs().remove(tab);
        self.data.modules.forget_tab(tab);
        self.data.modules.forget_surface(ModulePlace::Tab(tab));
        self.navigations.forget(tab);
        let closing = Closing::new(window_to_module(window))
            .tab(to_module(tab))
            .window_closing(closing);
        self.data.modules.publish(&Event::TabClosed(closing));
    }

    pub(super) fn tell_modules_navigation(&mut self, tab: TabId, step: NavigationStep) {
        if self.wants_navigations() {
            let title = self.tab(tab).map_or_default(|tab| tab.shown.title.clone());
            let events = self.navigations.step(tab, step, &title);
            self.publish(&events);
        }
    }

    pub(super) fn tab(&self, id: TabId) -> Option<&OpenTab> {
        self.window(self.window_of(id)?)?.tabs.get(id)
    }

    pub(super) fn tab_mut(&mut self, id: TabId) -> Option<&mut OpenTab> {
        self.window_mut(self.window_of(id)?)?.tabs.get_mut(id)
    }

    fn wants_navigations(&self) -> bool {
        let mut kinds = NAVIGATION_EVENTS.into_iter();
        kinds.any(|kind| self.data.modules.wants(kind))
    }

    fn publish(&self, events: &[Event]) {
        for event in events {
            self.data.modules.publish(event);
        }
    }

    /// Describes a tab only if a module wants to know about it.
    fn publish_tab(&self, kind: EventKind, tab: TabId, event: impl FnOnce(TabInfo) -> Event) {
        if self.data.modules.wants(kind)
            && let Ok(info) = self.data.modules.tabs().get(to_module(tab))
        {
            self.data.modules.publish(&event(info));
        }
    }
}
