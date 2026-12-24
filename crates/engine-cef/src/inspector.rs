//! Runs the isolated scripts of modules in the pages of tabs.
//!
//! Only the protocol of the developer tools can run a script beside the page's own ones, where the
//! page cannot reach it. A tab is connected to it as soon as a module needs that.

mod media;

use std::{collections::HashMap, sync::Arc};

use cef::{
    Browser, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost, ImplDevToolsMessageObserver,
    Registration, WrapDevToolsMessageObserver, rc::Rc, wrap_dev_tools_message_observer,
};
use meow_core::{IsolatedScript, Kept, PageCommand, ProfileEvent, TabId};
use meow_module_api::{
    Error, ErrorKind, UrlPattern,
    pages::{ScriptResult, ScriptRunId, ScriptWorld},
};
use serde_json::{Value, json};
use tracing::warn;

use crate::{
    page_code,
    state::{self, State},
};

/// The connection to one tab.
pub(crate) struct Inspector {
    browser: Browser,
    /// CEF reports to the observer as long as this exists.
    _registration: Option<Registration>,
    last_id: i32,
    /// What the answers with these numbers are for.
    waiting: HashMap<i32, Question>,
    scripts: Vec<Installed>,
    /// The environments of the modules in the current page.
    worlds: HashMap<String, World>,
    /// Collected while the state is borrowed, because CEF may answer at once.
    outbox: Vec<Value>,
}

struct Installed {
    code: Arc<str>,
    /// Chromium's name for the script, once it is known.
    identifier: Option<String>,
    is_wanted: bool,
}

enum Question {
    AddScript(Arc<str>),
    FindFrame {
        module: String,
    },
    CreateWorld {
        module: String,
    },
    /// With what the module handed over for it, which Chromium keeps until then.
    Evaluate(Option<ScriptRunId>, Kept),
    /// The pages of the tab, to go to the one at this position.
    Pages(u32),
    /// One of the steps to find out whether the page plays or records something.
    Media(media::Look),
}

/// What an answer leads to.
enum Outcome {
    Script(ScriptResult),
    /// The number of the question whether a page is in use, and the answer.
    Media(i32, bool),
}

enum World {
    /// Code that waits for the environment.
    Creating(Vec<Code>),
    Ready(Value),
}

struct Code {
    text: String,
    run: Option<ScriptRunId>,
    kept: Kept,
}

impl Inspector {
    fn connect(browser: &Browser, tab: TabId) -> Self {
        let host = browser.host();
        let mut inspector = Self {
            browser: browser.clone(),
            _registration: host
                .and_then(|host| host.add_dev_tools_message_observer(Some(&mut Answers::new(tab)))),
            last_id: 0,
            waiting: HashMap::new(),
            scripts: Vec::new(),
            worlds: HashMap::new(),
            outbox: Vec::new(),
        };
        // Scripts for new documents need it.
        inspector.ask("Page.enable", &json!({}), None);
        inspector
    }

    fn ask(&mut self, method: &str, parameters: &Value, question: Option<Question>) {
        self.last_id += 1;
        let id = self.last_id;
        self.waiting.extend(question.map(|question| (id, question)));
        self.outbox
            .push(json!({ "id": id, "method": method, "params": parameters }));
    }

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

    fn evaluate(&mut self, code: Code, context: Option<&Value>) {
        let mut parameters = json!({
            "expression": code.text,
            "awaitPromise": code.run.is_some(),
            "returnByValue": true,
        });
        if let (Some(context), Some(parameters)) = (context, parameters.as_object_mut()) {
            parameters.insert("contextId".to_owned(), context.clone());
        }
        let question = Question::Evaluate(code.run, code.kept);
        self.ask("Runtime.evaluate", &parameters, Some(question));
    }

    /// Runs code in the environment of a module, and creates that first if the page has none.
    fn evaluate_isolated(&mut self, module: &str, code: Code) {
        match self.worlds.get_mut(module) {
            Some(World::Creating(waiting)) => waiting.push(code),
            Some(World::Ready(context)) => {
                let context = context.clone();
                self.evaluate(code, Some(&context));
            }
            None => {
                let module = module.to_owned();
                self.worlds
                    .insert(module.clone(), World::Creating(vec![code]));
                let question = Question::FindFrame { module };
                self.ask("Page.getFrameTree", &json!({}), Some(question));
            }
        }
    }

    /// Continues with an answer. Returns the result if it was the last one.
    fn receive(&mut self, id: i32, succeeded: bool, answer: &Value) -> Option<Outcome> {
        match self.waiting.remove(&id)? {
            Question::AddScript(code) => {
                let identifier = answer
                    .get("identifier")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let mut scripts = self.scripts.iter_mut();
                if let Some(script) = scripts.find(|script| Arc::ptr_eq(&script.code, &code)) {
                    script.identifier = identifier;
                }
                if !succeeded {
                    warn!("a script of a module could not be added to a tab");
                }
                self.remove_unwanted();
            }
            Question::FindFrame { module } => {
                let parameters = json!({
                    "frameId": answer.pointer("/frameTree/frame/id"),
                    "worldName": world_name(&module),
                });
                let question = Question::CreateWorld { module };
                self.ask("Page.createIsolatedWorld", &parameters, Some(question));
            }
            Question::CreateWorld { module } => {
                let context = answer
                    .get("executionContextId")
                    .cloned()
                    .unwrap_or_default();
                let world = World::Ready(context.clone());
                if let Some(World::Creating(waiting)) = self.worlds.insert(module, world) {
                    for code in waiting {
                        self.evaluate(code, Some(&context));
                    }
                }
            }
            Question::Evaluate(run, _kept) => {
                let result = ScriptResult::new(run?, outcome(succeeded, answer));
                return Some(Outcome::Script(result));
            }
            Question::Pages(position) => {
                let entry = answer.pointer(&format!("/entries/{position}/id"));
                if let Some(entry) = entry {
                    let parameters = json!({ "entryId": entry });
                    self.ask("Page.navigateToHistoryEntry", &parameters, None);
                }
            }
            Question::Media(look) => return self.continue_look(look, answer),
        }
        None
    }

