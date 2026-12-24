//! All areas of the simulated browser except tabs and windows.

use std::{sync::Arc, time::Duration};

use super::TestHost;
use crate::{
    downloads::{DownloadId, DownloadInfo, Downloads, NewDownload},
    error::{Error, Result},
    navigation::NavigationGuard,
    network::{FetchId, FetchRequest, Http, Network, RequestFilter, Rule},
    notifications::{Notification, Notifications},
    pages::{DocumentHook, DocumentViewer, PageScript, Pages, ScriptRun, ScriptRunId, StyleId},
    settings::{SettingValue, Settings},
    storage::{Scan, Storage, StorageChange},
    system::{Clipboard, Timers},
    tabs::{TabId, WindowId},
    theme::{Theme, Themes},
    ui::{CommandState, MenuItem, Suggestion, SuggestionQueryId, SurfaceId, Ui},
};

impl Network for TestHost {
    fn set_filter(&self, filter: Option<Arc<dyn RequestFilter>>) -> Result<()> {
        self.note(format_args!("network.set_filter {}", filter.is_some()));
        self.state().filter = filter;
        Ok(())
    }

    fn set_rules(&self, set: &str, rules: Vec<Rule>) -> Result<()> {
        self.note(format_args!("network.set_rules {set} {}", rules.len()));
        self.state().rules.insert(set.to_owned(), rules);
        Ok(())
    }

    fn set_navigation_guard(&self, guard: Option<Arc<dyn NavigationGuard>>) -> Result<()> {
        self.note(format_args!(
            "network.set_navigation_guard {}",
            guard.is_some()
        ));
        self.state().navigation_guard = guard;
        Ok(())
    }
}

impl Http for TestHost {
    fn fetch(&self, request: FetchRequest) -> Result<FetchId> {
        let id = self.next_id();
        self.note(format_args!("http.fetch {id} {}", request.url));
        Ok(FetchId::from_raw(id))
    }

    fn cancel(&self, request: FetchId) -> Result<()> {
        self.note(format_args!("http.cancel {request}"));
        Ok(())
    }
}

impl Pages for TestHost {
    fn add_script(&self, script: PageScript) -> Result<()> {
        self.note(format_args!("pages.add_script {}", script.id));
        self.state().scripts.insert(script.id.clone(), script);
        Ok(())
    }

    fn remove_script(&self, id: &str) -> Result<()> {
        self.note(format_args!("pages.remove_script {id}"));
        let removed = self.state().scripts.remove(id);
        removed
            .map(drop)
            .ok_or_else(|| Error::not_found("page script"))
    }

    fn set_document_hook(&self, hook: Option<Arc<dyn DocumentHook>>) -> Result<()> {
        self.note(format_args!("pages.set_document_hook {}", hook.is_some()));
        self.state().document_hook = hook;
        Ok(())
    }

    fn set_document_viewer(&self, viewer: Option<Arc<dyn DocumentViewer>>) -> Result<()> {
        self.note(format_args!(
            "pages.set_document_viewer {}",
            viewer.is_some()
        ));
        self.state().document_viewer = viewer;
        Ok(())
    }

    fn run_script(&self, tab: TabId, run: ScriptRun) -> Result<ScriptRunId> {
        let id = self.next_id();
        self.note(format_args!("pages.run_script {id} {tab} {}", run.script));
        Ok(ScriptRunId::from_raw(id))
    }

    fn insert_style(&self, tab: TabId, css: &str) -> Result<StyleId> {
        let id = self.next_id();
        self.note(format_args!("pages.insert_style {id} {tab} {css}"));
        Ok(StyleId::from_raw(id))
    }

    fn remove_style(&self, tab: TabId, style: StyleId) -> Result<()> {
        self.note(format_args!("pages.remove_style {tab} {style}"));
        Ok(())
    }

    fn post_message(&self, tab: TabId, json: &str) -> Result<()> {
        self.note(format_args!("pages.post_message {tab} {json}"));
        Ok(())
    }
}

