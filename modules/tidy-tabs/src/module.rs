//! Decides now and then what to tidy up, while the user is there to see it.

use std::collections::HashMap;

use meow_module_api::{
    Context, Event, Module, Result, StartReason, StopReason,
    event::TabActivation,
    tabs::{TabId, TabInfo, Timestamp},
};
use serde::{Deserialize, Serialize};

use crate::{
    activity::{Activity, HOUR, MINUTE},
    options::Options,
    pairs::Pairs,
    plan::Situation,
};

/// Where the times are stored. No address is part of them.
const STORED: &str = "times";
/// Nobody wants to see tabs move or go right after the start or a break.
const FIRST_CHECK: u64 = MINUTE;
const CHECK_INTERVAL: u64 = 10 * MINUTE;
/// Tabs that stayed open or awake because they are in use are asked about again after this time.
const RETRY_INTERVAL: u64 = HOUR;
const SAVE_INTERVAL: u64 = 5 * MINUTE;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Times {
    activity: Activity,
    pairs: Pairs,
}

#[derive(Default)]
pub(crate) struct TidyTabs {
    times: Times,
    /// None until the user does something.
    next_check: Option<u64>,
    next_closing: u64,
    /// When tabs that are still awake should have fallen asleep.
    sent_to_sleep: HashMap<TabId, u64>,
    next_save: u64,
}

impl Module for TidyTabs {
    fn start(&mut self, context: &Context, _reason: &StartReason) -> Result<()> {
        if let Some(stored) = context.storage()?.get(STORED)? {
            self.times = serde_json::from_slice(&stored).unwrap_or_default();
        }
        Ok(())
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        match event {
            Event::UserActive(now) => self.note_use(context, *now),
            Event::TabActivated(activation) => self.see(context, activation),
            Event::SettingChanged(_) => self.apply_settings(context),
            _ => Ok(()),
        }
    }

    fn stop(&mut self, context: &Context, _reason: StopReason) -> Result<()> {
        self.save(context)
    }
}

impl TidyTabs {
    fn note_use(&mut self, context: &Context, now: Timestamp) -> Result<()> {
        if !self.times.activity.is_known() {
            // Then the tabs of the last time tell when the user was there.
            let tabs = context.tabs()?.list(None)?;
            let earlier = tabs.iter().filter(|tab| !tab.active);
            let times = earlier.map(|tab| tab.last_active);
            if let Some(last) = times.filter(|last| last.0 + MINUTE < now.0).max() {
                self.times.activity.note(last);
            }
        }
        if self.times.activity.note(now) {
            self.next_check = None;
        }
        let next = *self.next_check.get_or_insert(now.0 + FIRST_CHECK);
        if now.0 >= next {
            self.next_check = Some(now.0 + CHECK_INTERVAL);
            self.tidy(context, now)?;
        }
        if now.0 >= self.next_save {
            self.next_save = now.0 + SAVE_INTERVAL;
            self.save(context)?;
        }
        Ok(())
    }

    fn see(&mut self, context: &Context, activation: &TabActivation) -> Result<()> {
        // It can be gone again already.
        if let Ok(tab) = context.tabs()?.get(activation.tab)
            && !tab.pinned
        {
            let pairs = &mut self.times.pairs;
            pairs.see(tab.window, tab.key, tab.last_active);
        }
        Ok(())
    }

    fn tidy(&mut self, context: &Context, now: Timestamp) -> Result<()> {
        self.times.pairs.forget_old(now);
        let options = Options::read(context);
        let mut tabs = context.tabs()?.list(None)?;
        let situation = Situation {
            options: &options,
            activity: &self.times.activity,
            pairs: &self.times.pairs,
            now,
        };
        if now.0 >= self.next_closing {
            let old = situation.to_close(&tabs);
            if !old.is_empty() {
                self.next_closing = now.0 + RETRY_INTERVAL;
                context.tabs()?.close_unused(&old, options.notice_minutes)?;
                tabs.retain(|tab| !old.contains(&tab.id));
            }
        }
        for entry in situation.to_gather(&tabs) {
            context.tabs()?.gather(&entry.tabs, &entry.name)?;
        }
        let old = situation.to_sleep(&tabs);
        self.put_to_sleep(context, &old, now)
    }

    fn put_to_sleep(&mut self, context: &Context, tabs: &[TabId], now: Timestamp) -> Result<()> {
        self.sent_to_sleep
            .retain(|tab, at| tabs.contains(tab) && now.0 < *at + RETRY_INTERVAL);
        for tab in tabs {
            // One that is gone by now needs nothing.
            if !self.sent_to_sleep.contains_key(tab) && context.tabs()?.sleep(*tab).is_ok() {
                self.sent_to_sleep.insert(*tab, now.0);
            }
        }
        Ok(())
    }

    /// Tabs return to the bar at once if they should not be gathered.
    fn apply_settings(&mut self, context: &Context) -> Result<()> {
        // Someone who changes several settings is not done after the first one.
        self.next_check = None;
        if Options::read(context).gather_after.is_some() {
            return Ok(());
        }
        let tabs = context.tabs()?.list(None)?;
        let gathered = tabs.iter().filter(|tab| tab.gathered.is_some());
        let gathered: Vec<TabId> = gathered.map(|tab: &TabInfo| tab.id).collect();
        if gathered.is_empty() {
            return Ok(());
        }
        context.tabs()?.gather(&gathered, "")
    }

    fn save(&self, context: &Context) -> Result<()> {
        let times = serde_json::to_vec(&self.times);
        let times = times.map_err(|cause| meow_module_api::Error::invalid(cause.to_string()))?;
        context.storage()?.set(STORED, &times)
    }
}
