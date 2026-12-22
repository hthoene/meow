//! Keeps an installed Meow up to date.

use std::{
    env,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use meow_core::{
    UpdateChannel, UpdateMode, UpdateObstacle, UpdateService, UpdateSettings, UpdateStatus,
};
use meow_updater::{
    Command, Error, Event, HttpTransport, Installation, Mode, Running, Settings, TrustedKeys,
    Updater, Version,
};
use tracing::{error, info, warn};

/// Public minisign keys, set when a release is built. Without one, Meow does not look for updates.
const KEYS: Option<&str> = option_env!("MEOW_UPDATE_KEYS");
const ADDRESS: &str = "https://github.com/hthoene/meow/releases/download";

/// The installation this browser was started from.
struct Installed {
    installation: Installation,
    version: Version,
    running: Running,
}

/// Looks for updates on a thread of its own.
pub(crate) struct Updates {
    /// None if there is no installation, and once the thread has it.
    installed: Option<Installed>,
    address: Option<String>,
    status: Arc<Mutex<UpdateStatus>>,
    /// None as long as nobody listens.
    commands: Option<Sender<Command>>,
    restart: Restart,
}

/// Starts Meow again after it has ended, if the user wants that.
#[derive(Clone)]
pub(crate) struct Restart {
    installation: Option<Installation>,
    is_wanted: Arc<AtomicBool>,
}

impl Updates {
    /// Finds the installation and tells the launcher that it is in use.
    pub(crate) fn new(address: Option<String>) -> Self {
        let (installed, obstacle) = match find() {
            Ok(installed) if KEYS.is_some() => (Some(installed), None),
            Ok(installed) => (Some(installed), Some(UpdateObstacle::NoKey)),
            Err(obstacle) => (None, Some(obstacle)),
        };
        let installation = installed.as_ref().map(|found| found.installation.clone());
        let status = obstacle.map_or_else(UpdateStatus::default, |obstacle| {
            UpdateStatus::Impossible { obstacle }
        });
        Self {
            installed,
            address,
            status: Arc::new(Mutex::new(status)),
            commands: None,
            restart: Restart {
                installation,
                is_wanted: Arc::default(),
            },
        }
    }

    pub(crate) fn restart(&self) -> Restart {
        self.restart.clone()
    }

    fn send(&self, command: Command) {
        if let Some(commands) = &self.commands
            && commands.send(command).is_err()
        {
            error!("nobody looks for updates any more");
        }
    }
}

fn find() -> Result<Installed, UpdateObstacle> {
    let installation = env::current_exe()
        .ok()
        .and_then(|program| Installation::of_browser(&program));
    let Some(installation) = installation else {
        return Err(if cfg!(target_os = "windows") {
            UpdateObstacle::NotInstalled
        } else {
            UpdateObstacle::System
        });
    };
    let failed = |error: Error| {
        warn!(%error, "updates are not possible");
        UpdateObstacle::NoAccess
    };
    let version = Version::parse(env!("CARGO_PKG_VERSION"));
    Ok(Installed {
        version: version.map_err(|_invalid| UpdateObstacle::NotInstalled)?,
        running: installation.mark_running().map_err(failed)?,
        installation,
    })
}

impl UpdateService for Updates {
    fn start(&mut self, settings: &UpdateSettings, changed: Box<dyn Fn() + Send + Sync>) {
        let Some(installed) = self.installed.take() else {
            return;
        };
        let (sender, commands) = channel();
        self.commands = KEYS.map(|_| sender);
        let status = Arc::clone(&self.status);
        let show = move |shown| {
            *status.lock().unwrap_or_else(PoisonError::into_inner) = shown;
            changed();
        };
        let settings = translate(settings);
        let address = self.address.take();
        let address = address.unwrap_or_else(|| ADDRESS.to_owned());
        thread::spawn(move || installed.keep_current(settings, &address, &commands, show));
    }

    fn status(&self) -> UpdateStatus {
        let status = self.status.lock();
        status.unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn configure(&self, settings: &UpdateSettings) {
        self.send(Command::Configure(translate(settings)));
    }

    fn check(&self) {
        self.send(Command::Check);
    }

    fn install(&self) {
        self.send(Command::Install);
    }

    fn set_restart(&self, restart: bool) {
        self.restart.is_wanted.store(restart, Ordering::Relaxed);
        // Has to happen now: once the windows are closed, another program is in front.
        if restart && !meow_platform::give_up_foreground() {
            info!("the window may open behind others after the restart");
        }
    }
}

impl Restart {
    /// Called when all files are closed. The launcher waits until this process has ended. The options
    /// of this start apply again, but its addresses have been opened already.
    pub(crate) fn run(&self) {
        if !self.is_wanted.load(Ordering::Relaxed) {
            return;
        }
        let Some(installation) = &self.installation else {
            return;
        };
        let options = env::args_os()
            .skip(1)
            .filter(|argument| argument.as_encoded_bytes().starts_with(b"-"));
        if let Err(cause) = installation.restart().args(options).spawn() {
            error!(kind = ?cause.kind(), "cannot start Meow again");
        }
    }
}

impl Installed {
    fn keep_current(
        self,
        settings: Settings,
        address: &str,
        commands: &Receiver<Command>,
        show: impl Fn(UpdateStatus),
    ) {
        let confirmed = self.installation.confirm_start(&self.version);
        let result = confirmed.and_then(|()| self.update(settings, address, commands, &show));
        if let Err(error) = result {
            warn!(%error, "updates are not possible");
            let obstacle = match error {
                Error::InvalidKey => UpdateObstacle::NoKey,
                _ => UpdateObstacle::NoAccess,
            };
            show(UpdateStatus::Impossible { obstacle });
        }
        // The launcher looks at this until the process ends.
        let _running = self.running;
        loop {
            thread::park();
        }
    }

    fn update(
        &self,
        settings: Settings,
        address: &str,
        commands: &Receiver<Command>,
        show: impl Fn(UpdateStatus),
    ) -> Result<(), Error> {
        let Some(keys) = KEYS else {
            return Ok(());
        };
        let keys = TrustedKeys::parse(keys)?;
        if !meow_platform::enter_background() {
            info!("updates run with normal priority");
        }
        let updater = Updater::new(
            self.installation.clone(),
            self.version.clone(),
            keys,
            HttpTransport::new(address),
        );
        updater.run(settings, commands, |event| {
            info!(?event, "update");
            show(describe(&event));
        });
        Ok(())
    }
}

fn describe(event: &Event) -> UpdateStatus {
    match event {
        Event::Checking => UpdateStatus::Checking,
        Event::UpToDate => UpdateStatus::UpToDate,
        Event::Available(version) => UpdateStatus::Available {
            version: version.to_string(),
        },
        Event::Downloading(version) => UpdateStatus::Downloading {
            version: version.to_string(),
        },
        Event::Ready(version) => UpdateStatus::Ready {
            version: version.to_string(),
        },
        Event::Failed(version) => UpdateStatus::Failed {
            version: version.as_ref().map(ToString::to_string),
        },
    }
}

fn translate(settings: &UpdateSettings) -> Settings {
    let limit = settings.max_kilobytes_per_second;
    Settings {
        mode: match settings.mode {
            UpdateMode::Automatic => Mode::Automatic,
            UpdateMode::Notify => Mode::Notify,
            UpdateMode::Off => Mode::Off,
        },
        channel: match settings.channel {
            UpdateChannel::Stable => "stable".to_owned(),
            UpdateChannel::Beta => "beta".to_owned(),
        },
        check_interval: Duration::from_hours(settings.check_interval_hours.max(1).into()),
        max_bytes_per_second: (limit > 0).then(|| u64::from(limit) * 1000),
    }
}
