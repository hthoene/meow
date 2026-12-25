//! The tabs of a profile as they are stored, so that the next start continues with them.

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{AccountId, AppId, TabId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{WindowPlace, icon_table::IconTable, route::Wanted, tabs::OpenTab};

/// Pages can put their whole content into an address. Those are not worth keeping.
const MAX_ADDRESS_BYTES: usize = 32 * 1024;

/// All windows of a profile, the one that was used last first.
#[derive(Default)]
pub(crate) struct Session {
    /// Meow restarts for an update, so the tabs return even if the user wants to start without them.
    pub(crate) is_restarting: bool,
    pub(crate) windows: Vec<SavedWindow>,
    /// The installed websites that return after a restart.
    pub(crate) apps: Vec<AppId>,
}

#[derive(Default, Clone)]
pub(crate) struct SavedWindow {
    pub(crate) tabs: Vec<SavedTab>,
    /// Position of the visible tab.
    pub(crate) active: usize,
    pub(crate) place: Option<WindowPlace>,
}

#[derive(Clone)]
pub(crate) struct SavedTab {
    pub(crate) key: u64,
    pub(crate) url: String,
    /// The address that led to this one, if it was another.
    pub(crate) asked: Option<String>,
    pub(crate) title: String,
    pub(crate) icon: Option<String>,
    pub(crate) pinned: bool,
    pub(crate) last_used: Timestamp,
    /// None for the first one of a website.
    pub(crate) account: Option<AccountId>,
}

impl SavedTab {
    /// None if there is nothing to return to.
    pub(crate) fn new(tab: &OpenTab) -> Option<Self> {
        let shown = &tab.shown;
        let is_useful = !shown.url.is_empty() && shown.url.len() <= MAX_ADDRESS_BYTES;
        let asked = tab.route.asked.as_ref();
        let asked = asked.filter(|asked| **asked != shown.url && asked.len() <= MAX_ADDRESS_BYTES);
        is_useful.then(|| Self {
            key: tab.key,
            url: shown.url.clone(),
            asked: asked.cloned(),
            title: shown.title.clone(),
            icon: shown.icon.clone(),
            pinned: shown.pinned,
            last_used: tab.last_used(),
            account: tab.account,
        })
    }

    pub(crate) fn leads_to(&self, wanted: &Wanted) -> bool {
        wanted.is(&self.url) || self.asked.as_deref().is_some_and(|url| wanted.is(url))
    }

    /// A tab that loads its page once it is shown.
    pub(crate) fn open(self, id: TabId) -> OpenTab {
        let tab = OpenTab::new(id, &self.url, self.key, self.last_used);
        let mut tab = tab.not_loaded();
        tab.shown.title = self.title;
        tab.shown.icon = self.icon;
        tab.shown.pinned = self.pinned;
        tab.account = self.account;
        // The page only returns to where it was.
        tab.visit = Some((self.url, Timestamp(0)));
        if self.asked.is_some() {
            tab.route.asked = self.asked;
        }
        tab
    }
}

/// The content of the file. Tabs of the same website share their icon.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SessionFile {
    is_restarting: bool,
    windows: Vec<WindowEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    apps: Vec<AppId>,
    icons: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct WindowEntry {
    active: usize,
    tabs: Vec<TabEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<WindowPlace>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TabEntry {
    key: u64,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked: Option<String>,
    title: String,
    /// Position in the list of icons.
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<usize>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pinned: bool,
    last_used: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<AccountId>,
}

impl TabEntry {
    fn new<'a>(tab: &'a SavedTab, icons: &mut IconTable<'a>) -> Self {
        Self {
            key: tab.key,
            url: tab.url.clone(),
            asked: tab.asked.clone(),
            title: tab.title.clone(),
            icon: tab.icon.as_ref().map(|icon| icons.add(icon)),
            pinned: tab.pinned,
            last_used: tab.last_used.0,
            account: tab.account,
        }
    }
}

impl Serialize for Session {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut icons = IconTable::default();
        let windows = self.windows.iter().map(|window| WindowEntry {
            active: window.active,
            tabs: window
                .tabs
                .iter()
                .map(|tab| TabEntry::new(tab, &mut icons))
                .collect(),
            place: window.place.clone(),
        });
        let windows = windows.collect();
        SessionFile {
            is_restarting: self.is_restarting,
            apps: self.apps.clone(),
            windows,
            icons: icons.into_icons(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Session {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let file = SessionFile::deserialize(deserializer)?;
        let icons = file.icons;
        let tab = |entry: TabEntry| SavedTab {
            key: entry.key,
            url: entry.url,
            asked: entry.asked,
            title: entry.title,
            icon: entry.icon.and_then(|icon| icons.get(icon).cloned()),
            pinned: entry.pinned,
            last_used: Timestamp(entry.last_used),
            account: entry.account,
        };
        let windows = file.windows.into_iter().map(|window| SavedWindow {
            active: window.active,
            tabs: window.tabs.into_iter().map(tab).collect(),
            place: window.place,
        });
        Ok(Self {
            is_restarting: file.is_restarting,
            windows: windows.collect(),
            apps: file.apps,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_of_the_same_website_share_their_icon_in_the_file() {
        let tab = |key, icon: Option<&str>| SavedTab {
            key,
            url: format!("https://example.org/{key}"),
            asked: (key == 3).then(|| "https://example.org/".to_owned()),
            title: "Title".to_owned(),
            icon: icon.map(str::to_owned),
            pinned: key == 1,
            last_used: Timestamp(key * 10),
            account: (key == 2).then_some(AccountId(4)),
        };
        let window = SavedWindow {
            tabs: vec![tab(1, Some("data:a")), tab(2, Some("data:a")), tab(3, None)],
            active: 1,
            place: None,
        };
        let session = Session {
            is_restarting: true,
            windows: vec![window],
            apps: Vec::new(),
        };
        let text = serde_json::to_string(&session).unwrap();
        assert_eq!(text.matches("data:a").count(), 1);

        let session: Session = serde_json::from_str(&text).unwrap();
        assert!(session.is_restarting);
        let window = &session.windows[0];
        assert_eq!(window.active, 1);
        let icons: Vec<_> = window.tabs.iter().map(|tab| tab.icon.as_deref()).collect();
        assert_eq!(icons, [Some("data:a"), Some("data:a"), None]);
        assert_eq!(window.tabs[1].account, Some(AccountId(4)));
        let last = &window.tabs[2];
        assert_eq!(last.asked.as_deref(), Some("https://example.org/"));
        assert_eq!(window.tabs[0].asked, None);
        assert_eq!(
            (last.key, last.last_used, last.pinned),
            (3, Timestamp(30), false)
        );
    }
}
