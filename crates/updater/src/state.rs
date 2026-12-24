use std::hash::{BuildHasher, RandomState};

use semver::Version;
use serde::{Deserialize, Serialize};

/// A new version gets this many starts to confirm that it works. More than one, because the computer
/// may be switched off or the user may close Meow right away.
const MAX_STARTS: u32 = 3;

/// Which version to start. Launchers and versions of different age share it, so fields are only ever
/// added, with a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct State {
    pub(crate) current: Version,
    /// Version to return to.
    #[serde(default)]
    pub(crate) previous: Option<Version>,
    /// Complete version that takes over at the next start.
    #[serde(default)]
    pub(crate) pending: Option<Version>,
    /// Number of starts of a current version that has not confirmed yet that it works.
    #[serde(default)]
    pub(crate) unconfirmed_starts: Option<u32>,
    /// Version that did not work here and is not installed again.
    #[serde(default)]
    pub(crate) rejected: Option<Version>,
    /// See [`Installation::id`](crate::Installation::id).
    #[serde(default)]
    pub(crate) installation: Option<String>,
}

impl State {
    pub(crate) fn new(current: Version) -> Self {
        Self {
            current,
            previous: None,
            pending: None,
            unconfirmed_starts: None,
            rejected: None,
            installation: None,
        }
    }

    /// The first one after the user has installed Meow.
    pub(crate) fn of_new_installation(current: Version) -> Self {
        let id = RandomState::new().hash_one(());
        Self {
            installation: Some(format!("{id:016x}")),
            ..Self::new(current)
        }
    }

    /// Whether the current version can be started without any further steps.
    pub(crate) fn is_settled(&self) -> bool {
        self.pending.is_none() && self.unconfirmed_starts.is_none()
    }

    /// Switches to the pending version, or back if the current one used up its starts. Only valid
    /// while no browser is running.
    pub(crate) fn prepare_start(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.previous = Some(std::mem::replace(&mut self.current, pending));
            self.unconfirmed_starts = Some(0);
        }
        match self.unconfirmed_starts {
            Some(starts) if starts >= MAX_STARTS => {
                self.roll_back();
            }
            Some(starts) => self.unconfirmed_starts = Some(starts + 1),
            None => {}
        }
    }

    /// Returns to the previous version and tells whether there was one.
    pub(crate) fn roll_back(&mut self) -> bool {
        self.unconfirmed_starts = None;
        let Some(previous) = self.previous.take() else {
            return false;
        };
        self.rejected = Some(std::mem::replace(&mut self.current, previous));
        true
    }

    pub(crate) fn confirm(&mut self, version: &Version) {
        if self.current == *version {
            self.unconfirmed_starts = None;
        }
    }

    /// Selects a version that the user installed on purpose, even if it is older or was rejected.
    pub(crate) fn activate(&mut self, version: Version) {
        self.rejected = None;
        self.pending = (self.current != version).then_some(version);
    }

    /// Selects a downloaded version for the next start. Never goes back to an older one.
    pub(crate) fn offer(&mut self, version: Version) {
        if version > *self.newest_known() {
            self.pending = Some(version);
        }
    }

    /// The version that a release must exceed to be of interest.
    pub(crate) fn newest_known(&self) -> &Version {
        [&self.pending, &self.rejected]
            .into_iter()
            .flatten()
            .fold(&self.current, |newest, version| newest.max(version))
    }

    pub(crate) fn needs(&self, version: &Version) -> bool {
        self.current == *version
            || self.previous.as_ref() == Some(version)
            || self.pending.as_ref() == Some(version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: Version = Version::new(1, 0, 0);
    const NEW: Version = Version::new(1, 1, 0);

    fn updated() -> State {
        let mut state = State::new(OLD);
        state.offer(NEW);
        state.prepare_start();
        state
    }

    #[test]
    fn a_confirmed_version_stays() {
        let mut state = updated();
        state.confirm(&NEW);
        assert!(state.is_settled());
        assert_eq!(state.current, NEW);
        assert_eq!(state.previous, Some(OLD));
    }

    #[test]
    fn a_version_that_never_confirms_is_replaced_by_the_previous_one() {
        let mut state = updated();
        for _ in 1..MAX_STARTS {
            state.prepare_start();
            assert_eq!(state.current, NEW);
        }
        state.prepare_start();
        assert_eq!(state.current, OLD);
        assert!(state.is_settled());
    }

    #[test]
    fn a_rejected_version_is_offered_only_by_the_user() {
        let mut state = updated();
        state.roll_back();
        state.offer(NEW);
        assert_eq!(state.pending, None);
        state.activate(NEW);
        assert_eq!(state.pending, Some(NEW));
    }

    #[test]
    fn an_old_version_cannot_confirm_the_new_one() {
        let mut state = updated();
        state.confirm(&OLD);
        assert!(!state.is_settled());
    }

    #[test]
    fn a_download_never_leads_to_an_older_version() {
        let mut state = State::new(NEW);
        state.offer(OLD);
        assert_eq!(state.pending, None);
    }
}
