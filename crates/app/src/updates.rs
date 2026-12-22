//! Keeps an installed Meow up to date.

use std::{
    env,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::Duration,
};

use meow_core::{EngineEvent, EventHandler, UpdateMode, UpdateSettings, WindowEvent};
use meow_updater::{
    Error, HttpTransport, Installation, Mode, Running, Settings, TrustedKeys, Updater, Version,
};
use tracing::{info, warn};

/// Public minisign keys, set when a release is built. Without one, Meow does not look for updates.
const KEYS: Option<&str> = option_env!("MEOW_UPDATE_KEYS");
const ADDRESS: &str = "https://github.com/hthoene/meow/releases/download";

/// The installation this browser was started from.
pub(crate) struct Installed {
    installation: Installation,
    version: Version,
    running: Running,
}

impl Installed {
    /// Finds the installation and tells the launcher that it is in use. There is none in a build
    /// folder.
    pub(crate) fn find() -> Option<Self> {
        let installation = Installation::of_browser(&env::current_exe().ok()?)?;
        let version = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
        match installation.mark_running() {
            Ok(running) => Some(Self {
                installation,
                version,
                running,
            }),
            Err(error) => {
                warn!(%error, "updates are not possible");
                None
            }
        }
    }

    /// Passes all events on to `handler` and starts to look for updates once the interface works.
    pub(crate) fn watch(
        self,
        handler: Box<dyn EventHandler>,
        settings: UpdateSettings,
    ) -> Box<dyn EventHandler> {
        let (usable, receiver) = channel();
        thread::spawn(move || self.keep_current(&receiver, &settings));
        Box::new(Watched {
            handler,
            usable: Some(usable),
        })
    }

    fn keep_current(self, usable: &Receiver<()>, settings: &UpdateSettings) {
        // Ends without a confirmation if the browser ends before.
        if usable.recv().is_err() {
            return;
        }
        let result = self
            .installation
            .confirm_start(&self.version)
            .and_then(|()| self.update(settings));
        if let Err(error) = result {
            warn!(%error, "updates are not possible");
        }
        // The launcher looks at this until the process ends.
        let _running = self.running;
        loop {
            thread::park();
        }
    }

    fn update(&self, settings: &UpdateSettings) -> Result<(), Error> {
        let Some(keys) = KEYS else {
            return Ok(());
        };
        if !meow_platform::enter_background() {
            info!("updates run with normal priority");
        }
        let address = settings.address.as_deref().unwrap_or(ADDRESS);
        let updater = Updater::new(
            self.installation.clone(),
            self.version.clone(),
            TrustedKeys::parse(keys)?,
            HttpTransport::new(address),
        );
        // Nobody sends commands until the interface shows updates.
        let (_commands, received) = channel();
        updater.run(translate(settings), &received, |event| {
            info!(?event, "update");
        });
        Ok(())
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
        channel: settings.channel.clone(),
        check_interval: Duration::from_hours(settings.check_interval_hours.max(1).into()),
        max_bytes_per_second: (limit > 0).then(|| u64::from(limit) * 1000),
    }
}

/// Reports the first message of the interface, which shows that this version works.
struct Watched {
    handler: Box<dyn EventHandler>,
    usable: Option<Sender<()>>,
}

impl EventHandler for Watched {
    fn handle(&mut self, event: EngineEvent) {
        let works = matches!(
            event,
            EngineEvent::Window {
                event: WindowEvent::InterfaceMessage(_),
                ..
            }
        );
        self.handler.handle(event);
        if works
            && let Some(usable) = self.usable.take()
            && usable.send(()).is_err()
        {
            warn!("this version cannot be confirmed");
        }
    }
}
