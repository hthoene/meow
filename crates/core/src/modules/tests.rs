use std::sync::Mutex;

use meow_module_api::{
    ApiVersion, Context, Module, Permission, Result, StartReason,
    contribute::{Contributions, Setting},
    network::{Request, RequestAction, RequestFilter},
    settings::SettingKind,
};

use meow_ui_protocol::Platform;

use super::*;
use crate::{Folders, WindowId};

/// What the module below received, by the name of the test that runs it.
static RECEIVED: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Probe;

struct Nothing;

impl RequestFilter for Nothing {
    fn on_request(&self, _request: &Request<'_>) -> RequestAction {
        RequestAction::Allow
    }
}

impl Module for Probe {
    fn start(&mut self, context: &Context, _reason: &StartReason) -> Result<()> {
        context.network()?.set_filter(Some(Arc::new(Nothing)))?;
        context.settings()?.set("size", 3.into())?;
        context.timers()?.set("soon", Duration::ZERO, false)
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        let text = match event {
            Event::TimerFired(name) => {
                format!("timer {name}, windows {}", context.windows().is_ok())
            }
            Event::SettingChanged(change) => format!("setting {}", change.key),
            _ => break_down(),
        };
        RECEIVED.lock().unwrap().push(text);
        Ok(())
    }
}

fn break_down() -> String {
    panic!("the module breaks here")
}

fn manifest() -> Manifest {
    let kind = SettingKind::Integer {
        default: 1,
        min: 1,
        max: 9,
    };
    let settings = [Setting::new("size", "Size", kind)];
    Manifest::new("probe", "Probe", "1.0.0", ApiVersion::CURRENT)
        .permissions([Permission::Network, Permission::Tabs])
        .events([EventKind::TabClosed])
        .start(StartMode::BeforePages)
        .contributes(Contributions::new().settings(settings))
}

/// A clipboard that nobody uses.
pub(crate) struct NoClipboard;

impl meow_module_api::system::Clipboard for NoClipboard {
    fn read_text(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn write_text(&self, _text: &str) -> Result<()> {
        Ok(())
    }
}

const ENTRY: ModuleEntry = ModuleEntry::new(manifest, || Box::new(Probe));

#[test]
fn a_module_runs_until_it_panics_and_then_leaves_nothing_behind() {
    let folder = tempfile::tempdir().unwrap();
    let environment = Environment {
        folders: Folders::new(folder.path().to_owned()),
        platform: Platform::Linux,
        language: "en-US".to_owned(),
        version: "0.0.0",
        clock: crate::system_time,
        secrets: &crate::secrets::TestSecrets,
        file_opener: &crate::file_opener::NoFiles,
        programs: &crate::programs::TestPrograms,
        default_browser: &crate::default_browser::TestBrowser,
        app_entries: &crate::apps::TestEntries,
        other_browsers: Vec::new,
        modules: &[ENTRY],
        add_ons: &crate::add_ons::testing::TestRunner,
        clipboard: Arc::new(NoClipboard),
    };
    let modules = Modules::start(
        &environment,
        &environment.folders.profile(crate::ProfileId(1)),
        &Settings::default(),
    );
    modules.wait_for_start();
    assert!(modules.hooks().filters_requests());
    let (id, values) = modules.stored_values(0).unwrap();
    assert_eq!(
        (id.as_str(), values.get("size")),
        ("probe", Some(&3.into()))
    );
    let tasks = modules.take_tasks();
    assert!(matches!(
        tasks.as_slice(),
        [Task::SaveSettings { module: 0 }]
    ));

    let change = meow_module_api::event::SettingChange::new("size", 4);
    modules.send(0, Event::SettingChanged(change));
    let closing = meow_module_api::event::Closing::new(window_to_module(WindowId(1)));
    modules.publish(&Event::TabClosed(closing));
    // The thread ends because of the panic.
    let running = &modules.running[&0].alive;
    assert!(running.recv().is_err());
    assert_eq!(
        *RECEIVED.lock().unwrap(),
        ["timer soon, windows false", "setting size"]
    );
    assert!(!modules.hooks().filters_requests());
}
