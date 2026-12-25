//! What the engine reports about a profile, its windows and its tabs.

use meow_ui_protocol::{TabId, UiEvent};

use super::Profile;
use crate::{
    ModulePlace, WindowId,
    engine::{Engine, PagePlace, ProfileEvent, Reminder, TabEvent, WindowEvent},
    opening::Opening,
    tabs::Place,
};

impl<E: Engine> Profile<E> {
    pub(crate) fn profile_event(&mut self, event: ProfileEvent) {
        match event {
            ProfileEvent::Ready => self.begin(),
            ProfileEvent::PageRequested { address, place } => {
                self.open_requested(None, address, place, None);
            }
            ProfileEvent::ExtensionsChanged(extensions) => self.change_extensions(extensions),
            ProfileEvent::ExtensionChangeFailed(id) => self.report_failed_extension(id),
            ProfileEvent::Woken => {
                self.run_module_tasks();
                self.find_missing_downloads();
                self.use_chosen_folder();
                self.show_found_programs();
                self.continue_installation();
                self.receive_history();
                self.receive_import();
                self.receive_accounts();
            }
            ProfileEvent::Reminded(Reminder::SaveTabs) => self.save_tabs(),
            ProfileEvent::Reminded(Reminder::LoadPinnedTabs) => self.load_pinned_tabs(),
            ProfileEvent::Reminded(Reminder::LoadsTooLong(tab)) => self.stop_waiting_for(tab),
            ProfileEvent::Reminded(Reminder::SaveAccounts) => self.save_accounts(),
            ProfileEvent::Reminded(Reminder::AccountStep(step)) => self.expire_account_step(step),
            ProfileEvent::AccountsRead(data) => self.accounts_read(data),
            ProfileEvent::AccountsReplaced { succeeded } => self.accounts_replaced(succeeded),
            ProfileEvent::AccountsLost => self.lose_accounts(),
            ProfileEvent::Download(report) => self.change_download(report),
            ProfileEvent::DownloadFolder(folder) => self.change_download_folder(folder),
            ProfileEvent::DataCleared { is_complete } => self.finish_clearing(is_complete),
            ProfileEvent::PasswordsImported(imported) => self.finish_passwords(imported),
            ProfileEvent::CacheMeasured { size_bytes } => {
                self.emit_to_all(&UiEvent::CacheMeasured { size_bytes });
            }
            // The application waits for it, because the profile is closed by then.
            ProfileEvent::Released { .. } | ProfileEvent::Reminded(Reminder::ShowProgress) => {}
            ProfileEvent::FetchFinished(result) => {
                let result = self.receive_manifest(result);
                if let Some(result) = result.and_then(|result| self.receive_searches(result)) {
                    self.data.modules.finish_fetch(result);
                }
            }
            ProfileEvent::ScriptFinished(result) => self.data.modules.finish_script(result),
        }
    }

    pub(crate) fn window_event(&mut self, window: WindowId, event: WindowEvent) {
        match event {
            // The application decodes them, because some do not concern this profile alone.
            WindowEvent::InterfaceMessage(_) => {}
            WindowEvent::PageRequested {
                address,
                place,
                source,
            } => {
                self.open_requested(Some(window), address, place, source);
            }
            WindowEvent::PanelMessage { address, json } => {
                let place = ModulePlace::Panel(window);
                self.data.modules.receive_from_page(place, &address, json);
            }
            WindowEvent::Shortcut { key, is_repeated } => {
                self.note_use();
                self.press(window, key, is_repeated);
            }
            WindowEvent::Changed(state) => {
                let Some(position) = self.windows.iter().position(|known| known.id == window)
                else {
                    return;
                };
                let mut changed = self.windows.remove(position);
                let is_new = changed.state != state;
                changed.state = state;
                let position = if state.focused { 0 } else { position };
                self.windows.insert(position, changed);
                if is_new && state.focused {
                    self.note_use();
                }
                if is_new {
                    self.emit(window, &UiEvent::WindowChanged { window: state });
                }
            }
            WindowEvent::Placed(place) => {
                if let Some(window) = self.window_mut(window) {
                    window.place = Some(place);
                    self.remember_tabs();
                }
            }
            WindowEvent::PopupChanged { is_open } => self.change_popup(window, is_open),
            WindowEvent::TitleBarClicked(pointer) => {
                self.emit(window, &UiEvent::TitleBarClicked { pointer });
            }
            WindowEvent::CloseRequested => self.request_close(window),
            WindowEvent::Closed => {
                self.forget_window(window);
                self.forget_bar(window);
                self.data.modules.tabs().remove_window(window);
                self.data.modules.forget_surface(ModulePlace::Panel(window));
            }
        }
    }

