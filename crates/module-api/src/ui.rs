//! Commands, menus, own surfaces and suggestions while the module runs.

use crate::{
    error::{Error, Result},
    tabs::{TabId, WindowId},
};

id! {
    /// An open page or panel of the module.
    pub struct SurfaceId;
}

id! {
    /// A question for suggestions in the address bar.
    pub struct SuggestionQueryId;
}

names! {
    /// How the user triggered a command.
    #[derive(Default)]
    pub enum CommandSource {
        /// From the command palette.
        #[default]
        Palette = "palette",
        /// With its keyboard shortcut.
        Shortcut = "shortcut",
        /// From a menu.
        Menu = "menu",
        /// With its toolbar button.
        Toolbar = "toolbar",
    }
}

record! {
    /// The user triggered a command.
    pub struct CommandInvocation {
        /// The command.
        command: String,
        ;
        /// How it was triggered.
        source: CommandSource,
        /// Value of the chosen [`MenuItem`].
        argument: Option<String>,
        /// Window it was triggered in.
        window: Option<WindowId>,
        /// Tab it was triggered for.
        tab: Option<TabId>,
        /// Address of the page. Only with access to tabs, or to this page.
        page_url: Option<String>,
        /// Address of the link under the pointer.
        link_url: Option<String>,
        /// Address of the image, sound or video under the pointer.
        media_url: Option<String>,
        /// The selected text.
        selection: Option<String>,
    }
}

record! {
    /// Appearance of a command wherever it is shown. Replaces the previous one completely.
    #[derive(Default)]
    pub struct CommandState {
        ;
        /// Label, the declared one by default. Shown in the user's language if the manifest translates it.
        title: Option<String>,
        /// Icon, the declared one by default.
        icon: Option<String>,
        /// Show it greyed out.
        disabled: bool,
        /// Do not show it at all.
        hidden: bool,
        /// Show it as switched on.
        checked: bool,
        /// Short text on its toolbar button, such as a count.
        badge: String,
    }
}

record! {
    /// An entry of a menu that the module fills while it runs.
    pub struct MenuItem {
        /// Label. Shown in the user's language if the manifest translates it.
        title: String,
        /// Reported as [`CommandInvocation::argument`] when the user chooses it.
        argument: String,
        ;
        /// Icon.
        icon: Option<String>,
        /// Show it greyed out.
        disabled: bool,
        /// Show it as switched on.
        checked: bool,
        /// Draw a line above it.
        separator: bool,
        /// Entries of a submenu.
        children: Vec<MenuItem>,
    }
}

record! {
    /// A message from an own page or panel.
    pub struct SurfaceMessage {
        /// The page or panel. Answer it with [`Ui::post_message`].
        surface: SurfaceId,
        /// Path of the page or name of the panel.
        name: String,
        /// The message as JSON.
        json: String,
        ;
    }
}

record! {
    /// A message from one of the module's scripts in a web page.
    ///
    /// The page can influence it. Treat it as untrusted input.
    pub struct PageMessage {
        /// The tab. Answer it with [`Pages::post_message`](crate::pages::Pages::post_message).
        tab: TabId,
        /// Address of the document that sent it.
        url: String,
        /// The message as JSON.
        json: String,
        ;
        /// It comes from the page itself, not from a frame in it.
        main_frame: bool,
    }
}

record! {
    /// The user types in the address bar.
    pub struct SuggestionQuery {
        /// The question.
        id: SuggestionQueryId,
        /// What the user typed so far.
        text: String,
        ;
        /// Largest useful number of suggestions.
        limit: u32,
        /// It was typed in a private window.
        private: bool,
    }
}

record! {
    /// A suggestion for the address bar.
    pub struct Suggestion {
        /// Main text.
        title: String,
        /// Address it opens.
        url: String,
        ;
        /// Further text, the address by default.
        subtitle: Option<String>,
        /// Icon, or the address of a page's icon.
        icon: Option<String>,
        /// How well it fits, from 0 to 1000. Suggestions of all modules are sorted by it.
        relevance: u32,
        /// Switch to this tab instead of loading the address.
        tab: Option<TabId>,
    }
}

/// Changes what the module shows in the browser. Needs no permission.
///
/// Commands, pages and panels must be declared in
/// [`Manifest::contributes`](crate::Manifest::contributes).
///
/// An own page or panel talks to the module with `meow.postMessage(value)` and `meow.onMessage(callback)`.
pub trait Ui {
    /// Changes how a command looks.
    fn set_command_state(&self, command: &str, state: CommandState) -> Result<()>;

    /// Changes how a command looks while this tab is the visible one of its window, such as a button that
    /// depends on the website. It replaces the state from [`Self::set_command_state`] completely until it is
    /// taken back with `None` or the tab closes. It stays when the tab shows another page.
    fn set_tab_command_state(
        &self,
        command: &str,
        tab: TabId,
        state: Option<CommandState>,
    ) -> Result<()> {
        let _ = (command, tab, state);
        Err(Error::unsupported("the state of a command in one tab"))
    }

    /// Turns a command's menu entries into a submenu with these items. An empty list turns them back.
    fn set_menu(&self, command: &str, items: Vec<MenuItem>) -> Result<()>;

    /// Opens an own page in a tab, or switches to it if it is open. `path` can have a query and fragment.
    fn open_page(&self, path: &str) -> Result<TabId>;

    /// Opens a panel in a window, the last active one by default.
    fn open_panel(&self, panel: &str, window: Option<WindowId>) -> Result<SurfaceId>;

    /// Closes an own page or panel.
    fn close(&self, surface: SurfaceId) -> Result<()>;

    /// Sends a JSON value to an own page or panel.
    fn post_message(&self, surface: SurfaceId, json: &str) -> Result<()>;

    /// Sends a JSON value to every open page or panel called `name`.
    fn broadcast(&self, name: &str, json: &str) -> Result<()>;

    /// Answers a question for suggestions. Answers to an outdated question are ignored.
    fn suggest(&self, query: SuggestionQueryId, suggestions: Vec<Suggestion>) -> Result<()>;
}
