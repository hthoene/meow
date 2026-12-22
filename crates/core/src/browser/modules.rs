//! What the browser does for modules, and what it tells them.

use meow_module_api::{
    Event, EventKind,
    event::{Closing, SettingChange, TabActivation, TabChange, TabUpdate},
    pages::ScriptResult,
    tabs::TabInfo,
    ui::PageMessage,
};
use meow_ui_protocol::{ModuleSettings, SettingValue, Tab, TabId, UiEvent};
use tracing::warn;

use super::Browser;
use crate::{
    Engine, NavigationStep, PageCommand,
    modules::{TabAction, Task, WINDOW, from_protocol, no_access, to_module},
};

const NAVIGATION_EVENTS: [EventKind; 4] = [
    EventKind::NavigationStarted,
    EventKind::NavigationCommitted,
    EventKind::NavigationFinished,
    EventKind::NavigationFailed,
];

impl<E: Engine> Browser<E> {
    /// Has to happen before the first page loads.
    pub(super) fn connect_modules(&self) {
        self.engine.set_web_hooks(self.modules.hooks());
        self.modules.wait_for_start();
        self.engine.update_isolated_scripts();
        self.modules.connect(self.engine.waker());
    }

    pub(super) fn run_module_tasks(&mut self) {
        for task in self.modules.take_tasks() {
            match task {
                Task::OpenTab { tab, opened } => {
                    let opener = tab
                        .opener
                        .and_then(|id| self.modules.tabs().resolve(id).ok());
                    let id = self.engine.open_tab(&tab.url);
                    self.add(id, opener, !tab.background);
                    // The module may have given up waiting. The tab stays.
                    let _ = opened.send(id);
                }
                Task::ChangeTab(tab, action) => self.change_tab_for_module(tab, action),
                Task::RunInPage {
                    module,
                    tab,
                    command,
                } => self.run_in_page(module, tab, command),
                Task::UpdatePageScripts => self.engine.update_isolated_scripts(),
                Task::SaveSettings { module } => self.save_module_settings(module),
                Task::Fetch {
                    module,
                    id,
                    request,
                } => {
                    self.modules.expect_fetch(id, module);
                    self.engine.fetch(id, request);
                }
                Task::CancelFetch(id) => self.engine.cancel_fetch(id),
            }
        }
    }

    fn change_tab_for_module(&mut self, tab: TabId, action: TabAction) {
        match action {
            TabAction::Close => self.engine.close_tab(tab),
            TabAction::Activate => self.activate(tab),
            TabAction::Move(index) => self.move_to(tab, index),
            TabAction::Navigate(address) => self.engine.navigate(tab, &address),
            TabAction::Reload => self.engine.reload(tab),
            TabAction::Stop => self.engine.stop(tab),
            TabAction::Back => self.engine.go_back(tab),
            TabAction::Forward => self.engine.go_forward(tab),
        }
    }

    fn move_to(&mut self, tab: TabId, index: u32) {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        let mut others = self.tabs.all().iter().filter(|other| other.id != tab);
        let before = others.nth(index).map(|other| other.id);
        if let Some(index) = self.tabs.move_before(tab, before) {
            self.report_move(tab, index);
        }
    }

    fn run_in_page(&mut self, module: usize, tab: TabId, command: PageCommand) {
        let address = self.tabs.get(tab).map(|tab| tab.url.as_str());
        let is_allowed = address.is_some_and(|address| self.modules.may_see(module, address));
        let run = match &command {
            PageCommand::Run { id, .. } => Some(*id),
            _ => None,
        };
        if let Some(run) = run {
            self.modules.expect_script(run, module);
        }
        if !is_allowed {
            if let Some(run) = run {
                let result = ScriptResult::new(run, Err(no_access()));
                self.modules.finish_script(result);
            } else {
                // The page changed while the module still answered the previous one.
                warn!("ignored a change of a page that the module has no access to");
            }
        } else if let Some((id, _)) = self.modules.stored_values(module) {
            self.engine.run_in_page(tab, &id, command);
        }
    }

    pub(super) fn receive_message(&self, module: &str, message: PageMessage) {
        if let Some(module) = self.modules.find(module)
            && self.modules.may_see(module, &message.url)
        {
            self.modules.send(module, Event::PageMessage(message));
        }
    }

    pub(super) fn describe_modules(&self) -> Vec<ModuleSettings> {
        let language = self.settings.get().appearance.language.as_deref();
        self.modules.describe(language)
    }

    pub(super) fn show_modules(&self) {
        let modules = self.describe_modules();
        self.emit(&UiEvent::ModulesChanged { modules });
    }

    pub(super) fn set_module_setting(&mut self, module: &str, key: &str, value: SettingValue) {
        self.change_options(module, &[key.to_owned()], Some(value));
    }