    pub(crate) fn tab_event(&mut self, tab: TabId, event: TabEvent) {
        match event {
            TabEvent::Opened(new) => self.add_opened(tab, &new),
            TabEvent::Closed => self.close(tab),
            TabEvent::Unloaded => self.page_unloaded(tab),
            TabEvent::UseKnown { is_used } => {
                self.learn_use(tab, is_used);
                self.learn_use_for_accounts(tab, is_used);
            }
            TabEvent::Kept => self.keep_open(tab),
            TabEvent::FellAsleep => self.fall_asleep(tab),
            TabEvent::Changed(change) => self.change_tab(tab, change),
            TabEvent::Navigation(step) => self.follow(tab, step),
            TabEvent::PageFailed(failure) => self.show_error(tab, failure),
            TabEvent::ErrorPageLeft => self.leave_page(tab, true),
            TabEvent::PageBlocked { address, warning } => self.warn(tab, address, warning),
            TabEvent::OnlyDownloaded => self.close_unless_last(tab),
            TabEvent::ProgramRequested {
                address,
                page,
                is_clicked,
            } => self.ask_for_program(tab, address, &page, is_clicked),
            TabEvent::PermissionRequested(request) => self.ask_for_permission(tab, request),
            TabEvent::PermissionWithdrawn(request) => self.withdraw_permission(tab, request),
            TabEvent::DialogRequested(request) => self.open_dialog(tab, request),
            TabEvent::DialogWithdrawn(dialog) => self.withdraw_dialog(tab, dialog),
            TabEvent::PopupBlocked(popup) => {
                self.update_tab(tab, |tab| tab.blocked_popups.push(popup));
            }
            TabEvent::ManifestFound { page, manifest } => self.find_offer(tab, &page, &manifest),
            TabEvent::AppIcons(icons) => self.receive_app_icons(tab, icons),
            TabEvent::PageMessage { module, message } => self.receive_message(&module, message),
            TabEvent::MenuChosen { choice, target } => self.choose_from_menu(tab, choice, target),
            TabEvent::SearchRequested { terms } => self.search_from_page(tab, &terms),
            TabEvent::FindRequested(step) => self.request_find(tab, step),
            TabEvent::FindTyped(command) => self.type_into_find_bar(tab, command),
            TabEvent::FindResult(result) => self.show_find_result(tab, Some(result)),
            TabEvent::ModulePageMessage { address, json } => {
                let place = ModulePlace::Tab(tab);
                self.data.modules.receive_from_page(place, &address, json);
            }
        }
    }

    /// Without a window, the last one with tabs is the place for it.
    pub(super) fn open_requested(
        &mut self,
        asked_in: Option<WindowId>,
        address: String,
        place: PagePlace,
        source: Option<TabId>,
    ) {
        let foreground = match place {
            PagePlace::Tab { foreground } => foreground,
            PagePlace::Window => return self.open_window(Opening::address(address).addresses.0),
            // The application opens it, because it belongs to another profile.
            PagePlace::PrivateWindow => return,
        };
        let own = asked_in.filter(|window| !self.is_app_window(*window));
        let Some(window) = own.or_else(|| self.window_beside_apps()) else {
            return self.open_window(Opening::address(address).addresses.0);
        };
        let from = asked_in.or_else(|| self.windows.first().map(|window| window.id));
        if foreground && from.is_some_and(|from| self.is_app_window(from)) {
            self.engine().focus_window(window);
        }
        if address.is_empty() {
            self.open_new_tab_page(window);
        } else {
            let active = self.window(window).and_then(|window| window.tabs.active());
            let place = active.map_or(Place::End, Place::After);
            let account = self.account_for(source, &address);
            self.open_tab_with(account, window, &address, place, foreground);
        }
    }
}
