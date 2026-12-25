//! The search engines and how to ask them.

use std::fmt::Write;

use meow_ui_protocol::{SearchAddress, SearchEngine, SearchSettings};
use url::form_urlencoded;

use crate::query::after_www;

/// Longer selections would fill the screen.
const MAX_TITLE_CHARACTERS: usize = 50;

/// What Meow knows about a search engine. Addresses have `%s` in the place of the terms.
pub(crate) struct Provider {
    name: &'static str,
    search: &'static str,
    /// Answers with the terms and a list of suggestions as JSON.
    suggestions: &'static str,
}

const GOOGLE: Provider = Provider {
    name: "Google",
    search: "https://www.google.com/search?q=%s",
    suggestions: "https://www.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&q=%s",
};
const DUCK_DUCK_GO: Provider = Provider {
    name: "DuckDuckGo",
    search: "https://duckduckgo.com/?q=%s",
    suggestions: "https://duckduckgo.com/ac/?type=list&q=%s",
};
const STARTPAGE: Provider = Provider {
    name: "Startpage",
    search: "https://www.startpage.com/sp/search?query=%s",
    suggestions: "https://www.startpage.com/osuggestions?q=%s",
};
const ECOSIA: Provider = Provider {
    name: "Ecosia",
    search: "https://www.ecosia.org/search?q=%s",
    suggestions: "https://ac.ecosia.org/autocomplete?type=list&q=%s",
};
const BING: Provider = Provider {
    name: "Bing",
    search: "https://www.bing.com/search?q=%s",
    suggestions: "https://www.bing.com/osjson.aspx?query=%s",
};

/// The search engine of the user.
#[derive(Clone, Copy)]
pub(crate) enum Search<'a> {
    Known(&'static Provider),
    Own(&'a SearchAddress),
}

impl<'a> Search<'a> {
    pub(crate) fn new(settings: &'a SearchSettings) -> Self {
        match (settings.engine, &settings.own_address) {
            (SearchEngine::Own, Some(address)) => Self::Own(address),
            (SearchEngine::Google | SearchEngine::Own, _) => Self::Known(&GOOGLE),
            (SearchEngine::DuckDuckGo, _) => Self::Known(&DUCK_DUCK_GO),
            (SearchEngine::Startpage, _) => Self::Known(&STARTPAGE),
            (SearchEngine::Ecosia, _) => Self::Known(&ECOSIA),
            (SearchEngine::Bing, _) => Self::Known(&BING),
        }
    }

    pub(crate) fn name(&self) -> &'a str {
        match self {
            Self::Known(provider) => provider.name,
            Self::Own(address) => address.website(),
        }
    }

    /// Where the results for these terms are.
    pub(crate) fn address(&self, terms: &str) -> String {
        fill(self.template(), terms)
    }

    fn template(&self) -> &str {
        match self {
            Self::Known(provider) => provider.search,
            Self::Own(address) => address.as_str(),
        }
    }

    /// What the user searched for, if this is a page with results.
    pub(crate) fn terms(&self, address: &str) -> Option<String> {
        let (before, _) = self.template().split_once(SearchAddress::TERMS)?;
        let (before, address) = (after_www(before), after_www(address));
        let rest = if let Some((page, query)) = before.split_once('?') {
            let (found, parameters) = address.split_once('?')?;
            let name = query.rsplit('&').next()?;
            let mut parameters = parameters.split(['&', '#']);
            let value = parameters.find_map(|parameter| parameter.strip_prefix(name))?;
            (found == page).then_some(value)?
        } else {
            let rest = address.strip_prefix(before)?;
            rest.split(['/', '?', '#']).next()?
        };
        let encoded = format!("={rest}");
        let (_, terms) = form_urlencoded::parse(encoded.as_bytes()).next()?;
        Some(terms.into_owned())
    }

    /// Where to ask for suggestions. Nobody knows that about an own address.
    pub(crate) fn suggestions(&self, terms: &str) -> Option<String> {
        match self {
            Self::Known(provider) => Some(fill(provider.suggestions, terms)),
            Self::Own(_) => None,
        }
    }

    /// The entry of the context menu that searches for a selection.
    pub(crate) fn title(&self, selection: &str, language: &str) -> String {
        let terms = selection.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut shown: String = terms.chars().take(MAX_TITLE_CHARACTERS).collect();
        if shown.len() < terms.len() {
            shown.push('…');
        }
        let name = self.name();
        if language.split('-').next() == Some("de") {
            format!("Mit {name} nach „{shown}“ suchen")
        } else {
            format!("Search with {name} for “{shown}”")
        }
    }
}

