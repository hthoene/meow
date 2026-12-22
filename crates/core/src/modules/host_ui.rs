//! Commands, pages and panels for modules.

use std::sync::mpsc::channel;

use meow_module_api::{
    Error, Result,
    tabs::{TabId, WindowId},
    ui::{CommandState, MenuItem, Suggestion, SuggestionQueryId, SurfaceId, Ui},
};
use meow_ui_protocol as protocol;

use super::{
    host::{ModuleHost, check_json},
    host_tabs::wait_for,
    mailbox::Task,
    own_pages,
    surfaces::can_open,
    tab_list::{to_module, window_from_module},
    weight::Weight,
};
use crate::ModulePlace;

impl ModuleHost {
    fn check_command(&self, command: &str) -> Result<()> {
        let mut known = self.shown.commands.iter();
        let is_known = known.any(|known| known.id == command);
        is_known
            .then_some(())
            .ok_or_else(|| Error::not_found("the command"))
    }

    fn change_command(
        &self,
        command: &str,
        tab: Option<protocol::TabId>,
        state: Option<CommandState>,
    ) -> Result<()> {
        self.check_command(command)?;
        let weight = state.as_ref().map_or_default(Weight::weight);
        let kept = self.allowance.keep(weight)?;
        self.post_kept(Task::SetCommandState {
            module: self.index,
            command: command.to_owned(),
            tab,
            state,
            kept,
        });
        Ok(())
    }

    fn place_of(&self, surface: SurfaceId) -> Result<ModulePlace> {
        let place = self.shared.surfaces.find(self.index, surface);
        place.ok_or_else(|| Error::not_found("the page or panel"))
    }

    fn send_to_pages(&self, places: Vec<ModulePlace>, json: &str) -> Result<()> {
        check_json(json)?;
        // Every page gets a copy.
        let kept = self
            .allowance
            .pass(json.len().saturating_mul(places.len()))?;
        self.post_kept(Task::SendToPages {
            module: self.module.clone(),
            places,
            message: format!("{{\"message\":{json}}}"),
            kept,
        });
        Ok(())
    }
}

impl Ui for ModuleHost {
    fn set_command_state(&self, command: &str, state: CommandState) -> Result<()> {
        self.change_command(command, None, Some(state))
    }

    fn set_tab_command_state(
        &self,
        command: &str,
        tab: TabId,
        state: Option<CommandState>,
    ) -> Result<()> {
        let tab = self.shared.tabs.resolve(tab)?;
        self.change_command(command, Some(tab), state)
    }

    fn set_menu(&self, command: &str, items: Vec<MenuItem>) -> Result<()> {
        self.check_command(command)?;
        let weight = items.iter().map(Weight::weight).sum();
        let kept = self.allowance.keep(weight)?;
        self.post_kept(Task::SetMenu {
            module: self.index,
            command: command.to_owned(),
            items,
            kept,
        });
        Ok(())
    }

    fn open_page(&self, path: &str) -> Result<TabId> {
        let name = path.split(['?', '#']).next().unwrap_or_default();
        if !self.shown.pages.iter().any(|page| page.path == name) {
            return Err(Error::not_found("the page"));
        }
        let address = own_pages::address(&self.module, path);
        let (opened, id) = channel();
        self.post(address.len(), Task::OpenPage { address, opened })?;
        Ok(to_module(wait_for(&id)?))
    }

    fn open_panel(&self, panel: &str, window: Option<WindowId>) -> Result<SurfaceId> {
        let mut panels = self.shown.panels.iter();
        let declared = panels.find(|declared| declared.id == panel);
        if !can_open(declared.ok_or_else(|| Error::not_found("the panel"))?) {
            return Err(Error::unsupported("a panel that is no popup"));
        }
        let mut buttons = self.shown.toolbar.iter();
        let button = buttons.find(|button| button.panel.as_deref() == Some(panel));
        let button = button.ok_or_else(|| Error::unsupported("a popup without a button"))?;
        let window = window.map(window_from_module);
        if window.is_some() {
            self.shared.tabs.all(window)?;
        }
        let surface = self.shared.next_surface();
        let (opened, is_open) = channel();
        let task = Task::OpenPanel {
            module: self.index,
            command: button.command.clone(),
            window,
            surface,
            opened,
        };
        self.post(0, task)?;
        if wait_for(&is_open)? {
            Ok(surface)
        } else {
            Err(Error::not_found("the visible button of the panel"))
        }
    }

    fn close(&self, surface: SurfaceId) -> Result<()> {
        let place = self.place_of(surface)?;
        self.post(0, Task::CloseSurface(place))
    }

    fn post_message(&self, surface: SurfaceId, json: &str) -> Result<()> {
        self.send_to_pages(vec![self.place_of(surface)?], json)
    }

    fn broadcast(&self, name: &str, json: &str) -> Result<()> {
        let is_page = self.shown.pages.iter().any(|page| page.path == name);
        if !is_page && !self.shown.panels.iter().any(|panel| panel.id == name) {
            return Err(Error::not_found("the page or panel"));
        }
        self.send_to_pages(self.shared.surfaces.named(self.index, name), json)
    }

    fn suggest(&self, _query: SuggestionQueryId, _suggestions: Vec<Suggestion>) -> Result<()> {
        Err(Error::unsupported("suggestions"))
    }
}
