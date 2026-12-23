//! The files behind the pages and panels of modules.

use std::sync::{Arc, PoisonError, RwLock};

use meow_module_api::{Manifest, pages::Resource};
use meow_ui_protocol::Appearance;
use serde_json::json;

use super::{allowance::Kept, themes::ActiveTheme};
use crate::add_ons::ModuleSource;

/// Module pages have the address `meow://<module>/<path>`, so these names are taken.
pub(super) const RESERVED: [&str; 6] = ["history", "meow", "private", "settings", "ui", "warning"];

const SCHEME: &str = "meow://";
/// The attributes for colours in the files of the interface.
const DEFAULT_ATTRIBUTES: &str = "data-s2g-theme=\"keynote\" data-mode=\"dark\"";
const DOCTYPE: &str = "<!doctype";

/// Answers requests for `meow://<module>/`, on any thread.
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "it consists of modules")]
pub struct OwnPages {
    modules: RwLock<Arc<[(ModuleSource, Manifest)]>>,
    theme: Arc<ActiveTheme>,
}

/// A file for a page, with the rules for what the page may load.
#[derive(Debug)]
pub struct OwnFile {
    pub resource: Resource,
    /// The content security policy, if it needs one.
    pub policy: Option<&'static str>,
    /// Belongs to the file as long as it is in memory.
    pub kept: Kept,
}

/// Pages of add-ons must not get around the permissions of their add-on, which the user agreed to. So they
/// have no connection of their own.
const ADD_ON_POLICY: &str = "default-src 'self' 'unsafe-inline' data: blob:; connect-src 'self'; \
    frame-src 'none'; object-src 'none'; base-uri 'self'; form-action 'none'";

impl OwnPages {
    pub(super) fn new(theme: Arc<ActiveTheme>) -> Self {
        Self {
            modules: RwLock::default(),
            theme,
        }
    }

    pub(crate) fn without_modules(appearance: &Appearance) -> Self {
        let pages = Self::default();
        pages.theme.replace(appearance, "");
        pages
    }

    /// Gives a page of the interface its colours. They would otherwise change right after the page appears,
    /// because it only learns about them once its script runs.
    pub fn interface_page(&self, page: &str) -> String {
        page.replacen(DEFAULT_ATTRIBUTES, &self.theme.attributes(), 1)
    }

    pub(super) fn replace(&self, modules: Vec<(ModuleSource, Manifest)>) {
        let mut current = self.modules.write().unwrap_or_else(PoisonError::into_inner);
        *current = modules.into();
    }

    /// The file for an address. Documents also get the style of Meow and the channel to the module.
    pub fn answer(&self, address: &str) -> Option<OwnFile> {
        let (module, path) = split(address)?;
        // Reading a file takes a moment, in which a change must not have to wait.
        let modules = {
            let modules = self.modules.read().unwrap_or_else(PoisonError::into_inner);
            modules.clone()
        };
        let mut modules = modules.iter();
        let (source, manifest) = modules.find(|(_, manifest)| manifest.id == module)?;
        let resource = self.find(source, manifest, path)?;
        // A page can ask for many files and never read them.
        let kept = source.allowance().pass(resource.body.len()).ok()?;
        Some(OwnFile {
            resource,
            kept,
            policy: source.is_add_on().then_some(ADD_ON_POLICY),
        })
    }

    fn find(&self, source: &ModuleSource, manifest: &Manifest, path: &str) -> Option<Resource> {
        let mut pages = manifest.contributes.pages.iter();
        let page = pages.find(|page| page.path == path);
        let resource = source.file(page.map_or(path, |page| &page.file))?;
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
        ApiVersion, Module, ModuleEntry,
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
    fn pages_of_the_interface_start_with_the_chosen_colours() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src");
        let colors = json!({ "accent": "#ff8a5b", "background": "#1b2a41" });
        let start = |mode: &str| {
            let appearance = json!({ "mode": mode, "pitchBlack": colors, "light": colors });
            let pages = OwnPages::without_modules(&serde_json::from_value(appearance).unwrap());
            for file in std::fs::read_dir(folder).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|name| name == "html") {
                    let page = std::fs::read_to_string(&path).unwrap();
                    assert!(page.contains(DEFAULT_ATTRIBUTES), "{}", path.display());
                }
            }
            pages.interface_page(&format!("<html {DEFAULT_ATTRIBUTES}>"))
        };
        assert_eq!(start("dark"), format!("<html {DEFAULT_ATTRIBUTES}>"));
        assert_eq!(
            start("pitchBlack"),
            r##"<html data-s2g-theme="keynote" data-mode="pitchBlack" data-custom-accent="#ff8a5b">"##
        );
        assert_eq!(
            start("light"),
            r##"<html data-s2g-theme="daylight" data-mode="light" data-custom-accent="#ff8a5b" data-custom-background="#1b2a41">"##
        );
    }

    #[test]
    fn a_page_gets_its_title_and_the_style_of_meow() {
        let entry = ModuleEntry::new(manifest, || Box::new(Shelf)).with_files(file);
        let pages = OwnPages::default();
        pages.replace(vec![(ModuleSource::BuiltIn(entry), manifest())]);
        let body = |address: &str| {
            let body = pages.answer(address)?.resource.body.into_owned();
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