    pub(super) fn reset_module_settings(&mut self, module: &str) {
        let index = self.modules.find(module);
        let options = index.and_then(|module| self.modules.options(module));
        let keys: Vec<_> = options.map_or_else(Vec::new, |options| {
            options.keys().map(str::to_owned).collect()
        });
        self.change_options(module, &keys, None);
    }

    /// Sets these settings of a module to a value or to their defaults, as the user wishes.
    fn change_options(&mut self, module: &str, keys: &[String], value: Option<SettingValue>) {
        let Some(module) = self.modules.find(module) else {
            return;
        };
        let value = value.map(from_protocol);
        for key in keys {
            let Some(options) = self.modules.options(module) else {
                return;
            };
            let changed = match value.clone() {
                Some(value) => options.set(key, value),
                None => options.reset(key),
            };
            match changed.and_then(|changed| Ok(changed.then_some(options.get(key)?))) {
                Ok(Some(value)) => {
                    let change = SettingChange::new(key.as_str(), value);
                    self.modules.send(module, Event::SettingChanged(change));
                }
                Ok(None) => {}
                Err(cause) => warn!(%cause, "the interface sent an invalid setting"),
            }
        }
        self.save_module_settings(module);
    }

    fn save_module_settings(&mut self, module: usize) {
        if let Some((id, values)) = self.modules.stored_values(module) {
            self.settings.update(|settings| {
                if values.is_empty() {
                    settings.modules.remove(&id);
                } else {
                    settings.modules.insert(id, values);
                }
            });
        }
        self.show_modules();
    }

    pub(super) fn tell_modules_opened(&self, index: usize, tab: &Tab) {
        self.modules.tabs().insert(index, tab.clone());
        self.publish_tab(EventKind::TabCreated, tab.id, Event::TabCreated);
    }

    pub(super) fn tell_modules_updated(&mut self, before: &Tab, tab: &Tab) {
        self.modules.tabs().update(tab);
        let changes = [
            (TabChange::Url, before.url != tab.url),
            (TabChange::Title, before.title != tab.title),
            (TabChange::Favicon, before.icon != tab.icon),
            (TabChange::Loading, before.loading != tab.loading),
        ];
        let changes = changes.into_iter().filter(|(_, is_changed)| *is_changed);
        let changes: Vec<_> = changes.map(|(change, _)| change).collect();
        if !changes.is_empty() {
            self.publish_tab(EventKind::TabUpdated, tab.id, |info| {
                Event::TabUpdated(TabUpdate::new(info, changes))
            });
        }
        if before.url != tab.url && self.wants_navigations() {
            let events = self
                .navigations
                .address_changed(tab.id, &tab.url, &tab.title);
            self.publish(&events);
        }
    }

    pub(super) fn tell_modules_moved(&self, tab: TabId, index: usize) {
        self.modules.tabs().move_to(tab, index);
        self.publish_tab(EventKind::TabUpdated, tab, |info| {
            Event::TabUpdated(TabUpdate::new(info, vec![TabChange::Position]))
        });
    }

    pub(super) fn tell_modules_activated(&self, tab: TabId) {
        let previous = self.modules.tabs().activate(tab);
        if previous != Some(tab) {
            let activation = TabActivation::new(to_module(tab), WINDOW);
            let activation = activation.previous(previous.map(to_module));
            self.modules.publish(&Event::TabActivated(activation));
        }
    }

    pub(super) fn tell_modules_closed(&mut self, tab: TabId) {
        self.modules.tabs().remove(tab);
        self.navigations.forget(tab);
        let closing = Closing::new(WINDOW)
            .tab(to_module(tab))
            .window_closing(self.closing);
        self.modules.publish(&Event::TabClosed(closing));
    }

    pub(super) fn tell_modules_navigation(&mut self, tab: TabId, step: NavigationStep) {
        if self.wants_navigations() {
            let title = self.tabs.get(tab).map_or("", |tab| &tab.title);
            let events = self.navigations.step(tab, step, title);
            self.publish(&events);
        }
    }

    fn wants_navigations(&self) -> bool {
        let mut kinds = NAVIGATION_EVENTS.into_iter();
        kinds.any(|kind| self.modules.wants(kind))
    }

    fn publish(&self, events: &[Event]) {
        for event in events {
            self.modules.publish(event);
        }
    }

    /// Describes a tab only if a module wants to know about it.
    fn publish_tab(&self, kind: EventKind, tab: TabId, event: impl FnOnce(TabInfo) -> Event) {
        if self.modules.wants(kind)
            && let Ok(info) = self.modules.tabs().get(to_module(tab))
        {
            self.modules.publish(&event(info));
        }
    }
}
