use std::{
    collections::BTreeMap,
    env::consts::EXE_SUFFIX,
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

use semver::Version;

use crate::{
    digest::Digest,
    error::{Error, IoContext},
    files,
    launch::AFTER_EXIT,
    registration,
    state::State,
};

/// Written last, so its presence means that a version is complete.
const FILES: &str = "files.json";

/// The files of an installed version with their checksums. Paths are relative to the folder of the
/// version and separated by `/`.
pub type InstalledFiles = BTreeMap<String, Digest>;

/// The folder that Meow is installed in.
#[derive(Debug, Clone)]
pub struct Installation {
    root: PathBuf,
}

/// Tells the launcher that a browser is running for as long as this exists.
#[derive(Debug)]
pub struct Running {
    _lock: File,
}

impl Installation {
    pub fn at(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    /// Finds the installation that a running browser belongs to. There is none if Meow was started
    /// from a build folder or came with the package manager of the system, which then updates it.
    pub fn of_browser(executable: &Path) -> Option<Self> {
        let versions = executable.parent()?.parent()?;
        let root = versions.parent()?;
        let installed = versions.ends_with("versions") && root.join("state.json").exists();
        installed.then(|| Self::at(root))
    }

    pub fn launcher(&self) -> PathBuf {
        self.root.join(format!("meow{EXE_SUFFIX}"))
    }

    pub fn version_folder(&self, version: &Version) -> PathBuf {
        self.versions().join(version.to_string())
    }

    pub fn browser(&self, version: &Version) -> PathBuf {
        self.version_folder(version)
            .join(format!("meow{EXE_SUFFIX}"))
    }

    /// Called by the browser at startup, before anything else uses the installation.
    pub fn mark_running(&self) -> Result<Running, Error> {
        let path = self.running_lock();
        let lock = files::open_lock(&path)?;
        lock.lock_shared().at(&path)?;
        Ok(Running { _lock: lock })
    }

    pub fn is_running(&self) -> Result<bool, Error> {
        Ok(files::try_lock(&self.running_lock())?.is_none())
    }

    /// Called by the browser as soon as its window is usable. A new version that does not do this is
    /// replaced by the previous one.
    pub fn confirm_start(&self, version: &Version) -> Result<(), Error> {
        if self.state()?.unconfirmed_starts.is_some() {
            self.change_state(|state| state.confirm(version))?;
        }
        Ok(())
    }

    /// Selects a version for the next start that an installer has put in place.
    pub fn activate(&self, version: &Version) -> Result<(), Error> {
        if !self.is_complete(version) {
            return Err(Error::NotInstalled(version.clone()));
        }
        let _turn = self.lock_state()?;
        let state = match self.read_state()? {
            Some(mut state) if self.is_complete(&state.current) => {
                state.activate(version.clone());
                state
            }
            _ => State::of_new_installation(version.clone()),
        };
        self.write_state(&state)
    }

    /// Differs once Meow was removed and installed again, even in the same folder. None if an older installer
    /// put it there.
    pub fn id(&self) -> Result<Option<String>, Error> {
        Ok(self.read_state()?.and_then(|state| state.installation))
    }

    /// Tells the system that this installation contains a browser, so that the user can choose it for
    /// links. Returns whether that was new. Another installation keeps its place while it exists. Only
    /// Windows needs this.
    pub fn offer_browser(&self, running: &Version) -> Result<bool, Error> {
        if !registration::is_due(&self.launcher()) {
            return Ok(false);
        }
        // After an update, an older launcher is still in place. It might neither open links safely nor
        // remove the registration again.
        self.renew_launcher(running)?;
        self.register()?;
        Ok(true)
    }

    /// The same for an installer, which replaces what another installation has registered.
    pub(crate) fn register(&self) -> Result<(), Error> {
        registration::register(&self.launcher()).map_err(Error::Registration)
    }

    /// Called before an installer replaces or removes the files.
    pub(crate) fn prepare_uninstall(&self) -> Result<(), Error> {
        registration::remove_for_old_uninstaller(&self.launcher()).map_err(Error::Registration)
    }

    /// Starts Meow again once this browser has ended, with the new version if there is one.
    pub fn restart(&self) -> Command {
        let mut command = Command::new(self.launcher());
        command.arg(AFTER_EXIT);
        command
    }

    /// What an installed version consists of, or nothing if it is incomplete.
    pub(crate) fn files(&self, version: &Version) -> Result<InstalledFiles, Error> {
        let content = files::read_if_exists(&self.version_folder(version).join(FILES))?;
        content.map_or_else(
            || Ok(InstalledFiles::new()),
            |content| Ok(serde_json::from_slice(&content)?),
        )
    }

    /// Marks a version as complete. Its files must be on the disk already.
    pub fn complete(&self, version: &Version, files: &InstalledFiles) -> Result<(), Error> {
        let path = self.version_folder(version).join(FILES);
        files::write_atomically(&path, &serde_json::to_vec_pretty(files)?)
    }

    pub(crate) fn is_complete(&self, version: &Version) -> bool {
        self.version_folder(version).join(FILES).exists()
    }

    pub(crate) fn state(&self) -> Result<State, Error> {
        match self.read_state()? {
            Some(state) => Ok(state),
            None => self.rebuild_state(),
        }
    }

    /// Changes the state while no other process does.
    pub(crate) fn change_state(&self, change: impl FnOnce(&mut State)) -> Result<State, Error> {
        let _turn = self.lock_state()?;
        let mut state = self.state()?;
        change(&mut state);
        self.write_state(&state)?;
        Ok(state)
    }

    /// Deletes the versions that are not needed any more, except `unfinished`. What is still in use is
    /// left for the next time.
    pub(crate) fn clean_up(&self, unfinished: Option<&Version>) -> Result<(), Error> {
        let state = self.state()?;
        for version in self.installed_versions()? {
            if state.needs(&version) || unfinished == Some(&version) {
                continue;
            }
            let folder = self.version_folder(&version);
            // First, because a half deleted version must not count as complete.
            let deleted = files::remove_if_exists(&folder.join(FILES))
                .and_then(|()| fs::remove_dir_all(&folder).at(&folder));
            if let Err(error) = deleted {
                tracing::debug!(%error, "an old version cannot be deleted yet");
            }
        }
        Ok(())
    }

    /// Replaces the launcher by the one that came with the running version.
    pub(crate) fn renew_launcher(&self, version: &Version) -> Result<(), Error> {
        let path = self.version_folder(version).join(launcher_in_version());
        let Some(new) = files::read_if_exists(&path)? else {
            return Ok(());
        };
        let _turn = self.lock_state()?;
        let launcher = self.launcher();
        if files::read_if_exists(&launcher)?.as_ref() == Some(&new) {
            return Ok(());
        }
        let copy = self.root.join("launcher.new");
        fs::write(&copy, new).at(&copy)?;
        files::make_executable(&copy)?;
        File::options()
            .write(true)
            .open(&copy)
            .and_then(|file| file.sync_all())
            .at(&copy)?;
        fs::rename(&copy, &launcher).at(&launcher)
    }

    pub(crate) fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }

    pub(crate) fn launch_lock(&self) -> PathBuf {
        self.root.join("launch.lock")
    }

    fn running_lock(&self) -> PathBuf {
        self.root.join("running.lock")
    }

    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    fn lock_state(&self) -> Result<File, Error> {
        let path = self.root.join("state.lock");
        let lock = files::open_lock(&path)?;
        lock.lock().at(&path)?;
        Ok(lock)
    }

    fn read_state(&self) -> Result<Option<State>, Error> {
        let content = files::read_if_exists(&self.root.join("state.json"))?;
        Ok(content.and_then(|content| {
            serde_json::from_slice(&content)
                .inspect_err(
                    |error| tracing::warn!(%error, "the state of the installation is lost"),
                )
                .ok()
        }))
    }

    fn write_state(&self, state: &State) -> Result<(), Error> {
        files::write_atomically(
            &self.root.join("state.json"),
            &serde_json::to_vec_pretty(state)?,
        )
    }

    /// Falls back to the newest complete version if the state is missing or damaged.
    fn rebuild_state(&self) -> Result<State, Error> {
        self.installed_versions()?
            .into_iter()
            .filter(|version| self.is_complete(version))
            .max()
            .map(State::new)
            .ok_or(Error::NotInstalled(Version::new(0, 0, 0)))
    }

    fn installed_versions(&self) -> Result<Vec<Version>, Error> {
        let versions = self.versions();
        let mut found = Vec::new();
        for entry in fs::read_dir(&versions).at(&versions)? {
            let name = entry.at(&versions)?.file_name();
            found.extend(name.to_str().and_then(|name| Version::parse(name).ok()));
        }
        Ok(found)
    }
}

/// Name of the launcher inside the folder of a version.
pub(crate) fn launcher_in_version() -> String {
    format!("meow-launcher{EXE_SUFFIX}")
}
