//! Files of add-ons for tests, and a runner that needs no WebAssembly.

use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Duration,
};

use meow_addon_file::AddOnFile;
use meow_module_api::{
    Context, Error, ErrorKind, Event, Module, Result, StartReason,
    tabs::{NewTab, TabId},
};
use serde_json::{Value, json};

use super::{AddOnFault, AddOnRunner, ReadComponent};

/// A component without any code.
const EMPTY: &[u8] = b"\0asm\r\0\x01\0";

/// What an add-on in a test contains tells what it does: `incompatible.txt` cannot run, `crash.txt` breaks
/// down at the start, `busy.txt` always has something to do, and `escape.txt` opens [`ESCAPES`].
#[derive(Debug)]
pub(crate) struct TestRunner;

/// Addresses that lead out of the limits of an add-on, and one that does not.
pub(crate) const ESCAPES: [&str; 7] = [
    "javascript:void(0)",
    "\tjavascript:void(0)",
    "chrome://restart/",
    "file:///etc/passwd",
    "view-source:https://example.org/",
    "meow://settings/",
    "https://example.org/",
];

/// How often `busy.txt` did something.
pub(crate) static WORK: AtomicUsize = AtomicUsize::new(0);

struct TestAddOn(Option<ReadComponent>);

fn contains(component: &[u8], file: &str) -> bool {
    let mut parts = component.windows(file.len());
    parts.any(|part| part == file.as_bytes())
}

impl AddOnRunner for TestRunner {
    fn check(&self, component: &[u8]) -> std::result::Result<(), AddOnFault> {
        if contains(component, "incompatible.txt") {
            return Err(AddOnFault::Incompatible);
        }
        Ok(())
    }

    fn create(
        &self,
        component: ReadComponent,
        _compiled: Option<std::path::PathBuf>,
    ) -> Box<dyn Module> {
        Box::new(TestAddOn(Some(component)))
    }
}

impl Module for TestAddOn {
    /// Remembers every start.
    fn start(&mut self, context: &Context, reason: &StartReason) -> Result<()> {
        let bytes = self.0.take().unwrap()()?;
        if contains(&bytes, "crash.txt") {
            return Err(Error::new(ErrorKind::Fatal, "on purpose"));
        }
        if contains(&bytes, "escape.txt") {
            for address in ESCAPES {
                let _ = context.tabs()?.create(NewTab::new(address));
                let _ = context.tabs()?.navigate(TabId::from_raw(1), address);
            }
        }
        if contains(&bytes, "busy.txt") {
            let timers = context.timers()?;
            timers.set("work", Duration::ZERO, true)?;
            for _ in 0..100_000 {
                timers.set("never", Duration::from_hours(1), false)?;
            }
        }
        let storage = context.storage()?;
        let mut starts = storage.get("starts")?.unwrap_or_default();
        starts.extend(format!("{reason:?};").bytes());
        storage.set("starts", &starts)
    }

    fn on_event(&mut self, _context: &Context, event: &Event) -> Result<()> {
        if matches!(event, Event::TimerFired(_)) {
            WORK.fetch_add(1, Ordering::Relaxed);
            thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

/// An add-on with a setting and a button. `changes` replaces parts of its manifest.
pub(crate) fn pack(changes: &Value, files: &[&str]) -> Vec<u8> {
    let mut manifest = json!({
        "id": "example.notes",
        "name": "Notes",
        "version": "1.0",
        "api": "1.0",
        "author": "Someone",
        "permissions": ["tabs"],
        "contributes": {
            "commands": [{"id": "open", "title": "Open notes"}],
            "toolbar": [{"command": "open"}],
            "settings": [{
                "key": "large", "title": "Large", "kind": {"type": "toggle", "default": false},
            }],
        },
        "translations": [{"language": "de", "texts": {"Notes": "Notizen"}}],
    });
    for (key, value) in changes.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    let files = files.iter().map(|file| ((*file).to_owned(), Vec::new()));
    let files: BTreeMap<_, _> = files.collect();
    let packed = AddOnFile::pack(EMPTY.to_vec(), &manifest.to_string(), &files);
    packed.unwrap().into_bytes()
}
