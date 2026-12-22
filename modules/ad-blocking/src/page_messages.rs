//! Answers the script in web pages, see `page.js`.
//!
//! Lists contain thousands of rules that hide any element with a certain class or id. Adding them all to
//! every page would cost time and memory. Instead the script reports which names a page really uses.

use std::{collections::HashSet, sync::Arc};

use adblock::Engine;
use meow_module_api::{Context, Result, ui::PageMessage};
use serde::{Deserialize, Serialize};

use crate::{
    page_hook::{as_style, hiding_style},
    protection::Protection,
};

/// Longer messages do not come from the script in this form.
const MAX_MESSAGE_LENGTH: usize = 1 << 20;

/// Names of elements that are new on a page.
#[derive(Deserialize)]
struct NewNames {
    classes: Vec<String>,
    ids: Vec<String>,
    /// The page asks for the first time.
    #[serde(default)]
    first: bool,
}

/// What the script has to know about its page.
#[derive(Serialize)]
struct Instructions<'a> {
    /// Rules that need more than CSS, each as JSON.
    rules: Vec<&'a String>,
    /// Whether to report further names.
    observe: bool,
}

/// Rules for one page.
struct Page {
    url: String,
    engine: Arc<Engine>,
    exceptions: HashSet<String>,
    special_rules: HashSet<String>,
    observe: bool,
}

/// Keeps the rules of the page that asked last, because a page usually asks several times in a row.
#[derive(Default)]
pub(crate) struct PageMessages {
    last: Option<Page>,
}

impl PageMessages {
    pub(crate) fn answer(
        &mut self,
        context: &Context,
        protection: &Protection,
        message: &PageMessage,
    ) -> Result<()> {
        if !message.main_frame || message.json.len() > MAX_MESSAGE_LENGTH {
            return Ok(());
        }
        let Ok(names) = serde_json::from_str::<NewNames>(&message.json) else {
            return Ok(());
        };
        let host = host_of(&message.url);
        let Some(engine) = protection.engine_for_elements(&host) else {
            return Ok(());
        };
        let page = self.page(&message.url, engine);
        let pages = context.pages()?;
        if names.first {
            let instructions = Instructions {
                rules: page.special_rules.iter().collect(),
                observe: page.observe,
            };
            if let Ok(json) = serde_json::to_string(&instructions) {
                pages.post_message(message.tab, &json)?;
            }
        }
        if page.observe {
            let engine = &page.engine;
            let selectors =
                engine.hidden_class_id_selectors(names.classes, names.ids, &page.exceptions);
            let style = hiding_style(&selectors);
            if !style.is_empty() {
                pages.insert_style(message.tab, &style)?;
            }
        }
        Ok(())
    }

    pub(crate) fn forget(&mut self) {
        self.last = None;
    }

    fn page(&mut self, url: &str, engine: Arc<Engine>) -> &Page {
        let last = self.last.take();
        let known = last.filter(|page| page.url == url && Arc::ptr_eq(&page.engine, &engine));
        self.last.insert(known.unwrap_or_else(|| {
            let resources = engine.url_cosmetic_resources(url);
            let mut special_rules = resources.procedural_actions;
            special_rules.retain(|rule| as_style(rule).is_none());
            Page {
                url: url.to_owned(),
                engine,
                exceptions: resources.exceptions,
                special_rules,
                observe: !resources.generichide,
            }
        }))
    }
}

/// Host of a web address in lower case, or nothing.
pub(crate) fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    host.split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}
