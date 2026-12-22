//! Does what the user wants in the interface.

use meow_ui_protocol::{TabId, UiCommand};

use super::Profile;
use crate::{WindowId, address, engine::Engine};

impl<E: Engine> Profile<E> {
    pub(crate) fn command(&mut self, window: WindowId, command: UiCommand) {
        self.note_command(&command);
        let engine = self.engine();
        match command {
            UiCommand::Ready => self.show_everything(window),
            UiCommand::Resized {
                height,
                left,
                right,
            } => self.resize_bars(window, height, left, right),
            UiCommand::NewTab => self.open_empty_tab(window),
            command @ (UiCommand::CloseTab { .. }
            | UiCommand::Reload { .. }
            | UiCommand::PinTab { .. }
            | UiCommand::DuplicateTab { .. }
            | UiCommand::CloseOtherTabs { .. }
            | UiCommand::CloseTabsAfter { .. }
            | UiCommand::ReopenTab { .. }) => self.menu_command(window, &command),
            command @ (UiCommand::ActivateTab { .. }
            | UiCommand::SetTabBarBusy { .. }
            | UiCommand::ReturnTidiedTabs
            | UiCommand::MoveTab { .. }
            | UiCommand::OpenTabMenu { .. }
            | UiCommand::DescribeTabMenu { .. }
            | UiCommand::SetTabSettings { .. }) => self.bar_command(window, command),
            UiCommand::SetAppearance { appearance } => self.set_appearance(appearance),
            UiCommand::FocusInterface => engine.focus_interface(window),
            UiCommand::Navigate { id, input } => self.open_input(id, &input.0),
            UiCommand::Back { id } => engine.go_back(id),
            UiCommand::Forward { id } => engine.go_forward(id),
            UiCommand::Stop { id } => engine.stop(id),
            UiCommand::OpenSettings { place } => self.open_settings(window, place),
            UiCommand::OpenMenu { .. } | UiCommand::ActivateExtension { .. } => {
                self.open_popup(window, command);
            }
            command @ (UiCommand::SetExtensionEnabled { .. }
            | UiCommand::RemoveExtension { .. }
            | UiCommand::SetExtensionSettings { .. }) => self.extension_command(window, command),
            UiCommand::MinimizeWindow => engine.minimize_window(window),
            UiCommand::ToggleMaximizeWindow => engine.toggle_maximize_window(window),
            UiCommand::CloseWindow => self.close_window(window),
            UiCommand::SetModuleSetting { .. }
            | UiCommand::ResetModuleSettings { .. }
            | UiCommand::PressModuleButton { .. }
            | UiCommand::ShowModuleButton { .. } => self.module_command(window, command),
            command @ (UiCommand::DescribeWarning { .. }
            | UiCommand::LeaveWarning { .. }
            | UiCommand::IgnoreWarning { .. }) => self.warning_command(window, &command),
            // The application handles these, because they concern other profiles as well.
            UiCommand::SetPrivacy { .. }
            | UiCommand::SwitchProfile { .. }
            | UiCommand::OpenGuestWindow
            | UiCommand::CreateProfile { .. }
            | UiCommand::ChangeProfile { .. }
            | UiCommand::DeleteProfile { .. }
            | UiCommand::SetProfileOptions { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate => {}
        }
    }

    /// Opens what the user typed into the address bar.
    fn open_input(&mut self, tab: TabId, input: &str) {
        let settings = self.data.settings.get();
        let address = address::resolve(input, &settings.search_address, self.upgrades());
        if let Some(address) = address {
            self.enter(tab, &address);
        }
    }

    /// What the menus of the tab bar offer. They close with it.
    fn menu_command(&mut self, window: WindowId, command: &UiCommand) {
        self.close_tab_menu(window);
        match command {
            UiCommand::CloseTab { id } => self.close_tab(*id),
            UiCommand::Reload { id } => self.reload(*id),
            UiCommand::PinTab { id, pinned } => self.pin(*id, *pinned),
            UiCommand::DuplicateTab { id } => self.duplicate(*id),
            UiCommand::CloseOtherTabs { id } => self.close_others(*id),
            UiCommand::CloseTabsAfter { id } => self.close_after(*id),
            UiCommand::ReopenTab { id } => self.reopen_tab(window, *id),
            _ => {}
        }
    }

    fn warning_command(&mut self, window: WindowId, command: &UiCommand) {
        match command {
            UiCommand::DescribeWarning { id } => self.describe_warning(window, *id),
            UiCommand::LeaveWarning { id } => self.leave_warning(*id),
            UiCommand::IgnoreWarning { id } => self.ignore_warning(window, *id),
            _ => {}
        }
    }

    fn extension_command(&mut self, window: WindowId, command: UiCommand) {
        match command {
            UiCommand::SetExtensionEnabled { id, enabled } => {
                self.set_extension_enabled(id, enabled);
            }
            UiCommand::RemoveExtension { id } => self.remove_extension(window, &id),
            UiCommand::SetExtensionSettings { settings } => self.set_extension_settings(settings),
            _ => {}
        }
    }

    /// What happens in the tab bar around the tabs.
    fn bar_command(&mut self, window: WindowId, command: UiCommand) {
        match command {
            UiCommand::ActivateTab { id } => self.activate_from_bar(window, id),
            UiCommand::SetTabBarBusy { busy } => self.set_tab_bar_busy(window, busy),
            UiCommand::ReturnTidiedTabs => self.return_tidied(window),
            UiCommand::MoveTab { id, before } => self.move_before(id, before),
            UiCommand::OpenTabMenu { topic, anchor } => self.open_tab_menu(window, topic, anchor),
            UiCommand::DescribeTabMenu { topic } => self.describe_tab_menu(window, topic),
            UiCommand::SetTabSettings { settings } => self.set_tab_settings(settings),
            _ => {}
        }
    }
}
