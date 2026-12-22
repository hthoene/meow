//! Filters for addresses, in the syntax that ad blockers share.

use std::ops::Range;

/// The address of a request, prepared for many comparisons.
pub(crate) struct RequestAddress<'a> {
    /// Without the fragment, which is never sent.
    exact: &'a str,
    lower_case: String,
    host: Range<usize>,
}

impl<'a> RequestAddress<'a> {
    pub(crate) fn new(address: &'a str) -> Self {
        let exact = address.split('#').next().unwrap_or_default();
        let start = exact.find("://").map_or(0, |end| end + 3);
        let rest = exact.get(start..).unwrap_or_default();
        let authority = rest.split(['/', '?']).next().unwrap_or_default();
        let user = authority.rfind('@').map_or(0, |at| at + 1);
        Self {
            exact,
            lower_case: exact.to_ascii_lowercase(),
            host: start + user..start + authority.len(),
        }
    }
}

/// Selects addresses with `||`, `|`, `*` and `^`.
pub(super) struct AddressFilter {
    /// Whether it starts at the host or one of its parent domains, and otherwise with the address.
    starts_in_host: bool,
    /// What has to follow each other, with anything between. The first one stands at the start.
    parts: Vec<Part>,
    is_complete: bool,
    case_sensitive: bool,
}

/// Text in which `^` stands for a separator or the end.
struct Part(Vec<u8>);

impl AddressFilter {
    pub(super) fn new(filter: &str, case_sensitive: bool) -> Self {
        let filter = if case_sensitive {
            filter.to_owned()
        } else {
            filter.to_ascii_lowercase()
        };
        let (rest, is_complete) = match filter.strip_suffix('|') {
            Some(rest) => (rest, true),
            None => (&*filter, false),
        };
        let in_host = rest.strip_prefix("||");
        let anchored = in_host.or_else(|| rest.strip_prefix('|'));
        let mut parts: Vec<_> = anchored.unwrap_or(rest).split('*').map(Part::new).collect();
        if anchored.is_none() {
            parts.insert(0, Part::new(""));
        }
        Self {
            starts_in_host: in_host.is_some(),
            parts,
            is_complete,
            case_sensitive,
        }
    }

    /// The only domain in which the filter can match, if it names one completely.
    pub(super) fn domain(&self) -> Option<String> {
        let first = self.parts.first().filter(|_| self.starts_in_host)?;
        let end = first
            .0
            .iter()
            .position(|byte| matches!(byte, b'^' | b'/' | b':'))?;
        let domain = String::from_utf8(first.0.get(..end)?.to_vec()).ok()?;
        // The colons of an IPv6 address end nothing.
        let is_name = !domain.is_empty() && !domain.starts_with('[');
        is_name.then(|| domain.to_ascii_lowercase())
    }

    pub(super) fn matches(&self, address: &RequestAddress<'_>) -> bool {
        let text = if self.case_sensitive {
            address.exact.as_bytes()
        } else {
            address.lower_case.as_bytes()
        };
        if !self.starts_in_host {
            return self.matches_at(text, 0);
        }
        address.host.clone().any(|start| {
            let is_label = start == address.host.start || text.get(start - 1) == Some(&b'.');
            is_label && self.matches_at(text, start)
        })
    }

    fn matches_at(&self, text: &[u8], start: usize) -> bool {
        let Some((first, others)) = self.parts.split_first() else {
            return true;
        };
        let Some(mut position) = first.end_at(text, start) else {
            return false;
        };
        let Some((last, between)) = others.split_last() else {
            return !self.is_complete || position == text.len();
        };
        for part in between {
            let Some(end) = part.find(text, position) else {
                return false;
            };
            position = end;
        }
        if self.is_complete {
            (position..=text.len()).any(|start| last.end_at(text, start) == Some(text.len()))
        } else {
            last.find(text, position).is_some()
        }
    }
}

impl Part {
    fn new(text: &str) -> Self {
        Self(text.into())
    }

    /// Where the part ends if it stands at `start`.
    fn end_at(&self, text: &[u8], start: usize) -> Option<usize> {
        let mut position = start;
        for expected in &self.0 {
            match text.get(position) {
                Some(byte) if byte == expected || (*expected == b'^' && is_separator(*byte)) => {
                    position += 1;
                }
                None if *expected == b'^' => {}
                _ => return None,
            }
        }
        Some(position)
    }

    /// Where its first appearance from `start` on ends.
    fn find(&self, text: &[u8], start: usize) -> Option<usize> {
        (start..=text.len()).find_map(|start| self.end_at(text, start))
    }
}

const fn is_separator(byte: u8) -> bool {
    !byte.is_ascii_alphanumeric() && !matches!(byte, b'_' | b'-' | b'.' | b'%')
}
