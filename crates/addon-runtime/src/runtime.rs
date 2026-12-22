//! Compiles add-ons and limits what they may use.

use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use wasmtime::{
    Config, Engine,
    component::{Component, HasSelf, Linker},
};

use crate::{add_on::AddOn, bindings, state::State};

/// How often running add-ons are checked for having used up their time.
const TICK: Duration = Duration::from_millis(100);

/// What a single add-on may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Memory in bytes.
    pub memory: usize,
    /// Time for handling one event, including the calls into the browser.
    pub call: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory: 128 << 20,
            call: Duration::from_secs(10),
        }
    }
}

impl Limits {
    pub(crate) fn ticks(&self) -> u64 {
        let ticks = self.call.as_millis().div_ceil(TICK.as_millis());
        // The current tick may be almost over, so one more keeps the promised time.
        u64::try_from(ticks)
            .unwrap_or(u64::MAX - 1)
            .saturating_add(1)
    }
}

/// Why an add-on could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LoadError {
    /// This computer cannot run add-ons.
    #[error("add-ons cannot run here: {0}")]
    Unavailable(String),
    /// The file is not a WebAssembly component.
    #[error("not a valid add-on: {0}")]
    Invalid(String),
    /// The add-on needs functions this Meow does not have.
    #[error("the add-on does not fit this version of Meow: {0}")]
    Incompatible(String),
}

/// Compiles and links add-ons. One is enough for all of them.
///
/// It is only worth creating once the first add-on is installed, and costs nothing while no add-on works.
#[derive(Clone)]
pub struct Runtime {
    engine: Engine,
    linker: Arc<Linker<State>>,
    clock: Arc<Clock>,
}

impl Runtime {
    /// Prepares running add-ons.
    pub fn new() -> Result<Self, LoadError> {
        let unavailable = |error: wasmtime::Error| LoadError::Unavailable(format!("{error:#}"));
        let mut config = Config::new();
        config.epoch_interruption(true);
        // Errors in add-ons would otherwise arrive as signals of the whole process. Chromium resets the
        // handlers for them while it starts, and the next error of an add-on would end the browser.
        config.signals_based_traps(false);
        let engine = Engine::new(&config).map_err(unavailable)?;
        let mut linker = Linker::new(&engine);
        bindings::AddOn::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)
            .map_err(unavailable)?;
        let clock = Clock {
            engine: engine.clone(),
            state: Mutex::default(),
        };
        Ok(Self {
            engine,
            linker: Arc::new(linker),
            clock: Arc::new(clock),
        })
    }

    /// Compiles an add-on and checks that this Meow offers everything it needs.
    pub fn load(&self, wasm: &[u8], limits: Limits) -> Result<AddOn, LoadError> {
        let component = Component::from_binary(&self.engine, wasm)
            .map_err(|error| LoadError::Invalid(format!("{error:#}")))?;
        let linked = self
            .linker
            .instantiate_pre(&component)
            .and_then(bindings::AddOnPre::new);
        let linked = linked.map_err(|error| LoadError::Incompatible(format!("{error:#}")))?;
        Ok(AddOn::new(linked, limits, Arc::clone(&self.clock)))
    }
}

impl fmt::Debug for Runtime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Runtime").finish_non_exhaustive()
    }
}

/// Advances the engine's time while add-ons work. Without work there is no thread.
pub(crate) struct Clock {
    engine: Engine,
    state: Mutex<ClockState>,
}

#[derive(Default)]
struct ClockState {
    working: usize,
    ticking: bool,
}

/// Keeps the clock running until it is dropped.
pub(crate) struct Running(Arc<Clock>);

impl Clock {
    pub(crate) fn run(self: &Arc<Self>) -> std::io::Result<Running> {
        let mut state = self.state();
        if !state.ticking {
            let clock = Arc::clone(self);
            thread::Builder::new()
                .name("add-on clock".to_owned())
                .spawn(move || clock.tick())?;
            state.ticking = true;
        }
        state.working += 1;
        drop(state);
        Ok(Running(Arc::clone(self)))
    }

    fn tick(&self) {
        loop {
            thread::sleep(TICK);
            self.engine.increment_epoch();
            let mut state = self.state();
            if state.working == 0 {
                state.ticking = false;
                return;
            }
        }
    }

    fn state(&self) -> MutexGuard<'_, ClockState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.state().working -= 1;
    }
}
