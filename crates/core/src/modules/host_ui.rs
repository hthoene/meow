//! Commands for modules.

use meow_module_api::{
    Error, Result,
    tabs::{TabId, WindowId},
    ui::{CommandState, MenuItem, Suggestion, SuggestionQueryId, SurfaceId, Ui},
};
use meow_ui_protocol as protocol;

use super::{host::ModuleHost, mailbox::Task};

impl ModuleHost {
    fn change_command(
        &self,
        command: &str,
        tab: Option<protocol::TabId>,
        state: Option<CommandState>,
    ) -> Result<()> {
        if !self.commands.iter().any(|known| known == command) {
            return Err(Error::not_found("the command"));
        }
        self.shared.mailbox.post(Task::SetCommandState {
            module: self.index,
            command: command.to_owned(),
            tab,
            state,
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

    fn set_menu(&self, _command: &str, _items: Vec<MenuItem>) -> Result<()> {
        Err(Error::unsupported("menus"))
    }

    fn open_page(&self, _path: &str) -> Result<TabId> {
        Err(Error::unsupported("own pages"))
    }

    fn open_panel(&self, _panel: &str, _window: Option<WindowId>) -> Result<SurfaceId> {
        Err(Error::unsupported("panels"))
    }

    fn close(&self, _surface: SurfaceId) -> Result<()> {
        Err(Error::unsupported("own pages and panels"))
    }

    fn post_message(&self, _surface: SurfaceId, _json: &str) -> Result<()> {
        Err(Error::unsupported("own pages and panels"))
    }

    fn broadcast(&self, _name: &str, _json: &str) -> Result<()> {
        Err(Error::unsupported("own pages and panels"))
    }

    fn suggest(&self, _query: SuggestionQueryId, _suggestions: Vec<Suggestion>) -> Result<()> {
        Err(Error::unsupported("suggestions"))
    }
}
