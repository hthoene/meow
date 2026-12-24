//! Names that websites choose for themselves. Nobody checks them, so they must neither look like another
//! website nor contain anything that the system understands as more than a name.

use meow_ui_protocol::WebsiteName;

const MAX_CHARACTERS: usize = 40;
/// Shorter names of websites are found in too many words.
const SHORTEST_PART: usize = 3;

/// Characters that nobody sees, or that change the order of others.
fn is_invisible(character: char) -> bool {
    character.is_control()
        || matches!(character,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Leaves one line of visible text, or the website if the name is empty or claims to be another one.
pub(super) fn clean(name: &str, website: &WebsiteName) -> String {
    let visible: String = name
        .chars()
        .map(|character| {
            if character.is_whitespace() {
                ' '
            } else {
                character
            }
        })
        .filter(|character| !is_invisible(*character))
        .collect();
    let words = visible.split_whitespace();
    let is_misleading = words.clone().any(|word| names_other_website(word, website));
    let name = words.collect::<Vec<_>>().join(" ");
    if name.is_empty() || is_misleading {
        return website.domain.clone();
    }
    if name.chars().count() <= MAX_CHARACTERS {
        return name;
    }
    let short: String = name.chars().take(MAX_CHARACTERS - 1).collect();
    format!("{}…", short.trim_end())
}

fn names_other_website(word: &str, website: &WebsiteName) -> bool {
    let word = word.replace(['。', '．', '｡', '․'], ".").to_lowercase();
    let host = word.trim_matches(|character: char| !character.is_alphanumeric());
    let host = host.split(['/', ':', '@']).next().unwrap_or_default();
    // Many names contain a dot without being an address.
    let is_known = psl::suffix(host.as_bytes()).is_some_and(|suffix| suffix.is_known());
    let domain = psl::domain_str(host).filter(|_| is_known);
    domain.is_some_and(|domain| domain != website.domain)
}

/// The name for places that do not show the website beside it.
pub(super) fn title(name: &str, website: &WebsiteName) -> String {
    if belongs(name, website) {
        name.to_owned()
    } else {
        format!("{name} ({})", website.domain)
    }
}

/// Whether the name contains that of the website, like "Example Mail" at `mail.example.org`.
fn belongs(name: &str, website: &WebsiteName) -> bool {
    let name = name.to_lowercase();
    if name.contains(&website.domain) {
        return true;
    }
    let part = website.domain.split('.').next().unwrap_or_default();
    let is_letter = |character: &char| character.is_alphanumeric();
    let compact: String = name.chars().filter(is_letter).collect();
    let part: String = part.chars().filter(is_letter).collect();
    let mut words = name.split(|character: char| !character.is_alphanumeric());
    words.any(|word| word == part) || (part.len() >= SHORTEST_PART && compact.contains(&part))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::website::website_name;

    fn shown(name: &str, address: &str) -> String {
        let website = website_name(address).unwrap();
        title(&clean(name, &website), &website)
    }

    #[test]
    fn a_name_is_one_line_that_tells_whose_website_it_is() {
        let example = "https://www.railguide.example/";
        for (name, address, expected) in [
            ("Railguide", example, "Railguide"),
            (" Rail\u{202e}guide\n\t Go ", example, "Railguide Go"),
            ("", example, "railguide.example"),
            ("\u{200b}", example, "railguide.example"),
            ("PayPal", example, "PayPal (railguide.example)"),
            ("paypal.com", example, "railguide.example"),
            ("Pay at paypal．com!", example, "railguide.example"),
            ("Railguide.example", example, "Railguide.example"),
            ("Node.js", example, "Node.js (railguide.example)"),
            ("X", "https://x.com/", "X"),
            ("Exxon", "https://x.com/", "Exxon (x.com)"),
            ("Notes", "http://localhost:3000/", "Notes (localhost:3000)"),
        ] {
            assert_eq!(shown(name, address), expected);
        }
        assert_eq!(shown(&"railguide ".repeat(9), example).chars().count(), 40);
    }
}
