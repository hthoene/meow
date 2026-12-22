//! Connects the parts and reacts to the browser.

use std::sync::Arc;

use adblock::Engine;
use meow_module_api::{
    Context, Error, Event, LogLevel, Module, Result, StartReason, settings::SettingValue,
    ui::CommandInvocation,
};
use meow_module_lists::{Scope, Sites, Updates, forget_unknown, now, site_of};

use crate::{
    button,
    catalog::{LISTS, PAGE_SCRIPTS, REPLACEMENTS},
    compile, manifest,
    options::{File, Options},
    page_messages::PageMessages,
    protection::Protection,
    store,
};

const UPDATE_TIMER: &str = "update";

/// The module's state. Everything the browser's threads need is in [`Protection`].
#[derive(Default)]
pub(crate) struct AdBlocking {
    protection: Arc<Protection>,
    updates: Updates<File>,
    page_messages: PageMessages,
    options: Option<Options>,
}

impl Module for AdBlocking {
    fn start(&mut self, context: &Context, reason: &StartReason) -> Result<()> {
        button::hide(context)?;
        if *reason == StartReason::Installed {
            enable_list_for_language(context)?;
        }
        let options = Options::read(context);
        if options.is_active() {
            forget_unused_files(context, &options)?;
        }
        // The rules of the last run are ready before the first page loads.
        if options.is_active()
            && let Some(fingerprint) = store::fingerprint(context.storage()?, &options)?
            && let Some(compiled) = store::compiled(context.storage()?, &fingerprint)?
        {
            self.protection.expect(&fingerprint);
            let loaded = compile::load(context.storage()?, &options, &compiled);
            match loaded {
                Ok(engine) => {
                    self.configure(context, &options)?;
                    self.protection.install(context, &fingerprint, engine)?;
                }
                // The format changes with the version of the rule engine.
                Err(_) => self.protection.give_up(&fingerprint),
            }
        }
        self.apply(context, options)
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        match event {
            Event::PageMessage(message) => {
                self.page_messages
                    .answer(context, &self.protection, message)
            }
            Event::FetchFinished(result) => {
                let changed = self.updates.finish(context, result, now())?;
                self.after_download(context, changed)
            }
            Event::TimerFired(name) if name == UPDATE_TIMER => self.update(context, Scope::Due),
            Event::SettingChanged(_) => self.apply(context, Options::read(context)),
            Event::CommandInvoked(command) if command.command == manifest::UPDATE_LISTS => {
                self.update(context, Scope::All)
            }
            Event::CommandInvoked(command) if command.command == manifest::TOGGLE_SITE => {
                self.toggle_site(context, command)
            }
            Event::NavigationCommitted(navigation) => match &self.options {
                Some(options) => button::show_in(context, options, navigation.tab, &navigation.url),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }
}

impl AdBlocking {
    /// Makes the settings effective.
    fn apply(&mut self, context: &Context, options: Options) -> Result<()> {
        self.updates.keep_only(context, &options.files);
        let is_active = options.is_active();
        if is_active {
            self.configure(context, &options)?;
        }
        button::show_all(context, &options)?;
        self.options = Some(options);
        if !is_active {
            self.page_messages.forget();
            context.timers()?.clear(UPDATE_TIMER)?;
            return self.protection.remove(context);
        }
        self.provide_rules(context)?;
        self.update(context, Scope::Missing)
    }

    fn configure(&self, context: &Context, options: &Options) -> Result<()> {
        let sites = Sites::new(&options.allowed_sites);
        self.protection
            .configure(context, sites, options.hide_elements)
    }

    /// Compiles the rules in the background if files or settings changed.
    fn provide_rules(&self, context: &Context) -> Result<()> {
        let Some(options) = self.options.clone() else {
            return Ok(());
        };
        let Some(fingerprint) = store::fingerprint(context.storage()?, &options)? else {
            return self.protection.remove(context);
        };
        if !self.protection.expect(&fingerprint) {
            return Ok(());
        }
        let protection = self.protection.clone();
        context.spawn(move |context| {
            let compiled = context
                .storage()
                .and_then(|storage| compile::compile(storage, &options))
                .and_then(|engine| publish(context, &protection, &fingerprint, engine));
            if let Err(error) = compiled {
                protection.give_up(&fingerprint);
                context.log(
                    LogLevel::Error,
                    &format!("the filter lists could not be used: {}", error.kind()),
                );
            }
        })
    }

    fn update(&mut self, context: &Context, scope: Scope) -> Result<()> {
        let Some(options) = self.options.as_ref().filter(|options| options.is_active()) else {
            return Ok(());
        };
        let interval = options.update_interval;
        self.updates
            .start(context, &options.files, interval, scope, now())?;
        self.schedule(context)
    }

    fn after_download(&mut self, context: &Context, changed: bool) -> Result<()> {
        // Without any rules every list counts at once, otherwise all are compiled together.
        let is_last = !self.updates.is_running();
        if is_last || (changed && !self.protection.is_active()) {
            self.provide_rules(context)?;
        }
        if is_last {
            self.schedule(context)?;
        }
        Ok(())
    }

    fn schedule(&self, context: &Context) -> Result<()> {
        let Some(options) = self.options.as_ref().filter(|options| options.is_active()) else {
            return Ok(());
        };
        let interval = options.update_interval;
        let delay = self
            .updates
            .next_check(context.storage()?, &options.files, interval, now())?;
        context.timers()?.set(UPDATE_TIMER, delay, false)
    }

    /// Adds the website in the tab to the exceptions or removes it, and reloads the tab.
    fn toggle_site(&mut self, context: &Context, command: &CommandInvocation) -> Result<()> {
        let url = command.page_url.as_deref().unwrap_or_default();
        let no_website = || Error::invalid("the tab shows no website");
        let host = button::website(url).ok_or_else(no_website)?;
        let mut options = Options::read(context);
        let entries = &mut options.allowed_sites;
        if Sites::new(&*entries).contains(&host) {
            entries.retain(|entry| !Sites::new([entry]).contains(&host));
        } else {
            entries.push(site_of(&host).ok_or_else(no_website)?);
        }
        let entries = SettingValue::List(entries.clone());
        context.settings()?.set(manifest::ALLOWED_SITES, entries)?;
        self.apply(context, options)?;
        if let Some(tab) = command.tab {
            context.tabs()?.reload(tab, false)?;
        }
        Ok(())
    }
}

/// Puts new rules into use and keeps them for the next start.
fn publish(
    context: &Context,
    protection: &Protection,
    fingerprint: &str,
    engine: Engine,
) -> Result<()> {
    let compiled = engine.serialize();
    if protection.install(context, fingerprint, engine)? {
        store::save_compiled(context.storage()?, fingerprint, compiled)?;
        context.log(LogLevel::Info, "the filter lists are in use");
    }
    Ok(())
}

/// Switches on the list for the language of Meow, which the user can undo.
fn enable_list_for_language(context: &Context) -> Result<()> {
    let locale = &context.info().locale;
    let language = locale.split('-').next().unwrap_or_default();
    for list in LISTS {
        if list.language == Some(language) {
            context.settings()?.set(list.key, true.into())?;
        }
    }
    Ok(())
}

/// Keeps the copies of lists that are only switched off, so that switching them on works at once.
fn forget_unused_files(context: &Context, options: &Options) -> Result<()> {
    let sources = LISTS.iter().flat_map(|list| list.sources);
    let known: Vec<&str> = sources
        .map(|source| source.id)
        .chain([PAGE_SCRIPTS.id, REPLACEMENTS.id])
        .chain(options.files.iter().map(|file| &*file.id))
        .collect();
    forget_unknown(context.storage()?, |id| known.contains(&id))
}
