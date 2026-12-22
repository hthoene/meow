//! Events as add-ons see them.

use meow_module_api::{Event, tabs};
use wasmtime::component::Resource;

use crate::{
    bindings::{downloads, events, http, pages, tabs::TabInfo, themes, windows},
    convert::names,
    state::State,
};

/// An event while an add-on handles it.
#[expect(unreachable_pub, reason = "the generated bindings export it again")]
pub struct EventHandle(pub(crate) Event);

type Handle = Resource<EventHandle>;

impl State {
    /// Returns what `select` finds in the event, or nothing for other kinds of events.
    fn read<T>(&self, handle: &Handle, select: impl FnOnce(&Event) -> Option<T>) -> Option<T> {
        self.resources
            .get(handle)
            .ok()
            .and_then(|EventHandle(event)| select(event))
    }
}

impl events::Host for State {}

impl events::HostEvent for State {
    fn kind(&mut self, event: Handle) -> String {
        self.read(&event, |event| Some(event.kind().to_string()))
            .unwrap_or_default()
    }

    fn tab(&mut self, event: Handle) -> Option<TabInfo> {
        self.read(&event, |event| match event {
            Event::TabCreated(tab) => Some(tab.clone().into()),
            Event::TabUpdated(update) => Some(update.tab.clone().into()),
            _ => None,
        })
    }

    fn tab_changes(&mut self, event: Handle) -> Vec<String> {
        let changes = self.read(&event, |event| match event {
            Event::TabUpdated(update) => Some(names(&update.changes)),
            _ => None,
        });
        changes.unwrap_or_default()
    }

    fn tab_activation(&mut self, event: Handle) -> Option<events::TabActivation> {
        self.read(&event, |event| match event {
            Event::TabActivated(activation) => Some(events::TabActivation {
                tab: activation.tab.raw(),
                window: activation.window.raw(),
                previous: activation.previous.map(tabs::TabId::raw),
                private: activation.private,
            }),
            _ => None,
        })
    }

    fn closing(&mut self, event: Handle) -> Option<events::Closing> {
        self.read(&event, |event| match event {
            Event::TabClosed(closing) | Event::WindowClosed(closing) => Some(events::Closing {
                window: closing.window.raw(),
                tab: closing.tab.map(tabs::TabId::raw),
                window_closing: closing.window_closing,
                private: closing.private,
            }),
            _ => None,
        })
    }

    fn window(&mut self, event: Handle) -> Option<windows::WindowInfo> {
        self.read(&event, |event| match event {
            Event::WindowCreated(window) | Event::WindowUpdated(window) => {
                Some(window.clone().into())
            }
            _ => None,
        })
    }

    fn navigation(&mut self, event: Handle) -> Option<events::Navigation> {
        self.read(&event, |event| match event {
            Event::NavigationStarted(navigation)
            | Event::NavigationCommitted(navigation)
            | Event::NavigationFinished(navigation)
            | Event::NavigationFailed(navigation) => Some(events::Navigation {
                id: navigation.id.raw(),
                tab: navigation.tab.raw(),
                url: navigation.url.clone(),
                transition: navigation.transition.to_string(),
                private: navigation.private,
                status: navigation.status,
                title: navigation.title.clone(),
                error: navigation.error.clone(),
            }),
            _ => None,
        })
    }

    fn download(&mut self, event: Handle) -> Option<downloads::DownloadInfo> {
        self.read(&event, |event| match event {
            Event::DownloadCreated(download) | Event::DownloadUpdated(download) => {
                Some(download.clone().into())
            }
            _ => None,
        })
    }

    fn theme(&mut self, event: Handle) -> Option<themes::Theme> {
        self.read(&event, |event| match event {
            Event::ThemeChanged(theme) => Some(theme.clone().into()),
            _ => None,
        })
    }

    fn browsing_data(&mut self, event: Handle) -> Option<events::BrowsingData> {
        self.read(&event, |event| match event {
            Event::BrowsingDataCleared(cleared) => Some(events::BrowsingData {
                kinds: names(&cleared.kinds),
                from: cleared.from.0,
                until: cleared.until.map(|time| time.0),
            }),
            _ => None,
        })
    }

    fn memory_pressure(&mut self, event: Handle) -> Option<String> {
        self.read(&event, |event| match event {
            Event::MemoryPressure(pressure) => Some(pressure.to_string()),
            _ => None,
        })
    }

    fn command(&mut self, event: Handle) -> Option<events::CommandInvocation> {
        self.read(&event, |event| match event {
            Event::CommandInvoked(command) => Some(events::CommandInvocation {
                command: command.command.clone(),
                source: command.source.to_string(),
                argument: command.argument.clone(),
                window: command.window.map(tabs::WindowId::raw),
                tab: command.tab.map(tabs::TabId::raw),
                page_url: command.page_url.clone(),
                link_url: command.link_url.clone(),
                media_url: command.media_url.clone(),
                selection: command.selection.clone(),
            }),
            _ => None,
        })
    }

    fn surface_message(&mut self, event: Handle) -> Option<events::SurfaceMessage> {
        self.read(&event, |event| match event {
            Event::SurfaceMessage(message) => Some(events::SurfaceMessage {
                surface: message.surface.raw(),
                name: message.name.clone(),
                json: message.json.clone(),
            }),
            _ => None,
        })
    }

    fn page_message(&mut self, event: Handle) -> Option<events::PageMessage> {
        self.read(&event, |event| match event {
            Event::PageMessage(message) => Some(events::PageMessage {
                tab: message.tab.raw(),
                url: message.url.clone(),
                json: message.json.clone(),
                main_frame: message.main_frame,
            }),
            _ => None,
        })
    }

    fn suggestion_query(&mut self, event: Handle) -> Option<events::SuggestionQuery> {
        self.read(&event, |event| match event {
            Event::SuggestionsRequested(query) => Some(events::SuggestionQuery {
                id: query.id.raw(),
                text: query.text.clone(),
                limit: query.limit,
                private: query.private,
            }),
            _ => None,
        })
    }

    fn setting(&mut self, event: Handle) -> Option<events::SettingChange> {
        self.read(&event, |event| match event {
            Event::SettingChanged(change) => Some(events::SettingChange {
                key: change.key.clone(),
                value: change.value.clone().try_into().ok()?,
            }),
            _ => None,
        })
    }

    fn permission(&mut self, event: Handle) -> Option<String> {
        self.read(&event, |event| match event {
            Event::PermissionChanged(permission) => Some(permission.to_string()),
            _ => None,
        })
    }

    fn timer(&mut self, event: Handle) -> Option<String> {
        self.read(&event, |event| match event {
            Event::TimerFired(name) => Some(name.clone()),
            _ => None,
        })
    }

    fn fetch(&mut self, event: Handle) -> Option<http::FetchResult> {
        self.read(&event, |event| match event {
            Event::FetchFinished(result) => Some(result.clone().into()),
            _ => None,
        })
    }

    fn script(&mut self, event: Handle) -> Option<pages::ScriptResult> {
        self.read(&event, |event| match event {
            Event::ScriptFinished(result) => Some(result.clone().into()),
            _ => None,
        })
    }

    fn notification_click(&mut self, event: Handle) -> Option<events::NotificationClick> {
        self.read(&event, |event| match event {
            Event::NotificationClicked(click) => Some(events::NotificationClick {
                id: click.id.clone(),
                action: click.action.clone(),
            }),
            _ => None,
        })
    }

    fn drop(&mut self, event: Handle) -> wasmtime::Result<()> {
        self.resources.delete(event)?;
        Ok(())
    }
}
