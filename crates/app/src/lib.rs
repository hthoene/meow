//! Connects the parts of Meow.

mod add_ons;
mod default_browser;
mod entries;
mod files;
mod instance;
mod log;
mod programs;
mod secrets;
mod updates;

use std::{env, sync::Arc};

use instance::Instance;
use meow_core::{
    Application, Arguments, Environment, Folders, Launch, OtherBrowserPlace, Platform,
};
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
    meow_module_json_xml::MODULE,
];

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
    let environment = Environment {
        folders,
        platform: platform(),
        language: language.clone(),
        version: env!("CARGO_PKG_VERSION"),
        modules: MODULES,
        add_ons: &add_ons::AddOns,
        clipboard: Arc::new(meow_platform::Clipboard::default()),
        clock: meow_core::system_time,
        secrets: &secrets::SystemSecrets,
        file_opener: &files::Files,
        programs: &programs::SystemPrograms,
        default_browser: &default_browser::SystemBrowser,
        app_entries: &entries::SystemEntries,
        other_browsers,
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
        interface: INTERFACE,
        icon: ICON,
        #[cfg(target_os = "windows")]
        identify_window: meow_platform::identify_window,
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

fn other_browsers() -> Vec<OtherBrowserPlace> {
    let places = meow_platform::other_browsers().into_iter();
    places
        .map(|(kind, folder)| OtherBrowserPlace { kind, folder })
        .collect()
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
