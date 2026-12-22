//! Runs the add-ons that the user installed.

use std::sync::{Mutex, PoisonError};

use meow_addon_runtime::{Limits, LoadError, Runtime};
use meow_core::{AddOnFault, AddOnRunner, ReadComponent};
use meow_module_api::{Context, Error, ErrorKind, Event, Module, Result, StartReason, StopReason};
use tracing::error;

/// Shared by all add-ons. Without any, it is never created.
static RUNTIME: Mutex<Option<Runtime>> = Mutex::new(None);

#[derive(Debug)]
pub(crate) struct AddOns;

impl AddOnRunner for AddOns {
    fn check(&self, component: &[u8]) -> std::result::Result<(), AddOnFault> {
        let loaded = runtime().and_then(|runtime| runtime.load(component, Limits::default()));
        loaded.map(drop).map_err(|cause| match cause {
            LoadError::Invalid(_) => AddOnFault::Invalid,
            LoadError::Incompatible(_) => AddOnFault::Incompatible,
            cause => {
                error!(%cause, "add-ons cannot run");
                AddOnFault::Unavailable
            }
        })
    }

    fn create(&self, component: ReadComponent) -> Box<dyn Module> {
        Box::new(AddOn::Waiting(Some(component)))
    }
}

fn runtime() -> std::result::Result<Runtime, LoadError> {
    let mut runtime = RUNTIME.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(runtime) = &*runtime {
        return Ok(runtime.clone());
    }
    Ok(runtime.insert(Runtime::new()?).clone())
}

/// Compiles its code when it starts, which happens on a thread of its own.
enum AddOn {
    Waiting(Option<ReadComponent>),
    Running(Box<dyn Module>),
}

impl AddOn {
    fn module(&mut self) -> Result<&mut dyn Module> {
        match self {
            Self::Running(module) => Ok(&mut **module),
            Self::Waiting(_) => Err(Error::new(ErrorKind::Fatal, "the add-on is not running")),
        }
    }
}

impl Module for AddOn {
    fn start(&mut self, context: &Context, reason: &StartReason) -> Result<()> {
        if let Self::Waiting(read) = self
            && let Some(read) = read.take()
        {
            let fatal = |cause: LoadError| Error::new(ErrorKind::Fatal, cause.to_string());
            let component = read()?;
            let add_on = runtime().and_then(|runtime| runtime.load(&component, Limits::default()));
            *self = Self::Running(add_on.map_err(fatal)?.create());
        }
        self.module()?.start(context, reason)
    }

    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        self.module()?.on_event(context, event)
    }

    fn stop(&mut self, context: &Context, reason: StopReason) -> Result<()> {
        self.module()?.stop(context, reason)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io, sync::Arc};

    use meow_module_api::{
        ApiVersion, Grants, Manifest,
        host::{Failure, ModuleRunner},
        testing::TestHost,
        ui::CommandInvocation,
    };

    use super::*;

    const RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../module-api/compat/1.0");

    fn start(component: ReadComponent) -> std::result::Result<ModuleRunner, Failure> {
        let manifest = fs::read_to_string(format!("{RELEASE}/meow-module.json")).unwrap();
        let manifest = Manifest::from_json(&manifest, ApiVersion::CURRENT).unwrap();
        let host = Arc::new(TestHost::new());
        let create = || AddOns.create(component);
        ModuleRunner::start(
            manifest,
            create,
            host,
            Grants::default(),
            &StartReason::Normal,
        )
    }

    #[test]
    fn a_stored_add_on_runs_until_it_crashes() {
        let component = fs::read(format!("{RELEASE}/add-on.wasm")).unwrap();
        assert_eq!(AddOns.check(&component), Ok(()));
        let mut runner = start(Box::new(move || Ok(component))).unwrap();
        let mut send = |command| {
            let invocation = CommandInvocation::new(command);
            runner.deliver(&Event::CommandInvoked(invocation))
        };
        assert_eq!(send("other"), Ok(()));
        assert!(matches!(send("crash"), Err(Failure::Crashed(_))));
    }

    #[test]
    fn damaged_code_is_noticed_before_and_at_the_start() {
        assert_eq!(AddOns.check(b"\0asm\r\0\x01\0x"), Err(AddOnFault::Invalid));
        let damaged = start(Box::new(|| Ok(b"\0asm\r\0\x01\0x".to_vec())));
        assert!(matches!(damaged, Err(Failure::Crashed(_))));
        let missing = start(Box::new(|| Err(io::ErrorKind::NotFound.into())));
        assert!(matches!(missing, Err(Failure::Error(_))));
    }
}
