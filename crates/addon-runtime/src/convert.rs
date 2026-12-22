//! From Meow's types to those of the interface description.

use meow_module_api as api;

use crate::bindings::{downloads, http, pages, settings, storage, tabs, themes, types, windows};

/// Converts every element.
pub(crate) fn all<T, U: From<T>>(values: Vec<T>) -> Vec<U> {
    values.into_iter().map(U::from).collect()
}

/// The names of all elements.
pub(crate) fn names<T: ToString>(values: &[T]) -> Vec<String> {
    values.iter().map(T::to_string).collect()
}

fn headers(headers: Vec<(String, String)>) -> Vec<types::Header> {
    headers
        .into_iter()
        .map(|(name, value)| types::Header { name, value })
        .collect()
}

impl From<api::Error> for types::Error {
    fn from(error: api::Error) -> Self {
        Self {
            kind: error.kind().to_string(),
            message: error.message().to_owned(),
        }
    }
}

impl From<types::Error> for api::Error {
    fn from(error: types::Error) -> Self {
        let kind = api::ErrorKind::parse(&error.kind).unwrap_or(api::ErrorKind::Other);
        Self::new(kind, error.message)
    }
}

impl From<api::tabs::TabInfo> for tabs::TabInfo {
    fn from(tab: api::tabs::TabInfo) -> Self {
        Self {
            id: tab.id.raw(),
            window: tab.window.raw(),
            index: tab.index,
            url: tab.url,
            title: tab.title,
            favicon: tab.favicon,
            loading: tab.loading,
            active: tab.active,
            pinned: tab.pinned,
            audible: tab.audible,
            muted: tab.muted,
            asleep: tab.asleep,
            private: tab.private,
            capturing: tab.capturing,
            unsaved_input: tab.unsaved_input,
            opener: tab.opener.map(api::tabs::TabId::raw),
            last_active: tab.last_active.0,
        }
    }
}

impl From<api::tabs::Bounds> for windows::Bounds {
    fn from(bounds: api::tabs::Bounds) -> Self {
        let api::tabs::Bounds {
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

impl From<api::tabs::WindowInfo> for windows::WindowInfo {
    fn from(window: api::tabs::WindowInfo) -> Self {
        Self {
            id: window.id.raw(),
            bounds: window.bounds.into(),
            state: window.state.to_string(),
            focused: window.focused,
            private: window.private,
            active_tab: window.active_tab.map(api::tabs::TabId::raw),
        }
    }
}

impl From<api::network::FetchResult> for http::FetchResult {
    fn from(result: api::network::FetchResult) -> Self {
        let respond = |response: api::network::FetchResponse| http::FetchResponse {
            status: response.status,
            url: response.url,
            headers: headers(response.headers),
            body: response.body,
        };
        Self {
            id: result.id.raw(),
            outcome: result.outcome.map(respond).map_err(Into::into),
        }
    }
}

impl From<api::pages::ScriptResult> for pages::ScriptResult {
    fn from(result: api::pages::ScriptResult) -> Self {
        Self {
            id: result.id.raw(),
            outcome: result.outcome.map_err(Into::into),
        }
    }
}

impl TryFrom<api::settings::SettingValue> for settings::SettingValue {
    type Error = types::Error;

    fn try_from(value: api::settings::SettingValue) -> Result<Self, types::Error> {
        use api::settings::SettingValue as Value;

        Ok(match value {
            Value::Bool(value) => Self::Bool(value),
            Value::Integer(value) => Self::Integer(value),
            Value::Number(value) => Self::Number(value),
            Value::Text(value) => Self::Text(value),
            Value::List(value) => Self::List(value),
            _ => return Err(api::Error::unsupported("this type of setting").into()),
        })
    }
}

impl From<(String, Vec<u8>)> for storage::Entry {
    fn from((key, value): (String, Vec<u8>)) -> Self {
        Self { key, value }
    }
}

impl From<api::downloads::DownloadInfo> for downloads::DownloadInfo {
    fn from(download: api::downloads::DownloadInfo) -> Self {
        Self {
            id: download.id.raw(),
            url: download.url,
            state: download.state.to_string(),
            path: download
                .path
                .map(|path| path.to_string_lossy().into_owned()),
            mime: download.mime,
            received: download.received,
            total: download.total,
            speed: download.speed,
            started: download.started.0,
            ended: download.ended.map(|time| time.0),
            resumable: download.resumable,
            dangerous: download.dangerous,
            tab: download.tab.map(api::tabs::TabId::raw),
            private: download.private,
            error: download.error,
        }
    }
}

impl From<api::theme::Theme> for themes::Theme {
    fn from(theme: api::theme::Theme) -> Self {
        let token = |(name, value)| themes::Token { name, value };
        Self {
            id: theme.id,
            title: theme.title,
            mode: theme.mode.to_string(),
            tokens: theme.tokens.into_iter().map(token).collect(),
        }
    }
}
