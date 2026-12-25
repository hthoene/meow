//! Installs websites as programs of their own, and removes them.

mod offers;

use std::{
    path::PathBuf,
    thread::{self, JoinHandle},
};

use meow_ui_protocol::{AppCommand, AppId, InstalledApp, TabId, UiEvent};
use tracing::error;

use self::offers::Offers;
use super::Profile;
use crate::{
    WindowId,
    apps::{App, AppEntry, AppIcon, AppIcons, Apps},
    engine::{Engine, PagePlace},
    window::{MenuTopic, Window},
};

#[derive(Default)]
pub(super) struct ProfileApps {
    pub(super) installed: Apps,
    pub(super) offers: Offers,
    /// The website whose icon is on its way for the card, or whose installation waits for it.
    question: Option<Question>,
    entries: EntryWorker,
}

struct Question {
    window: WindowId,
    tab: TabId,
    /// None until the engine has answered.
    icons: Option<AppIcons>,
    is_confirmed: bool,
}

/// Creates and removes what the system shows, one after the other and all of it before the profile closes.
#[derive(Default)]
struct EntryWorker(Option<JoinHandle<()>>);

impl EntryWorker {
    fn run(&mut self, work: impl FnOnce() -> std::io::Result<()> + Send + 'static) {
        let mut before = Self(self.0.take());
        self.0 = Some(thread::spawn(move || {
            before.finish();
            if let Err(cause) = work() {
                error!(kind = ?cause.kind(), "cannot change what the system shows of a website");
            }
        }));
    }

    fn finish(&mut self) {
        if self.0.take().is_some_and(|thread| thread.join().is_err()) {
            error!("the entry of a website may be incomplete");
        }
    }
}

impl Drop for EntryWorker {
    fn drop(&mut self) {
        self.finish();
    }
}

impl<E: Engine> Profile<E> {
    pub(super) fn app_command(&mut self, window: WindowId, command: AppCommand) {
        match command {
            AppCommand::DescribeOffer => self.describe_offer(window),
            AppCommand::Install => self.confirm_installation(window),
            AppCommand::LeaveOffer => self.close_menu(window),
            AppCommand::List => self.show_apps(&[window]),
            AppCommand::Open { id } => {
                self.open_app(&id);
            }
            AppCommand::Remove { id } => self.remove_app(&id),
            AppCommand::OpenPageInTab => self.open_page_in_tab(window),
        }
    }

    fn show_apps(&self, windows: &[WindowId]) {
        let apps = self.apps.installed.describe();
        self.send(windows, &UiEvent::Apps { apps });
    }

    fn show_apps_everywhere(&self) {
        let windows: Vec<_> = self.browser_windows().map(|window| window.id).collect();
        self.show_apps(&windows);
    }

    /// The card has opened, or its icon has arrived.
    fn describe_offer(&mut self, window: WindowId) {
        let tab = self.window(window).and_then(|window| window.tabs.active());
        let offer = tab.and_then(|tab| Some((tab, self.apps.offers.get(tab)?)));
        let Some((tab, offer)) = offer else {
            self.close_menu(window);
            return;
        };
        let question = self.apps.question.as_ref();
        let known = question.filter(|known| (known.window, known.tab) == (window, tab));
        let icon = known.and_then(|known| known.icons.as_ref()?.shown.clone());
        let shown = offer.describe(icon);
        self.send(&[window], &UiEvent::AppOffered { offer: shown });
        if known.is_none() {
            self.apps.question = Some(Question {
                window,
                tab,
                icons: None,
                is_confirmed: false,
            });
            let icon = offer.icon.as_deref().unwrap_or_default();
            self.engine().load_app_icons(tab, icon);
        }
    }

    pub(super) fn receive_app_icons(&mut self, tab: TabId, icons: AppIcons) {
        let question = self.apps.question.as_mut();
        let Some(question) = question.filter(|question| question.tab == tab) else {
            return;
        };
        question.icons = Some(icons);
        let window = question.window;
        if question.is_confirmed {
            self.install(window);
        } else if matches!(
            self.window(window).and_then(|window| window.menu.as_ref()),
            Some(MenuTopic::InstallApp)
        ) {
            self.describe_offer(window);
        }
    }

