//! The browser as one module sees it.
//!
//! Everything here can be called on any thread. What has to happen on the UI thread is posted there.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, Instant},
};

use meow_module_api::{
    Error, LogLevel, Result, UrlPattern,
    contribute::Contributions,
    downloads::Downloads,
    host::{Host, HostInfo},
    navigation::NavigationGuard,
    network::{FetchId, FetchRequest, Http, Network, RequestFilter, Rule},
    pages::{
        DocumentHook, DocumentViewer, PageScript, Pages, ScriptRun, ScriptRunId, ScriptWorld,
        StyleId,
    },
    settings::{SettingValue, Settings},
    storage::{Scan, Storage, StorageChange},
    system::{Clipboard, Timers},
    tabs::{TabId, Tabs},
    theme::Themes,
    ui::{SurfaceId, Ui},
};
use tracing::{debug, error, info, warn};

use super::{
    allowance::{Allowance, Kept},
    download_list::DownloadList,
    mailbox::{Mailbox, Task},
    options::ModuleOptions,
    rules::RuleSet,
    storage::ModuleStorage,
    surfaces::Surfaces,
    tab_list::TabList,
    themes::ActiveTheme,
    timers::ModuleTimers,
    web_hooks::{Hooks, WebHooks, matches_any},
    weight::Weight,
    worker::Message,
};
use crate::PageCommand;

/// What all modules share.
#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) hooks: Arc<WebHooks>,
    pub(crate) mailbox: Arc<Mailbox>,
    pub(crate) tabs: Arc<TabList>,
    pub(crate) theme: Arc<ActiveTheme>,
    clipboard: Arc<dyn Clipboard + Send + Sync>,
    pub(crate) surfaces: Arc<Surfaces>,
    pub(crate) downloads: Arc<DownloadList>,
    last_id: Arc<AtomicU64>,
}

impl Shared {
    pub(crate) fn new(clipboard: Arc<dyn Clipboard + Send + Sync>) -> Self {
        let theme = Arc::<ActiveTheme>::default();
        Self {
            hooks: Arc::new(WebHooks::new(theme.clone())),
            mailbox: Arc::default(),
            tabs: Arc::default(),
            downloads: Arc::default(),
            theme,
            surfaces: Arc::default(),
            clipboard,
            last_id: Arc::default(),
        }
    }

    fn next_id(&self) -> u64 {
        self.last_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(crate) fn next_surface(&self) -> SurfaceId {
        SurfaceId::from_raw(self.next_id())
    }
}

pub(crate) struct ModuleHost {
    pub(crate) info: HostInfo,
    /// The number that [`Modules`](super::Modules) gave this start of the module.
    pub(crate) index: usize,
    pub(crate) module: Arc<str>,
    /// Nobody checked what an add-on writes into messages.
    pub(crate) is_add_on: bool,
    pub(crate) sites: Arc<[UrlPattern]>,
    /// What it adds to the interface.
    pub(crate) shown: Contributions,
    pub(crate) options: Arc<ModuleOptions>,
    pub(crate) storage: Arc<ModuleStorage>,
    pub(crate) allowance: Allowance,
    pub(crate) timers: ModuleTimers,
    pub(crate) shared: Shared,
    pub(crate) inbox: Sender<Message>,
}

impl ModuleHost {
    fn next_id(&self) -> u64 {
        self.shared.next_id()
    }

    pub(crate) fn change_hooks<T>(&self, change: impl FnOnce(&mut Hooks) -> T) -> Result<T> {
        let changed = self.shared.hooks.update(self.index, change);
        changed.ok_or_else(|| Error::not_found("the module"))
    }

    /// Asks the UI thread for something. `content_bytes` is the size of what the module wrote for it.
    pub(super) fn post(&self, content_bytes: usize, task: Task) -> Result<()> {
        let kept = self.allowance.pass(content_bytes)?;
        self.shared.mailbox.post(task, kept);
        Ok(())
    }

