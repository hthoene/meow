// Generated from crates/ui-protocol. Do not edit.

/**
 * What the interface asks the core to do. Commands have no direct answer. Their effect comes
 * back as a [`UiEvent`](crate::UiEvent).
 */
export type UiCommand = { "type": "ready" } | { "type": "resized", height: number, left: number, right: number, } | { "type": "newTab" } | { "type": "closeTab", id: TabId, } | { "type": "activateTab", id: TabId, } | { "type": "activateGroup", name: GroupName, } | { "type": "moveTab", id: TabId, before: TabId | null, } | { "type": "moveGroup", name: GroupName, before: TabId | null, } | { "type": "pinTab", id: TabId, pinned: boolean, } | { "type": "duplicateTab", id: TabId, } | { "type": "closeOtherTabs", id: TabId, } | { "type": "closeTabsAfter", id: TabId, } | { "type": "reopenTab", id: ClosedTabId | null, } | { "type": "setTabBarBusy", busy: boolean, } | { "type": "returnTidiedTabs" } | { "type": "openTabMenu", topic: TabMenuTopic, anchor: Anchor, } | { "type": "describeTabMenu", topic: TabMenuTopic | null, } | { "type": "transfer", command: TransferCommand, } | { "type": "setTabSettings", settings: TabSettings, } | { "type": "focusInterface" } | { "type": "navigate", id: TabId, input: AddressInput, } | { "type": "back", id: TabId, } | { "type": "forward", id: TabId, } | { "type": "describeSteps" } | { "type": "goToStep", id: TabId, position: number, } | { "type": "reload", id: TabId, } | { "type": "stop", id: TabId, } | { "type": "zoom", id: TabId, step: ZoomStep, } | { "type": "controlPage", id: TabId, action: PageAction, } | { "type": "chooseMainMenuEntry", entry: MainMenuEntry, } | { "type": "showQuestion", id: QuestionId, 
/**
 * The part of the interface below which the card appears.
 */
place: Rect, 
/**
 * Whether the card gets the keyboard, because the user asked for it.
 */
focus: boolean, } | { "type": "answerQuestion", id: QuestionId, answer: QuestionAnswer, } | { "type": "website", command: WebsiteCommand, } | { "type": "accounts", command: AccountCommand, } | { "type": "openSettings", place: SettingsPlace, } | { "type": "activateExtension", id: ExtensionId, anchor: Anchor, } | { "type": "setExtensionEnabled", id: ExtensionId, enabled: boolean, } | { "type": "removeExtension", id: ExtensionId, } | { "type": "setExtensionSettings", settings: ExtensionSettings, } | { "type": "minimizeWindow" } | { "type": "toggleMaximizeWindow" } | { "type": "closeWindow" } | { "type": "setAppearance", appearance: Appearance, } | { "type": "setModuleSetting", module: string, key: string, value: SettingValue, } | { "type": "pressModuleButton", module: string, command: string, anchor: Anchor, } | { "type": "showModuleButton", module: string, command: string, shown: boolean, } | { "type": "resetModuleSettings", module: string, } | { "type": "chooseAddOn" } | { "type": "acceptAddOn", number: number, } | { "type": "declineAddOn", number: number, } | { "type": "setAddOnEnabled", id: string, enabled: boolean, } | { "type": "restartAddOn", id: string, } | { "type": "removeAddOn", id: string, } | { "type": "describeWarning", id: WarningId, } | { "type": "leaveWarning", id: WarningId, } | { "type": "ignoreWarning", id: WarningId, } | { "type": "setPrivacy", privacy: Privacy, } | { "type": "openMenu", menu: Menu, anchor: Anchor, } | { "type": "controlDownload", id: DownloadId, action: DownloadAction, } | { "type": "clearDownloads" } | { "type": "setDownloadSettings", settings: DownloadSettings, } | { "type": "chooseDownloadFolder" } | { "type": "cancelDownloadsAndClose" } | { "type": "cancelDownloadsAndRestart" } | { "type": "apps", command: AppCommand, } | { "type": "checkDefaultBrowser" } | { "type": "becomeDefaultBrowser" } | { "type": "bookmarks", command: BookmarkCommand, } | { "type": "history", command: HistoryCommand, } | { "type": "browsingData", command: BrowsingDataCommand, } | { "type": "import", command: ImportCommand, } | { "type": "suggestions", command: SuggestionCommand, } | { "type": "setSearchSettings", settings: SearchSettings, } | { "type": "shortcuts", command: ShortcutCommand, } | { "type": "find", id: TabId, command: FindCommand, } | { "type": "switchProfile", id: ProfileId, } | { "type": "unlockProfile", id: ProfileId, password: Password, } | { "type": "recoverProfile", id: ProfileId, } | { "type": "leaveQuestion" } | { "type": "openPrivateWindow" } | { "type": "createProfile", look: ProfileLook, password: Password | null, } | { "type": "changeProfile", id: ProfileId, look: ProfileLook, } | { "type": "protectProfile", id: ProfileId, password: Password, } | { "type": "changePassword", id: ProfileId, current: Password, new: Password, } | { "type": "unprotectProfile", id: ProfileId, current: Password, } | { "type": "deleteProfile", id: ProfileId, } | { "type": "setProfileOptions", options: ProfileOptions, } | { "type": "setUpdateSettings", settings: UpdateSettings, } | { "type": "checkForUpdate" } | { "type": "installUpdate" } | { "type": "restartToUpdate" };

/**
 * What the core reports to the interface.
 */
