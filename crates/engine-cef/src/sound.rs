//! Which tabs play sound, and which ones are muted.
//!
//! CEF only tells about sound in its own style. Chromium tells extensions and some of its own pages about it,
//! so one of these watches from the moment something plays for the first time. Until then, it would
//! only cost memory.

use cef::{CefString, CommandLine, ImplBrowser, ImplBrowserHost, ImplCommandLine};
use meow_core::{ProfileId, TabChange, TabEvent, TabId};
use serde::Deserialize;

use crate::{
    background_page::{self, Subject},
    sleep,
    state::{Job, State, post},
};

/// The smallest file of a page that may ask about tabs.
pub(crate) const PAGE: &str = sleep::PAGE;
/// Reports every tab with sound, and every change of it.
pub(crate) const WATCH: &str = r"
(() => {
  const report = ({ windowId, audible, mutedInfo }) =>
    meowReport(JSON.stringify({
      windowId,
      audible,
      muted: mutedInfo.muted,
      byExtension: mutedInfo.reason === 'extension',
    }));
  chrome.tabs.onUpdated.addListener((id, change, tab) => {
    if ('audible' in change || 'mutedInfo' in change) report(tab);
  });
  chrome.tabs.query({}, (tabs) => {
    tabs.filter((tab) => tab.audible || tab.mutedInfo.muted).forEach(report);
  });
})()";
/// The process that plays all sound. Chromium starts it when there is some for the first time.
const SOUND_PROCESS: &str = "audio.mojom.AudioService";

/// The sound of a tab, which extensions know by the number of its window.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Sound {
    window_id: i64,
    audible: bool,
    muted: bool,
    by_extension: bool,
}

/// Can be called on every thread, with the command line of a new process.
pub(crate) fn notice_process(command_line: &CommandLine) {
    let kind = command_line.switch_value(Some(&CefString::from("utility-sub-type")));
    if CefString::from(&kind).to_string() == SOUND_PROCESS {
        post(Job::WatchSound);
    }
}

impl State {
    pub(crate) fn watch_sound(&self) {
        self.has_sound.set(true);
        let profiles = self.profiles.borrow().clone();
        for profile in &profiles {
            background_page::open(profile, Subject::Sound);
        }
    }

    pub(crate) fn sound_changed(&self, profile: ProfileId, sound: &Sound) {
        let tabs: Vec<_> = {
            let tabs = self.tabs.borrow();
            let own = tabs.iter().filter(|tab| tab.owner.profile.id == profile);
            own.map(|tab| tab.id).collect()
        };
        let mut tabs = tabs.into_iter();
        let tab = tabs.find(|tab| self.extension_window(*tab) == Some(sound.window_id));
        let Some(tab) = tab else { return };
        self.emit_for_tab(tab, TabEvent::Changed(TabChange::Audible(sound.audible)));
        if sound.by_extension {
            self.remember_muted(tab, sound.muted);
        }
        // Chromium forgets on the next page what neither its own tabs nor an extension muted.
        let is_forgotten = !sound.muted && self.is_muted(tab);
        if is_forgotten {
            self.mute(tab, true);
        } else {
            self.emit_for_tab(tab, TabEvent::Changed(TabChange::Muted(sound.muted)));
        }
    }

    pub(crate) fn mute(&self, tab: TabId, muted: bool) {
        self.remember_muted(tab, muted);
        if let Some(host) = self.tab_browser(tab).and_then(|browser| browser.host()) {
            host.set_audio_muted(muted.into());
            let is_muted = host.is_audio_muted() != 0;
            self.emit_for_tab(tab, TabEvent::Changed(TabChange::Muted(is_muted)));
        }
    }

    fn remember_muted(&self, id: TabId, muted: bool) {
        let mut tabs = self.tabs.borrow_mut();
        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) {
            tab.is_muted = muted;
        }
    }

    fn is_muted(&self, id: TabId) -> bool {
        let tabs = self.tabs.borrow();
        tabs.iter().any(|tab| tab.id == id && tab.is_muted)
    }
}
