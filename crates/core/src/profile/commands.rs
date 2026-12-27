//! Does what the user wants in the interface.

use meow_ui_protocol::{BrowserState, Menu, UiCommand, UiEvent};

use super::Profile;
use crate::{
    WindowId,
    engine::Engine,
    window::{MenuTopic, StepDirection},
};

impl<E: Engine> Profile<E> {
    #[expect(clippy::too_many_lines, reason = "a flat list of all commands")]
    pub(crate) fn command(&mut self, window: WindowId, command: UiCommand) {
        self.note_command(&command);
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
            UiCommand::Transfer { command } => self.transfer_command(window, command),
            command @ (UiCommand::ActivateTab { .. }
            | UiCommand::ActivateGroup { .. }
            | UiCommand::SetTabBarBusy { .. }
            | UiCommand::ReturnTidiedTabs
            | UiCommand::MoveTab { .. }
            | UiCommand::MoveGroup { .. }
            | UiCommand::OpenTabMenu { .. }
            | UiCommand::DescribeTabMenu { .. }
            | UiCommand::SetTabSettings { .. }) => self.bar_command(window, command),
            UiCommand::SetAppearance { appearance } => self.set_appearance(appearance),
            UiCommand::FocusInterface => self.engine().focus_interface(window),
            UiCommand::Navigate { id, input } => {
                self.end_suggestions(window);
                self.open_input(id, &input.0);
            }
            UiCommand::Suggestions { command } => self.suggestion_command(window, command),
            UiCommand::SetSearchSettings { settings } => self.set_search_settings(settings),
            UiCommand::Shortcuts { command } => self.shortcut_command(window, command),
            UiCommand::Back { id } => self.engine().go_back(id),
            UiCommand::Forward { id } => self.engine().go_forward(id),
            UiCommand::DescribeSteps => self.describe_steps(window),
            UiCommand::GoToStep { id, position } => self.go_to_step(window, id, position),
            UiCommand::Stop { id } => self.engine().stop(id),
            UiCommand::Zoom { id, step } => self.engine().zoom(id, step),
            UiCommand::ControlPage { id, action } => self.engine().control_page(id, action),
            command @ (UiCommand::ShowQuestion { .. } | UiCommand::AnswerQuestion { .. }) => {
                self.question_command(window, &command);
            }
            UiCommand::Website { command } => self.website_command(window, command),
            UiCommand::Accounts { command } => self.account_command(window, command),
            UiCommand::OpenSettings { place } => self.open_settings(window, place),
            UiCommand::OpenMenu { menu, anchor } => {
                let topic = match menu {
                    Menu::Main => Some(MenuTopic::Main),
                    Menu::Back => return self.open_steps(window, StepDirection::Back, anchor),
                    Menu::Forward => {
                        return self.open_steps(window, StepDirection::Forward, anchor);
                    }
                    Menu::Zoom => Some(MenuTopic::Zoom),
                    Menu::Website => Some(MenuTopic::Website),
                    Menu::Accounts => Some(MenuTopic::Accounts),
                    Menu::Popups => Some(MenuTopic::Popups),
                    Menu::InstallApp => Some(MenuTopic::InstallApp),
                    Menu::TabList => Some(MenuTopic::TabList),
                    _ => None,
                };
                self.open_menu(window, menu, topic, anchor);
            }
            UiCommand::ChooseMainMenuEntry { entry } => self.choose_from_main_menu(window, entry),
            UiCommand::ActivateExtension { id, anchor } => {
                self.open_extension_popup(window, &id, anchor);
            }
            command @ (UiCommand::SetExtensionEnabled { .. }
            | UiCommand::RemoveExtension { .. }
            | UiCommand::SetExtensionSettings { .. }) => self.extension_command(window, command),
            UiCommand::MinimizeWindow => self.engine().minimize_window(window),
            UiCommand::ToggleMaximizeWindow => self.engine().toggle_maximize_window(window),
            UiCommand::CloseWindow => self.request_close(window),
            UiCommand::SetModuleSetting { .. }
            | UiCommand::ResetModuleSettings { .. }
            | UiCommand::PressModuleButton { .. }
            | UiCommand::ShowModuleButton { .. } => self.module_command(window, command),
            UiCommand::ChooseAddOn
            | UiCommand::AcceptAddOn { .. }
            | UiCommand::DeclineAddOn { .. }
            | UiCommand::SetAddOnEnabled { .. }
            | UiCommand::RestartAddOn { .. }
            | UiCommand::RemoveAddOn { .. } => self.add_on_command(command),
            command @ (UiCommand::DescribeWarning { .. }
            | UiCommand::LeaveWarning { .. }
            | UiCommand::IgnoreWarning { .. }) => self.warning_command(window, &command),
            UiCommand::ControlDownload { .. }
            | UiCommand::ClearDownloads
            | UiCommand::SetDownloadSettings { .. }
            | UiCommand::ChooseDownloadFolder
            | UiCommand::CancelDownloadsAndClose => self.download_command(window, command),
            UiCommand::Bookmarks { command } => self.bookmark_command(window, command),
            UiCommand::History { command } => self.history_command(window, command),
            UiCommand::BrowsingData { command } => self.browsing_data_command(window, command),
            UiCommand::Apps { command } => self.app_command(window, command),
            UiCommand::Import { command } => self.import_command(window, command),
            UiCommand::Find { id, command } => self.find_command(id, command),
            // The application handles these, because they concern other profiles as well.
            UiCommand::SetPrivacy { .. }
            | UiCommand::SwitchProfile { .. }
            | UiCommand::OpenPrivateWindow
            | UiCommand::CreateProfile { .. }
            | UiCommand::ChangeProfile { .. }
            | UiCommand::DeleteProfile { .. }
            | UiCommand::UnlockProfile { .. }
            | UiCommand::RecoverProfile { .. }
            | UiCommand::LeaveQuestion
            | UiCommand::ProtectProfile { .. }
            | UiCommand::ChangePassword { .. }
            | UiCommand::UnprotectProfile { .. }
            | UiCommand::SetProfileOptions { .. }
            | UiCommand::SetUpdateSettings { .. }
            | UiCommand::CheckForUpdate
            | UiCommand::CheckDefaultBrowser
            | UiCommand::BecomeDefaultBrowser
            | UiCommand::InstallUpdate
            | UiCommand::RestartToUpdate
            | UiCommand::CancelDownloadsAndRestart => {}
        }
    }

    /// What the menus of the tab bar offer. They close with it.
    fn menu_command(&mut self, window: WindowId, command: &UiCommand) {
        self.close_menu(window);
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
                self.switch_extension(id, enabled);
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
            UiCommand::ActivateGroup { name } => self.activate_group(window, &name),
            UiCommand::SetTabBarBusy { busy } => self.set_tab_bar_busy(window, busy),
            UiCommand::ReturnTidiedTabs => self.return_tidied(window),
            UiCommand::MoveTab { id, before } => self.move_before(id, before),
            UiCommand::MoveGroup { name, before } => self.move_group(window, &name, before),
            UiCommand::OpenTabMenu { topic, anchor } => self.open_tab_menu(window, topic, anchor),
            UiCommand::DescribeTabMenu { topic } => self.describe_tab_menu(window, topic),
            UiCommand::SetTabSettings { settings } => self.set_tab_settings(settings),
            _ => {}
        }
    }

    fn show_everything(&self, window: WindowId) {
        let Some(shown) = self.window(window) else {
            return;
        };
        let settings = self.data.settings.get();
        let state = BrowserState {
            platform: self.shared.environment.platform,
            window: shown.state,
            app: self.describe_app_of(shown),
            tabs: shown
                .tabs
                .all()
                .iter()
                .map(|tab| tab.shown.clone())
                .collect(),
            active_tab: shown.tabs.active(),
            tab_settings: settings.tabs.clone(),
            can_transfer_tabs: self.engine().can_move_tabs(),
            extensions: self.extension_actions(),
            downloads: self.downloads.list.describe(),
            download_settings: settings.downloads.clone(),
            download_folder: self.downloads.folder.clone(),
            external_extensions: self.external_extensions(),
            extension_settings: settings.extensions.clone(),
            appearance: settings.appearance.clone(),
            module_buttons: shown.buttons.clone(),
            modules: self.describe_modules(),
            add_ons: self.data.modules.describe_add_ons(),
            add_on_installation: self.describe_installation(),
            search: settings.search.clone(),
            shortcuts: self.describe_shortcuts(),
            privacy: self.privacy(),
            profiles: self.shared.profiles(self.stored_id()),
            updates: self.shared.updates(),
            page_saved: shown.is_page_saved,
            bookmark_bar: self.bookmark_bar(),
        };
        self.emit(
            window,
            &UiEvent::Snapshot {
                state: Box::new(state),
            },
        );
    }
}
