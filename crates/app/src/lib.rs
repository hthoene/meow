//! Connects the parts of Meow.

mod add_ons;
mod default_browser;
mod files;
mod instance;
mod log;
mod programs;
mod updates;

use std::{env, sync::Arc};

use instance::Instance;
use meow_core::{Application, Arguments, Environment, Folders, Launch, Platform};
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
const MODULES: &[ModuleEntry] = &[
    meow_module_ad_blocking::MODULE,
    meow_module_dangerous_websites::MODULE,
    meow_module_tidy_tabs::MODULE,
];

/// Gives access to the lists of Google Safe Browsing. It is not part of the source code.
const GOOGLE_KEY: Option<&str> = option_env!("MEOW_GOOGLE_API_KEY");

entry_point!(config);

fn config() -> Config {
    let named = meow_platform::data_folder();
    let is_named = named.is_some();
    let data = named.unwrap_or_else(|| env::temp_dir().join("meow"));
    let data = meow_platform::real_folder(data);
    log::start(&data);
    if !is_named {
        warn!("the system names no folder for data, using a temporary one");
    }
    if !meow_platform::identify() {
        warn!("an icon in the taskbar will not follow updates");
    }
    let language = meow_platform::language().unwrap_or_else(|| "en-US".to_owned());
    let folders = Folders::new(data.clone());
    let (profiles, protected_profiles) = (folders.profiles(), folders.protected_profiles());
    let used_folders = folders.clone();
    let google_key = GOOGLE_KEY.filter(|key| !key.is_empty());
    let environment = Environment {
        folders,
        platform: platform(),
        language: language.clone(),
        version: env!("CARGO_PKG_VERSION"),
        modules: MODULES,
        add_ons: &add_ons::AddOns,
        clipboard: Arc::new(meow_platform::Clipboard::default()),
        has_safe_browsing: google_key.is_some(),
        clock: meow_core::system_time,
        file_opener: &files::Files,
        programs: &programs::SystemPrograms,
        default_browser: &default_browser::SystemBrowser,
    };
    let arguments = env::args_os().skip(1);
    let arguments = arguments.map(|argument| argument.to_string_lossy().into_owned());
    let arguments = Arguments::new(arguments, &env::current_dir().unwrap_or_default());
    // The modules get ready while the engine starts.
    let mut launch = Launch::from_arguments(arguments);
    launch.receive_password(updates::receive_password);
    let instance = Instance::new(&data, environment, launch);
    let settings = instance.settings();
    let updates = updates::Updates::new(settings.update_address);
    let restart = updates.restart();
    Config {
        profiles,
        protected_profiles,
        first_profile: instance.first_profile(),
        language,
        send_opt_out: settings.connections.send_opt_out,
        google_key,
        interface: INTERFACE,
        icon: ICON,
        start: Box::new(move |engine| {
            let updates = Box::new(updates);
            Box::new(Application::start(engine, instance.prepare(), updates))
        }),
        after_end: Box::new(move || {
            used_folders.remove_deleted_profiles();
            restart.run();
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
