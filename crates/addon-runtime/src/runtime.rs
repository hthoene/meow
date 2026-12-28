//! Compiles add-ons and limits what they may use.

use std::{
    fmt, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use tracing::warn;
use wasmtime::{
    Cache, CacheConfig, Config, Engine, OptLevel, RegallocAlgorithm,
    component::{Component, HasSelf, Linker},
};

use crate::{add_on::AddOn, bindings, outline::outline, state::State};

/// How often running add-ons are checked for having used up their time.
const TICK: Duration = Duration::from_millis(100);

/// Ends the name of a folder that is about to be deleted.
const REMOVED: &str = "removed";
/// How often deleting such a folder is tried while files still arrive in it.
const REMOVE_ATTEMPTS: usize = 5;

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

/// Compiles and links add-ons. It costs nothing while no add-on works.
#[derive(Clone)]
pub struct Runtime {
    engine: Engine,
    linker: Arc<Linker<State>>,
    clock: Arc<Clock>,
}

impl Runtime {
    /// Prepares running add-ons.
    pub fn new() -> Result<Self, LoadError> {
        Self::with(&config())
    }

    /// Prepares running this one add-on, whose compiled code stays in `folder` for the next time.
    ///
    /// The code is only used for exactly this add-on and this version of the runtime with its settings.
    /// Anything else in the folder is deleted, so it must not contain other things. What cannot be deleted
    /// yet goes the next time.
    pub fn with_cache(wasm: &[u8], folder: &Path) -> Result<Self, LoadError> {
        let mut config = config();
        let engine = Engine::new(&config).map_err(|error| unavailable(&error))?;
        // Only decides what is deleted. The runtime compares much more before it uses anything.
        let mut key = DefaultHasher::new();
        wasm.hash(&mut key);
        engine.precompile_compatibility_hash().hash(&mut key);
        let name = format!("{:016x}", key.finish());
        if let Err(cause) = keep_only(folder, &name) {
            warn!(%cause, "old compiled code of an add-on stays until the next start");
        }
        let mut cache = CacheConfig::new();
        cache.with_directory(folder.join(name));
        config.cache(Some(
            Cache::new(cache).map_err(|error| unavailable(&error))?,
        ));
        Self::with(&config)
    }

    /// Whether an add-on can run, without compiling its code.
    pub fn check(wasm: &[u8]) -> Result<(), LoadError> {
        let mut config = config();
        config
            .cranelift_opt_level(OptLevel::None)
            .cranelift_regalloc_algorithm(RegallocAlgorithm::SinglePass);
        let runtime = Self::with(&config)?;
        let outline = outline(&runtime.engine, wasm).map_err(|error| invalid(&error))?;
        runtime.load(&outline, Limits::default()).map(drop)
    }

    fn with(config: &Config) -> Result<Self, LoadError> {
        let engine = Engine::new(config).map_err(|error| unavailable(&error))?;
        let mut linker = Linker::new(&engine);
        bindings::AddOn::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)
            .map_err(|error| unavailable(&error))?;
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
        let component =
            Component::from_binary(&self.engine, wasm).map_err(|error| invalid(&error))?;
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

fn config() -> Config {
    let mut config = Config::new();
    config.epoch_interruption(true);
    // Errors in add-ons would otherwise arrive as signals of the whole process. Chromium resets the
    // handlers for them while it starts, and the next error of an add-on would end the browser.
    config.signals_based_traps(false);
    config
}

fn unavailable(error: &wasmtime::Error) -> LoadError {
    LoadError::Unavailable(format!("{error:#}"))
}

fn invalid(error: &wasmtime::Error) -> LoadError {
    LoadError::Invalid(format!("{error:#}"))
}

/// Deletes everything in the folder except for one entry.
fn keep_only(folder: &Path, name: &str) -> io::Result<()> {
    let entries = match fs::read_dir(folder) {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?.collect::<io::Result<Vec<_>>>()?,
    };
    for entry in entries {
        if entry.file_name() == name {
            continue;
        }
        if entry.file_type()?.is_dir() {
            remove_in_use(&entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Deletes a folder to which the runtime may still write.
///
/// A thread of its cache notes the use of the code there. Nobody can wait for that thread, and a file that
/// it adds meanwhile keeps the folder from being deleted. It only knows the old name of the folder.
fn remove_in_use(folder: &Path) -> io::Result<()> {
    let is_moved = folder.extension().is_some_and(|kind| kind == REMOVED);
    let moved = folder.with_extension(REMOVED);
    // Windows refuses this while a file is open in the folder.
    if is_moved || fs::rename(folder, &moved).is_err() {
        remove_with_late_files(folder)
    } else {
        remove_with_late_files(&moved)
    }
}

/// Deletes a folder, even if a file still arrives whose creation began before the folder was renamed.
fn remove_with_late_files(folder: &Path) -> io::Result<()> {
    for _ in 1..REMOVE_ATTEMPTS {
        match fs::remove_dir_all(folder) {
            Err(cause) if cause.kind() == io::ErrorKind::DirectoryNotEmpty => {}
            result => return result,
        }
    }
    fs::remove_dir_all(folder)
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
    pub(crate) fn run(self: &Arc<Self>) -> io::Result<Running> {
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

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    /// On Windows, a folder can only go once nothing in it is open.
    #[test]
    fn old_code_goes_while_the_runtime_still_writes_there() {
        let folder = tempfile::tempdir().unwrap();
        for round in 0..50 {
            let old = folder.path().join(format!("old{round}"));
            fs::create_dir(&old).unwrap();
            let is_over = AtomicBool::new(false);
            thread::scope(|scope| {
                scope.spawn(|| {
                    for number in 0_u64.. {
                        // Fails once the folder is gone.
                        let _ = fs::write(old.join(number.to_string()), "note");
                        if is_over.load(Ordering::Relaxed) {
                            break;
                        }
                    }
                });
                let kept = keep_only(folder.path(), "new");
                is_over.store(true, Ordering::Relaxed);
                kept.unwrap();
            });
            assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
        }
    }
}
