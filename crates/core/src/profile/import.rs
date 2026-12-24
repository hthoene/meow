//! Copies the data of another browser into the profile, once the user asks for it.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

use meow_other_browsers::{Bookmarks, Error, Page, Part, find};
use meow_ui_protocol::{
    ImportCommand, ImportProblem, ImportResult, Imported, OtherProfile, UiEvent,
};
use tracing::error;

use super::{Profile, history::is_worth_keeping};
use crate::{
    WindowId,
    engine::Engine,
    history::{MAX_AGE_MILLISECONDS, Request},
};

pub(super) struct ProfileImport {
    news: (Sender<News>, Receiver<News>),
    /// The profiles that the interface knows, at the position that is their number there.
    found: Vec<meow_other_browsers::Profile>,
    /// The one with passwords that the user chose. Only the engine reads it.
    file: Option<PathBuf>,
    is_choosing: bool,
    running: Option<Running>,
}

/// What another thread found out.
enum News {
    Profiles(Vec<meow_other_browsers::Profile>),
    File(Option<PathBuf>),
    Bookmarks(Result<Bookmarks, Error>),
    History(Result<Vec<Page>, Error>),
}

struct Running {
    window: WindowId,
    result: ImportResult,
    /// How many kinds of data have no result yet.
    waits_for: usize,
}

impl Default for ProfileImport {
    fn default() -> Self {
        Self {
            news: channel(),
            found: Vec::new(),
            file: None,
            is_choosing: false,
            running: None,
        }
    }
}

impl<E: Engine> Profile<E> {
    pub(super) fn import_command(&mut self, window: WindowId, command: ImportCommand) {
        match command {
            ImportCommand::FindBrowsers => {
                self.choose_password_file(None);
                let places = (self.shared.environment.other_browsers)();
                self.run_import(move |report| report(News::Profiles(find(&places))));
            }
            ImportCommand::ChoosePasswordFile => self.ask_for_password_file(),
            ImportCommand::Start {
                from,
                bookmarks,
                history,
                passwords,
            } => {
                if let Some(running) = &mut self.import.running {
                    running.window = window;
                    return;
                }
                let kinds = [bookmarks, history, passwords];
                self.import.running = Some(Running {
                    window,
                    result: ImportResult::default(),
                    waits_for: kinds.iter().filter(|is_wanted| **is_wanted).count(),
                });
                self.read_other_profile(from, bookmarks, history);
                if passwords {
                    match self.import.file.clone() {
                        Some(file) => self.engine().import_passwords(self.id(), &file),
                        None => self.finish_passwords(failed(ImportProblem::Unreadable)),
                    }
                }
                self.report_import();
            }
        }
    }

    fn read_other_profile(&mut self, from: Option<u32>, bookmarks: bool, history: bool) {
        let position = from.and_then(|from| usize::try_from(from).ok());
        let profile = position.and_then(|position| self.import.found.get(position).cloned());
        let gone = || Error::Unreadable(std::io::ErrorKind::NotFound.into());
        let now = self.now().0;
        self.run_import(move |report| {
            let profile = profile.ok_or_else(gone);
            let profile = profile.as_ref().map_err(|_| gone());
            if bookmarks {
                let read = match &profile {
                    Ok(profile) => profile.bookmarks(is_worth_keeping),
                    Err(_) => Err(gone()),
                };
                report(News::Bookmarks(read));
            }
            if history {
                let time = now.saturating_sub(MAX_AGE_MILLISECONDS)..=now;
                let read = match &profile {
                    Ok(profile) => profile.history(time, is_worth_keeping),
                    Err(_) => Err(gone()),
                };
                report(News::History(read));
            }
        });
    }

    /// Runs something that waits for the disk or the user.
    fn run_import(&self, action: impl FnOnce(&dyn Fn(News)) + Send + 'static) {
        let report = self.import_reporter();
        thread::spawn(move || action(&report));
    }

