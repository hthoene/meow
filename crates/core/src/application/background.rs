//! Work that would make the UI thread wait, such as checking a password.

use std::{
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

use super::Application;
use crate::{ProfileId, engine::Engine};

/// What follows on the UI thread.
type Then<E> = Box<dyn FnOnce(&mut Application<E>) + Send>;

pub(super) struct Background<E: Engine> {
    finish: Sender<Then<E>>,
    finished: Receiver<Then<E>>,
    /// Profiles with running work.
    busy: Vec<ProfileId>,
    #[cfg(test)]
    running: usize,
}

impl<E: Engine> Default for Background<E> {
    fn default() -> Self {
        let (finish, finished) = channel();
        Self {
            finish,
            finished,
            busy: Vec::new(),
            #[cfg(test)]
            running: 0,
        }
    }
}

impl<E: Engine> Background<E> {
    pub(super) fn is_busy(&self, profile: ProfileId) -> bool {
        self.busy.contains(&profile)
    }
}

impl<E: Engine + 'static> Application<E> {
    /// Does `work` for a profile on another thread and goes on with its result. Only one thing may
    /// happen to a profile at a time.
    pub(super) fn in_background<T: Send + 'static>(
        &mut self,
        profile: ProfileId,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        self.background.busy.push(profile);
        self.run_in_background(work, move |application, result| {
            application.background.busy.retain(|busy| *busy != profile);
            then(application, result);
        });
    }

    /// Does `work` that concerns no profile on another thread and goes on with its result.
    pub(super) fn run_in_background<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        #[cfg(test)]
        {
            self.background.running += 1;
        }
        let finish = self.background.finish.clone();
        let wake = self.shared.engine.application_waker();
        thread::spawn(move || {
            let result = work();
            let then = move |application: &mut Self| {
                #[cfg(test)]
                {
                    application.background.running -= 1;
                }
                then(application, result);
            };
            // Nobody waits any more while Meow ends.
            if finish.send(Box::new(then)).is_ok() {
                wake();
            }
        });
    }

    /// Called after the waker was.
    pub(super) fn finish_background(&mut self) {
        while let Ok(then) = self.background.finished.try_recv() {
            then(self);
        }
    }

    /// Waits for everything that runs.
    #[cfg(test)]
    pub(crate) fn wait_for_background(&mut self) {
        while self.background.running > 0 {
            let then = self.background.finished.recv().unwrap();
            then(self);
        }
    }
}
