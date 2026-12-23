//! Permissions that apply to a single visit of a website. The engine keeps every answer for good, so Meow
//! takes these back when the visit ends, or at the next start if there was no time for it.

use meow_ui_protocol::{Permission, TabId};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{
    engine::PermissionSite, stored_file::StoredFile, website::is_same_origin, writer::Writer,
};

/// An answer that does not outlive the visit.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct VisitAnswer {
    pub(crate) site: PermissionSite,
    pub(crate) permissions: Vec<Permission>,
}

impl VisitAnswer {
    fn remove(&mut self, other: &Self) {
        if is_same_origin(&self.site.origin, &other.site.origin) {
            let permissions = &mut self.permissions;
            permissions.retain(|permission| !other.permissions.contains(permission));
        }
    }
}

/// The answers of a profile.
#[derive(Default)]
pub(crate) struct Visits {
    running: Vec<(TabId, VisitAnswer)>,
    /// Already taken back. They stay in the file until the profile closes, because the engine writes its own
    /// files later, and a crash would bring them back.
    over: Vec<VisitAnswer>,
    /// None until there is something to store.
    writer: Option<Writer<Vec<VisitAnswer>>>,
}

impl Visits {
    /// Returns what is left of the last time, which has to be taken back.
    pub(crate) fn read(file: &StoredFile) -> Vec<VisitAnswer> {
        let read = file.read().unwrap_or_else(|cause| {
            warn!(kind = ?cause.kind(), "cannot read the permissions of the last visits");
            None
        });
        read.unwrap_or_default()
    }

    pub(crate) fn begin_after(&mut self, left: Vec<VisitAnswer>, file: StoredFile) {
        if !left.is_empty() {
            self.writer = Some(Writer::new(file, "permissions of visits"));
            self.over = left;
        }
    }

    /// `file` is none if nothing may be stored.
    pub(crate) fn add(&mut self, tab: TabId, answer: VisitAnswer, file: Option<StoredFile>) {
        self.running.push((tab, answer));
        if self.writer.is_none() {
            self.writer = file.map(|file| Writer::new(file, "permissions of visits"));
        }
        self.save();
    }

    /// The user decided for good.
    pub(crate) fn forget(&mut self, answer: &VisitAnswer) {
        let running = self.running.iter_mut().map(|(_, running)| running);
        for known in running.chain(&mut self.over) {
            known.remove(answer);
        }
        self.clean();
    }

    /// The tab shows this page now, or none any more. Returns what has to be taken back.
    pub(crate) fn follow(&mut self, tab: TabId, page: Option<&str>) -> Vec<VisitAnswer> {
        let goes_on =
            |answer: &VisitAnswer| page.is_some_and(|page| is_same_origin(page, &answer.site.page));
        let is_over = |(owner, answer): &mut (TabId, _)| *owner == tab && !goes_on(answer);
        let mut ended: Vec<_> = self.running.extract_if(.., is_over).collect();
        if ended.is_empty() {
            return Vec::new();
        }
        // Another tab can still visit the same website.
        for (_, answer) in &mut ended {
            for (_, other) in &self.running {
                answer.remove(other);
            }
        }
        let ended = ended.into_iter().map(|(_, answer)| answer);
        let ended: Vec<_> = ended
            .filter(|answer| !answer.permissions.is_empty())
            .collect();
        self.over.extend(ended.iter().cloned());
        self.save();
        ended
    }

    /// The engine writes its files now as well.
    pub(crate) fn finish(&mut self) {
        self.over.clear();
        self.save();
    }

    fn clean(&mut self) {
        self.running
            .retain(|(_, answer)| !answer.permissions.is_empty());
        self.over.retain(|answer| !answer.permissions.is_empty());
        self.save();
    }

    fn save(&self) {
        if let Some(writer) = &self.writer {
            let running = self.running.iter().map(|(_, answer)| answer);
            writer.save(running.chain(&self.over).cloned().collect());
        }
    }
}
