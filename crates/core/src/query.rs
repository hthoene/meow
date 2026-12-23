//! Finds what someone means while they are still typing it.

use std::collections::HashSet;

use memchr::memmem::Finder;

/// Characters from here on belong to scripts that write no spaces between words.
const FIRST_IDEOGRAPH: char = '\u{2e80}';

/// The beginnings of words that all have to be in a text.
#[derive(Clone, Default)]
pub(crate) struct Query {
    words: Vec<Finder<'static>>,
    first: String,
    outline: Outline,
}

/// Rules out most texts without reading them. Every word of a text sets some bits by how it begins: the first
/// 64 by one character, the next 128 by two, and the others by three and four.
#[derive(Clone, Copy, Default)]
pub(crate) struct Outline([u64; 5]);

/// Lower case, as [`Query`] expects it, and without what is in front of nearly every address.
pub(crate) fn searched_text(title: &str, address: &str) -> String {
    let address = address.split_once("://").map_or(address, |(_, rest)| rest);
    format!("{title}\n{address}").to_lowercase()
}

impl Query {
    pub(crate) fn new(input: &str) -> Self {
        let input = input.to_lowercase();
        let words = input.split_whitespace().filter_map(|word| {
            let word = word.split_once("://").map_or(word, |(_, rest)| rest);
            let word = word.trim_start_matches(|character: char| !character.is_alphanumeric());
            (!word.is_empty()).then(|| word.to_owned())
        });
        let words: Vec<_> = words.collect();
        let mut outline = Outline::default();
        for word in &words {
            outline.add(word);
        }
        Self {
            words: words
                .iter()
                .map(|word| Finder::new(word).into_owned())
                .collect(),
            first: words.into_iter().next().unwrap_or_default(),
            outline,
        }
    }

    /// Whether a text with this outline can match.
    pub(crate) fn may_match(&self, outline: &Outline) -> bool {
        let mut parts = self.outline.0.iter().zip(&outline.0);
        !self.words.is_empty() && parts.all(|(wanted, bits)| wanted & bits == *wanted)
    }

    /// Whether every word is at the beginning of one in a [`searched_text`].
    pub(crate) fn matches(&self, text: &str) -> bool {
        let is_in = |word: &Finder<'_>| {
            let mut places = word.find_iter(text.as_bytes());
            places.any(|at| is_word_start(text, at))
        };
        !self.words.is_empty() && self.words.iter().all(is_in)
    }

    /// Whether the user began to type the name of the website at this address.
    pub(crate) fn begins(&self, address: &str) -> bool {
        let bare = bare(address);
        let first = &self.first;
        !first.is_empty() && bare.starts_with(first.strip_prefix("www.").unwrap_or(first))
    }
}

impl Outline {
    pub(crate) fn of(text: &str) -> Self {
        let mut outline = Self::default();
        let mut previous = None;
        for (at, character) in text.char_indices() {
            if starts_word(previous, character) {
                outline.add(text.get(at..).unwrap_or_default());
            }
            previous = Some(character);
        }
        outline
    }

    /// Adds what the text begins with.
    fn add(&mut self, text: &str) {
        let mut hash: u32 = 0;
        for (index, character) in text.chars().take(4).enumerate() {
            hash = (hash ^ u32::from(character))
                .wrapping_mul(0x9e37_79b1)
                .rotate_left(15);
            let bit = match index {
                0 => hash % 64,
                1 => 64 + hash % 128,
                _ => 192 + hash % 128,
            };
            let part = usize::try_from(bit / 64).unwrap_or_default();
            if let Some(part) = self.0.get_mut(part) {
                *part |= 1 << (bit % 64);
            }
        }
    }
}

/// The address without its scheme and `www`.
pub(crate) fn after_www(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// The address without what makes no difference to people.
pub(crate) fn bare(address: &str) -> &str {
    let rest = after_www(address);
    rest.strip_suffix('/').unwrap_or(rest)
}

/// Lets every page through once, whatever its address looks like.
#[derive(Default)]
pub(crate) struct Once(HashSet<String>);

impl Once {
    pub(crate) fn is_new(&mut self, address: &str) -> bool {
        self.0.insert(bare(address).to_owned())
    }
}

fn is_word_start(text: &str, at: usize) -> bool {
    let (before, after) = text.split_at_checked(at).unwrap_or_default();
    let first = after.chars().next();
    first.is_some_and(|first| starts_word(before.chars().next_back(), first))
}

fn starts_word(previous: Option<char>, character: char) -> bool {
    character.is_alphanumeric()
        && (character >= FIRST_IDEOGRAPH || !previous.is_some_and(char::is_alphanumeric))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finds(input: &str, title: &str, address: &str) -> bool {
        let text = searched_text(title, address);
        let query = Query::new(input);
        let is_match = query.matches(&text);
        assert!(!is_match || query.may_match(&Outline::of(&text)), "{input}");
        is_match
    }

    #[test]
    fn words_match_from_their_beginning() {
        let page = |input| {
            finds(
                input,
                "Ferry timetable",
                "https://www.harbour.example/a-b?Ä=1",
            )
        };
        for input in [
            "ti",
            "TIMET",
            "fer tim",
            "tim fer",
            "harb",
            "www.harb",
            "https://www.harbour",
            "harbour.example/a",
            "b",
            "ä",
            "/a-",
            "\"ferry",
        ] {
            assert!(page(input), "{input}");
        }
        for input in ["", " ", "erry", "table", "https", "ferry x", "tim ble", "/"] {
            assert!(!page(input), "{input}");
        }
    }

    #[test]
    fn scripts_without_spaces_match_everywhere() {
        assert!(finds("時刻", "列車時刻表", "https://a.example"));
    }

    #[test]
    fn an_outline_rules_out_other_texts() {
        let outline = Outline::of(&searched_text(
            "Ferry timetable",
            "https://harbour.example/",
        ));
        assert!(Query::new("ferr").may_match(&outline));
        assert!(!Query::new("bicycle").may_match(&outline));
        assert!(Query::new("f").may_match(&outline));
        assert!(!Query::new("b").may_match(&outline));
        assert!(!Query::new("").may_match(&outline));
    }

    #[test]
    fn a_page_counts_once() {
        let mut once = Once::default();
        assert!(once.is_new("https://www.a.example/"));
        assert!(!once.is_new("http://a.example"));
        assert!(once.is_new("https://a.example/b"));
        assert!(Query::new("a.ex").begins("https://www.a.example/b"));
        assert!(!Query::new("exam").begins("https://www.a.example/b"));
    }
}
