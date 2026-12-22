//! One call of every function of the interface.

use crate::{
    bindings::meow::module::{
        clipboard, downloads, host, http, network, notifications, pages, settings, storage, tabs,
        themes, timers,
        types::{Error, Header},
        ui, windows,
    },
    log,
};

pub fn use_everything() -> Result<(), Error> {
    use_host();
    use_tabs()?;
    use_windows()?;
    use_network()?;
    use_pages()?;
    use_ui()?;
    use_data()?;
    use_downloads()?;
    use_notifications_and_themes()
}

/// Only the kind of an error is part of the interface, its message may change.
fn kind<T>(result: Result<T, Error>) -> Result<T, String> {
    result.map_err(|error| error.kind)
}

fn use_host() {
    let info = host::get_info();
    log(&format!(
        "{} {} {:?}",
        info.platform, info.locale, info.features
    ));
    log(&format!("has tabs: {}", host::has_permission("tabs")));
    log(&format!(
        "has telepathy: {}",
        host::has_permission("telepathy")
    ));
    log(&format!(
        "{:?}",
        kind(host::request_permission("telepathy"))
    ));
}

fn use_tabs() -> Result<(), Error> {
    let new = tabs::NewTab {
        url: "https://a.example/".to_owned(),
        window: None,
        index: Some(0),
        background: true,
        pinned: true,
        asleep: false,
        title: Some("A".to_owned()),
        opener: None,
        state: Some(vec![1, 2]),
    };
    let tab = tabs::create(&new)?;
    tabs::activate(tab)?;
    tabs::move_to(tab, 1, 2)?;
    tabs::navigate(tab, "https://b.example/")?;
    tabs::reload(tab, true)?;
    tabs::stop(tab)?;
    tabs::go(tab, -1)?;
    tabs::set_pinned(tab, false)?;
    tabs::set_muted(tab, true)?;
    tabs::set_zoom(tab, 1.5)?;
    tabs::sleep(tab)?;
    log(&format!("{:?}", tabs::get(tab)?));
    log(&format!("memory {}", tabs::memory(tab)?));
    log(&format!("state {} bytes", tabs::capture_state(tab)?.len()));
    tabs::wake(tab)?;
    tabs::close(tab)?;
    log(&format!(
        "{} tabs, {:?}",
        tabs::list(None)?.len(),
        kind(tabs::get(tab))
    ));
    Ok(())
}

fn use_windows() -> Result<(), Error> {
    let bounds = windows::Bounds {
        x: 1,
        y: 2,
        width: 300,
        height: 400,
    };
    let window = windows::create(&windows::NewWindow {
        tabs: Vec::new(),
        bounds: Some(bounds),
        state: "normal".to_owned(),
        private: false,
    })?;
    windows::focus(window)?;
    windows::set_state(window, "maximized")?;
    windows::set_bounds(window, bounds)?;
    log(&format!("{:?}", windows::get(window)?));
    log(&format!("{} windows", windows::list()?.len()));
    log(&format!("{:?}", kind(windows::set_state(window, "folded"))));
    windows::close(window)
}

fn use_network() -> Result<(), Error> {
    let header = || Header {
        name: "x-test".to_owned(),
        value: "1".to_owned(),
    };
    let changes = || {
        vec![
            network::HeaderChange::Set(header()),
            network::HeaderChange::Append(header()),
            network::HeaderChange::Remove("cookie".to_owned()),
        ]
    };
    let actions = [
        network::RuleAction::Block,
        network::RuleAction::Allow,
        network::RuleAction::UpgradeScheme,
        network::RuleAction::Redirect("https://c.example/".to_owned()),
        network::RuleAction::RequestHeaders(changes()),
        network::RuleAction::ResponseHeaders(changes()),
    ];
    let rule = |action| network::Rule {
        condition: network::RuleCondition {
            url: "||ads.example^".to_owned(),
            kinds: vec!["script".to_owned()],
            excluded_kinds: vec!["image".to_owned()],
            initiators: vec!["a.example".to_owned()],
            excluded_initiators: vec!["b.example".to_owned()],
            methods: vec!["GET".to_owned()],
            third_party: Some(true),
            case_sensitive: true,
        },
        action,
        priority: 7,
    };
    network::set_rules("ads", &actions.map(rule))?;
    let request = http::fetch(&http::FetchRequest {
        url: "https://a.example/list".to_owned(),
        method: "POST".to_owned(),
        headers: vec![header()],
        body: vec![1],
        max_size: Some(1000),
    })?;
    http::cancel(request)
}