impl Ui for TestHost {
    fn set_command_state(&self, command: &str, state: CommandState) -> Result<()> {
        let title = state.title.unwrap_or_default();
        self.note(format_args!(
            "ui.set_command_state {command} {title} {}",
            state.badge
        ));
        Ok(())
    }

    fn set_tab_command_state(
        &self,
        command: &str,
        tab: TabId,
        state: Option<CommandState>,
    ) -> Result<()> {
        let look = state.map_or_else(
            || "none".to_owned(),
            |state| {
                format!(
                    "{} {} {}",
                    state.title.unwrap_or_default(),
                    state.icon.unwrap_or_default(),
                    state.badge
                )
            },
        );
        self.note(format_args!(
            "ui.set_tab_command_state {command} {tab} {}",
            look.trim()
        ));
        Ok(())
    }

    fn set_menu(&self, command: &str, items: Vec<MenuItem>) -> Result<()> {
        self.note(format_args!("ui.set_menu {command} {}", outline(&items)));
        Ok(())
    }

    fn open_page(&self, path: &str) -> Result<TabId> {
        self.note(format_args!("ui.open_page {path}"));
        Ok(self.add_tab(&format!("meow://module/{path}")))
    }

    fn open_panel(&self, panel: &str, _window: Option<WindowId>) -> Result<SurfaceId> {
        self.note(format_args!("ui.open_panel {panel}"));
        Ok(SurfaceId::from_raw(self.next_id()))
    }

    fn close(&self, surface: SurfaceId) -> Result<()> {
        self.note(format_args!("ui.close {surface}"));
        Ok(())
    }

    fn post_message(&self, surface: SurfaceId, json: &str) -> Result<()> {
        self.note(format_args!("ui.post_message {surface} {json}"));
        Ok(())
    }

    fn broadcast(&self, name: &str, json: &str) -> Result<()> {
        self.note(format_args!("ui.broadcast {name} {json}"));
        Ok(())
    }

    fn suggest(&self, query: SuggestionQueryId, suggestions: Vec<Suggestion>) -> Result<()> {
        self.note(format_args!("ui.suggest {query} {}", suggestions.len()));
        Ok(())
    }
}

/// The titles of a menu with submenus in brackets, such as `File [Open, Close], Help`.
fn outline(items: &[MenuItem]) -> String {
    let entry = |item: &MenuItem| match item.children.as_slice() {
        [] => item.title.clone(),
        children => format!("{} [{}]", item.title, outline(children)),
    };
    items.iter().map(entry).collect::<Vec<_>>().join(", ")
}

impl Settings for TestHost {
    fn get(&self, key: &str) -> Result<SettingValue> {
        self.state()
            .settings
            .get(key)
            .cloned()
            .ok_or_else(|| Error::not_found("setting"))
    }

    fn set(&self, key: &str, value: SettingValue) -> Result<()> {
        self.note(format_args!("settings.set {key}"));
        let mut state = self.state();
        let current = state
            .settings
            .get_mut(key)
            .ok_or_else(|| Error::not_found("setting"))?;
        *current = value;
        Ok(())
    }

    fn reset(&self, key: &str) -> Result<()> {
        self.note(format_args!("settings.reset {key}"));
        Ok(())
    }
}

impl Storage for TestHost {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.state().storage.get(key).cloned())
    }

    fn scan(&self, scan: Scan) -> Result<Vec<(String, Vec<u8>)>> {
        let state = self.state();
        let entries = state
            .storage
            .iter()
            .filter(|(key, _)| key.starts_with(&scan.prefix));
        let mut entries: Vec<_> = entries
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        if scan.reverse {
            entries.reverse();
        }
        if let Some(after) = scan.after {
            entries.retain(|(key, _)| {
                if scan.reverse {
                    *key < after
                } else {
                    *key > after
                }
            });
        }
        entries.truncate(scan.limit.map_or(usize::MAX, |limit| limit as usize));
        Ok(entries)
    }

    fn apply(&self, changes: Vec<StorageChange>) -> Result<()> {
        let mut state = self.state();
        for change in changes {
            match change {
                StorageChange::Set { key, value } => drop(state.storage.insert(key, value)),
                StorageChange::Remove { key } => drop(state.storage.remove(&key)),
            }
        }
        Ok(())
    }
}

