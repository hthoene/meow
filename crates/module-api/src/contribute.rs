//! What a module adds to the browser's surface, declared in its manifest.
//!
//! Declarations are data. Meow can show menus, settings and shortcuts without starting the module, which
//! keeps start-up fast and unused modules out of memory.
//!
//! Icons are either a name from Meow's icon set, such as `bookmark`, or the path of an SVG file of the
//! module, such as `icons/shelf.svg`.

use crate::{settings::SettingKind, shortcut::Shortcut};

manifest_record! {
    /// Everything a module adds to the browser's surface.
    #[derive(Default)]
    pub struct Contributions {
        ;
        /// Actions the user can trigger.
        commands: Vec<Command>,
        /// Commands in menus.
        menus: Vec<MenuEntry>,
        /// Buttons in the toolbar.
        toolbar: Vec<ToolbarButton>,
        /// Own pages that open in a tab.
        pages: Vec<OwnPage>,
        /// Own surfaces next to the web page.
        panels: Vec<Panel>,
        /// Settings, shown by Meow on the module's settings page.
        settings: Vec<Setting>,
        /// Offer suggestions while the user types in the address bar, see
        /// [`Event::SuggestionsRequested`](crate::Event::SuggestionsRequested).
        suggestions: bool,
        /// Where Meow shows the settings.
        settings_area: SettingsArea,
    }
}

names! {
    /// A part of the settings page.
    #[derive(Default)]
    pub enum SettingsArea {
        /// A part of its own with the name of the module.
        #[default]
        Own = "own",
        /// Next to what Meow itself offers for tabs.
        Tabs = "tabs",
    }
}

manifest_record! {
    /// An action the user can trigger from the command palette, a shortcut, a menu or the toolbar.
    ///
    /// It arrives as [`Event::CommandInvoked`](crate::Event::CommandInvoked).
    pub struct Command {
        /// Name, unique within the module.
        id: String,
        /// Label shown to the user.
        title: String,
        ;
        /// Icon.
        icon: Option<String>,
        /// Default shortcut. The user can change it, and shortcuts of the browser win.
        shortcut: Option<Shortcut>,
        /// Leave it out of the command palette, for commands that only make sense in a menu.
        hidden: bool,
    }
}

names! {
    /// A menu of the browser.
    pub enum MenuLocation {
        /// Context menu of a web page.
        Page = "page",
        /// Context menu of a link.
        Link = "link",
        /// Context menu of an image.
        Image = "image",
        /// Context menu of sound or video.
        Media = "media",
        /// Context menu of selected text.
        Selection = "selection",
        /// Context menu of an input field.
        Editable = "editable",
        /// Context menu of a tab.
        Tab = "tab",
        /// Main menu.
        Main = "main",
    }
}

manifest_record! {
    /// Shows a command, or a menu filled with [`Ui::set_menu`](crate::ui::Ui::set_menu), in a menu.
    pub struct MenuEntry {
        /// The menu.
        location: MenuLocation,
        /// The command. If it has a menu set, the entry opens it as a submenu.
        command: String,
        ;
        /// Entries with the same group stand together, groups are sorted by name.
        group: String,
        /// Pages it is shown on. Empty means everywhere.
        matches: Vec<crate::UrlPattern>,
    }
}

manifest_record! {
    /// A button in the toolbar.
    pub struct ToolbarButton {
        /// The command it triggers.
        command: String,
        ;
        /// Panel it opens instead of triggering the command.
        panel: Option<String>,
        /// Start hidden. The user can show it.
        hidden: bool,
    }
}

manifest_record! {
    /// An own page with the address `meow://<module>/<path>`.
    pub struct OwnPage {
        /// Path in the address, such as `index`.
        path: String,
        /// Title shown to the user.
        title: String,
        /// HTML file of the module.
        file: String,
        ;
        /// Icon.
        icon: Option<String>,
    }
}

names! {
    /// Where a panel appears.
    #[derive(Default)]
    pub enum PanelPlacement {
        /// Beside the web page.
        #[default]
        Side = "side",
        /// Attached to its toolbar button, closed when it loses the focus.
        Popup = "popup",
        /// A strip between toolbar and web page.
        Bar = "bar",
    }
}

manifest_record! {
    /// An own surface next to the web page.
    pub struct Panel {
        /// Name, unique within the module.
        id: String,
        /// Title shown to the user.
        title: String,
        /// HTML file of the module.
        file: String,
        ;
        /// Where it appears.
        placement: PanelPlacement,
        /// Icon.
        icon: Option<String>,
        /// Show it in new windows until the user closes it.
        open: bool,
    }
}

manifest_record! {
    /// A setting the user can change on the module's settings page.
    pub struct Setting {
        /// Name, unique within the module. Also the key for [`Settings`](crate::settings::Settings).
        key: String,
        /// Label shown to the user.
        title: String,
        /// Type, default and limits.
        kind: SettingKind,
        ;
        /// Explanation shown below the label.
        description: String,
        /// Settings with the same section stand together under it.
        section: String,
        /// Key of a switch without which the setting has no effect. Meow shows it only while that one is on.
        needs: Option<String>,
    }
}