export type UiEvent = { "type": "snapshot", state: BrowserState, } | { "type": "tabOpened", tab: Tab, index: number, } | { "type": "tabUpdated", tab: Tab, } | { "type": "tabClosed", id: TabId, } | { "type": "tabMoved", id: TabId, index: number, } | { "type": "tabActivated", id: TabId, at: number, } | { "type": "tabsArranged", tabs: Array<TabPlace>, } | { "type": "tabsTidied", count: number, minutes: number, } | { "type": "tabSettingsChanged", settings: TabSettings, } | { "type": "tabMenu", menu: TabMenu, } | { "type": "tabIncoming", tab: IncomingTab | null, } | { "type": "dragImage", image: DragImage, } | { "type": "windowChanged", window: WindowState, } | { "type": "titleBarClicked", pointer: Point, } | { "type": "extensionsChanged", extensions: Array<ExtensionAction>, } | { "type": "externalExtensionsChanged", extensions: Array<ExternalExtension>, } | { "type": "extensionSettingsChanged", settings: ExtensionSettings, } | { "type": "appearanceChanged", appearance: Appearance, } | { "type": "moduleButtonsChanged", buttons: Array<ModuleButton>, } | { "type": "modulePanelRequested", module: string, command: string, } | { "type": "modulesChanged", modules: Array<ModuleSettings>, } | { "type": "addOnsChanged", addOns: Array<AddOn>, } | { "type": "addOnInstallationChanged", installation: AddOnInstallation, } | { "type": "searchSettingsChanged", settings: SearchSettings, } | { "type": "shortcutsChanged", groups: Array<ShortcutGroup>, } | { "type": "shortcutPressed", keys: string, problem: ShortcutProblem | null, } | { "type": "privacyChanged", privacy: Privacy, } | { "type": "profilesChanged", profiles: Profiles, } | { "type": "updatesChanged", updates: Updates, } | { "type": "defaultBrowserChanged", browser: DefaultBrowser, } | { "type": "downloadsChanged", downloads: Array<Download>, } | { "type": "downloadSettingsChanged", settings: DownloadSettings, folder: string, } | { "type": "downloadMenuRequested", menu: Menu, } | { "type": "pageSavedChanged", saved: boolean, } | { "type": "bookmarkBarChanged", bar: BookmarkBar, } | { "type": "bookmarkMenu", menu: BookmarkMenu, } | { "type": "bookmarkMenuRequested", topic: BookmarkMenuTopic, } | { "type": "pageSteps", steps: PageSteps, } | { "type": "menuShown", menu: ShownMenu | null, } | { "type": "historyFound", list: HistoryList, } | { "type": "historyChanged" } | { "type": "suggestions", list: SuggestionList, } | { "type": "suggestionSelected", index: number | null, } | { "type": "suggestionChosen" } | { "type": "visitedPagesCounted", span: TimeSpan, count: number, } | { "type": "cacheMeasured", sizeBytes: number, } | { "type": "browsingDataCleared", 
/**
 * Whether everything is gone that the user chose.
 */
isComplete: boolean, } | { "type": "otherProfilesFound", profiles: Array<OtherProfile>, } | { "type": "passwordFileChosen", name: string | null, } | { "type": "importFinished", result: ImportResult, } | { "type": "website", details: WebsiteDetails, } | { "type": "accounts", menu: AccountMenu | null, } | { "type": "accountSwitchFailed", tab: TabId, account: Account, } | { "type": "decidedWebsites", websites: Array<DecidedWebsite>, } | { "type": "appOffered", offer: AppOffer, } | { "type": "apps", apps: Array<InstalledApp>, } | { "type": "findBar", bar: FindBar, } | { "type": "findResultChanged", id: TabId, result: FindResult | null, } | { "type": "findBarFocused", id: TabId, } | { "type": "profileChoice", choice: ProfileChoice, } | { "type": "passwordAnswered", action: PasswordAction, problem: PasswordProblem | null, } | { "type": "profileMenuRequested" } | { "type": "warning", warning: Warning, } | { "type": "warningIgnored", id: WarningId, address: PageAddress, } | { "type": "focusAddressBar" };

/**
 * Everything one window of the interface shows.
 */
export type BrowserState = { platform: Platform, window: WindowState, 
/**
 * The installed website that has this window for itself. It is the only tab.
 */
app: InstalledApp | null, 
/**
 * In the order of the tab bar.
 */
tabs: Array<Tab>, activeTab: TabId | null, tabSettings: TabSettings, 
/**
 * Whether a tab can move to another window on this system.
 */
canTransferTabs: boolean, extensions: Array<ExtensionAction>, externalExtensions: Array<ExternalExtension>, extensionSettings: ExtensionSettings, appearance: Appearance, 
/**
 * Buttons of modules for the visible tab.
 */
moduleButtons: Array<ModuleButton>, 
/**
 * Modules that have settings or buttons.
 */
modules: Array<ModuleSettings>, 
/**
 * The add-ons for Meow itself, which the user installed from files.
 */
addOns: Array<AddOn>, addOnInstallation: AddOnInstallation, search: SearchSettings, 
/**
 * In the order of the settings.
 */
shortcuts: Array<ShortcutGroup>, privacy: Privacy, profiles: Profiles, updates: Updates, 
/**
 * The downloads of the profile since it opened, the newest first.
 */
downloads: Array<Download>, downloadSettings: DownloadSettings, 
/**
 * Where files are saved.
 */
downloadFolder: string, 
/**
 * Whether the visible page is a bookmark.
 */
pageSaved: boolean, 
/**
 * Empty while the bookmarks bar is switched off.
 */
bookmarkBar: BookmarkBar, };

export type Platform = "windows" | "linux" | "macOs";

export type WindowState = { maximized: boolean, focused: boolean, 
/**
 * How many pixels of the screen the system hides at each edge of the window.
 */
hiddenEdge: number, };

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
 * Whose page is at the address, or none if it belongs to no website.
 */
website: WebsiteName | null, 
/**
 * None as long as the website has a single account.
 */
account: TabAccount | null, 
/**
 * None as long as nobody knows, for example while the page loads.
 */
connection: Connection | null, 
/**
 * The site icon as a `data:` or `meow:` address, so showing it never uses the network.
 */
icon: string | null, loading: boolean, canGoBack: boolean, canGoForward: boolean, 
/**
 * Stands in front of the others and only shows its icon.
 */
pinned: boolean, 
/**
 * Has no page at the moment. It loads as soon as the tab is shown.
 */
asleep: boolean, 
/**
 * The group it belongs to. The tabs of a group stand next to each other.
 */
group: GroupName | null, 
/**
 * When it was last visible, in milliseconds since 1970.
 */
lastUsed: number, 
/**
 * What the page wants to know from the user first.
 */
question: PageQuestion | null, 
/**
 * The windows that the page could not open.
 */
blockedPopups: Array<BlockedPopup>, 
/**
 * Whether the user can install the website, see [`AppCommand::Install`](crate::AppCommand::Install).
 */
installable: boolean, zoom: Zoom, media: TabMedia, 
/**
 * The page has not responded for a while.
 */
unresponsive: boolean, };

/**
 * What the page of a tab plays and records.
 */
export type TabMedia = { 
/**
 * It plays sound, which nobody hears if it is muted.
 */
audible: boolean, 
/**
 * The user or an extension muted the tab.
 */
muted: boolean, camera: boolean, microphone: boolean, };

/**
 * What the user can do about the page of a tab without opening another one.
 */
export type PageAction = { "type": "mute", muted: boolean, } | { "type": "wait" } | { "type": "end" };

/**
 * How large the page of a tab is shown. All pages of a website share it.
 */
export type Zoom = { percent: number, 
/**
 * Whether it is another size than pages usually have.
 */
changed: boolean, canEnlarge: boolean, canShrink: boolean, };

/**
 * What the user does with the [`Zoom`].
 */
export type ZoomStep = "enlarge" | "shrink" | "reset";

/**
 * What the main menu offers besides the settings and the zoom, which have commands of their own.
 */
export type MainMenuEntry = "newWindow" | "privateWindow" | "bookmarks" | "history" | "downloads" | "extensions" | "fullScreen" | "findOnPage" | "print" | "clearBrowsingData";

/**
 * A menu whose button stands out while it is open.
 */
export type ShownMenu = { "type": "main" } | { "type": "back" } | { "type": "forward" } | { "type": "zoom" } | { "type": "bookmarks", topic: BookmarkMenuTopic, } | { "type": "question" } | { "type": "website" } | { "type": "accounts" } | { "type": "popups" } | { "type": "installApp" } | { "type": "tabList" };

