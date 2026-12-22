//! Runs the add-ons that the user installed.

use std::path::{Path, PathBuf};

use meow_addon_runtime::{Limits, LoadError, Runtime};
use meow_core::{AddOnFault, AddOnRunner, ReadComponent};
use meow_module_api::{Context, Error, ErrorKind, Event, Module, Result, StartReason, StopReason};
use tracing::{error, warn};

#[derive(Debug)]
pub(crate) struct AddOns;

impl AddOnRunner for AddOns {
    fn check(&self, component: &[u8]) -> std::result::Result<(), AddOnFault> {
        Runtime::check(component).map_err(|cause| match cause {
            LoadError::Invalid(_) => AddOnFault::Invalid,
            LoadError::Incompatible(_) => AddOnFault::Incompatible,
            cause => {
                error!(%cause, "add-ons cannot run");
                AddOnFault::Unavailable
            }
        })
    }

    fn create(&self, component: ReadComponent, compiled: Option<PathBuf>) -> Box<dyn Module> {
        Box::new(AddOn::Waiting(Some((component, compiled))))
    }
}

/// Compiles its code when it starts, which happens on a thread of its own.
enum AddOn {
    Waiting(Option<(ReadComponent, Option<PathBuf>)>),
    Running(Box<dyn Module>),
}

fn load(
    component: &[u8],
    compiled: Option<&Path>,
) -> std::result::Result<Box<dyn Module>, LoadError> {
    let kept = compiled.and_then(|folder| {
        let kept = Runtime::with_cache(component, folder);
        kept.inspect_err(|cause| warn!(%cause, "the compiled code of an add-on is not kept"))
            .ok()
    });
    let runtime = kept.map_or_else(Runtime::new, Ok)?;
    Ok(runtime.load(component, Limits::default())?.create())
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
            && let Some((read, compiled)) = read.take()
        {
            let fatal = |cause: LoadError| Error::new(ErrorKind::Fatal, cause.to_string());
            let component = read()?;
            *self = Self::Running(load(&component, compiled.as_deref()).map_err(fatal)?);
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
    use std::{collections::BTreeSet, fs, io, sync::Arc};

    use meow_module_api::{
        ApiVersion, Grants, Manifest,
        host::{Failure, ModuleRunner},
        testing::TestHost,
        ui::CommandInvocation,
    };

    use super::*;

    const RELEASE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../module-api/compat/1.0");

    fn start(component: ReadComponent) -> std::result::Result<ModuleRunner, Failure> {
        start_with(component, tempfile::tempdir().unwrap().path())
    }

    fn start_with(
        component: ReadComponent,
        folder: &Path,
    ) -> std::result::Result<ModuleRunner, Failure> {
        let manifest = fs::read_to_string(format!("{RELEASE}/meow-module.json")).unwrap();
        let manifest = Manifest::from_json(&manifest, ApiVersion::CURRENT).unwrap();
        let host = Arc::new(TestHost::new());
        let create = || AddOns.create(component, Some(folder.join("notes.compiled")));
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

    /// All files with compiled code.
    fn compiled(folder: &Path) -> BTreeSet<PathBuf> {
        let mut files = BTreeSet::new();
        let mut folders = vec![folder.to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else if entry.path().extension().is_none() {
                    files.insert(entry.path());
                }
            }
        }
        files
    }

    #[test]
    fn compiled_code_is_kept_for_the_same_file_only() {
        let folder = tempfile::tempdir().unwrap();
        let component = fs::read(format!("{RELEASE}/add-on.wasm")).unwrap();
        let start = |component: Vec<u8>| {
            start_with(Box::new(move || Ok(component)), folder.path()).unwrap();
            compiled(folder.path())
        };
        let first = start(component.clone());
        assert_eq!(first.len(), 1);
        let code = first.first().unwrap();
        let written = fs::metadata(code).unwrap().modified().unwrap();

        assert_eq!(start(component.clone()), first);
        assert_eq!(fs::metadata(code).unwrap().modified().unwrap(), written);

        // Damaged code is compiled again.
        fs::write(code, "damaged").unwrap();
        assert_eq!(start(component.clone()), first);
        assert!(fs::metadata(code).unwrap().len() > 1000);

        // An empty section of its own changes the file, but not the code.
        let changed = [&component[..], &[0, 2, 1, b'x']].concat();
        let second = start(changed);
        assert_eq!(second.len(), 1);
        assert!(second.is_disjoint(&first));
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
