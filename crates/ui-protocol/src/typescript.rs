//! Keeps `ui/src/protocol.ts` identical to the Rust types.

use std::{env, fs, path::Path};

use ts_rs::{Config, TS};

use crate::{
    Account, AccountCommand, AccountId, AccountMenu, AccountName, AddOn, AddOnAccess,
    AddOnInstallation, AddOnOffer, AddOnPermission, AddOnProblem, AddOnState, AddressBarWidth,
    AddressInput, Anchor, AppCommand, AppId, AppOffer, Appearance, BlockedPopup, Bookmark,
    BookmarkBar, BookmarkCommand, BookmarkContent, BookmarkId, BookmarkList, BookmarkMenu,
    BookmarkMenuTopic, BookmarkName, BrowserAction, BrowserKind, BrowserState, BrowsingData,
    BrowsingDataCommand, Certificate, CertificateFlaw, ClosedPage, ClosedTab, ClosedTabId,
    ColorMode, Colors, Connection, Danger, DecidedWebsite, Decision, DefaultBrowser, DnsServer,
    Download, DownloadAction, DownloadButton, DownloadFailure, DownloadId, DownloadSettings,
    DownloadState, DragImage, ErrorPage, ExtensionAccess, ExtensionAction, ExtensionId,
    ExtensionPermission, ExtensionSettings, ExternalExtension, FindBar, FindCommand, FindInput,
    FindResult, FindText, FirstProfile, GroupName, HexColor, HistoryCommand, HistoryList,
    HistorySearch, HttpsMode, ImportCommand, ImportProblem, ImportResult, Imported, IncomingTab,
    InstalledApp, Layout, MainMenuEntry, Menu, MessageReply, ModuleButton, ModuleButtonChoice,
    ModuleSetting, ModuleSettings, OtherProfile, OtherWindow, PageAction, PageAddress, PageProblem,
    PageQuestion, PageStep, PageSteps, PageText, PageVisit, Password, PasswordAction,
    PasswordProblem, Permission, Platform, Point, PopupId, Privacy, ProfileButton, ProfileChoice,
    ProfileEntry, ProfileId, ProfileLook, ProfileName, ProfileOptions, ProfileStep, ProfileSymbol,
    Profiles, QuestionAnswer, QuestionId, QuestionTopic, Rect, ReplacedAddOn, SearchAddress,
    SearchEngine, SearchSettings, SearchText, SecureDns, SettingControl, SettingOption,
    SettingValue, SettingsArea, SettingsPlace, Shortcut, ShortcutCommand, ShortcutGroup,
    ShortcutOwner, ShortcutProblem, ShortcutTopic, ShownMenu, Site, SitePermission, StartTabs,
    Suggestion, SuggestionCommand, SuggestionKind, SuggestionList, Tab, TabAccount, TabId,
    TabMedia, TabMenu, TabMenuContent, TabMenuTopic, TabPlace, TabPlacement, TabSettings,
    TabTransfer, Threat, TimeSpan, TimeUnit, TimeUnitLimits, TransferCommand, UiCommand, UiEvent,
    UpdateChannel, UpdateMode, UpdateObstacle, UpdateSettings, UpdateStatus, Updates, VersionOrder,
    Warning, WarningId, WebsiteCommand, WebsiteDetails, WebsiteName, WindowId, WindowState, Zoom,
    ZoomStep,
};

const HEADER: &str = "// Generated from crates/ui-protocol. Do not edit.\n";

fn declare<T: TS>(config: &Config) -> String {
    let docs = T::docs().unwrap_or_default();
    format!("\n{docs}export {}\n", T::decl(config))
}

fn module_declarations(config: &Config) -> String {
    [
        declare::<ModuleButton>(config),
        declare::<ModuleSettings>(config),
        declare::<SettingsArea>(config),
        declare::<ModuleButtonChoice>(config),
        declare::<ModuleSetting>(config),
        declare::<SettingControl>(config),
        declare::<SettingOption>(config),
        declare::<TimeUnitLimits>(config),
        declare::<TimeUnit>(config),
        declare::<SettingValue>(config),
    ]
    .concat()
}

