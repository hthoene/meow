//! The visited pages of a profile, and what the user clears of them and of other data.

use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{
    BrowsingData, BrowsingDataCommand, HistoryCommand, HistoryList, HistorySearch, SettingsPlace,
    TabId, TimeSpan, UiEvent,
};
use tracing::error;

use super::Profile;
use crate::{
    WindowId,
    engine::Engine,
    history::{self, Answer, History, News, Request},
    route::Arrival,
    tabs::{OpenTab, Place},
};

const HISTORY_PAGE: &str = "meow://history/";
/// Longer addresses contain data that nobody wants to return to.
const MAX_ADDRESS_BYTES: usize = 8 * 1024;
/// Later, a page changes its title to tell about something, for example to count messages.
const ARRIVAL_MILLISECONDS: u64 = 15_000;
const MILLISECONDS_PER_HOUR: u64 = 60 * 60 * 1000;

#[derive(Default)]
pub(super) struct ProfileHistory {
    pub(super) pages: History,
    /// What the user cleared, until it is really gone. The oldest comes first.
    clearing: Vec<Clearing>,
}

/// Several parts of Meow forget something at the same time.
struct Clearing {
    window: WindowId,
    waits_for: Vec<Part>,
    is_complete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The visited pages.
    Pages,
    Engine,
    /// The other accounts of websites, which are signed out.
    Accounts,
}

impl<E: Engine> Profile<E> {
    /// Private windows have no history.
    pub(super) fn open_history(&mut self) {
        if self.is_temporary() {
            return;
        }
        let folder = self.data.folder.own().clone();
        let clock = self.shared.environment.clock;
        let wake = self.engine().waker(self.id());
        self.history.pages = History::open(folder, clock, wake);
    }

    pub(super) fn open_history_page(&mut self, window: WindowId) {
        self.open_own_page(window, HISTORY_PAGE, "");
    }

    /// Everything of private windows disappears in the end.
    pub(super) fn ask_what_to_clear(&mut self, window: WindowId) {
        self.open_settings(window, SettingsPlace::ClearBrowsingData);
    }

    /// The tab has another address.
    pub(super) fn note_visit(&mut self, id: TabId) {
        let now = self.now();
        let Some(tab) = self.tab_mut(id) else { return };
        let Some(arrival) = tab.route.arrive() else {
            return;
        };
        let address = &tab.shown.url;
        let is_new = tab
            .visit
            .as_ref()
            .is_none_or(|(visited, _)| visited != address);
        if !is_new || !is_worth_keeping(address) {
            return;
        }
        tab.visit = Some((address.clone(), now));
        let is_typed = matches!(arrival, Arrival::NewPage) && tab.route.is_typed();
        let title = match arrival {
            // The tab still has the title of the page before.
            Arrival::NewPage => None,
            Arrival::SamePage => title_of(tab),
        };
        let (address, icon) = (address.clone(), tab.shown.icon.clone());
        let visit = News::Visit {
            terms: self.search_engine().terms(&address),
            address,
            title,
            icon,
            is_typed,
            at: now,
        };
        self.history.pages.send(Request::Learn(visit));
    }

    /// The page in a tab has another title or icon.
    pub(super) fn describe_visit(&self, id: TabId, is_title: bool) {
        let Some(tab) = self.tab(id) else { return };
        let is_visit = tab.visit.as_ref().is_some_and(|(address, at)| {
            let age = self.now().0.saturating_sub(at.0);
            *address == tab.shown.url && age < ARRIVAL_MILLISECONDS
        });
        let title = title_of(tab).filter(|_| is_title);
        let icon = tab.shown.icon.clone().filter(|_| !is_title);
        if is_visit && (title.is_some() || icon.is_some()) {
            self.history.pages.send(Request::Learn(News::Describe {
                address: tab.shown.url.clone(),
                title,
                icon,
            }));
        }
    }

