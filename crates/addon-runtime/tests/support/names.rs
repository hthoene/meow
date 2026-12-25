//! All names that manifests and add-ons may contain.

use meow_module_api::{
    ErrorKind, EventKind, LogLevel, Permission, StartMode, StopReason, contribute, downloads,
    event, host, network, notifications, pages, settings, tabs, theme, ui,
};

macro_rules! list {
    ( $( $($path:ident)::+, )* ) => {
        vec![ $( ($($path)::+::ALL.iter().map(ToString::to_string).collect(), stringify!($($path)::+)) ),* ]
    };
}

/// One line per name, such as `Permission tabs`.
pub(crate) fn all() -> Vec<String> {
    let sets: Vec<(Vec<String>, &str)> = list![
        ErrorKind,
        EventKind,
        LogLevel,
        Permission,
        StartMode,
        StopReason,
        contribute::MenuLocation,
        contribute::PanelPlacement,
        downloads::DownloadState,
        downloads::FileConflict,
        event::BrowsingDataKind,
        event::MemoryPressure,
        event::TabChange,
        host::Platform,
        network::ResourceKind,
        notifications::NotificationStyle,
        pages::RunAt,
        pages::ScriptWorld,
        settings::TimeUnit,
        tabs::Transition,
        tabs::WindowState,
        theme::ThemeMode,
        ui::CommandSource,
    ];
    let lines = |(names, set): (Vec<String>, &str)| {
        let set = set.rsplit(':').next().unwrap_or_default().trim().to_owned();
        names
            .into_iter()
            .map(move |name| format!("{set} {name}"))
            .collect::<Vec<_>>()
    };
    sets.into_iter().flat_map(lines).collect()
}