fn add_on_declarations(config: &Config) -> String {
    [
        declare::<AddOn>(config),
        declare::<AddOnState>(config),
        declare::<AddOnAccess>(config),
        declare::<AddOnPermission>(config),
        declare::<AddOnOffer>(config),
        declare::<ReplacedAddOn>(config),
        declare::<VersionOrder>(config),
        declare::<AddOnInstallation>(config),
        declare::<AddOnProblem>(config),
    ]
    .concat()
}

fn tab_declarations(config: &Config) -> String {
    [
        declare::<TabId>(config),
        declare::<Tab>(config),
        declare::<TabMedia>(config),
        declare::<PageAction>(config),
        declare::<Zoom>(config),
        declare::<ZoomStep>(config),
        declare::<MainMenuEntry>(config),
        declare::<ShownMenu>(config),
        declare::<PageSteps>(config),
        declare::<PageStep>(config),
        declare::<TabSettings>(config),
        declare::<StartTabs>(config),
        declare::<ClosedTabId>(config),
        declare::<GroupName>(config),
        declare::<TabPlace>(config),
        declare::<ClosedTab>(config),
        declare::<TabMenuTopic>(config),
        declare::<TabMenu>(config),
        declare::<TabMenuContent>(config),
        declare::<TabTransfer>(config),
        declare::<WindowId>(config),
        declare::<OtherWindow>(config),
        declare::<TransferCommand>(config),
        declare::<Point>(config),
        declare::<IncomingTab>(config),
        declare::<DragImage>(config),
    ]
    .concat()
}

fn website_declarations(config: &Config) -> String {
    [
        declare::<WebsiteName>(config),
        declare::<Connection>(config),
        declare::<Certificate>(config),
        declare::<Decision>(config),
        declare::<SitePermission>(config),
        declare::<WebsiteDetails>(config),
        declare::<DecidedWebsite>(config),
        declare::<PopupId>(config),
        declare::<BlockedPopup>(config),
        declare::<WebsiteCommand>(config),
    ]
    .concat()
}

fn account_declarations(config: &Config) -> String {
    [
        declare::<AccountId>(config),
        declare::<AccountName>(config),
        declare::<Account>(config),
        declare::<TabAccount>(config),
        declare::<AccountMenu>(config),
        declare::<AccountCommand>(config),
    ]
    .concat()
}

fn download_declarations(config: &Config) -> String {
    [
        declare::<DownloadId>(config),
        declare::<Download>(config),
        declare::<DownloadState>(config),
        declare::<Danger>(config),
        declare::<DownloadFailure>(config),
        declare::<DownloadAction>(config),
        declare::<DownloadSettings>(config),
        declare::<DownloadButton>(config),
    ]
    .concat()
}

fn bookmark_declarations(config: &Config) -> String {
    [
        declare::<BookmarkCommand>(config),
        declare::<BookmarkId>(config),
        declare::<BookmarkName>(config),
        declare::<Bookmark>(config),
        declare::<BookmarkContent>(config),
        declare::<BookmarkList>(config),
        declare::<BookmarkBar>(config),
        declare::<BookmarkMenuTopic>(config),
        declare::<BookmarkMenu>(config),
    ]
    .concat()
}

fn history_declarations(config: &Config) -> String {
    [
        declare::<HistoryCommand>(config),
        declare::<HistorySearch>(config),
        declare::<SearchText>(config),
        declare::<HistoryList>(config),
        declare::<PageVisit>(config),
        declare::<ClosedPage>(config),
        declare::<BrowsingDataCommand>(config),
        declare::<BrowsingData>(config),
        declare::<TimeSpan>(config),
        declare::<ImportCommand>(config),
        declare::<BrowserKind>(config),
        declare::<OtherProfile>(config),
        declare::<ImportResult>(config),
        declare::<Imported>(config),
        declare::<ImportProblem>(config),
    ]
    .concat()
}

fn shortcut_declarations(config: &Config) -> String {
    [
        declare::<BrowserAction>(config),
        declare::<Shortcut>(config),
        declare::<ShortcutOwner>(config),
        declare::<ShortcutProblem>(config),
        declare::<ShortcutGroup>(config),
        declare::<ShortcutTopic>(config),
        declare::<ShortcutCommand>(config),
    ]
    .concat()
}

fn search_declarations(config: &Config) -> String {
    [
        declare::<SearchSettings>(config),
        declare::<SearchEngine>(config),
        declare::<SearchAddress>(config),
        declare::<SuggestionCommand>(config),
        declare::<SuggestionList>(config),
        declare::<Suggestion>(config),
        declare::<SuggestionKind>(config),
    ]
    .concat()
}

