//! The files behind the pages and panels of modules.

use std::sync::Arc;

use meow_module_api::{Manifest, ModuleEntry, pages::Resource};
use serde_json::json;

use super::themes::ActiveTheme;

/// Module pages have the address `meow://<module>/<path>`, so these names are taken.
pub(super) const RESERVED: [&str; 3] = ["settings", "ui", "warning"];

const SCHEME: &str = "meow://";
const DOCTYPE: &str = "<!doctype";

/// Answers requests for `meow://<module>/`, on any thread.
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "it consists of modules")]
pub struct OwnPages {
    modules: Vec<(ModuleEntry, Manifest)>,
    theme: Arc<ActiveTheme>,
}

impl OwnPages {
    pub(super) const fn new(
        modules: Vec<(ModuleEntry, Manifest)>,
        theme: Arc<ActiveTheme>,
    ) -> Self {
        Self { modules, theme }
    }

    /// The file for an address. Documents also get the style of Meow and the channel to the module.
    pub fn answer(&self, address: &str) -> Option<Resource> {
        let (module, path) = split(address)?;
        let mut modules = self.modules.iter();
        let (entry, manifest) = modules.find(|(_, manifest)| manifest.id == module)?;
        let mut pages = manifest.contributes.pages.iter();
        let page = pages.find(|page| page.path == path);
        let resource = entry.file(page.map_or(path, |page| &page.file))?;
        if !resource.mime.starts_with("text/html") {
            return Some(resource);
        }
        let title = page.map(|page| manifest.translate(&self.theme.language(), &page.title));
        let head = self.head(title.as_deref());
        let start = end_of_doctype(&resource.body);
        let (doctype, rest) = resource.body.split_at_checked(start)?;
        let body = [doctype, head.as_bytes(), rest].concat();
        Some(Resource::new(resource.mime, body))
    }

    /// Belongs in front of everything else. Meow answers for the folder `meow` at every address.
    fn head(&self, title: Option<&str>) -> String {
        let title = title.map_or_default(|title| format!("<title>{}</title>", escaped(title)));
        let appearance = json!(self.theme.appearance()).to_string();
        format!(
            "{title}<link rel=\"stylesheet\" href=\"/meow/module-page.css\">\
            <script src=\"/meow/module-page.js\" data-appearance=\"{}\"></script>",
            escaped(&appearance)
        )
    }
}

/// The module and the path, without query and fragment.
pub(super) fn split(address: &str) -> Option<(&str, &str)> {
    let address = address.split(['?', '#']).next()?;
    address.strip_prefix(SCHEME)?.split_once('/')
}

pub(super) fn address(module: &str, path: &str) -> String {
    format!("{SCHEME}{module}/{path}")
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('"', "&quot;")
}

/// Without the type in front, the page would be shown like one from the nineties.
fn end_of_doctype(page: &[u8]) -> usize {
    let has_type = page.get(..DOCTYPE.len());
    let has_type = has_type.is_some_and(|start| start.eq_ignore_ascii_case(DOCTYPE.as_bytes()));
    let end = page.iter().position(|byte| *byte == b'>');
    end.filter(|_| has_type).map_or(0, |end| end + 1)
}

#[cfg(test)]
mod tests {
    use meow_module_api::{
        ApiVersion, Module,
        contribute::{Contributions, OwnPage},
    };

    use super::*;

    struct Shelf;

    impl Module for Shelf {}

    fn manifest() -> Manifest {
        let page = OwnPage::new("index", "Books & more", "pages/shelf.html");
        Manifest::new("shelf", "Shelf", "1.0.0", ApiVersion::CURRENT)
            .contributes(Contributions::new().pages([page]))
    }

    fn file(path: &str) -> Option<Resource> {
        match path {
            "pages/shelf.html" => Some(Resource::new("text/html", &b"<!DOCTYPE html><p>Hi"[..])),
            "a.css" => Some(Resource::new("text/css", &b"p{}"[..])),
            _ => None,
        }
    }

    #[test]
    fn a_page_gets_its_title_and_the_style_of_meow() {
        let entry = ModuleEntry::new(manifest, || Box::new(Shelf)).with_files(file);
        let pages = OwnPages::new(vec![(entry, manifest())], Arc::default());
        let body = |address: &str| {
            let body = pages.answer(address)?.body.into_owned();
            Some(String::from_utf8(body).unwrap())
        };
        let page = body("meow://shelf/index?a#b").unwrap();
        assert!(page.starts_with("<!DOCTYPE html><title>Books &amp; more</title><link "));
        assert!(page.ends_with("</script><p>Hi"));
        assert_eq!(body("meow://shelf/a.css").as_deref(), Some("p{}"));
        assert_eq!(body("meow://shelf/other"), None);
        assert_eq!(body("meow://settings/index"), None);
    }
}