/**
 * The pages that a tab showed before or after the visible one, the nearest first.
 */
export type PageSteps = { appearance: Appearance, tab: TabId, pages: Array<PageStep>, };

/**
 * One of these pages. `Debug` hides which one.
 */
export type PageStep = { 
/**
 * Its place among all pages of the tab.
 */
position: number, 
/**
 * Empty for an empty tab.
 */
url: PageAddress, title: string, icon: string | null, };

/**
 * How tabs behave.
 */
export type TabSettings = { start: StartTabs, 
/**
 * Whether pinned tabs of the last time load by themselves. All others wait until they are shown.
 */
loadPinned: boolean, 
/**
 * Whether several tabs of a website form a group.
 */
groupWebsites: boolean, 
/**
 * Whether an address that is already open leads to its tab instead of a second one.
 */
avoidDuplicates: boolean, 
/**
 * Whether that also reloads the tab if this computer serves the page.
 */
reloadLocal: boolean, 
/**
 * Whether closed tabs can still be reopened after a restart.
 */
keepClosed: boolean, 
/**
 * How long, in days.
 */
closedDays: number, };

/**
 * The tabs that a profile starts with.
 */
export type StartTabs = "continue" | "newTab";

/**
 * Identifies a closed tab for as long as the profile is open.
 */
export type ClosedTabId = number;

/**
 * Name of a group of tabs, which is their website. `Debug` hides it to keep it out of logs.
 */
export type GroupName = string;

/**
 * Where a tab stands, see [`UiEvent::TabsArranged`](crate::UiEvent::TabsArranged).
 */
export type TabPlace = { id: TabId, group: GroupName | null, };

/**
 * A tab that can be reopened. `Debug` hides what the user visited.
 */
export type ClosedTab = { id: ClosedTabId, 
/**
 * Can be empty.
 */
title: string, url: PageAddress, };

/**
 * What a menu of the tab bar is about.
 */
export type TabMenuTopic = { "type": "tab", id: TabId, } | { "type": "windows", id: TabId, } | { "type": "bar" } | { "type": "merge" } | { "type": "recentlyClosed" };

/**
 * Everything a menu of the tab bar shows.
 */
export type TabMenu = { appearance: Appearance, content: TabMenuContent, };

export type TabMenuContent = { "type": "tab", id: TabId, pinned: boolean, 
/**
 * Whether there are tabs that [`UiCommand::CloseOtherTabs`](crate::UiCommand::CloseOtherTabs)
 * closes.
 */
hasOthers: boolean, 
/**
 * The same for [`UiCommand::CloseTabsAfter`](crate::UiCommand::CloseTabsAfter).
 */
hasNext: boolean, transfer: TabTransfer, canReopen: boolean, } | { "type": "windows", id: TabId, 
/**
 * Whether the tab can get a window of its own, because it is not the only one.
 */
canLeave: boolean, windows: Array<OtherWindow>, } | { "type": "bar", canReopen: boolean, 
/**
 * How many windows have tabs that can come here.
 */
otherWindows: number, } | { "type": "merge", windows: Array<OtherWindow>, } | { "type": "recentlyClosed", tabs: Array<ClosedTab>, };

/**
 * Where a tab can move, apart from the bar it is in.
 */
export type TabTransfer = "impossible" | "nowhere" | "newWindow" | "windows";

/**
 * Identifies a window for as long as the browser runs.
 */
export type WindowId = number;

/**
 * A window to which a tab can move. `Debug` hides what it shows.
 */
export type OtherWindow = { id: WindowId, 
/**
 * The visible tab.
 */
tab: Tab, 
/**
 * How many tabs it has besides that.
 */
others: number, };

/**
 * Moves tabs to other windows of the same profile. Their pages do not load again.
 */
export type TransferCommand = { "type": "drag", id: TabId, pointer: Point, width: number, height: number, } | { "type": "drop" } | { "type": "cancel" } | { "type": "take", before: TabId | null, } | { "type": "describeImage" } | { "type": "move", id: TabId, window: WindowId | null, } | { "type": "merge", window: WindowId | null, };

/**
 * A point inside the interface, in CSS pixels. It is outside if the pointer has left the window.
 */
export type Point = { x: number, y: number, };

/**
 * A tab from another window that is over the interface of this one.
 */
export type IncomingTab = { pointer: Point, pinned: boolean, 
/**
 * Whether the user let go of it. The interface answers with [`TransferCommand::Take`].
 */
dropped: boolean, };

/**
 * What follows the pointer while the user drags a tab outside of the tab bar.
 */
export type DragImage = { appearance: Appearance, tab: Tab, };

/**
 * Something that a page wants and the user decides, shown in a card at the address. The answer is
 * [`UiCommand::AnswerQuestion`](crate::UiCommand::AnswerQuestion).
 */
export type PageQuestion = { id: QuestionId, 
/**
 * Who asks, or none if the page belongs to no website.
 */
website: WebsiteName | null, 
/**
 * The website of the tab, if the one that asks is embedded there.
 */
around: WebsiteName | null, topic: QuestionTopic, };

/**
 * Identifies a question for as long as the browser runs. An answer to another one has no effect.
 */
export type QuestionId = number;

/**
 * What the page wants.
 */
export type QuestionTopic = { "type": "permissions", permissions: Array<Permission>, 
/**
 * Whether the user can choose between always and only this visit.
 */
canRemember: boolean, } | { "type": "program", 
/**
 * The name of the program, or none if the system knows no program for the address.
 */
program: string | null, address: PageAddress, } | { "type": "message", text: PageText, reply: MessageReply, } | { "type": "leave" } | { "type": "signIn", 
/**
 * Whether the server between Meow and the internet asks, not a website.
 */
isProxy: boolean, };

/**
 * What the user can answer to a [`QuestionTopic::Message`].
 */
export type MessageReply = { "type": "nothing" } | { "type": "yesOrNo" } | { "type": "text", suggestion: PageText, };

/**
 * What a page writes or gets. `Debug` hides it to keep it out of logs.
 */
export type PageText = string;

/**
 * What the user decided.
 */
export type QuestionAnswer = { "type": "decline" } | { "type": "accept" } | { "type": "permission", allow: boolean, 
/**
 * Whether it stays decided after this visit.
 */
remember: boolean, } | { "type": "text", text: PageText, } | { "type": "signIn", name: PageText, password: Password, };

/**
 * Something that websites may only do if the user agrees.
 */
export type Permission = "camera" | "cameraMovement" | "microphone" | "location" | "notifications" | "clipboard" | "midi" | "downloads" | "sharedTab" | "embeddedData" | "storage" | "fonts" | "hands" | "identity" | "presence" | "keyboard" | "pointer" | "protectedMedia" | "links" | "augmentedReality" | "virtualReality" | "appInstallation" | "windows" | "files" | "localNetwork" | "thisComputer" | "sensors" | "popups";