    pub(super) fn history_command(&mut self, window: WindowId, command: HistoryCommand) {
        match command {
            HistoryCommand::OpenPage => {
                self.engine().close_popup(window);
                self.open_history_page(window);
            }
            HistoryCommand::Find(search) => self.find_visits(window, search),
            HistoryCommand::Visit { url, new_tab } if is_worth_keeping(&url.0) => {
                let active = self.window(window).and_then(|window| window.tabs.active());
                match active {
                    Some(tab) if !new_tab => self.navigate(tab, &url.0),
                    _ => {
                        let place = active.map_or(Place::End, Place::After);
                        self.open_tab(window, &url.0, place, !new_tab);
                    }
                }
            }
            HistoryCommand::Visit { .. } => {}
            HistoryCommand::Remove { url, since, until } => {
                self.forget_page(url.0, Timestamp(since), Timestamp(until));
            }
            HistoryCommand::ForgetClosedTab { id } => {
                if self.memory.closed.take(Some(id)).is_some() {
                    self.save_closed_tabs();
                    self.emit_to_all(&UiEvent::HistoryChanged);
                }
            }
        }
    }

    fn find_visits(&mut self, window: WindowId, search: HistorySearch) {
        let is_beginning = search.before.is_none() && search.text.0.trim().is_empty();
        let mut closed = if is_beginning {
            self.memory.closed.former()
        } else {
            Vec::new()
        };
        closed.retain(|tab| is_worth_keeping(&tab.address));
        if self.is_temporary() {
            let list = history::only_closed(&search, &closed);
            self.show_visits(window, list);
        } else {
            self.history.pages.send(Request::Find {
                window,
                search,
                closed,
            });
        }
    }

    fn forget_page(&mut self, address: String, since: Timestamp, until: Timestamp) {
        self.forget_closed_tabs(Some(&address), since, until);
        if !self.is_temporary() {
            self.engine().forget_visits(self.id(), &address, since);
        }
        self.history.pages.send(Request::Remove {
            address,
            since,
            until,
        });
        self.emit_to_all(&UiEvent::HistoryChanged);
    }

    /// The user removed a suggestion, and these were its visits.
    fn forget_visits(&mut self, visits: Vec<(Arc<str>, Timestamp)>) {
        for (address, at) in visits {
            self.forget_closed_tabs(Some(&address), Timestamp(0), Timestamp(u64::MAX));
            self.engine().forget_visits(self.id(), &address, at);
        }
        self.emit_to_all(&UiEvent::HistoryChanged);
    }

    pub(super) fn browsing_data_command(&mut self, window: WindowId, command: BrowsingDataCommand) {
        match command {
            BrowsingDataCommand::CountPages { span } => {
                let since = beginning_of(span, self.now());
                self.history.pages.send(Request::Count {
                    window,
                    span,
                    since,
                });
            }
            BrowsingDataCommand::MeasureCache => self.engine().measure_cache(self.id()),
            BrowsingDataCommand::Clear { span, data } => self.clear_data(window, span, data),
        }
    }

    fn clear_data(&mut self, window: WindowId, span: TimeSpan, data: BrowsingData) {
        let since = beginning_of(span, self.now());
        if data.history {
            self.forget_closed_tabs(None, since, Timestamp(u64::MAX));
            self.forget_left_windows();
            self.forget_tidied();
        }
        if data.downloads {
            self.forget_downloads(UNIX_EPOCH + Duration::from_millis(since.0));
        }
        let mut waits_for = vec![Part::Engine];
        if data.cookies && self.clear_accounts(since) {
            waits_for.push(Part::Accounts);
        }
        if data.history && self.history.pages.send(Request::Clear { since }) {
            waits_for.push(Part::Pages);
        }
        self.history.clearing.push(Clearing {
            window,
            waits_for,
            is_complete: true,
        });
        self.engine().clear_data(window, span, data);
    }