impl Timers for TestHost {
    fn set(&self, name: &str, delay: Duration, repeat: bool) -> Result<()> {
        self.note(format_args!(
            "timers.set {name} {} {repeat}",
            delay.as_millis()
        ));
        Ok(())
    }

    fn clear(&self, name: &str) -> Result<()> {
        self.note(format_args!("timers.clear {name}"));
        Ok(())
    }
}

impl Downloads for TestHost {
    fn list(&self) -> Result<Vec<DownloadInfo>> {
        Ok(Vec::new())
    }

    fn get(&self, _download: DownloadId) -> Result<DownloadInfo> {
        Err(Error::not_found("download"))
    }

    fn start(&self, download: NewDownload) -> Result<DownloadId> {
        let id = self.next_id();
        self.note(format_args!("downloads.start {id} {}", download.url));
        Ok(DownloadId::from_raw(id))
    }

    fn pause(&self, download: DownloadId) -> Result<()> {
        self.note(format_args!("downloads.pause {download}"));
        Ok(())
    }

    fn resume(&self, download: DownloadId) -> Result<()> {
        self.note(format_args!("downloads.resume {download}"));
        Ok(())
    }

    fn cancel(&self, download: DownloadId) -> Result<()> {
        self.note(format_args!("downloads.cancel {download}"));
        Ok(())
    }

    fn open(&self, download: DownloadId) -> Result<()> {
        self.note(format_args!("downloads.open {download}"));
        Ok(())
    }

    fn reveal(&self, download: DownloadId) -> Result<()> {
        self.note(format_args!("downloads.reveal {download}"));
        Ok(())
    }
}

impl Notifications for TestHost {
    fn show(&self, notification: Notification) -> Result<()> {
        self.note(format_args!(
            "notifications.show {} {}",
            notification.id, notification.title
        ));
        Ok(())
    }

    fn dismiss(&self, id: &str) -> Result<()> {
        self.note(format_args!("notifications.dismiss {id}"));
        Ok(())
    }
}

impl Themes for TestHost {
    fn current(&self) -> Result<Theme> {
        let state = self.state();
        let theme = state.themes.get(state.active_theme);
        theme.cloned().ok_or_else(|| Error::not_found("theme"))
    }

    fn list(&self) -> Result<Vec<Theme>> {
        Ok(self.state().themes.clone())
    }

    fn activate(&self, id: &str) -> Result<()> {
        self.note(format_args!("themes.activate {id}"));
        let mut state = self.state();
        let position = state.themes.iter().position(|theme| theme.id == id);
        state.active_theme = position.ok_or_else(|| Error::not_found("theme"))?;
        Ok(())
    }

    fn save(&self, theme: Theme) -> Result<()> {
        self.note(format_args!("themes.save {}", theme.id));
        let mut state = self.state();
        match state.themes.iter_mut().find(|known| known.id == theme.id) {
            Some(known) => *known = theme,
            None => state.themes.push(theme),
        }
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<()> {
        self.note(format_args!("themes.remove {id}"));
        let mut state = self.state();
        state.themes.retain(|theme| theme.id != id);
        state.active_theme = 0;
        Ok(())
    }
}

impl Clipboard for TestHost {
    fn read_text(&self) -> Result<Option<String>> {
        Ok(self.state().clipboard.clone())
    }

    fn write_text(&self, text: &str) -> Result<()> {
        self.state().clipboard = Some(text.to_owned());
        Ok(())
    }
}
