// Generated from crates/ui-protocol. Do not edit.

/**
 * What the interface asks the core to do. Commands have no direct answer. Their effect comes
 * back as a [`UiEvent`](crate::UiEvent).
 */
export type UiCommand = { "type": "ready" } | { "type": "resized", height: number, left: number, right: number, } | { "type": "newTab" } | { "type": "closeTab", id: TabId, } | { "type": "activateTab", id: TabId, } | { "type": "moveTab", id: TabId, before: TabId | null, } | { "type": "focusInterface" } | { "type": "navigate", id: TabId, input: AddressInput, } | { "type": "back", id: TabId, } | { "type": "forward", id: TabId, } | { "type": "reload", id: TabId, } | { "type": "stop", id: TabId, } | { "type": "openSettings" } | { "type": "activateExtension", id: ExtensionId, anchor: Rect, } | { "type": "minimizeWindow" } | { "type": "toggleMaximizeWindow" } | { "type": "closeWindow" } | { "type": "setAppearance", appearance: Appearance, };

/**
 * What the core reports to the interface.
 */
export type UiEvent = { "type": "snapshot", state: BrowserState, } | { "type": "tabOpened", tab: Tab, index: number, } | { "type": "tabUpdated", tab: Tab, } | { "type": "tabClosed", id: TabId, } | { "type": "tabMoved", id: TabId, index: number, } | { "type": "tabActivated", id: TabId, } | { "type": "windowChanged", window: WindowState, } | { "type": "extensionsChanged", extensions: Array<ExtensionAction>, } | { "type": "appearanceChanged", appearance: Appearance, } | { "type": "focusAddressBar" };

/**
 * Everything one window of the interface shows.
 */
export type BrowserState = { platform: Platform, window: WindowState, 
/**
 * In the order of the tab bar.
 */
tabs: Array<Tab>, activeTab: TabId | null, extensions: Array<ExtensionAction>, appearance: Appearance, };

export type Platform = "windows" | "linux" | "macOs";

export type WindowState = { maximized: boolean, focused: boolean, };

/**
 * Identifies a tab for as long as the browser runs.
 */
export type TabId = number;

/**
 * One tab. `Debug` hides what the user visits to keep it out of logs.
 */
export type Tab = { id: TabId, 
/**
 * Empty until the page has a title.
 */
title: string, 
/**
 * The full address. Empty for a new tab.
 */
url: string, 
/**
 * The site icon as a `data:` or `meow:` address, so showing it never uses the network.
 */
icon: string | null, loading: boolean, canGoBack: boolean, canGoForward: boolean, };

/**
 * The identifier Chrome gives an extension.
 */
export type ExtensionId = string;

export type ExtensionAction = { id: ExtensionId, title: string, 
/**
 * A `data:` or `meow:` address, like [`Tab::icon`].
 */
icon: string | null, 
/**
 * A few characters shown on the icon. Empty for none.
 */
badge: string, enabled: boolean, };

/**
 * What someone typed into the address bar. `Debug` hides it to keep it out of logs.
 */
export type AddressInput = string;

/**
 * A position inside the interface, in CSS pixels.
 */
export type Rect = { x: number, y: number, width: number, height: number, };

/**
 * How Meow looks, including its language. Each mode keeps its own colours. This is also the stored form, so new fields
 * need a default.
 */
export type Appearance = { mode: ColorMode, dark: Colors, pitchBlack: Colors, light: Colors, layout: Layout, 
/**
 * Tag of the language of the interface, such as `de`. `None` follows the system, and so does
 * a language the interface does not know.
 */
language: string | null, };

export type ColorMode = "dark" | "pitchBlack" | "light";

/**
 * Colours the user chose. `None` keeps the colour of the theme.
 */
export type Colors = { accent: HexColor | null, 
/**
 * Has no effect in pitch black, which is always `#000000`.
 */
background: HexColor | null, text: HexColor | null, };

/**
 * A colour written as `#rrggbb`.
 */
export type HexColor = string;

/**
 * Where the parts of the interface are.
 */
export type Layout = { tabs: TabPlacement, addressBar: AddressBarWidth, 
/**
 * Width of the tab list at the side in CSS pixels. `None` keeps the default. The interface
 * limits it to what fits the window.
 */
sideTabsWidth: number | null, 
/**
 * Length of the centred address bar in CSS pixels. `None` keeps the default.
 */
centeredAddressWidth: number | null, };

export type TabPlacement = "top" | "left" | "right";

export type AddressBarWidth = "full" | "centered";
