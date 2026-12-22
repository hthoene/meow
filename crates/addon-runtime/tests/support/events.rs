//! One event of every kind that version 1.0 knows, with every field set.

use meow_module_api::{
    Error, Event, Permission,
    downloads::{DownloadId, DownloadInfo, DownloadState},
    event::{
        BrowsingDataCleared, BrowsingDataKind, Closing, MemoryPressure, SettingChange,
        TabActivation, TabChange, TabUpdate,
    },
    network::{FetchId, FetchResponse, FetchResult},
    notifications::NotificationClick,
    pages::{ScriptResult, ScriptRunId},
    tabs::{
        Bounds, Navigation, NavigationId, TabId, TabInfo, Timestamp, Transition, WindowId,
        WindowInfo, WindowState,
    },
    theme::{Theme, ThemeMode},
    ui::{
        CommandInvocation, CommandSource, PageMessage, SuggestionQuery, SuggestionQueryId,
        SurfaceId, SurfaceMessage,
    },
};

const URL: &str = "https://a.example/";
const TAB: TabId = TabId::from_raw(3);
const WINDOW: WindowId = WindowId::from_raw(4);

pub(crate) fn all() -> Vec<Event> {
    let mut events = tabs_and_windows();
    events.extend(navigations());
    events.extend(data_and_system());
    events.extend(answers());
    events
}

fn tabs_and_windows() -> Vec<Event> {
    let tab = TabInfo::new(TAB, WINDOW)
        .index(5_u32)
        .url(URL)
        .title("A")
        .favicon("https://a.example/icon".to_owned())
        .loading(true)
        .active(true)
        .pinned(true)
        .audible(true)
        .muted(true)
        .asleep(true)
        .private(true)
        .capturing(true)
        .unsaved_input(true)
        .opener(TabId::from_raw(2))
        .last_active(Timestamp(1_000));
    let bounds = Bounds {
        x: -1,
        y: 2,
        width: 3,
        height: 4,
    };
    let window = WindowInfo::new(WINDOW, bounds)
        .state(WindowState::Fullscreen)
        .focused(true)
        .private(true)
        .active_tab(TAB);
    let activation = TabActivation::new(TAB, WINDOW)
        .previous(TabId::from_raw(2))
        .private(true);
    let closing = Closing::new(WINDOW).private(true);
    vec![
        Event::TabCreated(tab.clone()),
        Event::TabUpdated(TabUpdate::new(
            tab,
            [TabChange::Url, TabChange::UnsavedInput],
        )),
        Event::TabActivated(activation),
        Event::TabClosed(closing.clone().tab(TAB).window_closing(true)),
        Event::WindowCreated(window.clone()),
        Event::WindowUpdated(window),
        Event::WindowClosed(closing),
    ]
}

fn navigations() -> Vec<Event> {
    let navigation = Navigation::new(NavigationId::from_raw(9), TAB, URL)
        .transition(Transition::Typed)
        .private(true)
        .title("A");
    vec![
        Event::NavigationStarted(navigation.clone()),
        Event::NavigationCommitted(navigation.clone().status(200)),
        Event::NavigationFinished(navigation.clone().status(200)),
        Event::NavigationFailed(navigation.error("ERR_FAILED".to_owned())),
    ]
}

fn data_and_system() -> Vec<Event> {
    let download = DownloadInfo::new(DownloadId::from_raw(6), URL)
        .state(DownloadState::Failed)
        .path(std::path::PathBuf::from("file.zip"))
        .mime("application/zip")
        .received(10_u64)
        .total(20)
        .speed(30_u64)
        .started(Timestamp(1))
        .ended(Timestamp(2))
        .resumable(true)
        .dangerous(true)
        .tab(TAB)
        .private(true)
        .error("NETWORK_FAILED".to_owned());
    let token = ("color-accent".to_owned(), "#fff".to_owned());
    let theme = Theme::new("night", "Night")
        .mode(ThemeMode::Black)
        .tokens([token]);
    let kinds = [BrowsingDataKind::History, BrowsingDataKind::Cache];
    let cleared = BrowsingDataCleared::new(kinds)
        .from(Timestamp(7))
        .until(Timestamp(8));
    vec![
        Event::DownloadCreated(download.clone()),
        Event::DownloadUpdated(download),
        Event::ThemeChanged(theme),
        Event::BrowsingDataCleared(cleared),
        Event::MemoryPressure(MemoryPressure::Critical),
    ]
}

fn answers() -> Vec<Event> {
    let command = CommandInvocation::new("other")
        .source(CommandSource::Menu)
        .argument("argument".to_owned())
        .window(WINDOW)
        .tab(TAB)
        .page_url(URL.to_owned())
        .link_url("https://b.example/".to_owned())
        .media_url("https://c.example/".to_owned())
        .selection("text".to_owned());
    let page_message = PageMessage::new(TAB, URL, "[1]").main_frame(true);
    let query = SuggestionQuery::new(SuggestionQueryId::from_raw(11), "exa");
    let header = ("etag".to_owned(), "1".to_owned());
    let response = FetchResponse::new(404_u16)
        .url(URL)
        .headers([header])
        .body([1, 2]);
    let fetch = FetchId::from_raw(12);
    let run = ScriptRunId::from_raw(13);
    vec![
        Event::CommandInvoked(command),
        Event::SurfaceMessage(SurfaceMessage::new(SurfaceId::from_raw(10), "side", "{}")),
        Event::PageMessage(page_message),
        Event::SuggestionsRequested(query.limit(6_u32).private(true)),
        Event::SettingChanged(SettingChange::new("list", vec!["a".to_owned()])),
        Event::PermissionChanged(Permission::Fetch),
        Event::TimerFired("tick".to_owned()),
        Event::FetchFinished(FetchResult::new(fetch, Ok(response))),
        Event::FetchFinished(FetchResult::new(fetch, Err(Error::invalid("no")))),
        Event::ScriptFinished(ScriptResult::new(run, Ok("null".to_owned()))),
        Event::NotificationClicked(NotificationClick::new("done").action("undo".to_owned())),
    ]
}
