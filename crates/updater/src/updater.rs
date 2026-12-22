use std::{
    io::Read,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

use semver::Version;

use crate::{
    download::Downloader,
    error::Error,
    installation::Installation,
    release::{Release, SignedRelease, TrustedKeys},
    stage::Stage,
    transport::Transport,
};

/// Keeps a broken server from filling the memory.
const MAX_RELEASE_BYTES: u64 = 4 * 1024 * 1024;
/// Startup belongs to the user.
const FIRST_CHECK: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_mins(15);

/// What Meow does about new versions without being asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Downloads them. They are used after the next restart.
    #[default]
    Automatic,
    /// Reports them and waits for [`Command::Install`].
    Notify,
    /// Nothing. [`Command::Check`] still works.
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    /// Which releases to follow.
    pub channel: String,
    pub check_interval: Duration,
    /// Leaves the rest of the connection to the pages. `None` means as fast as possible.
    pub max_bytes_per_second: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            channel: "stable".to_owned(),
            check_interval: Duration::from_hours(4),
            max_bytes_per_second: Some(1024 * 1024),
        }
    }
}

#[derive(Debug)]
pub enum Command {
    Configure(Settings),
    /// Looks for a new version now.
    Check,
    /// Looks for a new version now and downloads it at full speed.
    Install,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// There is a new version that has not been downloaded.
    Available(Version),
    /// The next start uses this version.
    Ready(Version),
    /// The check that the user asked for found nothing new.
    UpToDate,
    /// What the user asked for failed. Automatic checks fail silently and are repeated.
    Failed,
}

/// Looks for new versions and prepares them for the next start.
#[derive(Debug)]
pub struct Updater<T> {
    installation: Installation,
    running: Version,
    keys: TrustedKeys,
    transport: T,
}

impl<T: Transport> Updater<T> {
    pub fn new(
        installation: Installation,
        running: Version,
        keys: TrustedKeys,
        transport: T,
    ) -> Self {
        Self {
            installation,
            running,
            keys,
            transport,
        }
    }

    /// Works until the sender of the commands is gone. Belongs on a thread of its own with a low
    /// priority.
    pub fn run(
        &self,
        mut settings: Settings,
        commands: &Receiver<Command>,
        mut report: impl FnMut(Event),
    ) {
        let mut wait = FIRST_CHECK;
        loop {
            let (mode, limit, asked) = match commands.recv_timeout(wait) {
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Command::Configure(changed)) => {
                    settings = changed;
                    wait = FIRST_CHECK;
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {
                    (settings.mode, settings.max_bytes_per_second, false)
                }
                Ok(Command::Check) => (
                    settings.mode.max_notify(),
                    settings.max_bytes_per_second,
                    true,
                ),
                Ok(Command::Install) => (Mode::Automatic, None, true),
            };
            wait = settings.check_interval;
            match self.update(&settings.channel, mode, limit) {
                Ok(Some(event)) => report(event),
                Ok(None) if asked => report(Event::UpToDate),
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(%error, "looking for a new version failed");
                    wait = wait.min(RETRY);
                    if asked {
                        report(Event::Failed);
                    }
                }
            }
        }
    }

    /// Does one round and returns what the user may want to know.
    pub fn update(
        &self,
        channel: &str,
        mode: Mode,
        max_bytes_per_second: Option<u64>,
    ) -> Result<Option<Event>, Error> {
        if let Err(error) = self.installation.renew_launcher(&self.running) {
            tracing::debug!(%error, "the launcher cannot be replaced yet");
        }
        if mode == Mode::Off {
            return Ok(None);
        }
        let Some(release) = self.check(channel)? else {
            self.installation.clean_up(None)?;
            let ready = self.installation.state()?.pending;
            return Ok(ready.map(Event::Ready));
        };
        let version = release.version.clone();
        if mode == Mode::Notify {
            return Ok(Some(Event::Available(version)));
        }
        self.install(&release, max_bytes_per_second)?;
        Ok(Some(Event::Ready(version)))
    }

    /// Returns the published release if it is newer than everything known here. A channel that is behind,
    /// for example after switching from beta to stable, therefore has nothing to offer until it catches
    /// up: an older browser cannot read the profile of a newer one.
    fn check(&self, channel: &str) -> Result<Option<Release>, Error> {
        let target = Release::current_target();
        let path = Release::published_path(channel, &target);
        let mut content = Vec::new();
        self.transport
            .get(&path, None)?
            .content
            .take(MAX_RELEASE_BYTES)
            .read_to_end(&mut content)
            .map_err(Error::Connection)?;
        let signed: SignedRelease = serde_json::from_slice(&content)?;
        let release = signed.verify(&self.keys)?;
        if release.channel != channel || release.target != target {
            return Err(Error::InvalidRelease("it is for another system or channel"));
        }
        let state = self.installation.state()?;
        let newest = state.newest_known().max(&self.running);
        let is_new = release.version > *newest;
        Ok(is_new.then_some(release))
    }

    fn install(&self, release: &Release, max_bytes_per_second: Option<u64>) -> Result<(), Error> {
        let version = &release.version;
        self.installation.clean_up(Some(version))?;
        let files = self.installation.files(&self.running)?;
        let folder = self.installation.version_folder(&self.running);
        let stage = Stage {
            installation: &self.installation,
            release,
            downloader: Downloader {
                transport: &self.transport,
                archive: &release.archive,
                folder: self.installation.downloads(),
                max_bytes_per_second,
            },
            running: (&folder, &files),
        };
        stage.assemble()?;
        self.installation
            .change_state(|state| state.offer(version.clone()))?;
        Ok(())
    }
}

impl Mode {
    /// The user asked for a check, so the answer matters even if updates are off.
    fn max_notify(self) -> Self {
        match self {
            Self::Automatic => Self::Automatic,
            Self::Notify | Self::Off => Self::Notify,
        }
    }
}
