//! Chooses the styles and scripts for each page before it is shown.

use std::{fmt::Write, sync::Arc};

use adblock::{
    Engine,
    filters::cosmetic::{CosmeticFilterAction, CosmeticFilterOperator},
};
use meow_module_api::pages::{Document, DocumentHook, Injection};
use meow_module_lists::Sites;
use serde::Deserialize;

pub(crate) struct PageHook {
    engine: Arc<Engine>,
    allowed_sites: Arc<Sites>,
    hide_elements: bool,
}

impl PageHook {
    pub(crate) const fn new(
        engine: Arc<Engine>,
        allowed_sites: Arc<Sites>,
        hide_elements: bool,
    ) -> Self {
        Self {
            engine,
            allowed_sites,
            hide_elements,
        }
    }
}

impl DocumentHook for PageHook {
    fn on_document(&self, document: &Document<'_>) -> Injection {
        if self.allowed_sites.contains(document.page_host) {
            return Injection::new();
        }
        let resources = self.engine.url_cosmetic_resources(document.url);
        let mut injection = Injection::new();
        if self.hide_elements {
            let mut style = hiding_style(&resources.hide_selectors);
            for rule in &resources.procedural_actions {
                if let Some((selector, declarations)) = as_style(rule) {
                    push_rule(&mut style, &selector, &declarations);
                }
            }
            if !style.is_empty() {
                injection.styles.push(style.into());
            }
        }
        if !resources.injected_script.is_empty() {
            // The function keeps the names of the scripts away from the page.
            let script = format!("(function() {{\n{}\n}})();", resources.injected_script);
            injection.scripts.push(script.into());
        }
        injection
    }
}

/// A rule that needs more than a selector.
#[derive(Deserialize)]
struct SpecialRule {
    selector: Vec<CosmeticFilterOperator>,
    action: Option<CosmeticFilterAction>,
}

/// Selector and declarations of a special rule that CSS alone can express.
pub(crate) fn as_style(rule: &str) -> Option<(String, String)> {
    let mut rule: SpecialRule = serde_json::from_str(rule).ok()?;
    let last = rule.selector.pop()?;
    let (CosmeticFilterOperator::CssSelector(selector), true) = (last, rule.selector.is_empty())
    else {
        return None;
    };
    match rule.action {
        Some(CosmeticFilterAction::Style(declarations)) => Some((selector, declarations)),
        None => Some((selector, HIDDEN.to_owned())),
        Some(_) => None,
    }
}

const HIDDEN: &str = "display:none!important";

/// A style sheet that hides everything the selectors match.
pub(crate) fn hiding_style<'a>(selectors: impl IntoIterator<Item = &'a String>) -> String {
    let mut style = String::new();
    for selector in selectors {
        push_rule(&mut style, selector, HIDDEN);
    }
    style
}

/// Appends a rule of its own per selector, because one invalid selector would disable all others next to it.
fn push_rule(style: &mut String, selector: &str, declarations: &str) {
    let breaks_out = |text: &str| text.contains(['{', '}']) || text.contains("/*");
    if !breaks_out(selector) && !breaks_out(declarations) {
        // Writing into a string cannot fail.
        let _ = writeln!(style, "{selector}{{{declarations}}}");
    }
}
