//! The context menu of pages: the useful entries of Chrome, and those of modules below.

use cef::{
    Browser, CefString, ContextMenuHandler, ContextMenuMediaType, ContextMenuParams, EventFlags,
    Frame, ImplContextMenuHandler, ImplContextMenuParams, ImplFrame, ImplMenuModel, MenuModel,
    WrapContextMenuHandler, rc::Rc, sys::cef_menu_id_t, wrap_context_menu_handler,
};
use meow_core::{
    BrowserAction, ClickTarget, MediaKind, MenuAction, MenuChoice, MenuEntry, PagePlace, TabEvent,
    TabId,
};

use crate::{
    chrome_entries,
    client::Role,
    commands::source_address,
    keys, state,
    tools::{PRINT, SAVE_PAGE, VIEW_SOURCE},
};

// From `cef_command_ids.h`, which the crate does not contain.
const BACK: i32 = 33000;
const FORWARD: i32 = 33001;
const RELOAD: i32 = 33002;
const INSPECT: i32 = 50162;
const OPEN_LINK_PRIVATELY: i32 = 50102;
const VIEW_FRAME_SOURCE: i32 = 50181;
/// Search for the selection, in the panel of Chrome or in a new tab.
const SEARCH: [i32; 2] = [50191, 50192];

/// Entries of Chrome that show the shortcut for something that the browser does.
const WITH_SHORTCUT: [(i32, BrowserAction); 7] = [
    (BACK, BrowserAction::Back),
    (FORWARD, BrowserAction::Forward),
    (RELOAD, BrowserAction::Reload),
    (SAVE_PAGE, BrowserAction::SavePage),
    (PRINT, BrowserAction::Print),
    (VIEW_SOURCE, BrowserAction::PageSource),
    (INSPECT, BrowserAction::InspectElement),
];

const FIRST_ID: i32 = cef_menu_id_t::MENU_ID_USER_FIRST as i32;
const LAST_ID: i32 = cef_menu_id_t::MENU_ID_USER_LAST as i32;

/// The menu that is open or was open last.
pub(crate) struct OpenMenu {
    target: ClickTarget,
    /// By the number of the entry. None for those that open another menu.
    choices: Vec<Option<MenuChoice>>,
}

wrap_context_menu_handler! {
    pub(crate) struct ContextMenu {
        tab: TabId,
    }

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(params), Some(model)) = (params, model) else {
                return;
            };
            chrome_entries::tidy(model);
            show_shortcuts(self.tab, model);
            // Chrome's title promises a window that Meow does not have.
            let title = state::with(|state| state.private_link_title(self.tab)).flatten();
            match title {
                Some(title) => {
                    model.set_label(OPEN_LINK_PRIVATELY, Some(&CefString::from(title)));
                }
                None => {
                    model.remove(OPEN_LINK_PRIVATELY);
                }
            }
            let target = describe(params);
            // Chrome searches with its own setting.
            if let Some(selection) = &target.selection
                && let Some(title) = state::with(|state| state.search_title(self.tab, selection)).flatten()
            {
                for command in SEARCH {
                    model.set_label(command, Some(&CefString::from(&*title.replace('&', "&&"))));
                }
            }
            let entries = state::with(|state| state.page_menu(self.tab, &target));
            let mut choices = Vec::new();
            add(model, entries.unwrap_or_default(), &mut choices);
            let menu = OpenMenu { target, choices };
            state::with(|state| state.open_menu.replace(Some(menu)));
        }

        fn on_context_menu_command(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            command_id: i32,
            _event_flags: EventFlags,
        ) -> i32 {
            if command_id == VIEW_FRAME_SOURCE {
                let address = frame.map_or_default(|frame| CefString::from(&frame.url()).to_string());
                if let (Some(browser), Some(address)) = (browser, source_address(&address)) {
                    let (role, place) = (Role::Tab(self.tab), PagePlace::Tab { foreground: true });
                    state::with(|state| state.request_page(role, browser, address, place));
                }
                return 1;
            }
            if let Some(params) = params.filter(|_| SEARCH.contains(&command_id)) {
                let terms = CefString::from(&params.selection_text()).to_string();
                state::with(|state| {
                    state.emit_for_tab(self.tab, TabEvent::SearchRequested { terms });
                });
                return 1;
            }
            let Ok(index) = usize::try_from(command_id - FIRST_ID) else {
                return 0;
            };
            let chosen = state::with(|state| {
                let menu = state.open_menu.take()?;
                let choice = menu.choices.into_iter().nth(index)??;
                let target = menu.target;
                state.emit_for_tab(self.tab, TabEvent::MenuChosen { choice, target });
                Some(())
            });
            chosen.flatten().is_some().into()
        }
    }
}

/// Chrome knows only its own combinations.
fn show_shortcuts(tab: TabId, model: &MenuModel) {
    for (command, action) in WITH_SHORTCUT {
        if model.index_of(command) < 0 {
            continue;
        }
        model.remove_accelerator(command);
        let key = state::with(|state| state.key_of(tab, action)).flatten();
        if let Some(key) = key
            && let Some(code) = keys::code(key.key)
            && !key.control
        {
            model.set_accelerator(
                command,
                code,
                key.shift.into(),
                key.command.into(),
                key.alt.into(),
            );
        }
    }
}

fn describe(params: &ContextMenuParams) -> ClickTarget {
    let present = |text: String| (!text.is_empty()).then_some(text);
    let media_kind = match params.media_type() {
        ContextMenuMediaType::IMAGE => Some(MediaKind::Image),
        ContextMenuMediaType::VIDEO | ContextMenuMediaType::AUDIO => Some(MediaKind::Player),
        _ => None,
    };
    ClickTarget {
        link: present(CefString::from(&params.link_url()).to_string()),
        media: present(CefString::from(&params.source_url()).to_string())
            .filter(|_| media_kind.is_some()),
        media_kind,
        selection: present(CefString::from(&params.selection_text()).to_string()),
        is_editable: params.is_editable() != 0,
    }
}

fn add(model: &MenuModel, entries: Vec<MenuEntry>, choices: &mut Vec<Option<MenuChoice>>) {
    for entry in entries {
        let id = i32::try_from(choices.len()).map_or(LAST_ID, |number| FIRST_ID + number);
        if id >= LAST_ID {
            return;
        }
        if entry.has_line_above && model.count() > 0 {
            model.add_separator();
        }
        // A single `&` would underline the next letter.
        let title = CefString::from(&*entry.title.replace('&', "&&"));
        match entry.action {
            MenuAction::Invoke(choice) => {
                choices.push(Some(choice));
                if entry.is_checked {
                    model.add_check_item(id, Some(&title));
                    model.set_checked(id, 1);
                } else {
                    model.add_item(id, Some(&title));
                }
            }
            MenuAction::Open(entries) => {
                choices.push(None);
                if let Some(submenu) = model.add_sub_menu(id, Some(&title)) {
                    add(&submenu, entries, choices);
                }
            }
        }
        model.set_enabled(id, entry.is_enabled.into());
    }
}