/**
 * The host of a website, divided so that nobody can hide behind a long name. `Debug` hides it to keep it
 * out of logs.
 */
export type WebsiteName = { 
/**
 * What its owner can choose freely, such as `www.`, or nothing.
 */
before: string, 
/**
 * The registered domain with the port, which tells whose website it is.
 */
domain: string, };

/**
 * How the page of a tab arrived.
 */
export type Connection = "secure" | "insecure";

/**
 * Who vouches for a website. `Debug` hides it like the website itself.
 */
export type Certificate = { 
/**
 * Both can be empty, because certificates do not have to name them.
 */
issuedTo: string, issuedBy: string, 
/**
 * In milliseconds since 1970.
 */
validUntil: number, };

/**
 * What happens if a website wants something.
 */
export type Decision = "ask" | "allowed" | "blocked";

export type SitePermission = { permission: Permission, decision: Decision, };

/**
 * What the card of the visible website shows.
 */
export type WebsiteDetails = { website: WebsiteName, 
/**
 * None if nothing arrived, for example without a network.
 */
connection: Connection | null, certificate: Certificate | null, 
/**
 * The usual ones and all others that are decided.
 */
permissions: Array<SitePermission>, };

/**
 * What the user decided for a website.
 */
export type DecidedWebsite = { website: WebsiteName, permissions: Array<SitePermission>, };

/**
 * Identifies a blocked window for as long as the browser runs.
 */
export type PopupId = number;

/**
 * A window that a page wanted to open on its own.
 */
export type BlockedPopup = { id: PopupId, address: PageAddress, };

/**
 * What the user does about a website.
 */
export type WebsiteCommand = { "type": "describe" } | { "type": "decide", website: WebsiteName, permission: Permission, decision: Decision, } | { "type": "openPopup", id: PopupId, } | { "type": "list" } | { "type": "reset", website: WebsiteName, };

/**
 * Identifies an account within its profile. The number never changes and is never used again.
 */
export type AccountId = number;

/**
 * What the user calls an account. The interface suggests a name and never sends an empty one, which would
 * change nothing. `Debug` hides it to keep it out of logs.
 */
export type AccountName = string;

/**
 * One of the accounts of a website.
 */
export type Account = { id: AccountId, name: AccountName, };

/**
 * The account that a tab uses.
 */
export type TabAccount = { id: AccountId, name: AccountName, 
/**
 * Another account has its place, so the page is gone. Showing the tab brings the account back. Until
 * that is done, the tab is [loading](crate::Tab::loading) as well.
 */
paused: boolean, };

/**
 * The accounts of the visible website.
 */
export type AccountMenu = { 
/**
 * The visible tab.
 */
tab: TabId, 
/**
 * The registered domain, which all accounts share.
 */
site: string, 
/**
 * The one that every website starts with comes first. It always stays open. Empty as long as the
 * website has no other one.
 */
accounts: Array<Account>, 
/**
 * The one of the tab, or none as long as there are no accounts.
 */
current: AccountId | null, 
/**
 * The one that is open beside the first. All others take its place, and none of them can show
 * notifications.
 */
second: AccountId | null, 
/**
 * The one that is about to take that place.
 */
switching: AccountId | null, 
/**
 * Those whose sign-in cannot be kept completely while another one has their place.
 */
incomplete: Array<AccountId>, };

/**
 * What the user does with the accounts of a website.
 */
export type AccountCommand = { "type": "describe" } | { "type": "use", tab: TabId, account: AccountId, } | { "type": "add", tab: TabId, name: AccountName, 
/**
 * The name of the one that the website had so far, if this is the second one.
 */
first: AccountName | null, } | { "type": "rename", account: AccountId, name: AccountName, } | { "type": "remove", account: AccountId, };

/**
 * The identifier Chrome gives an extension.
 */
export type ExtensionId = string;

/**
 * The icon of an extension in the toolbar.
 */
export type ExtensionAction = { id: ExtensionId, title: string, 
/**
 * A `data:` or `meow:` address, like [`Tab::icon`](crate::Tab::icon).
 */
icon: string | null, 
/**
 * A few characters shown on the icon. Empty for none.
 */
badge: string, enabled: boolean, };

/**
 * An extension that another program on the computer added.
 */
export type ExternalExtension = { id: ExtensionId, name: string, 
/**
 * A `data:` address.
 */
icon: string | null, access: ExtensionAccess, enabled: boolean, 
/**
 * The user has not decided yet, and Meow is configured to ask.
 */
isQuestion: boolean, 
/**
 * The last decision of the user could not be carried out.
 */
hasFailed: boolean, };

/**
 * An installed add-on for Meow itself, with texts in the language of the interface.
 */
export type AddOn = { 
/**
 * Also the identifier of its [`ModuleSettings`](crate::ModuleSettings), if it has any.
 */
id: string, name: string, version: string, description: string, 
/**
 * Empty if the add-on does not say it.
 */
author: string, access: AddOnAccess, state: AddOnState, };

export type AddOnState = "running" | "off" | "failed" | "unusable";

/**
 * What an add-on may do.
 */
export type AddOnAccess = { permissions: Array<AddOnPermission>, 
/**
 * Names of permissions that the interface has no words for.
 */
other: Array<string>, 
/**
 * Includes [`AddOnAccess::sites`], which is empty then.
 */
allSites: boolean, 
/**
 * The websites that it may work on, where `*.example.org` includes the subdomains.
 */
sites: Array<string>, };

/**
 * The most sensitive come first.
 */
export type AddOnPermission = "changePages" | "changeRequests" | "controlTabs" | "readClipboard" | "manageDownloads" | "useInternet" | "noticeCleanup" | "writeClipboard" | "changeAppearance" | "showNotifications";

/**
 * The add-on in a file that the user chose.
 */
export type AddOnOffer = { 
/**
 * Belongs to exactly this content of the file.
 */
number: number, name: string, version: string, description: string, author: string, 
/**
 * Everything that it may do, including [`ReplacedAddOn::added`].
 */
access: AddOnAccess, replaces: ReplacedAddOn | null, };

/**
 * The installed version of an offered add-on.
 */
export type ReplacedAddOn = { version: string, 
/**
 * The offered version compared with this one.
 */
order: VersionOrder, 
/**
 * What the offered version may do in addition.
 */
added: AddOnAccess, };

export type VersionOrder = "newer" | "same" | "older" | "unknown";

/**
 * What happens with the file of an add-on.
 */
export type AddOnInstallation = { "type": "idle" } | { "type": "checking" } | { "type": "offered", offer: AddOnOffer, } | { "type": "installing" } | { "type": "done", name: string, version: string, } | { "type": "failed", problem: AddOnProblem, };

export type AddOnProblem = "unreadable" | "tooLarge" | "codeTooLarge" | "invalid" | "needsNewerMeow" | "idTaken" | "unavailable" | "notStored";

/**
 * What an extension may read and change.
 */