    /// The card closes at once. The rest follows when the icon is there.
    fn confirm_installation(&mut self, window: WindowId) {
        let is_shown = matches!(
            self.window(window).and_then(|window| window.menu.as_ref()),
            Some(MenuTopic::InstallApp)
        );
        self.close_menu(window);
        let question = self.apps.question.as_mut();
        if is_shown && let Some(question) = question.filter(|question| question.window == window) {
            question.is_confirmed = true;
            if question.icons.is_some() {
                self.install(window);
            }
        }
    }

    fn install(&mut self, window: WindowId) {
        let question = self
            .apps
            .question
            .take_if(|question| question.window == window);
        let Some(Question { tab, icons, .. }) = question else {
            return;
        };
        // The user may have gone to another website meanwhile.
        let Some(offer) = self.apps.offers.get(tab) else {
            return;
        };
        if self.is_temporary() || self.apps.installed.is_installed(&offer) {
            return;
        }
        let AppIcons { shown, sizes } = icons.unwrap_or_default();
        let app = App::new(&offer, shown);
        let id = app.id.clone();
        if let Some(entry) = self.entry_of(&app, sizes) {
            let entries = self.shared.environment.app_entries;
            self.apps.entries.run(move || entries.create(&entry));
        }
        self.apps.installed.add(app);
        self.renew_offers();
        self.show_apps_everywhere();
        self.open_app(&id);
    }

    /// None if the file was changed by hand.
    fn entry_of(&self, app: &App, icons: Vec<AppIcon>) -> Option<AppEntry> {
        let website = app.describe()?.website;
        Some(AppEntry {
            id: app.id.clone(),
            profile: self.id(),
            title: app.title(),
            website: format!("{}{}", website.before, website.domain),
            icons,
            folder: self.app_folder(&app.id),
        })
    }

    /// Meow may have been removed and installed again since the last time.
    pub(super) fn restore_entries(&mut self) {
        let apps = self.apps.installed.all().iter();
        let lost: Vec<_> = apps
            .filter_map(|app| self.entry_of(app, Vec::new()))
            .collect();
        if lost.is_empty() {
            return;
        }
        let entries = self.shared.environment.app_entries;
        self.apps.entries.run(move || {
            let results = lost.iter().map(|entry| entries.restore(entry));
            // One that fails does not keep the others away.
            results.fold(Ok(()), Result::and)
        });
    }

    fn app_folder(&self, id: &AppId) -> PathBuf {
        self.shared.environment.folders.apps(self.id()).join(&id.0)
    }

    fn remove_app(&mut self, id: &AppId) {
        if self.apps.installed.remove(id).is_none() {
            return;
        }
        if let Some(window) = self.app_window(id) {
            self.close_window(window);
        }
        let (entries, folder) = (self.shared.environment.app_entries, self.app_folder(id));
        self.apps.entries.run(move || entries.remove(&folder));
        self.renew_offers();
        self.show_apps_everywhere();
    }

    fn open_page_in_tab(&mut self, window: WindowId) {
        let tab = self.window(window).and_then(|window| {
            let tab = window.tabs.get(window.tabs.active()?)?;
            window.app.as_ref().map(|_| tab.shown.url.clone())
        });
        if let Some(address) = tab.filter(|address| !address.is_empty()) {
            let place = PagePlace::Tab { foreground: true };
            self.open_requested(Some(window), address, place, None);
        }
    }

    /// What the window shows if it belongs to an installed website.
    pub(super) fn describe_app_of(&self, window: &Window) -> Option<InstalledApp> {
        self.apps.installed.get(window.app.as_ref()?)?.describe()
    }

    /// Keeps the places of all windows that show an app.
    pub(super) fn save_app_places(&mut self) {
        for window in &self.windows {
            if let (Some(app), Some(place)) = (&window.app, &window.place) {
                self.apps.installed.set_place(app, place);
            }
        }
    }

    /// Waits until the system shows everything as it is.
    #[cfg(test)]
    pub(crate) fn wait_for_entries(&mut self) {
        self.apps.entries.finish();
    }
}