    /// The task itself carries what it takes, because that outlives it.
    pub(super) fn post_kept(&self, task: Task) {
        self.shared.mailbox.post(task, Kept::default());
    }

    fn run_in_page(&self, tab: TabId, command: PageCommand) -> Result<()> {
        let tab = self.shared.tabs.resolve(tab)?;
        let kept = self.allowance.pass(command.weight())?;
        self.post_kept(Task::RunInPage {
            module: self.index,
            tab,
            command,
            kept,
        });
        Ok(())
    }
}

impl Host for ModuleHost {
    fn info(&self) -> &HostInfo {
        &self.info
    }

    fn log(&self, level: LogLevel, message: &str) {
        let module = &*self.module;
        if self.is_add_on {
            debug!(module, %level, "{message}");
            return;
        }
        match level {
            LogLevel::Error => error!(module, "{message}"),
            LogLevel::Warn => warn!(module, "{message}"),
            LogLevel::Info => info!(module, "{message}"),
            _ => debug!(module, "{message}"),
        }
    }

    fn spawn(&self, work: Box<dyn FnOnce() + Send>) -> Result<()> {
        let name = format!("{} (background)", self.module);
        thread::Builder::new().name(name).spawn(work)?;
        Ok(())
    }

    fn tabs(&self) -> Result<&dyn Tabs> {
        Ok(self)
    }

    fn network(&self) -> Result<&dyn Network> {
        Ok(self)
    }

    fn http(&self) -> Result<&dyn Http> {
        Ok(self)
    }

    fn pages(&self) -> Result<&dyn Pages> {
        Ok(self)
    }

    fn ui(&self) -> Result<&dyn Ui> {
        Ok(self)
    }

    fn downloads(&self) -> Result<&dyn Downloads> {
        Ok(self)
    }

    fn settings(&self) -> Result<&dyn Settings> {
        Ok(self)
    }

    fn storage(&self) -> Result<&dyn Storage> {
        Ok(self)
    }

    fn timers(&self) -> Result<&dyn Timers> {
        Ok(self)
    }

    fn themes(&self) -> Result<&dyn Themes> {
        Ok(self)
    }

    fn clipboard(&self) -> Result<&dyn Clipboard> {
        Ok(&*self.shared.clipboard)
    }
}

impl Network for ModuleHost {
    fn set_filter(&self, filter: Option<Arc<dyn RequestFilter>>) -> Result<()> {
        self.change_hooks(|hooks| hooks.set_filter(filter))
    }

    fn set_navigation_guard(&self, guard: Option<Arc<dyn NavigationGuard>>) -> Result<()> {
        self.change_hooks(|hooks| hooks.set_guard(guard))
    }

    fn set_rules(&self, set: &str, rules: Vec<Rule>) -> Result<()> {
        let weight = set.len() + rules.iter().map(Weight::weight).sum::<usize>();
        let kept = self.allowance.keep(weight)?;
        // Long lists take a moment, in which requests must not wait.
        let rules = RuleSet::new(rules, kept)?;
        self.change_hooks(|hooks| hooks.set_rules(set, rules))
    }
}

impl Http for ModuleHost {
    fn fetch(&self, request: FetchRequest) -> Result<FetchId> {
        if !request.url.starts_with("http://") && !request.url.starts_with("https://") {
            return Err(Error::invalid("only web addresses can be fetched"));
        }
        if !matches_any(&self.sites, &request.url) {
            return Err(no_access());
        }
        let id = FetchId::from_raw(self.next_id());
        let kept = self.allowance.pass(request.weight())?;
        self.post_kept(Task::Fetch {
            module: self.index,
            id,
            request,
            kept,
        });
        Ok(id)
    }

    fn cancel(&self, request: FetchId) -> Result<()> {
        self.post(0, Task::CancelFetch(request))
    }
}

impl Pages for ModuleHost {
    fn add_script(&self, script: PageScript) -> Result<()> {
        let is_isolated = script.world == ScriptWorld::Isolated && !script.script.is_empty();
        if is_isolated && script.all_frames {
            return Err(Error::unsupported("an isolated script in frames"));
        }
        let kept = self.allowance.keep(script.weight())?;
        let is_limited = self.allowance.is_limited();
        self.change_hooks(|hooks| hooks.add_script(script, kept, is_limited))??;
        self.post(0, Task::UpdatePageScripts)
    }