export type ExtensionAccess = { 
/**
 * Includes [`ExtensionAccess::sites`], which is empty then.
 */
allSites: boolean, 
/**
 * Hosts, where `*.example.org` includes the subdomains.
 */
sites: Array<string>, permissions: Array<ExtensionPermission>, 
/**
 * Chrome's names of permissions that Meow does not know.
 */
other: Array<string>, };

/**
 * Something that an extension may do besides changing websites. The most sensitive come first.
 */
export type ExtensionPermission = "debugPages" | "controlNetwork" | "manageExtensions" | "talkToPrograms" | "answerPasskeys" | "captureScreen" | "readHistory" | "readClipboard" | "writeClipboard" | "readLocation" | "changePrivacy" | "manageDownloads" | "manageBookmarks" | "readEmailAddress" | "blockContent" | "showNotifications";

/**
 * How Meow treats extensions. This is also the stored form, so new fields need a default.
 */
export type ExtensionSettings = { 
/**
 * Asks whether to use an extension that another program added. It stays off in any case until
 * the user switches it on.
 */
askAboutExternal: boolean, };

/**
 * What someone typed into the address bar. `Debug` hides it to keep it out of logs.
 */
export type AddressInput = string;

/**
 * A position inside the interface, in CSS pixels.
 */
export type Rect = { x: number, y: number, width: number, height: number, };

/**
 * The button that opens a menu or the popup of an extension.
 */
export type Anchor = { button: Rect, 
/**
 * When the mouse went down on the button, in milliseconds since 1970. If that took the focus
 * from what is open below the button, the click only closes it. `None` always opens it.
 */
pressedAt: number | null, };

/**
 * A menu that opens as a page of its own, above the website.
 */
export type Menu = "main" | "back" | "forward" | "zoom" | "question" | "website" | "accounts" | "popups" | "installApp" | "profiles" | "update" | "tabs" | "tabList" | "downloads" | "closeWithDownloads" | "restartWithDownloads" | "bookmarks" | "bookmarkFolder" | "bookmarkActions";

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
centeredAddressWidth: number | null, 
/**
 * Whether a row below the address bar shows bookmarks.
 */
bookmarkBar: boolean, };

export type TabPlacement = "top" | "left" | "right";

export type AddressBarWidth = "full" | "centered";

/**
 * A button of a module in the toolbar, as it looks for the visible tab.
 */
export type ModuleButton = { module: string, command: string, title: string, 
/**
 * The name of an icon of the interface.
 */
icon: string | null, disabled: boolean, 
/**
 * Shown as switched on.
 */
checked: boolean, badge: string, };

/**
 * The settings of a module, with texts in the language of the interface.
 */
export type ModuleSettings = { id: string, name: string, description: string, area: SettingsArea, settings: Array<ModuleSetting>, buttons: Array<ModuleButtonChoice>, };

/**
 * Where the settings page shows the settings of a module.
 */
export type SettingsArea = "own" | "tabs" | "addOn";

/**
 * Whether the user wants to see a button of a module.
 */
export type ModuleButtonChoice = { command: string, title: string, shown: boolean, default: boolean, };

export type ModuleSetting = { key: string, title: string, description: string, 
/**
 * Settings with the same section stand together under it. Empty for none.
 */
section: string, 
/**
 * Key of a switch of the same module. The setting is only visible while that one is on.
 */
needs: string | null, control: SettingControl, value: SettingValue, default: SettingValue, };

/**
 * What the user changes a setting with.
 */
export type SettingControl = { "type": "toggle" } | { "type": "integer", min: number, max: number, } | { "type": "text" } | { "type": "choice", options: Array<SettingOption>, } | { "type": "list" } | { "type": "color" } | { "type": "timeSpan", units: Array<TimeUnitLimits>, };

export type SettingOption = { value: string, title: string, };

/**
 * The numbers that a time span can have in one unit.
 */
export type TimeUnitLimits = { unit: TimeUnit, min: number, max: number, };

/**
 * Named like in the value.
 */
export type TimeUnit = "m" | "h" | "d";

/**
 * The value of a setting. `Debug` hides it, because it can name websites of the user.
 */
export type SettingValue = boolean | number | string | Array<string>;

/**
 * Identifies a download within its profile.
 */
export type DownloadId = number;

/**
 * One download. `Debug` hides the name to keep it out of logs.
 */
export type Download = { id: DownloadId, 
/**
 * Name of the file.
 */
name: string, state: DownloadState, receivedBytes: number, 
/**
 * `None` if the server did not tell.
 */
totalBytes: number | null, 
/**
 * `None` if nobody can tell.
 */
secondsLeft: number | null, };

export type DownloadState = { "type": "running" } | { "type": "paused" } | { "type": "dangerous", danger: Danger, } | { "type": "finished" } | { "type": "missing" } | { "type": "cancelled" } | { "type": "failed", cause: DownloadFailure, };

/**
 * Why Chromium holds a file back until the user decides.
 */
export type Danger = "fileType" | "harmful" | "insecure";

/**
 * Why a download failed, as far as it helps the user.
 */
export type DownloadFailure = "network" | "website" | "diskFull" | "disk" | "blocked" | "unknown";

/**
 * What the user can do with one download.
 */
export type DownloadAction = "pause" | "resume" | "cancel" | "keep" | "discard" | "retry" | "open" | "reveal" | "remove";

/**
 * What the user configured about downloads. This is also the stored form, so new fields need a default.
 * `Debug` hides the folder.
 */
export type DownloadSettings = { 
/**
 * `None` stands for the folder of the system.
 */
folder: string | null, 
/**
 * Asks where to save each file.
 */
ask: boolean, button: DownloadButton, };

/**
 * When the toolbar has a button for downloads.
 */
export type DownloadButton = "automatic" | "always";

/**
 * What the interface asks the core to do with bookmarks.
 */
export type BookmarkCommand = { "type": "openMenu", topic: BookmarkMenuTopic, anchor: Anchor, } | { "type": "requestMenu", topic: BookmarkMenuTopic, } | { "type": "describeMenu" } | { "type": "closeMenu" } | { "type": "open", id: BookmarkId, newTab: boolean, } | { "type": "saveVisiblePage" } | { "type": "rename", id: BookmarkId, name: BookmarkName, } | { "type": "move", id: BookmarkId, folder: BookmarkId | null, before: BookmarkId | null, } | { "type": "moveToNewFolder", id: BookmarkId, name: BookmarkName, } | { "type": "remove", id: BookmarkId, };

/**
 * Identifies a bookmark or folder within its profile, also after a restart.
 */
export type BookmarkId = number;

/**
 * What the user calls a bookmark or folder. `Debug` hides it to keep it out of logs.
 */
export type BookmarkName = string;

/**
 * A saved page or a folder.
 */
export type Bookmark = { id: BookmarkId, 
/**
 * The folder that contains it. `None` at the top level.
 */
folder: BookmarkId | null, 
/**
 * Can be empty.
 */
name: BookmarkName, content: BookmarkContent, };

export type BookmarkContent = { "type": "folder" } | { "type": "page", url: PageAddress, 
/**
 * Position in [`BookmarkList::icons`].
 */
icon: number | null, };

