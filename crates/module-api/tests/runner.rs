//! What the browser guarantees to a module, and what it is protected from.
#![cfg(feature = "testing")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    reason = "helpers of tests may fail like tests"
)]

use std::{
    borrow::Cow,
    sync::{Arc, Mutex},
};

use meow_module_api::{
    ApiVersion, Context, Error, ErrorKind, Event, EventKind, Grants, Manifest, Module, Permission,
    Result, StartReason, StopReason,
    event::MemoryPressure,
    host::{Failure, Guarded, ModuleRunner},
    network::{Headers, Request, RequestAction, RequestFilter, ResourceKind},
    tabs::{TabId, TabInfo, WindowId},
    testing::TestHost,
    ui::CommandInvocation,
};

type Received = Arc<Mutex<Vec<EventKind>>>;

/// Notes what it receives, and fails on the commands `error`, `fatal` and `panic`.
struct Probe(Received);

impl Module for Probe {
    fn on_event(&mut self, _context: &Context, event: &Event) -> Result<()> {
        self.0.lock().unwrap().push(event.kind());
        let Event::CommandInvoked(command) = event else {
            return Ok(());
        };
        match command.command.as_str() {
            "panic" => panic!("on purpose"),
            "fatal" => Err(Error::new(ErrorKind::Fatal, "on purpose")),
            "error" => Err(Error::invalid("on purpose")),
            _ => Ok(()),
        }
    }
}

fn start(manifest: Manifest, grants: Grants) -> (ModuleRunner, Received) {
    let received = Received::default();
    let probe = Box::new(Probe(Arc::clone(&received)));
    let host = Arc::new(TestHost::new());
    let runner = ModuleRunner::start(manifest, || probe, host, grants, &StartReason::Normal);
    (runner.unwrap(), received)
}

fn manifest() -> Manifest {
    Manifest::new("probe", "Probe", "1.0.0", ApiVersion::CURRENT)
        .permissions([Permission::Tabs])
        .events([EventKind::TabCreated])
}

fn command(name: &str) -> Event {
    Event::CommandInvoked(CommandInvocation::new(name))
}

fn tab() -> TabInfo {
    TabInfo::new(TabId::from_raw(1), WindowId::from_raw(1))
}

#[test]
fn a_module_receives_answers_and_the_events_it_asked_for() {
    let (mut runner, received) = start(manifest(), Grants::new([Permission::Tabs]));

    runner.deliver(&Event::TabCreated(tab())).unwrap();
    runner
        .deliver(&Event::MemoryPressure(MemoryPressure::Critical))
        .unwrap();
    runner.deliver(&command("open")).unwrap();

    assert_eq!(
        *received.lock().unwrap(),
        [EventKind::TabCreated, EventKind::CommandInvoked]
    );
}

#[test]
fn revoking_a_permission_stops_events_and_calls_at_once() {
    let grants = Grants::new([Permission::Tabs]);
    let (mut runner, received) = start(manifest(), grants.clone());
    let host = Arc::new(TestHost::new());
    let context = Context::new(Arc::new(manifest()), grants.clone(), host);
    assert!(context.tabs().is_ok());

    grants.revoke(Permission::Tabs);
    runner.deliver(&Event::TabCreated(tab())).unwrap();

    assert!(received.lock().unwrap().is_empty());
    let denied = context.tabs().map(|_| ()).unwrap_err();
    assert_eq!(denied.kind(), ErrorKind::PermissionDenied);
}

#[test]
fn private_windows_stay_hidden_unless_the_module_asks_for_them() {
    let grants = Grants::new([Permission::Tabs]);
    let private = Event::TabCreated(tab().private(true));
    let (mut without, received_without) = start(manifest(), grants.clone());
    let (mut with, received_with) = start(manifest().private_windows(true), grants);

    without.deliver(&private).unwrap();
    with.deliver(&private).unwrap();

    assert!(received_without.lock().unwrap().is_empty());
    assert_eq!(received_with.lock().unwrap().len(), 1);
}

#[test]
fn an_error_keeps_the_module_running() {
    let (mut runner, received) = start(manifest(), Grants::default());

    assert!(matches!(
        runner.deliver(&command("error")),
        Err(Failure::Error(_))
    ));
    assert_eq!(runner.deliver(&command("next")), Ok(()));
    assert_eq!(received.lock().unwrap().len(), 2);
}

#[test]
fn a_crash_ends_the_module_but_not_the_browser() {
    for cause in ["panic", "fatal"] {
        let (mut runner, _) = start(manifest(), Grants::default());

        assert!(matches!(
            runner.deliver(&command(cause)),
            Err(Failure::Crashed(_))
        ));
        assert_eq!(runner.deliver(&command("next")), Err(Failure::Ended));
        assert_eq!(runner.stop(StopReason::Shutdown), Err(Failure::Ended));
    }
}

#[test]
fn a_module_for_a_newer_interface_is_not_started() {
    let newer = Manifest::new("probe", "Probe", "1.0.0", ApiVersion::new(1, u16::MAX));
    let host = Arc::new(TestHost::new());
    let create = || -> Box<dyn Module> { panic!("must not be created") };

    let runner = ModuleRunner::start(newer, create, host, Grants::default(), &StartReason::Normal);

    assert!(matches!(runner, Err(Failure::Incompatible(_))));
}

struct NoHeaders;

impl Headers for NoHeaders {
    fn get(&self, _name: &str) -> Option<Cow<'_, str>> {
        None
    }
}

struct Blocker;

impl RequestFilter for Blocker {
    fn on_request(&self, request: &Request<'_>) -> RequestAction {
        assert_ne!(request.host, "panic.example", "on purpose");
        RequestAction::Block
    }
}

#[test]
fn a_filter_that_panics_is_switched_off_and_pages_keep_loading() {
    let filter = Guarded::<dyn RequestFilter>::new(Arc::new(Blocker));
    let ask = |host| {
        let request = Request::new("https://a.example/", host, ResourceKind::Script, &NoHeaders);
        filter.on_request(&request)
    };

    assert_eq!(ask("ads.example"), RequestAction::Block);
    assert_eq!(ask("panic.example"), RequestAction::Allow);
    assert!(filter.has_failed());
    assert_eq!(ask("ads.example"), RequestAction::Allow);
}