    fn remove_script(&self, id: &str) -> Result<()> {
        if !self.change_hooks(|hooks| hooks.remove_script(id))? {
            return Err(Error::not_found("the script"));
        }
        self.post(0, Task::UpdatePageScripts)
    }

    fn set_document_hook(&self, hook: Option<Arc<dyn DocumentHook>>) -> Result<()> {
        self.change_hooks(|hooks| hooks.set_document_hook(hook))
    }

    /// Its script reads the files of the user, which no permission of an add-on covers.
    fn set_document_viewer(&self, viewer: Option<Arc<dyn DocumentViewer>>) -> Result<()> {
        if self.is_add_on {
            return Err(Error::unsupported("a document viewer of an add-on"));
        }
        self.change_hooks(|hooks| hooks.set_document_viewer(viewer))
    }

    fn run_script(&self, tab: TabId, run: ScriptRun) -> Result<ScriptRunId> {
        let id = ScriptRunId::from_raw(self.next_id());
        self.run_in_page(tab, PageCommand::Run { id, run })?;
        Ok(id)
    }

    fn insert_style(&self, tab: TabId, css: &str) -> Result<StyleId> {
        let id = StyleId::from_raw(self.next_id());
        let css = css.to_owned();
        self.run_in_page(tab, PageCommand::InsertStyle { id, css })?;
        Ok(id)
    }

    fn remove_style(&self, tab: TabId, style: StyleId) -> Result<()> {
        self.run_in_page(tab, PageCommand::RemoveStyle(style))
    }

    fn post_message(&self, tab: TabId, json: &str) -> Result<()> {
        check_json(json)?;
        self.run_in_page(tab, PageCommand::Message(json.to_owned()))
    }
}

impl Settings for ModuleHost {
    fn get(&self, key: &str) -> Result<SettingValue> {
        self.options.get(key)
    }

    fn set(&self, key: &str, value: SettingValue) -> Result<()> {
        if self.options.set_within_limit(key, value)? {
            self.post(0, Task::SaveSettings { module: self.index })?;
        }
        Ok(())
    }

    fn reset(&self, key: &str) -> Result<()> {
        if self.options.reset(key)? {
            self.post(0, Task::SaveSettings { module: self.index })?;
        }
        Ok(())
    }
}

impl Storage for ModuleHost {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        self.storage.get(key)
    }

    fn scan(&self, scan: Scan) -> Result<Vec<(String, Vec<u8>)>> {
        self.storage.scan(&scan)
    }

    fn apply(&self, changes: Vec<StorageChange>) -> Result<()> {
        self.storage.apply(changes)
    }

    fn directory(&self) -> Result<PathBuf> {
        self.storage.directory()
    }
}

impl Timers for ModuleHost {
    fn set(&self, name: &str, delay: Duration, repeat: bool) -> Result<()> {
        let kept = self.allowance.keep(name.len())?;
        self.timers.set(name, Instant::now(), delay, repeat, kept);
        // The module's thread may be waiting for a later one.
        if self.timers.announce() {
            let _ = self.inbox.send(Message::TimersChanged);
        }
        Ok(())
    }

    fn clear(&self, name: &str) -> Result<()> {
        self.timers.clear(name);
        Ok(())
    }
}

pub(super) fn check_json(message: &str) -> Result<()> {
    let checked = serde_json::from_str::<serde::de::IgnoredAny>(message);
    checked.map_err(|_| Error::invalid("the message is no valid JSON"))?;
    Ok(())
}

pub(crate) fn no_access() -> Error {
    Error::new(
        meow_module_api::ErrorKind::PermissionDenied,
        "the module has no access to this website",
    )
}
