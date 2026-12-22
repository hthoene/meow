use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError},
    time::Instant,
};

use crate::updater::Command;

/// Commands of the user in order, which can be noticed before their turn.
pub(crate) struct Requests<'a> {
    receiver: &'a Receiver<Command>,
    noticed: RefCell<VecDeque<Command>>,
}

pub(crate) enum Next {
    Command(Command),
    /// Nobody asked for anything until then.
    Time,
    /// Nobody can ask for anything any more.
    End,
}

impl<'a> Requests<'a> {
    pub(crate) fn new(receiver: &'a Receiver<Command>) -> Self {
        Self {
            receiver,
            noticed: RefCell::default(),
        }
    }

    pub(crate) fn wait_until(&self, time: Instant) -> Next {
        if let Some(command) = self.noticed.borrow_mut().pop_front() {
            return Next::Command(command);
        }
        let duration = time.saturating_duration_since(Instant::now());
        match self.receiver.recv_timeout(duration) {
            Ok(command) => Next::Command(command),
            Err(RecvTimeoutError::Timeout) => Next::Time,
            Err(RecvTimeoutError::Disconnected) => Next::End,
        }
    }

    /// Whether there is something else to do, which includes the end.
    pub(crate) fn are_waiting(&self) -> bool {
        let mut noticed = self.noticed.borrow_mut();
        match self.receiver.try_recv() {
            Ok(command) => noticed.push_back(command),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return true,
        }
        !noticed.is_empty()
    }
}
