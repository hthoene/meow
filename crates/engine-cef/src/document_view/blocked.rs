//! Shows documents whose website forbids all scripts, such as the plain files on GitHub.
//!
//! Such a rule is only about what belongs to the document. An environment beside it is free of that, but only
//! the protocol of the developer tools can create one.

use cef::{Browser, CefString, ImplBrowser, ImplFrame};
use meow_core::{TabId, host_of};
use meow_module_api::{pages::Document, tabs};
use serde_json::Value;

use super::{Access, PREPARE, ViewReport, describe};
use crate::state::State;

/// The environment beside a document. No module can be called this, because of the space.
pub(crate) const BESIDE: &str = "document view";
/// The function that hands a report over. Only that environment has it.
pub(crate) const REPORT: &str = "meowReport";

impl State {
    pub(super) fn show_beside(&self, tab: TabId, browser: &Browser, kind: &str) {
        let Some(window) = self.window_of(tab) else {
            return;
        };
        let frame = browser.main_frame();
        let address = frame.map_or_default(|frame| CefString::from(&frame.url()).to_string());
        let mut document = Document::new(
            &address,
            host_of(&address),
            tabs::TabId::from_raw(tab.0.into()),
        );
        document.mime = kind;
        let shown = window.profile.hooks.get();
        let Some(shown) = shown.and_then(|hooks| hooks.view(&document)) else {
            return;
        };
        let mut page = describe(&shown);
        if let Some(page) = page.as_object_mut() {
            page.remove("script");
            page.insert("kind".to_owned(), kind.into());
        }
        let script = &shown.view.script;
        // The environment outlives the visit if Chromium keeps the page to go back to it.
        let code = format!(
            "globalThis.meowView ??= {PREPARE}({page}, (page) => {{\n{script}\n}}, \
             (...report) => {REPORT}(JSON.stringify(report))); 0"
        );
        self.connect_inspector(tab, browser);
        self.with_inspector(tab, |inspector| {
            inspector.evaluate_isolated(BESIDE, code.into());
        });
    }

    pub(super) fn command_beside(&self, tab: TabId, name: &str, value: &str) {
        let code = format!(
            "globalThis.meowView?.({}, {}); 0",
            Value::from(name),
            Value::from(value)
        );
        self.with_inspector(tab, |inspector| {
            inspector.evaluate_isolated(BESIDE, code.into());
        });
    }

    /// Something happened in the page of a tab, of which only the reports of a view matter.
    pub(crate) fn receive_from_beside(&self, tab: TabId, event: &Value) {
        let text = |name| event.get(name).and_then(Value::as_str).unwrap_or_default();
        if text("name") != REPORT {
            return;
        }
        let report: Value = serde_json::from_str(text("payload")).unwrap_or_default();
        let number = |index| report.get(index).and_then(Value::as_f64);
        let report = match report.get(0).and_then(Value::as_str) {
            Some("shown") => ViewReport::Shown(Access::Beside),
            Some("search") => ViewReport::Search,
            Some("found") => ViewReport::found(|index| number(index).unwrap_or_default()),
            _ => return,
        };
        if let Some(browser) = self.tab_browser(tab) {
            self.receive_from_view(tab, &browser, &report);
        }
    }
}
