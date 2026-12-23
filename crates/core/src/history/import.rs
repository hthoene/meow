//! Adds the history of another browser.

use std::{borrow::Cow, collections::HashSet};

use meow_other_browsers::Page;

use super::{
    file::{Record, icon_number},
    pages::Pages,
};

/// What came in.
#[derive(Default)]
pub(super) struct Import {
    /// The new lines of the file.
    pub(super) lines: Vec<u8>,
    /// How many pages have visits that are new.
    pub(super) added: u32,
    /// How many pages have none.
    pub(super) kept: u32,
}

/// Adds the visits that are new. What Meow knows about a page itself stays as it is.
pub(super) fn import(pages: &mut Pages, found: &[Page]) -> Import {
    let mut import = Import::default();
    let mut records = Vec::new();
    let mut icons = HashSet::new();
    let known = pages.known_visits();
    for page in found {
        let is_new = |at: &u64| !known.contains(&(&*page.url, *at));
        let mut visits: Vec<_> = page.visits.iter().copied().filter(is_new).collect();
        visits.sort_unstable();
        visits.dedup();
        if visits.is_empty() {
            import.kept += 1;
            continue;
        }
        import.added += 1;
        let existing = pages.get(&page.url);
        let has_title = existing.is_some_and(|existing| !existing.title.is_empty());
        let has_icon = existing.is_some_and(|existing| pages.icon_of(existing).is_some());
        let image = page.icon.as_deref().filter(|_| !has_icon);
        let icon = image.map(icon_number);
        if let (Some(image), Some(icon)) = (image, icon)
            && !pages.has_icon(icon)
            && icons.insert(icon)
        {
            records.push(Record::image(icon, image));
        }
        records.push(Record {
            url: Cow::Borrowed(&page.url),
            title: (!has_title).then_some(Cow::Borrowed(&page.title)),
            visits,
            icon,
            ..Record::default()
        });
    }
    for record in &records {
        record.write(&mut import.lines);
    }
    pages.apply_all(&records);
    import
}