/// Reads the answer of a search engine, `["terms", ["suggestion", …], …]`.
pub(crate) fn read_suggestions(answer: &[u8]) -> Vec<String> {
    let answer: serde_json::Value = serde_json::from_slice(answer).unwrap_or_default();
    let list = answer.get(1).and_then(serde_json::Value::as_array);
    let texts = list.into_iter().flatten().filter_map(|text| text.as_str());
    texts.map(|text| text.trim().to_owned()).collect()
}

fn fill(address: &str, terms: &str) -> String {
    let (before, after) = address
        .split_once(SearchAddress::TERMS)
        .unwrap_or((address, ""));
    // A plus only stands for a space in the query.
    let space = if before.contains('?') { "+" } else { "%20" };
    let mut filled = String::from(before);
    for byte in terms.trim().bytes() {
        match byte {
            b' ' => filled.push_str(space),
            b'-' | b'.' | b'_' | b'~' => filled.push(byte.into()),
            _ if byte.is_ascii_alphanumeric() => filled.push(byte.into()),
            // Writing into a string cannot fail.
            _ => drop(write!(filled, "%{byte:02X}")),
        }
    }
    filled + after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(engine: SearchEngine, own_address: Option<&str>) -> SearchSettings {
        SearchSettings {
            engine,
            own_address: own_address.map(|own| own.to_owned().try_into().unwrap()),
            suggests: true,
            completes: true,
        }
    }

    #[test]
    fn terms_take_their_place_in_the_address() {
        let own = |address| settings(SearchEngine::Own, Some(address));
        let query = own("https://www.search.example/?q=%s&lang=en");
        let search = Search::new(&query);
        assert_eq!(
            search.address(" what is größe? "),
            "https://www.search.example/?q=what+is+gr%C3%B6%C3%9Fe%3F&lang=en"
        );
        assert_eq!(search.name(), "search.example");
        assert_eq!(search.suggestions("a"), None);
        let path = own("https://wiki.example/find/%s");
        let address = Search::new(&path).address("a/b c");
        assert_eq!(address, "https://wiki.example/find/a%2Fb%20c");
    }

    #[test]
    fn a_page_with_results_tells_its_terms() {
        let own = |address| settings(SearchEngine::Own, Some(address));
        let google = settings(SearchEngine::Google, None);
        let terms = |settings, address| Search::new(settings).terms(address);
        let found = terms(
            &google,
            "https://www.google.com/search?hl=de&q=gr%C3%B6%C3%9Fe+a#x",
        );
        assert_eq!(found.as_deref(), Some("größe a"));
        for other in [
            "https://www.google.com/maps?q=a",
            "https://www.google.com/search?hl=de",
        ] {
            assert_eq!(terms(&google, other), None);
        }
        let path = own("https://wiki.example/find/%s");
        let found = terms(&path, "https://www.wiki.example/find/a%2Fb%20c?page=2");
        assert_eq!(found.as_deref(), Some("a/b c"));
    }

    #[test]
    fn google_searches_until_there_is_an_own_address() {
        let settings = settings(SearchEngine::Own, None);
        assert_eq!(Search::new(&settings).name(), "Google");
    }

    #[test]
    fn a_menu_shows_the_beginning_of_a_long_selection() {
        let settings = settings(SearchEngine::Ecosia, None);
        let title = |text: &str, language| Search::new(&settings).title(text, language);
        assert_eq!(
            title(" old\n maps ", "en-US"),
            "Search with Ecosia for “old maps”"
        );
        assert_eq!(title("Karte", "de"), "Mit Ecosia nach „Karte“ suchen");
        let long = title(&"ä".repeat(60), "en");
        assert!(long.ends_with(&format!("“{}…”", "ä".repeat(50))));
    }

    #[test]
    fn suggestions_are_read_from_any_answer() {
        let answer = r#"["ti",["tide table"," tickets ",7],[],{"x":1}]"#;
        assert_eq!(
            read_suggestions(answer.as_bytes()),
            ["tide table", "tickets"]
        );
        assert!(read_suggestions(b"<html>").is_empty());
        assert!(read_suggestions(b"[\"ti\"]").is_empty());
    }
}
