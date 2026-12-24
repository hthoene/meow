//! Keeps the scripts that modules run in every page of a tab.

use std::sync::Arc;

use cef::Browser;
use meow_core::{IsolatedScript, TabId};
use serde_json::{Value, json};
use tracing::warn;

use super::{Inspector, Question, world_name};
use crate::{page_code, state::State};

pub(super) struct Installed {
    code: Arc<str>,
    /// Chromium's name for the script, once it is known.
    identifier: Option<String>,
    is_wanted: bool,
}

impl Inspector {
    /// Installs scripts that are missing and removes those that are not wanted any more.
    fn install(&mut self, scripts: &[IsolatedScript]) {
        for installed in &mut self.scripts {
            installed.is_wanted = scripts
                .iter()
                .any(|script| Arc::ptr_eq(&script.script, &installed.code));
        }
        for script in scripts {
            let mut installed = self.scripts.iter();
            if installed.any(|installed| Arc::ptr_eq(&installed.code, &script.script)) {
                continue;
            }
            self.scripts.push(Installed {
                code: script.script.clone(),
                identifier: None,
                is_wanted: true,
            });
            let parameters = json!({
                "source": page_code::isolated(script),
                "worldName": world_name(&script.module),
            });
            let question = Question::AddScript(script.script.clone());
            self.ask(
                "Page.addScriptToEvaluateOnNewDocument",
                &parameters,
                Some(question),
            );
        }
        self.remove_unwanted();
    }

    fn remove_unwanted(&mut self) {
        let is_removable = |script: &Installed| !script.is_wanted && script.identifier.is_some();
        let (removed, kept) = std::mem::take(&mut self.scripts)
            .into_iter()
            .partition(is_removable);
        self.scripts = kept;
        let removed: Vec<Installed> = removed;
        for identifier in removed.into_iter().filter_map(|script| script.identifier) {
            let parameters = json!({ "identifier": identifier });
            self.ask(
                "Page.removeScriptToEvaluateOnNewDocument",
                &parameters,
                None,
            );
        }
    }

    /// Chromium has answered to a new script.
    pub(super) fn confirm_script(&mut self, code: &Arc<str>, succeeded: bool, answer: &Value) {
        let identifier = answer
            .get("identifier")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut scripts = self.scripts.iter_mut();
        if let Some(script) = scripts.find(|script| Arc::ptr_eq(&script.code, code)) {
            script.identifier = identifier;
        }
        if !succeeded {
            warn!("a script of a module could not be added to a tab");
        }
        self.remove_unwanted();
    }
}

impl State {
    /// Gives a new tab the scripts of all modules.
    pub(crate) fn inspect(&self, tab: TabId, browser: &Browser, scripts: &[IsolatedScript]) {
        let is_connected = self.inspectors.borrow().contains_key(&tab);
        if !is_connected && scripts.is_empty() {
            return;
        }
        self.connect_inspector(tab, browser);
        self.with_inspector(tab, |inspector| inspector.install(scripts));
    }
}