    fn import_reporter(&self) -> impl Fn(News) + Send + 'static + use<E> {
        let news = self.import.news.0.clone();
        let wake = self.engine().waker(self.id());
        move |new| {
            // The profile may have closed.
            let _ = news.send(new);
            wake();
        }
    }

    fn ask_for_password_file(&mut self) {
        if self.import.is_choosing {
            return;
        }
        self.import.is_choosing = true;
        let report = self.import_reporter();
        let chosen = Box::new(move |file| report(News::File(file)));
        let opener = self.shared.environment.file_opener;
        opener.choose_file("CSV", "csv", chosen);
    }

    fn choose_password_file(&mut self, file: Option<PathBuf>) {
        let name = file.as_ref().and_then(|file| file.file_name());
        let name = name.map(|name| name.to_string_lossy().into_owned());
        self.import.file = file;
        self.emit_to_all(&UiEvent::PasswordFileChosen { name });
    }

    pub(super) fn receive_import(&mut self) {
        while let Ok(news) = self.import.news.1.try_recv() {
            self.use_import_news(news);
        }
    }

    fn use_import_news(&mut self, news: News) {
        match news {
            News::Profiles(found) => {
                let profiles = found.iter().zip(0..).map(|(profile, id)| OtherProfile {
                    id,
                    browser: profile.kind,
                    name: profile.name.clone(),
                });
                let profiles = profiles.collect();
                self.import.found = found;
                self.emit_to_all(&UiEvent::OtherProfilesFound { profiles });
            }
            News::File(file) => {
                self.import.is_choosing = false;
                // Who changes their mind keeps the file from before.
                if file.is_some() {
                    self.choose_password_file(file);
                }
            }
            News::Bookmarks(read) => {
                let imported =
                    read.map_or_else(|cause| report(&cause), |it| self.add_bookmarks(it));
                self.finish_import(|result| result.bookmarks = Some(imported));
            }
            News::History(Ok(pages)) => {
                if !self.history.pages.send(Request::Import(pages)) {
                    self.finish_history_import(None);
                }
            }
            News::History(Err(cause)) => {
                let imported = report(&cause);
                self.finish_import(|result| result.history = Some(imported));
            }
        }
    }

    fn add_bookmarks(&mut self, bookmarks: Bookmarks) -> Imported {
        let language = self.language();
        let is_german = language.split('-').next() == Some("de");
        let parts = bookmarks.parts.into_iter();
        let parts = parts.map(|(part, entries)| (part_name(part, is_german), entries));
        let now = self.now();
        let counts = self.bookmarks.import(parts.collect(), now);
        if counts.added > 0 {
            self.follow_bookmarks();
        }
        Imported::Done {
            added: counts.added,
            kept: counts.kept,
            left_out: bookmarks.left_out,
        }
    }

    /// How many pages the history got, and how many it already had. None if it could not store them.
    pub(super) fn finish_history_import(&mut self, counts: Option<(u32, u32)>) {
        let imported = match counts {
            Some((added, kept)) => Imported::Done {
                added,
                kept,
                left_out: 0,
            },
            None => failed(ImportProblem::NotStored),
        };
        self.finish_import(|result| result.history = Some(imported));
        self.emit_to_all(&UiEvent::HistoryChanged);
    }

    pub(super) fn finish_passwords(&mut self, imported: Imported) {
        self.finish_import(|result| result.passwords = Some(imported));
    }

    fn finish_import(&mut self, add: impl FnOnce(&mut ImportResult)) {
        if let Some(running) = &mut self.import.running {
            add(&mut running.result);
            running.waits_for = running.waits_for.saturating_sub(1);
        }
        self.report_import();
    }

    /// Tells the user once everything has a result.
    fn report_import(&mut self) {
        let finished = self
            .import
            .running
            .take_if(|running| running.waits_for == 0);
        if let Some(Running { window, result, .. }) = finished {
            self.emit(window, &UiEvent::ImportFinished { result });
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_for_import(&mut self) {
        let news = self.import.news.1.recv().unwrap();
        self.use_import_news(news);
    }
}

fn report(cause: &Error) -> Imported {
    error!(%cause, "cannot read the data of another browser");
    failed(match cause {
        Error::Unreadable(_) => ImportProblem::Unreadable,
        Error::Damaged => ImportProblem::Damaged,
        Error::TooLarge => ImportProblem::TooLarge,
    })
}

fn failed(problem: ImportProblem) -> Imported {
    Imported::Failed { problem }
}

/// The folder for a part of the bookmarks. The bookmarks bar is the top level.
fn part_name(part: Part, is_german: bool) -> Option<&'static str> {
    let (english, german) = match part {
        Part::Bar => return None,
        Part::Menu => ("Bookmarks menu", "Lesezeichen-Menü"),
        Part::Other => ("Other bookmarks", "Weitere Lesezeichen"),
        Part::Mobile => ("Mobile bookmarks", "Mobile Lesezeichen"),
    };
    Some(if is_german { german } else { english })
}
