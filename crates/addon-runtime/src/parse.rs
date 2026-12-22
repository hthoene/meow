//! From the types of the interface description to Meow's. Fails on names this version does not know.

use meow_module_api as api;

use crate::bindings::{
    downloads, http, network, notifications, pages, settings, storage, tabs, themes, types, ui,
    windows,
};

type Result<T> = std::result::Result<T, types::Error>;

/// Finds the value with this name.
pub(crate) fn name<T>(parse: fn(&str) -> Option<T>, what: &str, text: &str) -> Result<T> {
    parse(text).ok_or_else(|| api::Error::invalid(format!("unknown {what} `{text}`")).into())
}

fn names<T>(parse: fn(&str) -> Option<T>, what: &str, texts: &[String]) -> Result<Vec<T>> {
    texts.iter().map(|text| name(parse, what, text)).collect()
}

fn patterns(texts: &[String]) -> Result<Vec<api::UrlPattern>> {
    texts
        .iter()
        .map(|text| text.parse().map_err(types::Error::from))
        .collect()
}

fn headers(headers: Vec<types::Header>) -> Vec<(String, String)> {
    headers
        .into_iter()
        .map(|header| (header.name, header.value))
        .collect()
}

impl From<tabs::NewTab> for api::tabs::NewTab {
    fn from(tab: tabs::NewTab) -> Self {
        Self::new(tab.url)
            .window(tab.window.map(api::tabs::WindowId::from_raw))
            .index(tab.index)
            .background(tab.background)
            .pinned(tab.pinned)
            .asleep(tab.asleep)
            .title(tab.title)
            .opener(tab.opener.map(api::tabs::TabId::from_raw))
            .state(tab.state.map(api::tabs::TabState))
    }
}

