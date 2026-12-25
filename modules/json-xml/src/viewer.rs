//! Chooses the documents.

use meow_module_api::pages::{Document, DocumentViewer, View};

const SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/json-xml.js"));
const STYLE: &str = include_str!(concat!(env!("OUT_DIR"), "/json-xml.css"));

/// Reading and drawing a longer text would take noticeably long.
const LONGEST_TEXT: usize = 20_000_000;

pub(crate) struct Viewer {
    view: View,
}

impl Viewer {
    pub(crate) fn new() -> Self {
        let script = format!("{SCRIPT}\nreturn jsonXml.show(page);");
        Self {
            view: View::new(script).style(STYLE).longest_text(LONGEST_TEXT),
        }
    }
}

impl DocumentViewer for Viewer {
    fn view(&self, document: &Document<'_>) -> Option<View> {
        (document.main_frame && is_wanted(document)).then(|| self.view.clone())
    }
}

fn is_wanted(document: &Document<'_>) -> bool {
    let mime = document.mime;
    if mime == "text/plain" {
        // Many websites send files this way, for example those with source code.
        return ["json", "xml"].contains(&&*extension(document.url));
    }
    let format = mime.rsplit(['/', '+']).next().unwrap_or_default();
    // Pictures and pages can be XML as well.
    let is_shown = mime.starts_with("image/") || mime == "application/xhtml+xml";
    !is_shown && ["json", "xml"].contains(&format)
}

/// In lower case, without query and fragment.
fn extension(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or_default();
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.unwrap_or_default().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use meow_module_api::tabs::TabId;

    use super::*;

    fn is_shown(mime: &str, url: &str) -> bool {
        let mut document = Document::new(url, "", TabId::from_raw(1));
        document.mime = mime;
        Viewer::new().view(&document).is_some()
    }

    #[test]
    fn documents_are_chosen_by_their_type() {
        for mime in [
            "application/json",
            "text/json",
            "application/geo+json",
            "application/xml",
            "text/xml",
        ] {
            assert!(is_shown(mime, "https://a.example/data"), "{mime}");
        }
        for mime in [
            "text/html",
            "application/xhtml+xml",
            "image/svg+xml",
            "text/csv",
            "application/pdf",
        ] {
            assert!(!is_shown(mime, "https://a.example/data.json"), "{mime}");
        }
    }

    #[test]
    fn plain_text_is_chosen_by_its_address() {
        let is_shown = |url| is_shown("text/plain", url);
        assert!(is_shown("https://a.example/b/data.json"));
        assert!(is_shown("https://a.example/DATA.XML?raw=1#a.txt"));
        assert!(is_shown("file:///home/a/b.json"));
        assert!(!is_shown("https://a.example/data.txt?c=.json"));
        assert!(!is_shown("https://a.example/json"));
        assert!(!is_shown("https://a.json/"));
        assert!(!is_shown("https://a.json/readme"));
    }
}