    fn forget_closed_tabs(&mut self, address: Option<&str>, since: Timestamp, until: Timestamp) {
        if self.memory.closed.forget_closed_in(address, since..until) {
            self.save_closed_tabs();
        }
    }

    /// Chromium has cleared its part.
    pub(super) fn finish_clearing(&mut self, is_complete: bool) {
        self.finish_clearing_part(Part::Engine, is_complete);
    }

    /// The other accounts of websites are signed out.
    pub(super) fn finish_clearing_accounts(&mut self, is_complete: bool) {
        self.finish_clearing_part(Part::Accounts, is_complete);
    }

    fn finish_clearing_part(&mut self, part: Part, is_complete: bool) {
        let mut clearing = self.history.clearing.iter_mut();
        if let Some(waiting) = clearing.find(|clearing| clearing.waits_for.contains(&part)) {
            waiting.waits_for.retain(|waited| *waited != part);
            waiting.is_complete &= is_complete;
        }
        let is_over = |clearing: &mut Clearing| clearing.waits_for.is_empty();
        let over: Vec<_> = self.history.clearing.extract_if(.., is_over).collect();
        for Clearing {
            window,
            is_complete,
            ..
        } in over
        {
            self.emit(window, &UiEvent::BrowsingDataCleared { is_complete });
            self.emit_to_all(&UiEvent::HistoryChanged);
        }
    }

    pub(super) fn receive_history(&mut self) {
        for answer in self.history.pages.answers() {
            self.use_answer(answer);
        }
    }

    fn use_answer(&mut self, answer: Answer) {
        match answer {
            Answer::Suggested {
                window,
                number,
                suggested,
            } => self.show_suggestions(window, number, suggested),
            Answer::Forgotten { visits } => self.forget_visits(visits),
            Answer::Found { window, list } => self.show_visits(window, list),
            Answer::Icons { window, icons } => {
                if !icons.is_empty() {
                    self.send_steps(window, &icons);
                }
            }
            Answer::Counted {
                window,
                span,
                count,
            } => self.emit(window, &UiEvent::VisitedPagesCounted { span, count }),
            Answer::Imported(counts) => self.finish_history_import(counts),
            Answer::Cleared { is_complete } => {
                self.finish_clearing_part(Part::Pages, is_complete);
            }
        }
    }

    fn show_visits(&self, window: WindowId, list: HistoryList) {
        match serde_json::to_string(&UiEvent::HistoryFound { list }) {
            Ok(message) => self.engine().send_to_page(window, HISTORY_PAGE, &message),
            Err(cause) => error!(%cause, "cannot encode the history"),
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_for_history(&mut self) {
        let answer = self.history.pages.wait();
        self.use_answer(answer);
    }
}

/// Pages of Meow and Chromium say nothing about what the user looked at.
pub(super) fn is_worth_keeping(address: &str) -> bool {
    let mut schemes = ["https://", "http://", "file://"].into_iter();
    address.len() <= MAX_ADDRESS_BYTES && schemes.any(|scheme| address.starts_with(scheme))
}

/// None while Chromium shows the address in the place of a title.
fn title_of(tab: &OpenTab) -> Option<String> {
    let title = tab.shown.title.trim();
    let address = tab.shown.url.trim_end_matches('/');
    let rest = title.trim_end_matches('/');
    let is_address = address.ends_with(rest) && address.len() - rest.len() <= "https://www.".len();
    (!rest.is_empty() && !is_address).then(|| title.to_owned())
}

fn beginning_of(span: TimeSpan, now: Timestamp) -> Timestamp {
    let hours = match span {
        TimeSpan::LastHour => 1,
        TimeSpan::LastDay => 24,
        TimeSpan::LastWeek => 7 * 24,
        TimeSpan::All => return Timestamp(0),
    };
    Timestamp(now.0.saturating_sub(hours * MILLISECONDS_PER_HOUR))
}
