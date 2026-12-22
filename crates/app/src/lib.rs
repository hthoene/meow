//! Connects the parts of Meow.

mod log;
mod updates;

use std::env;

use meow_core::{Browser, Environment, Modules, Platform, SettingsStore};
use meow_engine_cef::{Config, Icon, entry_point};
use meow_module_api::ModuleEntry;
use tracing::warn;

/// The files of `ui/dist` by name.
const INTERFACE: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/interface.rs"));

const ICON: Icon = [
    include_bytes!("../../../packaging/icon/meow-16.png"),
    include_bytes!("../../../packaging/icon/meow-128.png"),
];

/// The modules that are part of Meow. The settings show them in this order.
const MODULES: &[ModuleEntry] = &[meow_module_ad_blocking::MODULE];

entry_point!(config);

fn config() -> Config {
    let named = meow_platform::data_folder();
    let is_named = named.is_some();
    let data = named.unwrap_or_else(|| env::temp_dir().join("meow"));
    log::start(&data);
    if !is_named {
        warn!("the system names no folder for data, using a temporary one");
    }
    if !meow_platform::identify() {
        warn!("an icon in the taskbar will not follow updates");
    }
    let language = meow_platform::language().unwrap_or_else(|| "en-US".to_owned());
    let settings = SettingsStore::open(data.join("settings.json"));
    let environment = Environment {
        folder: data.join("profiles/default/modules"),
        platform: platform(),
        language: language.clone(),
        version: env!("CARGO_PKG_VERSION"),
    };
    // They get ready while the engine starts.
    let modules = Modules::start(MODULES, &environment, settings.get());
    let installed = updates::Installed::find();
    Config {
        profile: data.join("profile"),
        language,
        send_opt_out: settings.get().privacy.send_opt_out,
        interface: INTERFACE,
        icon: ICON,
        start: Box::new(move |engine| {
            let addresses = addresses();
            let updates = settings.get().updates.clone();
            let browser = Browser::start(engine, settings, modules, platform(), &addresses);
            match installed {
                Some(installed) => installed.watch(Box::new(browser), updates),
                None => Box::new(browser),
            }
        }),
    }
}

fn platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Linux
    }
}

/// What the user wants to open, for example from another program.
fn addresses() -> Vec<String> {
    let arguments = env::args().skip(1);
    arguments
        .filter(|argument| !argument.starts_with('-'))
        .collect()
}
