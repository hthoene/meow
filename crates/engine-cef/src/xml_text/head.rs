//! Finds out from the beginning of an XML document what it is.

/// The namespace of web pages.
pub(super) const HTML: &str = "http://www.w3.org/1999/xhtml";
/// Elements in these namespaces are something to see, not data.
const VISIBLE: [&str; 3] = [
    HTML,
    "http://www.w3.org/2000/svg",
    "http://www.w3.org/1998/Math/MathML",
];

/// All encodings that XML may use have the characters of ASCII at the same place.
#[derive(Default, PartialEq, Eq, Clone, Copy, Debug)]
pub(super) enum Width {
    #[default]
    One,
    /// UTF-16 with the lower byte first.
    TwoLittle,
    TwoBig,
}

impl Width {
    /// The character, or one that means nothing to XML.
    pub(super) fn ascii(self, character: &[u8]) -> u8 {
        match (self, character) {
            (Self::One, [code]) | (Self::TwoLittle, [code, 0]) | (Self::TwoBig, [0, code]) => *code,
            _ => b'x',
        }
    }
}

/// The byte order mark and how the characters behind it are stored.
pub(super) fn width_of(text: &[u8]) -> (&'static [u8], Width) {
    match text {
        [0xEF, 0xBB, 0xBF, ..] => (b"\xEF\xBB\xBF", Width::One),
        [0xFF, 0xFE, ..] => (b"\xFF\xFE", Width::TwoLittle),
        [0xFE, 0xFF, ..] => (b"\xFE\xFF", Width::TwoBig),
        [b'<', 0, ..] => (b"", Width::TwoLittle),
        [0, b'<', ..] => (b"", Width::TwoBig),
        _ => (b"", Width::One),
    }
}

pub(super) fn ascii(text: &[u8], width: Width) -> String {
    let size = if width == Width::One { 1 } else { 2 };
    let characters = text.chunks_exact(size);
    characters
        .map(|character| match width.ascii(character) {
            code if code.is_ascii() => char::from(code),
            _ => 'x',
        })
        .collect()
}

/// Whether the document is only data, for which Chromium has no style. None if more of it is needed.
pub(super) fn is_data(head: &str) -> Option<bool> {
    let mut rest = head;
    loop {
        rest = rest.trim_ascii_start();
        let end = if rest.starts_with("<?") {
            let end = rest.find("?>")?;
            if rest.starts_with("<?xml-stylesheet") {
                return Some(false);
            }
            end + 2
        } else if rest.starts_with("<!--") {
            rest.find("-->")? + 3
        } else if rest.starts_with("<!") {
            end_of_type(rest)?
        } else {
            let end = rest.find('>')?;
            return Some(!is_visible(rest.get(..end)?));
        };
        rest = rest.get(end..)?;
    }
}

/// The type of the document can contain definitions in brackets.
fn end_of_type(text: &str) -> Option<usize> {
    let end = text.find('>')?;
    let Some(start) = text.find('[').filter(|start| *start < end) else {
        return Some(end + 1);
    };
    let inside = text.get(start..)?;
    let closing = start + inside.rfind("]>").or_else(|| inside.rfind(']'))?;
    Some(closing + text.get(closing..)?.find('>')? + 1)
}

/// Whether the outermost element belongs to a namespace that Chromium draws.
fn is_visible(tag: &str) -> bool {
    let name = tag.split_ascii_whitespace().next().unwrap_or_default();
    let prefix = name.trim_start_matches('<').split_once(':');
    let attribute = prefix.map_or("xmlns=".to_owned(), |(prefix, _)| {
        format!("xmlns:{prefix}=")
    });
    let value = tag
        .split_ascii_whitespace()
        .find_map(|part| part.strip_prefix(&*attribute));
    let value = value.unwrap_or_default().trim_start_matches(['"', '\'']);
    let namespace = value.split(['"', '\'']).next().unwrap_or_default();
    VISIBLE.contains(&namespace)
}

/// The encoding that the document names for itself, which Chromium only finds at the very beginning.
pub(super) fn encoding(head: &str) -> Option<&str> {
    let declaration = head.strip_prefix("<?xml")?.split("?>").next()?;
    let (_, value) = declaration.split_once("encoding")?;
    let value = value.trim_start().strip_prefix('=')?.trim_start();
    let quote = value
        .chars()
        .next()
        .filter(|first| ['"', '\''].contains(first))?;
    let name = value.get(1..)?.split(quote).next()?;
    let is_name = |byte: u8| byte.is_ascii_alphanumeric() || b"-._".contains(&byte);
    (!name.is_empty() && name.bytes().all(is_name)).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_namespace_of_the_outermost_element_counts() {
        let feed = "<rss xmlns:x=\"http://www.w3.org/1999/xhtml\" version=\"2.0\">";
        assert_eq!(is_data(feed), Some(true));
        assert_eq!(
            is_data("<x:a xmlns:x='http://www.w3.org/1999/xhtml'>"),
            Some(false)
        );
        assert_eq!(is_data("<?xml version='1.0'?><!-- <a> --><a"), None);
    }
}