/**
 * Bookmarks and folders. Those of the same folder are in their order.
 */
export type BookmarkList = { entries: Array<Bookmark>, 
/**
 * The icons of the websites as `data:` addresses. Pages of the same website share one.
 */
icons: Array<string>, };

/**
 * What the bookmarks bar shows: the beginning of the top level, as far as a window could have room.
 */
export type BookmarkBar = { list: BookmarkList, 
/**
 * The first one behind them.
 */
next: BookmarkId | null, };

/**
 * What a menu with bookmarks is about.
 */
export type BookmarkMenuTopic = { "type": "all" } | { "type": "visiblePage" } | { "type": "edit", id: BookmarkId, } | { "type": "remove", id: BookmarkId, } | { "type": "folder", id: BookmarkId, } | { "type": "rest", first: BookmarkId, } | { "type": "actions", id: BookmarkId, };

/**
 * Everything a menu with bookmarks shows.
 */
export type BookmarkMenu = { appearance: Appearance, topic: BookmarkMenuTopic, list: BookmarkList, 
/**
 * Whether the visible page has an address to save.
 */
canSave: boolean, 
/**
 * The bookmark of the visible page.
 */
saved: BookmarkId | null, };

/**
 * What the interface asks the core to do with the history.
 */
export type HistoryCommand = { "type": "openPage" } | { "type": "find" } & HistorySearch | { "type": "visit", url: PageAddress, newTab: boolean, } | { "type": "remove", url: PageAddress, since: number, until: number, } | { "type": "forgetClosedTab", id: ClosedTabId, };

export type HistorySearch = { 
/**
 * Comes back with the answer, because the user may have typed something else by then.
 */
number: number, 
/**
 * Every word of it is in the title or address of what is found. Empty for all pages.
 */
text: SearchText, 
/**
 * Only visits before this time, in milliseconds since 1970.
 */
before: number | null, 
/**
 * About how many visits are wanted.
 */
limit: number, };

/**
 * What someone looks for in the history. `Debug` hides it to keep it out of logs.
 */
export type SearchText = string;

/**
 * The visits that a [`HistorySearch`] found, the last one first.
 */
export type HistoryList = { number: number, visits: Array<PageVisit>, 
/**
 * Closed tabs, the last one first. Only for the beginning of the whole history.
 */
closed: Array<ClosedPage>, 
/**
 * The icons of the websites as `data:` addresses.
 */
icons: Array<string>, 
/**
 * Where the next search goes on, or none if there is nothing more.
 */
next: number | null, };

/**
 * One visit of a page. `Debug` hides which one.
 */
export type PageVisit = { url: PageAddress, 
/**
 * Can be empty.
 */
title: string, 
/**
 * Position in [`HistoryList::icons`].
 */
icon: number | null, 
/**
 * In milliseconds since 1970.
 */
at: number, };

/**
 * A tab that can be reopened, with the time when it closed.
 */
export type ClosedPage = { id: ClosedTabId, page: PageVisit, };

/**
 * What the interface asks the core to do with the data of websites.
 */
export type BrowsingDataCommand = { "type": "countPages", span: TimeSpan, } | { "type": "measureCache" } | { "type": "clear", span: TimeSpan, data: BrowsingData, };

/**
 * What is cleared.
 */
export type BrowsingData = { 
/**
 * The visited pages and the closed tabs.
 */
history: boolean, 
/**
 * Cookies and everything else that websites store.
 */
cookies: boolean, 
/**
 * Files that would otherwise load again.
 */
cache: boolean, 
/**
 * The list of downloads, but not the files.
 */
downloads: boolean, };

/**
 * How far back something is cleared.
 */
export type TimeSpan = "lastHour" | "lastDay" | "lastWeek" | "all";

/**
 * What the interface asks the core to do with the data of other browsers.
 */
export type ImportCommand = { "type": "findBrowsers" } | { "type": "choosePasswordFile" } | { "type": "start", 
/**
 * Where bookmarks and history come from.
 */
from: number | null, bookmarks: boolean, history: boolean, 
/**
 * The ones in the chosen file.
 */
passwords: boolean, };

/**
 * A browser whose data Meow can read.
 */
export type BrowserKind = "chrome" | "edge" | "firefox" | "brave" | "vivaldi" | "chromium";

/**
 * A profile of another browser. The name can be the one of a person, so `Debug` hides it.
 */
export type OtherProfile = { 
/**
 * Only valid until the next [`ImportCommand::FindBrowsers`].
 */
id: number, browser: BrowserKind, name: string, };

/**
 * What became of each kind of data that the user wanted.
 */
export type ImportResult = { bookmarks: Imported | null, 
/**
 * Counts pages, not visits.
 */
history: Imported | null, passwords: Imported | null, };

export type Imported = { "type": "done", 
/**
 * For passwords, this includes the ones that Meow already had.
 */
added: number, 
/**
 * Stayed as they are in Meow. Passwords only count here if they are different.
 */
kept: number, 
/**
 * Meow cannot use them.
 */
leftOut: number, } | { "type": "failed", problem: ImportProblem, };

export type ImportProblem = "unreadable" | "damaged" | "tooLarge" | "notStored";

/**
 * The settings for searches from the address bar and the context menu of pages.
 */
export type SearchSettings = { engine: SearchEngine, ownAddress: SearchAddress | null, 
/**
 * Whether the search engine gets every letter while the user types, to suggest searches.
 */
suggests: boolean, 
/**
 * Whether the address bar adds the rest of a website's address that the user has opened before.
 */
completes: boolean, };

/**
 * Finds what is no address.
 */
export type SearchEngine = "google" | "duckDuckGo" | "startpage" | "ecosia" | "bing" | "own";

/**
 * The address of a search, with `%s` in the place of the terms. `Debug` hides it to keep it out of logs.
 */
export type SearchAddress = string;

/**
 * What the interface asks the core to do with the suggestions of a window.
 */
export type SuggestionCommand = { "type": "prepare" } | { "type": "find", 
/**
 * The one in which something opens.
 */
tab: TabId, number: number, text: AddressInput, 
/**
 * Whether the address bar can add something to the text. Not after someone has deleted a part.
 */
completes: boolean, 
/**
 * The address bar, below which the list appears with the same width.
 */
place: Rect, } | { "type": "select", index: number | null, } | { "type": "choose", number: number, index: number | null, } | { "type": "remove", number: number, index: number, } | { "type": "openCompleted", tab: TabId, url: PageAddress, } | { "type": "hide" } | { "type": "describe" } | { "type": "drawn", number: number, height: number, };

/**
 * The suggestions for a text. `Debug` hides them to keep them out of logs.
 */
export type SuggestionList = { number: number, text: AddressInput, 
/**
 * The text with the rest of an address. The first entry opens it.
 */
completed: AddressInput | null, 
/**
 * Who searches for the text, or none if it is an address.
 */
searchEngine: string | null, entries: Array<Suggestion>, 
/**
 * The highlighted entry, or none for the text.
 */
selected: number | null, 
/**
 * The icons of the websites as `data:` addresses.
 */
icons: Array<string>, };