fn use_pages() -> Result<(), Error> {
    pages::add_script(&pages::PageScript {
        id: "hide".to_owned(),
        matches: vec!["*://*.example/*".to_owned()],
        excludes: vec!["https://b.example/*".to_owned()],
        script: "1".to_owned(),
        style: "p{}".to_owned(),
        run_at: "document-start".to_owned(),
        world: "page".to_owned(),
        all_frames: true,
    })?;
    let run = pages::ScriptRun {
        script: "2".to_owned(),
        world: "isolated".to_owned(),
    };
    pages::run_script(1, &run)?;
    let style = pages::insert_style(1, "p{}")?;
    pages::remove_style(1, style)?;
    pages::post_message(1, "{}")
}

fn use_ui() -> Result<(), Error> {
    ui::set_command_state(
        "run",
        &ui::CommandState {
            title: Some("Run again".to_owned()),
            icon: None,
            disabled: false,
            hidden: false,
            checked: true,
            badge: "3".to_owned(),
        },
    )?;
    let paused = ui::CommandState {
        title: Some("Go on".to_owned()),
        icon: Some("play".to_owned()),
        disabled: false,
        hidden: false,
        checked: false,
        badge: String::new(),
    };
    ui::set_tab_command_state("run", 1, Some(&paused))?;
    ui::set_tab_command_state("run", 1, None)?;
    let item = |depth, title: &str| ui::MenuItem {
        depth,
        title: title.to_owned(),
        argument: title.to_owned(),
        icon: None,
        disabled: false,
        checked: false,
        separator: false,
    };
    ui::set_menu(
        "run",
        &[
            item(0, "a"),
            item(1, "b"),
            item(2, "c"),
            item(1, "d"),
            item(0, "e"),
        ],
    )?;
    log(&format!(
        "{:?}",
        kind(ui::set_menu("run", &[item(0, "a"), item(2, "b")]))
    ));
    ui::open_page("index")?;
    let panel = ui::open_panel("side", None)?;
    ui::post_message(panel, "1")?;
    ui::broadcast("side", "2")?;
    ui::close(panel)?;
    let suggestion = ui::Suggestion {
        title: "A".to_owned(),
        url: "https://a.example/".to_owned(),
        subtitle: None,
        icon: None,
        relevance: 900,
        tab: None,
    };
    ui::suggest(5, &[suggestion])
}

fn use_data() -> Result<(), Error> {
    log(&format!("{:?}", settings::get("toggle")?));
    settings::set("toggle", &settings::SettingValue::Bool(false))?;
    log(&format!(
        "{:?} {:?}",
        settings::get("toggle")?,
        kind(settings::get("missing"))
    ));
    settings::reset("toggle")?;

    let entry = |key: &str| storage::Entry {
        key: key.to_owned(),
        value: vec![1, 2, 3],
    };
    storage::apply(&[
        storage::StorageChange::Set(entry("a/1")),
        storage::StorageChange::Set(entry("a/2")),
        storage::StorageChange::Set(entry("b/1")),
        storage::StorageChange::Remove("a/2".to_owned()),
    ])?;
    let options = storage::ScanOptions {
        prefix: "a/".to_owned(),
        after: None,
        reverse: false,
        limit: Some(5),
    };
    log(&format!(
        "{:?} {:?}",
        storage::scan(&options)?,
        storage::get("a/2")?
    ));

    timers::set("tick", 1500, true)?;
    timers::clear("tick")?;
    clipboard::write_text("copied")?;
    log(&format!("{:?}", clipboard::read_text()?));
    Ok(())
}

fn use_downloads() -> Result<(), Error> {
    let download = downloads::start(&downloads::NewDownload {
        url: "https://a.example/file".to_owned(),
        file_name: Some("file".to_owned()),
        conflict: "overwrite".to_owned(),
        ask: false,
    })?;
    downloads::pause(download)?;
    downloads::resume(download)?;
    downloads::cancel(download)?;
    downloads::open(download)?;
    downloads::reveal(download)?;
    log(&format!(
        "{} downloads, {:?}",
        downloads::list()?.len(),
        kind(downloads::get(download))
    ));
    Ok(())
}

fn use_notifications_and_themes() -> Result<(), Error> {
    notifications::show(&notifications::Notification {
        id: "done".to_owned(),
        title: "Done".to_owned(),
        body: String::new(),
        icon: None,
        style: "system".to_owned(),
        actions: vec![notifications::NotificationAction {
            id: "undo".to_owned(),
            title: "Undo".to_owned(),
        }],
    })?;
    notifications::dismiss("done")?;

    themes::save(&themes::Theme {
        id: "night".to_owned(),
        title: "Night".to_owned(),
        mode: "black".to_owned(),
        tokens: vec![themes::Token {
            name: "color-accent".to_owned(),
            value: "#fff".to_owned(),
        }],
    })?;
    themes::activate("night")?;
    log(&format!(
        "{:?} of {}",
        themes::current()?,
        themes::list()?.len()
    ));
    themes::remove("night")
}
