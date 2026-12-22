use std::{
    io::Read,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use semver::Version;

use crate::{
    download::Downloader,
    error::Error,
    installation::Installation,
    release::{Release, SignedRelease, TrustedKeys},
    requests::{Next, Requests},
    stage::Stage,
    transport::Transport,
};

/// Keeps a broken server from filling the memory.
const MAX_RELEASE_BYTES: u64 = 4 * 1024 * 1024;
/// Startup belongs to the user.
const FIRST_CHECK: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_mins(15);
/// Whoever changes the settings often changes them again right away.
const CHECK_AFTER_CHANGE: Duration = Duration::from_secs(3);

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
    /// The user asked for a check, which begins.
    Checking,
    /// The check that the user asked for found nothing new.
    UpToDate,
    /// There is a new version that has not been downloaded.
    Available(Version),
    Downloading(Version),
    /// The next start uses this version.
    Ready(Version),
    /// What the user asked for failed: the download of this version, or already the check. Automatic
    /// checks fail silently and are repeated.
    Failed(Option<Version>),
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
        settings: Settings,
        commands: &Receiver<Command>,
        mut report: impl FnMut(Event),
    ) {
        let requests = Requests::new(commands);
        let mut plan = Plan {
            settings,
            next: Instant::now() + FIRST_CHECK,
            is_installing: false,
        };
        loop {
            let is_asked = match requests.wait_until(plan.next) {
                Next::End => return,
                Next::Command(Command::Configure(settings)) => {
                    plan.configure(settings);
                    continue;
                }
                Next::Command(Command::Check) => {
                    report(Event::Checking);
                    true
                }
                Next::Command(Command::Install) => {
                    plan.is_installing = true;
                    true
                }
                Next::Time => plan.is_installing,
            };
            let (mode, limit) = plan.round(is_asked);
            let mut found = None;
            let is_interrupted = || requests.are_waiting();
            let channel = &plan.settings.channel;
            let result = self.update(channel, mode, limit, &is_interrupted, |event| {
                if let Event::Available(version) = &event {
                    found = Some(version.clone());
                }
                report(event);
            });
            plan.next = Instant::now() + plan.settings.check_interval;
            match result {
                Ok(is_known) => {
                    if is_asked && !is_known {
                        report(Event::UpToDate);
                    }
                }
                Err(Error::Interrupted) => {
                    plan.next = Instant::now();
                    continue;
                }
                Err(error) => {
                    tracing::warn!(%error, "looking for a new version failed");
                    plan.next = plan.next.min(Instant::now() + RETRY);
                    if is_asked {
                        report(Event::Failed(found));
                    }
                }
            }
            plan.is_installing = false;
        }
    }

    /// Does one round. Reports what the user may want to know, and returns whether there was anything.
    /// `is_interrupted` can stop a download, which the next round continues.
    pub fn update(
        &self,
        channel: &str,
        mode: Mode,
        max_bytes_per_second: Option<u64>,
        is_interrupted: &dyn Fn() -> bool,
        mut report: impl FnMut(Event),
    ) -> Result<bool, Error> {
        if let Err(error) = self.installation.renew_launcher(&self.running) {
            tracing::debug!(%error, "the launcher cannot be replaced yet");
        }
        if mode == Mode::Off {
            return Ok(false);
        }
        let Some(release) = self.check(channel)? else {
            self.installation.clean_up(None)?;
            let ready = self.installation.state()?.pending;
            let is_ready = ready.is_some();
            ready.map(Event::Ready).into_iter().for_each(report);
            return Ok(is_ready);
        };
        let version = release.version.clone();
        if mode == Mode::Notify {
            report(Event::Available(version));
            return Ok(true);
        }
        report(Event::Downloading(version.clone()));
        let result = self.install(&release, max_bytes_per_second, is_interrupted);
        report(if result.is_ok() {
            Event::Ready(version)
        } else {
            Event::Available(version)
        });
        result.map(|()| true)
    }

    /// Returns the published release if it is newer than everything known here. A channel that is behind,
    /// for example after switching from beta to stable, therefore has nothing to offer until it catches
    /// up: an older browser cannot read the profile of a newer one.
    fn check(&self, channel: &str) -> Result<Option<Release>, Error> {
        let target = Release::current_target();
        let path = Release::published_path(channel, &target);
        let mut content = Vec::new();
        let response = match self.transport.get(&path, None) {
            // Nothing has been released there yet.
            Err(Error::Status(404)) => return Ok(None),
            response => response?,
        };
        response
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

    fn install(
        &self,
        release: &Release,
        max_bytes_per_second: Option<u64>,
        is_interrupted: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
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
                is_interrupted,
            },
            running: (&folder, &files),
        };
        stage.assemble()?;
        self.installation
            .change_state(|state| state.offer(version.clone()))?;
        Ok(())
    }
}

/// What happens next and how.
struct Plan {
    settings: Settings,
    next: Instant,
    /// The user started a download. An interruption does not end it.
    is_installing: bool,
}

impl Plan {
    fn configure(&mut self, settings: Settings) {
        let is_other_release =
            settings.mode != self.settings.mode || settings.channel != self.settings.channel;
        let delay = if is_other_release {
            CHECK_AFTER_CHANGE
        } else {
            settings.check_interval
        };
        self.next = self.next.min(Instant::now() + delay);
        self.settings = settings;
    }

    /// Mode and speed limit of a round.
    fn round(&self, is_asked: bool) -> (Mode, Option<u64>) {
        let Settings {
            mode,
            max_bytes_per_second: limit,
            ..
        } = self.settings;
        match (self.is_installing, is_asked) {
            (true, _) => (Mode::Automatic, None),
            (false, true) => (mode.max_notify(), limit),
            (false, false) => (mode, limit),
        }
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