/**
 * `Debug` hides which page it is.
 */
export type Suggestion = { kind: SuggestionKind, 
/**
 * The title of the page, which can be empty, or the terms of a search.
 */
title: string, 
/**
 * Empty for a search.
 */
url: PageAddress, 
/**
 * Position in [`SuggestionList::icons`].
 */
icon: number | null, };

export type SuggestionKind = "tab" | "bookmark" | "page" | "search" | "earlierSearch";

/**
 * What a shortcut of the browser itself does.
 */
export type BrowserAction = "newTab" | "closeTab" | "reopenTab" | "nextTab" | "previousTab" | "moveTabForward" | "moveTabBack" | "newWindow" | "privateWindow" | "closeWindow" | "addressBar" | "back" | "forward" | "reload" | "reloadCompletely" | "findOnPage" | "findNext" | "findPrevious" | "zoomIn" | "zoomOut" | "resetZoom" | "fullScreen" | "print" | "savePage" | "openFile" | "pageSource" | "developerTools" | "console" | "inspectElement" | "history" | "downloads" | "saveBookmark" | "bookmarkBar" | "profileMenu" | "clearBrowsingData" | "taskManager" | "firstTab" | "secondTab" | "thirdTab" | "fourthTab" | "fifthTab" | "sixthTab" | "seventhTab" | "eighthTab" | "lastTab";

export type Shortcut = { owner: ShortcutOwner, 
/**
 * What the command of a module is called. The interface names what the browser does.
 */
title: string | null, 
/**
 * All combinations with this effect. Menus show the first one. None if there is a problem.
 */
keys: Array<string>, 
/**
 * Whether the user chose it.
 */
changed: boolean, 
/**
 * Why it has no combination, or could not get back its own one.
 */
problem: ShortcutProblem | null, };

/**
 * Who gets the keys of a shortcut.
 */
export type ShortcutOwner = { "type": "browser", action: BrowserAction, } | { "type": "module", module: string, command: string, };

/**
 * Why a combination cannot be used.
 */
export type ShortcutProblem = { "type": "needsModifier" } | { "type": "reserved" } | { "type": "taken", by: ShortcutOwner, };

/**
 * Shortcuts that belong together.
 */
export type ShortcutGroup = { topic: ShortcutTopic, shortcuts: Array<Shortcut>, };

export type ShortcutTopic = { "type": "tabs" } | { "type": "page" } | { "type": "meow" } | { "type": "tabPositions" } | { "type": "module", name: string, };

/**
 * What the user does in the list of shortcuts.
 */
export type ShortcutCommand = { "type": "record", owner: ShortcutOwner | null, } | { "type": "assign", owner: ShortcutOwner, keys: string, } | { "type": "reset", owner: ShortcutOwner, } | { "type": "resetAll" };

/**
 * What the find bar of a tab asks for.
 */
export type FindCommand = { "type": "describe" } | { "type": "show", width: number, height: number, } | { "type": "focus", input: FindInput, } | { "type": "search", text: FindText, } | { "type": "next" } | { "type": "previous" } | { "type": "close" };

/**
 * What the user looks for on a page. `Debug` hides it to keep it out of logs.
 */
export type FindText = string;

/**
 * The text field of a find bar.
 */
export type FindInput = { text: FindText, 
/**
 * The next character replaces the text. Otherwise it follows behind.
 */
isSelected: boolean, };

/**
 * The small area above the page of a tab that searches it.
 */
export type FindBar = { id: TabId, appearance: Appearance, input: FindInput, 
/**
 * None before the first answer of the page.
 */
result: FindResult | null, };

/**
 * How often the text is on the page.
 */
export type FindResult = { count: number, 
/**
 * The match that stands out, counted from one. Zero as long as the user did not go to one.
 */
current: number, };

/**
 * Identifies a profile. The number of a stored one never changes and is never used again.
 */
export type ProfileId = number;

/**
 * What the user calls a profile. Empty as long as they chose no name, then the interface uses the
 * number. `Debug` hides it to keep it out of logs.
 */
export type ProfileName = string;

/**
 * A picture that tells profiles apart.
 */
export type ProfileSymbol = "briefcase" | "house" | "book" | "bag" | "gamepad" | "heart" | "star" | "cat";

/**
 * How the user recognises a profile. This is also the stored form, so new fields need a default.
 */
export type ProfileLook = { name: ProfileName, 
/**
 * `None` shows the first letter of the name.
 */
symbol: ProfileSymbol | null, 
/**
 * `None` keeps the colours of the interface.
 */
color: HexColor | null, };

/**
 * A stored profile.
 */
export type ProfileEntry = { id: ProfileId, look: ProfileLook, };

/**
 * Which profile opens when Meow starts.
 */
export type FirstProfile = { "type": "last" } | { "type": "fixed", id: ProfileId, } | { "type": "ask" };

/**
 * When the toolbar has a button for the profile.
 */
export type ProfileButton = "automatic" | "always" | "never";

/**
 * What the user configured about profiles in general. This is also the stored form.
 */
export type ProfileOptions = { first: FirstProfile, button: ProfileButton, };

/**
 * All profiles, as one window sees them. A private window learns nothing about them.
 */
export type Profiles = { 
/**
 * The profile of the window, or none if that is private.
 */
current: ProfileId | null, all: Array<ProfileEntry>, 
/**
 * The ones with a password. Everything about them except their look is encrypted.
 */
protected: Array<ProfileId>, 
/**
 * Those of them with an old readable copy that could not be deleted yet.
 */
exposed: Array<ProfileId>, 
/**
 * Meow restarts to give this one a password, because the engine needs its files until it ends.
 */
needsRestart: ProfileId | null, 
/**
 * Whether profiles can have a password on this system.
 */
canProtect: boolean, options: ProfileOptions, };

/**
 * What the small window without tabs shows.
 */
export type ProfileChoice = { profiles: Array<ProfileEntry>, 
/**
 * The ones that ask for a password.
 */
protected: Array<ProfileId>, 
/**
 * Those of them with an old readable copy that could not be deleted yet.
 */
exposed: Array<ProfileId>, 
/**
 * The profile that was used last.
 */
suggested: ProfileId, 
/**
 * That of the suggested profile, or the usual one as long as it is locked.
 */
appearance: Appearance, step: ProfileStep, };

/**
 * What the user does in the small window.
 */
export type ProfileStep = { "type": "choose" } | { "type": "password", profile: ProfileId, 
/**
 * The answer takes about half a second.
 */
isChecking: boolean, 
/**
 * What was wrong with the last password.
 */
problem: PasswordProblem | null, } | { "type": "displaced", profile: ProfileId, 
/**
 * Another try can take half a minute.
 */
isChecking: boolean, 
/**
 * Whether another try did not help either.
 */
hasTried: boolean, } | { "type": "convert", profile: ProfileId, action: PasswordAction, 
/**
 * Up to 100.
 */
percent: number, } | { "type": "failed", profile: ProfileId, action: PasswordAction, problem: PasswordProblem, } | { "type": "exposed", profile: ProfileId, };

