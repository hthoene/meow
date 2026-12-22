//! An add-on as a module.

use std::{fmt, sync::Arc};

use meow_module_api::{Context, Error, ErrorKind, Event, Module, Result, StartReason, StopReason};
use wasmtime::Store;

use crate::{
    bindings::{self, exports::meow::module::lifecycle::Guest, types},
    event::EventHandle,
    runtime::{Clock, Limits},
    state::State,
};

/// A compiled add-on. It occupies no memory for running until a module made by it starts.
#[derive(Clone)]
pub struct AddOn {
    linked: bindings::AddOnPre<State>,
    limits: Limits,
    clock: Arc<Clock>,
}

impl AddOn {
    pub(crate) fn new(
        linked: bindings::AddOnPre<State>,
        limits: Limits,
        clock: Arc<Clock>,
    ) -> Self {
        Self {
            linked,
            limits,
            clock,
        }
    }

    /// Creates a module that runs the add-on, for
    /// [`ModuleRunner::start`](meow_module_api::host::ModuleRunner::start).
    pub fn create(&self) -> Box<dyn Module> {
        Box::new(AddOnModule {
            add_on: self.clone(),
            running: None,
        })
    }
}

impl fmt::Debug for AddOn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AddOn")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

struct AddOnModule {
    add_on: AddOn,
    running: Option<Running>,
}

struct Running {
    store: Store<State>,
    instance: bindings::AddOn,
}

type Outcome = wasmtime::Result<std::result::Result<(), types::Error>>;

impl AddOnModule {
    fn instantiate(&mut self, context: &Context) -> Result<()> {
        let limits = self.add_on.limits;
        let state = State::new(context.clone(), limits.memory);
        let mut store = Store::new(self.add_on.linked.engine(), state);
        store.limiter(|state| &mut state.limits);
        store.set_epoch_deadline(limits.ticks());
        let _running = self.add_on.clock.run()?;
        let instance = self
            .add_on
            .linked
            .instantiate(&mut store)
            .map_err(|error| crash(&error))?;
        self.running = Some(Running { store, instance });
        Ok(())
    }

    fn call(&mut self, code: impl FnOnce(&Guest, &mut Store<State>) -> Outcome) -> Result<()> {
        let stopped = || Error::new(ErrorKind::Fatal, "the add-on is not running");
        let Running { store, instance } = self.running.as_mut().ok_or_else(stopped)?;
        store.set_epoch_deadline(self.add_on.limits.ticks());
        let _running = self.add_on.clock.run()?;
        let outcome = code(instance.meow_module_lifecycle(), store);
        outcome.map_err(|error| crash(&error))?.map_err(Error::from)
    }
}

/// After a trap the add-on's memory can be inconsistent, so it must not go on.
fn crash(error: &wasmtime::Error) -> Error {
    Error::new(
        ErrorKind::Fatal,
        format!("the add-on crashed: {}", error.root_cause()),
    )
}

impl Module for AddOnModule {
    fn start(&mut self, context: &Context, reason: &StartReason) -> Result<()> {
        self.instantiate(context)?;
        let (reason, previous) = match reason {
            StartReason::Installed => ("installed", None),
            StartReason::Updated { from } => ("updated", Some(from.as_str())),
            _ => ("normal", None),
        };
        self.call(|guest, store| guest.call_start(store, reason, previous))
    }

    fn on_event(&mut self, _context: &Context, event: &Event) -> Result<()> {
        self.call(|guest, store| {
            let owned = store
                .data_mut()
                .resources
                .push(EventHandle(event.clone()))?;
            let borrowed = wasmtime::component::Resource::new_borrow(owned.rep());
            let outcome = guest.call_on_event(&mut *store, borrowed);
            store.data_mut().resources.delete(owned)?;
            outcome
        })
    }

    fn stop(&mut self, _context: &Context, reason: StopReason) -> Result<()> {
        self.call(|guest, store| guest.call_stop(store, reason.as_str()))
    }
}
