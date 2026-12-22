//! Connects the parts and reacts to the browser.

use std::{collections::HashMap, sync::Arc};

use meow_module_api::{Context, Event, LogLevel, Module, Result, StartReason};
use meow_module_lists::{Scope, Sites, Updates, content, forget_unknown, now, record};

use crate::{
    catalog::LISTS,
    domains::Domains,
    guard::{Guard, LoadedList},
    options::{File, Options},
};

const UPDATE_TIMER: &str = "update";

/// Lists by their name, each with the digest of its version.
type Loaded = HashMap<String, (String, Arc<Domains>)>;

/// The module's state. What the browser asks is in the [`Guard`], which is replaced after each change.
#[derive(Default)]
pub(crate) struct DangerousWebsites {
    updates: Updates<File>,
    options: Option<Options>,
    /// The lists in memory.
    loaded: Loaded,
}

impl Module for DangerousWebsites {
    /// The lists of the last run are ready before the first page loads.
    fn start(&mut self, context: &Context, _reason: &StartReason) -> Result<()> {
        let options = Options::read(context);
        let is_known = |id: &str| {
            LISTS.iter().any(|list| list.id == id) || options.files.iter().any(|file| file.id == id)
        };
        forget_unknown(context.storage()?, is_known)?;
        self.apply(context, options)
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        match event {
            Event::FetchFinished(result) => {
                if self.updates.finish(context, result, now())? {
                    self.install(context)?;
                }
                self.schedule(context)
            }
            Event::TimerFired(name) if name == UPDATE_TIMER => self.update(context, Scope::Due),
            Event::SettingChanged(_) => self.apply(context, Options::read(context)),
            _ => Ok(()),
        }
    }
}

impl DangerousWebsites {
    /// Makes the settings effective.
    fn apply(&mut self, context: &Context, options: Options) -> Result<()> {
        self.updates.keep_only(context, &options.files);
        self.options = Some(options);
        self.install(context)?;
        self.update(context, Scope::Missing)
    }

    /// Lets the browser use the newest lists on the disk.
    fn install(&mut self, context: &Context) -> Result<()> {
        let Some(options) = &self.options else {
            return Ok(());
        };
        let is_used = |id: &String| options.files.iter().any(|file| file.id == *id);
        self.loaded.retain(|id, _| is_used(id));
        let mut lists = Vec::new();
        for file in &options.files {
            if let Some(domains) = domains(context, &mut self.loaded, &file.id)? {
                lists.push(LoadedList {
                    name: file.name.clone(),
                    threat: file.threat,
                    domains,
                });
            }
        }
        let network = context.network()?;
        if lists.is_empty() {
            return network.set_navigation_guard(None);
        }
        network.set_navigation_guard(Some(Arc::new(Guard {
            lists,
            allowed_sites: Sites::new(&options.allowed_sites),
            continue_for: options.continue_for,
        })))
    }

    fn update(&mut self, context: &Context, scope: Scope) -> Result<()> {
        if let Some(options) = &self.options {
            let interval = options.update_interval;
            self.updates
                .start(context, &options.files, interval, scope, now())?;
        }
        self.schedule(context)
    }

    /// Plans the next look for new versions, once no download is running.
    fn schedule(&self, context: &Context) -> Result<()> {
        let Some(options) = &self.options else {
            return Ok(());
        };
        let files = &options.files;
        if files.is_empty() {
            return context.timers()?.clear(UPDATE_TIMER);
        }
        if self.updates.is_running() {
            return Ok(());
        }
        let storage = context.storage()?;
        let interval = options.update_interval;
        let delay = self.updates.next_check(storage, files, interval, now())?;
        context.timers()?.set(UPDATE_TIMER, delay, false)
    }
}

/// The newest version of a list, which is only read if it is not in memory yet.
fn domains(context: &Context, loaded: &mut Loaded, id: &str) -> Result<Option<Arc<Domains>>> {
    let storage = context.storage()?;
    let Some(record) = record(storage, id)? else {
        return Ok(None);
    };
    if let Some((digest, domains)) = loaded.get(id)
        && *digest == record.digest
    {
        return Ok(Some(domains.clone()));
    }
    let stored = content(storage, id)?;
    let Some(domains) = stored.and_then(|bytes| Domains::from_bytes(&bytes)) else {
        context.log(LogLevel::Error, "a stored list is damaged");
        // Without its record it is downloaded again.
        forget_unknown(storage, |known| known != id)?;
        return Ok(None);
    };
    let domains = Arc::new(domains);
    loaded.insert(id.to_owned(), (record.digest, domains.clone()));
    Ok(Some(domains))
}