/**
 * The password of a profile. `Debug` hides it, and its memory is overwritten afterwards.
 */
export type Password = string;

/**
 * What the user does with the password of a profile.
 */
export type PasswordAction = "create" | "protect" | "change" | "unprotect";

/**
 * Why a profile does not open, or why its password stays as it is.
 */
export type PasswordProblem = "wrong" | "notEnoughMemory" | "damaged" | "unsupported" | "unfinishedDownloads" | "failed";

/**
 * Where the page with the settings opens.
 */
export type SettingsPlace = "anywhere" | "profiles" | "newProfile" | "updates" | "clearBrowsingData";

/**
 * The privacy settings as the interface shows them. They are stored in two places, because Chromium
 * has some of them only once for all profiles.
 */
export type Privacy = { blockThirdPartyCookies: boolean, 
/**
 * Websites that may use third-party cookies anyway.
 */
cookieExceptions: Array<Site>, https: HttpsMode, 
/**
 * Websites that open without HTTPS.
 */
httpExceptions: Array<Site>, 
/**
 * Keeps websites from learning the addresses in the local network through WebRTC.
 */
hideLocalAddresses: boolean, 
/**
 * Loads pages in advance if the current one suggests it.
 */
preloadPages: boolean, 
/**
 * Loads a dictionary from Google once for each language.
 */
checkSpelling: boolean, 
/**
 * Asks Google whether a network wants a sign-in when secure pages fail to load.
 */
detectNetworkSignIn: boolean, 
/**
 * Otherwise Chromium leaves this to the password manager of the user.
 */
offerToSavePasswords: boolean, 
/**
 * Global Privacy Control. Changes need a restart.
 */
sendOptOut: boolean, secureDns: SecureDns, dnsServer: DnsServer | null, };

/**
 * The host of a website in lower case, such as `example.org`. It stands for its subdomains too.
 * `Debug` hides it to keep it out of logs.
 */
export type Site = string;

/**
 * What happens with websites that are reached without encryption.
 */
export type HttpsMode = "automatic" | "ask" | "off";

/**
 * Whether the names of websites are looked up over an encrypted connection.
 */
export type SecureDns = "automatic" | "custom" | "off";

/**
 * The address of a DNS server that is asked over HTTPS. It can identify the user, so `Debug` hides
 * it.
 */
export type DnsServer = string;

/**
 * Everything the interface shows about updates.
 */
export type Updates = { 
/**
 * The version that is running.
 */
version: string, settings: UpdateSettings, status: UpdateStatus, 
/**
 * Whether a private window is open, which does not come back after a restart.
 */
closesPrivateWindow: boolean, };

/**
 * How Meow gets new versions. It applies to the installation, so to all profiles.
 */
export type UpdateSettings = { mode: UpdateMode, channel: UpdateChannel, checkIntervalHours: number, 
/**
 * Leaves the rest of the connection to the pages. 0 means no limit.
 */
maxKilobytesPerSecond: number, };

/**
 * What Meow does about a new version. It is used after the next restart in any case.
 */
export type UpdateMode = "automatic" | "notify" | "off";

/**
 * Which releases to follow.
 */
export type UpdateChannel = "stable" | "beta";

/**
 * Where links from other programs open.
 */
export type DefaultBrowser = "meow" | "another" | "notInstalled" | "failed";

/**
 * What the user does with installed websites.
 */
export type AppCommand = { "type": "describeOffer" } | { "type": "install" } | { "type": "leaveOffer" } | { "type": "list" } | { "type": "open", id: AppId, } | { "type": "remove", id: AppId, } | { "type": "openPageInTab" };

/**
 * Identifies an installed website for good, also for the system.
 */
export type AppId = string;

/**
 * What the visible page offers to install. `Debug` hides it like [`InstalledApp`].
 */
export type AppOffer = { name: string, website: WebsiteName, 
/**
 * None until it is loaded, and if there is none.
 */
icon: string | null, };

/**
 * An installed website. `Debug` hides which one it is to keep it out of logs.
 */
export type InstalledApp = { id: AppId, 
/**
 * What the website calls itself. Only `website` tells whose it is.
 */
name: string, website: WebsiteName, 
/**
 * As a `data:` address, or none if the website has no usable one.
 */
icon: string | null, };

/**
 * What is known about a new version.
 */
export type UpdateStatus = { "type": "unknown" } | { "type": "impossible", obstacle: UpdateObstacle, } | { "type": "checking" } | { "type": "upToDate" } | { "type": "available", version: string, } | { "type": "downloading", version: string, } | { "type": "ready", version: string, } | { "type": "failed", version: string | null, };

/**
 * Why Meow cannot update itself.
 */
export type UpdateObstacle = "system" | "notInstalled" | "noAccess" | "noKey";

/**
 * What the page shows that takes the place of a website which did not open, or not safely. `Debug` hides
 * which one it is.
 */
export type ErrorPage = { appearance: Appearance, 
/**
 * The host, or the whole address if it has none.
 */
website: string, 
/**
 * The name of the tab. Empty if the page never had one.
 */
title: string, problem: PageProblem, 
/**
 * What Chromium calls it, for a search or a question to others. Can be empty.
 */
code: string, };

/**
 * Why a website is not there.
 */
export type PageProblem = { "type": "offline" } | { "type": "notFound" } | { "type": "noAnswer" } | { "type": "proxy" } | { "type": "encryption" } | { "type": "redirects" } | { "type": "status", status: number, } | { "type": "blocked" } | { "type": "noFile" } | { "type": "resend" } | { "type": "unknown" } | { "type": "certificate", flaw: CertificateFlaw, 
/**
 * Whether the user may open the website all the same.
 */
canContinue: boolean, } | { "type": "unencrypted" } | { "type": "unencryptedForm" } | { "type": "crashed" } | { "type": "ended" };

/**
 * Why a certificate does not prove which website it is.
 */
export type CertificateFlaw = { "type": "expired", 
/**
 * Milliseconds since 1970.
 */
since: number, } | { "type": "wrongTime" } | { "type": "otherWebsite" } | { "type": "unknownIssuer" } | { "type": "revoked" } | { "type": "unknown" };

/**
 * What the user has to know before a dangerous website opens. `Debug` hides which one it is.
 */
export type Warning = { id: WarningId, 
/**
 * The domain the decision applies to, with its subdomains.
 */
site: string, threat: Threat, 
/**
 * The list that contains it. Empty for one the user added.
 */
source: string, 
/**
 * How long the decision to continue applies, or none for as long as Meow runs.
 */
continueMinutes: number | null, };

/**
 * Identifies a warning for as long as the browser runs. The address of the page that shows it ends with
 * this number, so that it never names the website.
 */
export type WarningId = number;

/**
 * Why a website is dangerous.
 */
export type Threat = "harmful" | "phishing" | "malware";

/**
 * The address of a website. `Debug` hides it to keep it out of logs.
 */
export type PageAddress = string;
