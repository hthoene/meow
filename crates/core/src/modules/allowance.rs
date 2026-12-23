//! Limits what Meow keeps for an add-on outside of the add-on's own memory.
//!
//! Everything that an add-on hands over and everything on its way to it takes a part of one allowance. The
//! part travels along as [`Kept`] and is free again once that is dropped, wherever in Meow this happens.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use meow_module_api::{Error, ErrorKind, Result};

/// For everything together.
pub(crate) const LIMIT_BYTES: usize = 64 << 20;
/// Only for what is on its way. With a full storage, an add-on still hears events and can remove something.
const PASSING_BYTES: usize = 8 << 20;
/// What every entry counts besides its content. Many small ones need more memory and disk space than theirs.
pub(crate) const ENTRY_BYTES: usize = 1 << 10;

/// What one module may still hand over. The modules of Meow itself have no limit.
#[derive(Clone, Default)]
pub(crate) struct Allowance(Option<Arc<AtomicUsize>>);

/// The part of an allowance that something takes as long as it exists.
#[derive(Debug, Default)]
pub struct Kept {
    /// What the add-on uses altogether.
    used: Option<Arc<AtomicUsize>>,
    limit: usize,
    bytes: usize,
}

impl Allowance {
    pub(crate) fn for_add_on() -> Self {
        Self(Some(Arc::default()))
    }

    pub(crate) const fn is_limited(&self) -> bool {
        self.0.is_some()
    }

    /// For what stays until the add-on takes it back.
    pub(crate) fn keep(&self, content_bytes: usize) -> Result<Kept> {
        self.take(LIMIT_BYTES - PASSING_BYTES, content_bytes)
    }

    /// For what is gone once somebody has dealt with it.
    pub(crate) fn pass(&self, content_bytes: usize) -> Result<Kept> {
        self.take(LIMIT_BYTES, content_bytes)
    }

    /// Counts what is there in any case, so that there is less room for something new.
    pub(crate) fn count(&self, content_bytes: usize) -> Kept {
        let mut kept = self.nothing(LIMIT_BYTES - PASSING_BYTES);
        kept.set(content_bytes);
        kept
    }

    fn take(&self, limit: usize, content_bytes: usize) -> Result<Kept> {
        let mut kept = self.nothing(limit);
        kept.resize(content_bytes)?;
        Ok(kept)
    }

    fn nothing(&self, limit: usize) -> Kept {
        Kept {
            used: self.0.clone(),
            limit,
            bytes: 0,
        }
    }
}

impl Kept {
    /// Whether it belongs to an add-on, and not to a module of Meow.
    pub const fn is_limited(&self) -> bool {
        self.used.is_some()
    }

    /// Makes room for more content. After an error the part is as large as before.
    pub fn grow(&mut self, more_bytes: usize) -> Result<()> {
        self.resize(self.content_bytes().saturating_add(more_bytes))
    }

    /// Adapts the part to another size of the content. After an error it is as large as before.
    pub(crate) fn resize(&mut self, content_bytes: usize) -> Result<()> {
        let bytes = content_bytes.saturating_add(ENTRY_BYTES);
        let Some(more) = bytes.checked_sub(self.bytes) else {
            self.set(content_bytes);
            return Ok(());
        };
        if let Some(used) = &self.used {
            let add = |used: usize| used.checked_add(more).filter(|used| *used <= self.limit);
            let added = used.try_update(Ordering::Relaxed, Ordering::Relaxed, add);
            added.map_err(|_| too_much())?;
        }
        self.bytes = bytes;
        Ok(())
    }

    pub(crate) const fn content_bytes(&self) -> usize {
        self.bytes.saturating_sub(ENTRY_BYTES)
    }

    /// Like [`Self::resize`], but regardless of the limit.
    pub(crate) fn set(&mut self, content_bytes: usize) {
        let bytes = content_bytes.saturating_add(ENTRY_BYTES);
        self.count(bytes);
    }

    fn count(&mut self, bytes: usize) {
        if let Some(used) = &self.used {
            // Wraps around like the subtraction, so the order does not matter.
            used.fetch_add(bytes, Ordering::Relaxed);
            used.fetch_sub(self.bytes, Ordering::Relaxed);
        }
        self.bytes = bytes;
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        self.count(0);
    }
}

fn too_much() -> Error {
    Error::new(
        ErrorKind::LimitExceeded,
        format!("Meow keeps at most {} MB for an add-on", LIMIT_BYTES >> 20),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEGABYTE: usize = 1 << 20;

    #[test]
    fn everything_counts_together_until_it_is_gone() {
        let allowance = Allowance::for_add_on();
        let mut first = allowance.keep(40 * MEGABYTE).unwrap();
        let cause = allowance.keep(20 * MEGABYTE).unwrap_err();
        assert_eq!(cause.kind(), ErrorKind::LimitExceeded);
        // What is on its way still finds room.
        let message = allowance.pass(20 * MEGABYTE).unwrap();
        assert!(first.resize(50 * MEGABYTE).is_err());
        drop(message);
        first.resize(50 * MEGABYTE).unwrap();
        first.resize(MEGABYTE).unwrap();
        let second = allowance.keep(50 * MEGABYTE).unwrap();
        drop((first, second));
        assert_eq!(allowance.0.unwrap().load(Ordering::Relaxed), 0);
    }

    #[test]
    fn many_small_entries_count_as_well() {
        let allowance = Allowance::for_add_on();
        let entries = (0..100_000).map(|_| allowance.keep(0));
        let kept: Vec<_> = entries.map_while(Result::ok).collect();
        assert!(kept.len() < 60_000);
    }

    #[test]
    fn modules_of_meow_have_no_limit() {
        let kept = Allowance::default().keep(usize::MAX);
        assert!(kept.is_ok());
    }
}