    /// Another page has replaced the one that everything so far was about. Returns the scripts
    /// that never get a result now.
    fn forget_page(&mut self) -> Vec<ScriptRunId> {
        let mut interrupted = Vec::new();
        self.waiting.retain(|_, question| match question {
            Question::AddScript(_) => true,
            Question::Evaluate(run, _) => {
                interrupted.extend(*run);
                false
            }
            Question::FindFrame { .. }
            | Question::CreateWorld { .. }
            | Question::Pages(_)
            | Question::Media(_) => false,
        });
        for world in std::mem::take(&mut self.worlds).into_values() {
            if let World::Creating(waiting) = world {
                interrupted.extend(waiting.into_iter().filter_map(|code| code.run));
            }
        }
        interrupted
    }
}

fn world_name(module: &str) -> String {
    format!("meow:{module}")
}

fn outcome(succeeded: bool, answer: &Value) -> Result<String, Error> {
    if !succeeded {
        return Err(Error::new(ErrorKind::Other, "the script could not run"));
    }
    if answer.get("exceptionDetails").is_some() {
        return Err(Error::new(ErrorKind::Other, "the script failed"));
    }
    Ok(answer
        .pointer("/result/value")
        .unwrap_or(&Value::Null)
        .to_string())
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

    fn connect_inspector(&self, tab: TabId, browser: &Browser) {
        let is_connected = self.inspectors.borrow().contains_key(&tab);
        if !is_connected {
            let inspector = Inspector::connect(browser, tab);
            self.inspectors.borrow_mut().insert(tab, inspector);
        }
    }

    pub(crate) fn run_in_page(
        &self,
        tab: TabId,
        module: &str,
        sites: &[UrlPattern],
        command: PageCommand,
        kept: Kept,
    ) {
        let Some(browser) = self.tab_browser(tab) else {
            return;
        };
        self.connect_inspector(tab, &browser);
        // Chromium keeps the code back while the tab is on its way to another page, and runs it there.
        let guard = page_code::guard(sites);
        let (text, run) = match command {
            PageCommand::Run { id, run } if run.world == ScriptWorld::Page => {
                let code = Code {
                    text: guard + &run.script,
                    run: Some(id),
                    kept,
                };
                self.with_inspector(tab, |inspector| inspector.evaluate(code, None));
                return;
            }
            PageCommand::Run { id, run } => (run.script, Some(id)),
            PageCommand::InsertStyle { id, css } => (page_code::insert_style(id, &css), None),
            PageCommand::RemoveStyle(id) => (page_code::remove_style(id), None),
            PageCommand::Message(json) => (page_code::receive(&json), None),
        };
        let text = guard + &text;
        let code = Code { text, run, kept };
        self.with_inspector(tab, |inspector| inspector.evaluate_isolated(module, code));
    }

    /// CEF itself only goes to the next page before or after the visible one.
    pub(crate) fn go_to_page(&self, tab: TabId, position: u32) {
        if let Some(browser) = self.tab_browser(tab) {
            self.connect_inspector(tab, &browser);
            self.with_inspector(tab, |inspector| {
                let question = Question::Pages(position);
                inspector.ask("Page.getNavigationHistory", &json!({}), Some(question));
            });
        }
    }

    /// The tab shows another page.
    pub(crate) fn page_replaced(&self, tab: TabId) {
        let interrupted = self.with_inspector(tab, Inspector::forget_page);
        for run in interrupted.into_iter().flatten() {
            let cause = Error::new(ErrorKind::Interrupted, "the page is gone");
            let result = ScriptResult::new(run, Err(cause));
            self.report_script(tab, result);
        }
    }

    fn report_script(&self, tab: TabId, result: ScriptResult) {
        if let Some(window) = self.window_of(tab) {
            self.emit_for_profile(window.profile.id, ProfileEvent::ScriptFinished(result));
        }
    }

    fn with_inspector<T>(&self, tab: TabId, action: impl FnOnce(&mut Inspector) -> T) -> Option<T> {
        let (result, browser, messages) = {
            let mut inspectors = self.inspectors.borrow_mut();
            let inspector = inspectors.get_mut(&tab)?;
            let result = action(inspector);
            let messages = std::mem::take(&mut inspector.outbox);
            (result, inspector.browser.clone(), messages)
        };
        if let Some(host) = browser.host() {
            for message in messages {
                host.send_dev_tools_message(Some(message.to_string().as_bytes()));
            }
        }
        Some(result)
    }
}

wrap_dev_tools_message_observer! {
    struct Answers {
        tab: TabId,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            id: i32,
            succeeded: i32,
            answer: Option<&[u8]>,
        ) {
            let answer = answer.and_then(|answer| serde_json::from_slice(answer).ok());
            let answer = answer.unwrap_or_default();
            state::with(|state| {
                let result = state.with_inspector(self.tab, |inspector| {
                    inspector.receive(id, succeeded != 0, &answer)
                });
                match result.flatten() {
                    Some(Outcome::Script(result)) => state.report_script(self.tab, result),
                    Some(Outcome::Media(number, is_used)) => state.receive_answer(number, is_used),
                    None => {}
                }
            });
        }
    }
}