fn question_declarations(config: &Config) -> String {
    [
        declare::<PageQuestion>(config),
        declare::<QuestionId>(config),
        declare::<QuestionTopic>(config),
        declare::<MessageReply>(config),
        declare::<PageText>(config),
        declare::<QuestionAnswer>(config),
        declare::<Permission>(config),
    ]
    .concat()
}

fn find_declarations(config: &Config) -> String {
    [
        declare::<FindCommand>(config),
        declare::<FindText>(config),
        declare::<FindInput>(config),
        declare::<FindBar>(config),
        declare::<FindResult>(config),
    ]
    .concat()
}

fn declarations() -> String {
    let config = Config::default();
    [
        declare::<UiCommand>(&config),
        declare::<UiEvent>(&config),
        declare::<BrowserState>(&config),
        declare::<Platform>(&config),
        declare::<WindowState>(&config),
        tab_declarations(&config),
        question_declarations(&config),
        website_declarations(&config),
        account_declarations(&config),
        declare::<ExtensionId>(&config),
        declare::<ExtensionAction>(&config),
        declare::<ExternalExtension>(&config),
        add_on_declarations(&config),
        declare::<ExtensionAccess>(&config),
        declare::<ExtensionPermission>(&config),
        declare::<ExtensionSettings>(&config),
        declare::<AddressInput>(&config),
        declare::<Rect>(&config),
        declare::<Anchor>(&config),
        declare::<Menu>(&config),
        declare::<Appearance>(&config),
        declare::<ColorMode>(&config),
        declare::<Colors>(&config),
        declare::<HexColor>(&config),
        declare::<Layout>(&config),
        declare::<TabPlacement>(&config),
        declare::<AddressBarWidth>(&config),
        module_declarations(&config),
        download_declarations(&config),
        bookmark_declarations(&config),
        history_declarations(&config),
        search_declarations(&config),
        shortcut_declarations(&config),
        find_declarations(&config),
        profile_declarations(&config),
        declare::<SettingsPlace>(&config),
        declare::<Privacy>(&config),
        declare::<Site>(&config),
        declare::<HttpsMode>(&config),
        declare::<SecureDns>(&config),
        declare::<DnsServer>(&config),
        declare::<Updates>(&config),
        declare::<UpdateSettings>(&config),
        declare::<UpdateMode>(&config),
        declare::<UpdateChannel>(&config),
        declare::<DefaultBrowser>(&config),
        app_declarations(&config),
        declare::<UpdateStatus>(&config),
        declare::<UpdateObstacle>(&config),
        declare::<ErrorPage>(&config),
        declare::<PageProblem>(&config),
        declare::<CertificateFlaw>(&config),
        declare::<Warning>(&config),
        declare::<WarningId>(&config),
        declare::<Threat>(&config),
        declare::<PageAddress>(&config),
    ]
    .concat()
}

fn app_declarations(config: &Config) -> String {
    [
        declare::<AppCommand>(config),
        declare::<AppId>(config),
        declare::<AppOffer>(config),
        declare::<InstalledApp>(config),
    ]
    .concat()
}

fn profile_declarations(config: &Config) -> String {
    [
        declare::<ProfileId>(config),
        declare::<ProfileName>(config),
        declare::<ProfileSymbol>(config),
        declare::<ProfileLook>(config),
        declare::<ProfileEntry>(config),
        declare::<FirstProfile>(config),
        declare::<ProfileButton>(config),
        declare::<ProfileOptions>(config),
        declare::<Profiles>(config),
        declare::<ProfileChoice>(config),
        declare::<ProfileStep>(config),
        declare::<Password>(config),
        declare::<PasswordAction>(config),
        declare::<PasswordProblem>(config),
    ]
    .concat()
}

#[test]
fn typescript_matches_the_rust_types() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/protocol.ts");
    let expected = format!("{HEADER}{}", declarations());
    if env::var_os("MEOW_UPDATE_PROTOCOL").is_some() {
        fs::write(&path, &expected).unwrap();
    }
    let actual = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    assert!(
        actual == expected,
        "ui/src/protocol.ts is outdated, run this test with MEOW_UPDATE_PROTOCOL=1"
    );
}