impl From<windows::Bounds> for api::tabs::Bounds {
    fn from(bounds: windows::Bounds) -> Self {
        let windows::Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

pub(crate) fn new_window(window: windows::NewWindow) -> Result<api::tabs::NewWindow> {
    let state = name(api::tabs::WindowState::parse, "window state", &window.state)?;
    Ok(api::tabs::NewWindow::new()
        .tabs(crate::convert::all(window.tabs))
        .bounds(window.bounds.map(api::tabs::Bounds::from))
        .state(state)
        .private(window.private))
}

fn header_changes(changes: Vec<network::HeaderChange>) -> Vec<api::network::HeaderChange> {
    use api::network::HeaderChange as Change;

    let change = |change| match change {
        network::HeaderChange::Set(types::Header { name, value }) => Change::Set { name, value },
        network::HeaderChange::Append(types::Header { name, value }) => {
            Change::Append { name, value }
        }
        network::HeaderChange::Remove(name) => Change::Remove { name },
    };
    changes.into_iter().map(change).collect()
}

pub(crate) fn rule(rule: network::Rule) -> Result<api::network::Rule> {
    use api::network::{ResourceKind, RuleAction, RuleCondition};

    let network::Rule {
        condition,
        action,
        priority,
    } = rule;
    let condition = RuleCondition::new()
        .url(condition.url)
        .kinds(names(
            ResourceKind::parse,
            "kind of request",
            &condition.kinds,
        )?)
        .excluded_kinds(names(
            ResourceKind::parse,
            "kind of request",
            &condition.excluded_kinds,
        )?)
        .initiators(condition.initiators)
        .excluded_initiators(condition.excluded_initiators)
        .methods(condition.methods)
        .third_party(condition.third_party)
        .case_sensitive(condition.case_sensitive);
    let action = match action {
        network::RuleAction::Block => RuleAction::Block,
        network::RuleAction::Allow => RuleAction::Allow,
        network::RuleAction::UpgradeScheme => RuleAction::UpgradeScheme,
        network::RuleAction::Redirect(url) => RuleAction::Redirect(url),
        network::RuleAction::RequestHeaders(changes) => {
            RuleAction::RequestHeaders(header_changes(changes))
        }
        network::RuleAction::ResponseHeaders(changes) => {
            RuleAction::ResponseHeaders(header_changes(changes))
        }
    };
    Ok(api::network::Rule::new(condition, action).priority(priority))
}

impl From<http::FetchRequest> for api::network::FetchRequest {
    fn from(request: http::FetchRequest) -> Self {
        Self::new(request.url)
            .method(request.method)
            .headers(headers(request.headers))
            .body(request.body)
            .max_size(request.max_size)
    }
}

pub(crate) fn page_script(script: pages::PageScript) -> Result<api::pages::PageScript> {
    Ok(
        api::pages::PageScript::new(script.id, patterns(&script.matches)?)
            .excludes(patterns(&script.excludes)?)
            .script(script.script)
            .style(script.style)
            .run_at(name(api::pages::RunAt::parse, "moment", &script.run_at)?)
            .world(name(
                api::pages::ScriptWorld::parse,
                "script world",
                &script.world,
            )?)
            .all_frames(script.all_frames),
    )
}

pub(crate) fn script_run(run: pages::ScriptRun) -> Result<api::pages::ScriptRun> {
    let world = name(api::pages::ScriptWorld::parse, "script world", &run.world)?;
    Ok(api::pages::ScriptRun::new(run.script).world(world))
}

impl From<ui::CommandState> for api::ui::CommandState {
    fn from(state: ui::CommandState) -> Self {
        Self::new()
            .title(state.title)
            .icon(state.icon)
            .disabled(state.disabled)
            .hidden(state.hidden)
            .checked(state.checked)
            .badge(state.badge)
    }
}

/// Turns the entries of a menu and their depths into a tree.
pub(crate) fn menu(items: Vec<ui::MenuItem>) -> Result<Vec<api::ui::MenuItem>> {
    // One list per depth, for the submenus that are not complete yet.
    let mut open = vec![Vec::new()];
    for item in items {
        let depth = item.depth as usize;
        close_submenus(&mut open, depth);
        if depth == open.len() && open.last().is_some_and(|parents| !parents.is_empty()) {
            open.push(Vec::new());
        }
        let level = open.get_mut(depth);
        let level = level.ok_or_else(|| api::Error::invalid("a menu entry has no parent"))?;
        level.push(
            api::ui::MenuItem::new(item.title, item.argument)
                .icon(item.icon)
                .disabled(item.disabled)
                .checked(item.checked)
                .separator(item.separator),
        );
    }
    close_submenus(&mut open, 0);
    Ok(open.pop().unwrap_or_default())
}

/// Attaches all submenus below `depth` to the entry before them.
fn close_submenus(open: &mut Vec<Vec<api::ui::MenuItem>>, depth: usize) {
    while open.len() > depth + 1 {
        let children = open.pop().unwrap_or_default();
        if let Some(parent) = open.last_mut().and_then(|level| level.last_mut()) {
            parent.children = children;
        }
    }
}

impl From<ui::Suggestion> for api::ui::Suggestion {
    fn from(suggestion: ui::Suggestion) -> Self {
        Self::new(suggestion.title, suggestion.url)
            .subtitle(suggestion.subtitle)
            .icon(suggestion.icon)
            .relevance(suggestion.relevance)
            .tab(suggestion.tab.map(api::tabs::TabId::from_raw))
    }
}

impl From<settings::SettingValue> for api::settings::SettingValue {
    fn from(value: settings::SettingValue) -> Self {
        match value {
            settings::SettingValue::Bool(value) => Self::Bool(value),
            settings::SettingValue::Integer(value) => Self::Integer(value),
            settings::SettingValue::Number(value) => Self::Number(value),
            settings::SettingValue::Text(value) => Self::Text(value),
            settings::SettingValue::List(value) => Self::List(value),
        }
    }
}

impl From<storage::ScanOptions> for api::storage::Scan {
    fn from(options: storage::ScanOptions) -> Self {
        Self::new()
            .prefix(options.prefix)
            .after(options.after)
            .reverse(options.reverse)
            .limit(options.limit)
    }
}

impl From<storage::StorageChange> for api::storage::StorageChange {
    fn from(change: storage::StorageChange) -> Self {
        match change {
            storage::StorageChange::Set(storage::Entry { key, value }) => Self::Set { key, value },
            storage::StorageChange::Remove(key) => Self::Remove { key },
        }
    }
}

pub(crate) fn new_download(new: downloads::NewDownload) -> Result<api::downloads::NewDownload> {
    let conflict = name(
        api::downloads::FileConflict::parse,
        "conflict rule",
        &new.conflict,
    )?;
    Ok(api::downloads::NewDownload::new(new.url)
        .file_name(new.file_name)
        .conflict(conflict)
        .ask(new.ask))
}

pub(crate) fn notification(
    new: notifications::Notification,
) -> Result<api::notifications::Notification> {
    use api::notifications::{Notification, NotificationAction, NotificationStyle};

    let action = |action: notifications::NotificationAction| {
        NotificationAction::new(action.id, action.title)
    };
    Ok(Notification::new(new.id, new.title)
        .body(new.body)
        .icon(new.icon)
        .style(name(
            NotificationStyle::parse,
            "notification style",
            &new.style,
        )?)
        .actions(new.actions.into_iter().map(action).collect::<Vec<_>>()))
}

pub(crate) fn theme(theme: themes::Theme) -> Result<api::theme::Theme> {
    let mode = name(api::theme::ThemeMode::parse, "theme mode", &theme.mode)?;
    let tokens = theme
        .tokens
        .into_iter()
        .map(|token| (token.name, token.value));
    Ok(api::theme::Theme::new(theme.id, theme.title)
        .mode(mode)
        .tokens(tokens.collect::<Vec<_>>()))
}
