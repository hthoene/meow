//! Start of the main process and of the helper processes of Chromium. All use the same program.

use std::path::PathBuf;

use cef::{
    App, CefString, ImplCommandLine, Settings, api_hash, args::Args, execute_process,
    get_exit_code, initialize, run_message_loop, shutdown, sys,
};
use meow_core::EventHandler;
use tracing::info;

use crate::{CefEngine, EngineError, app::MeowApp, first_profile, local_state, redirect, state};

/// The icon of windows on Linux, as PNG files with 16 and 128 pixels.
pub type Icon = [&'static [u8]; 2];

/// The number of the icon in Meow's program for Windows, which the packaging puts there.
const PROGRAM_ICON: i32 = 1;

/// Lets Windows show a window as the program with this name. Returns whether it agreed.
#[cfg(target_os = "windows")]
pub type IdentifyWindow = fn(*mut std::ffi::c_void, &str) -> bool;

/// Creates the browser once the engine is ready.
pub type StartBrowser = Box<dyn FnOnce(CefEngine) -> Box<dyn EventHandler>>;

/// Runs after Chromium has ended and closed all files.
pub type AfterEnd = Box<dyn FnOnce()>;

/// What the main process needs. Helper processes never ask for it.
pub struct Config {
    /// The folder that contains those of all stored profiles. Chromium also keeps here what they share.
    pub profiles: PathBuf,
    /// The folder with the encrypted files of profiles that have a password.
    pub protected_profiles: PathBuf,
    /// The folder of the stored profile that opens first, if that is certain.
    pub first_profile: Option<PathBuf>,
    /// The language of Chromium's own texts, and the one that pages should prefer.
    pub language: String,
    /// Tells websites not to share or sell data. Chromium reads it only while it starts.
    pub send_opt_out: bool,
    /// The files of the interface by path, for example `index.html`.
    pub interface: &'static [(&'static str, &'static [u8])],
    pub icon: Icon,
    #[cfg(target_os = "windows")]
    pub identify_window: IdentifyWindow,
    pub start: StartBrowser,
    pub after_end: AfterEnd,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Config").finish_non_exhaustive()
    }
}

/// Defines the entry point of the program. `$config` is a function that returns the [`Config`].
///
/// Windows needs one that CEF's own executable calls in a library, because only that executable can
/// set up the sandbox. Everywhere else this is an ordinary `main` function.
#[macro_export]
macro_rules! entry_point {
    ($config:path) => {
        /// Runs this process, whatever its role is.
        #[cfg(not(target_os = "windows"))]
        pub fn main() -> ::std::process::ExitCode {
            $crate::entry::main($config)
        }

        /// Called by CEF's executable for programs with windows.
        ///
        /// # Safety
        ///
        /// Only that executable may call it, with the values the system gave it.
        #[cfg(target_os = "windows")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn RunWinMain(
            instance: *mut ::std::ffi::c_void,
            _command_line: *const u16,
            _show: i32,
            sandbox: *mut ::std::ffi::c_void,
            _version: *mut ::std::ffi::c_void,
        ) -> i32 {
            // SAFETY: The caller passes valid values, see above.
            unsafe { $crate::entry::windows_main(instance, sandbox, $config) }
        }
    };
}

/// What [`entry_point`](crate::entry_point) expands to. Not meant to be used directly.
pub mod entry {
    use super::{Args, Config, EngineError, run};
    use tracing::error;

    #[cfg(not(target_os = "windows"))]
    pub fn main(config: fn() -> Config) -> std::process::ExitCode {
        finish(start(config))
    }

    /// # Safety
    ///
    /// The pointers have to be the ones CEF's executable passes to the library.
    #[cfg(target_os = "windows")]
    #[expect(unsafe_code, reason = "the caller vouches for the pointers")]
    pub unsafe fn windows_main(
        instance: *mut std::ffi::c_void,
        sandbox: *mut std::ffi::c_void,
        config: fn() -> Config,
    ) -> i32 {
        let args = Args::from(cef::MainArgs {
            instance: cef::sys::HINSTANCE(instance.cast()),
        });
        finish(run(&args, sandbox.cast(), config))
    }

    #[cfg(target_os = "linux")]
    fn start(config: fn() -> Config) -> Result<i32, EngineError> {
        run(&Args::new(), std::ptr::null_mut(), config)
    }

    /// The framework is loaded from the application bundle, and helpers enter the sandbox first.
    #[cfg(target_os = "macos")]
    fn start(config: fn() -> Config) -> Result<i32, EngineError> {
        let args = Args::new();
        let is_helper = std::env::args().any(|argument| argument.starts_with("--type="));
        let mut sandbox = is_helper.then(cef::sandbox::Sandbox::new);
        if let Some(sandbox) = &mut sandbox {
            sandbox.initialize(args.as_main_args());
        }
        let program = std::env::current_exe().map_err(|_| EngineError::Framework)?;
        let framework = cef::library_loader::LibraryLoader::new(&program, is_helper);
        if !framework.load() {
            return Err(EngineError::Framework);
        }
        run(&args, std::ptr::null_mut(), config)
    }

    #[cfg(not(target_os = "windows"))]
    fn finish(result: Result<i32, EngineError>) -> std::process::ExitCode {
        u8::try_from(finish_with_code(result)).map_or(std::process::ExitCode::FAILURE, Into::into)
    }

    #[cfg(target_os = "windows")]
    fn finish(result: Result<i32, EngineError>) -> i32 {
        finish_with_code(result)
    }

    fn finish_with_code(result: Result<i32, EngineError>) -> i32 {
        result.unwrap_or_else(|cause| {
            error!(%cause, "cannot start the browser");
            1
        })
    }
}

/// Returns the exit code of the process.
fn run(args: &Args, sandbox: *mut u8, config: fn() -> Config) -> Result<i32, EngineError> {
    // Also selects the version of the API, so it has to be the first call.
    if api_hash(sys::CEF_API_VERSION_LAST, 0).is_null() {
        return Err(EngineError::Version(sys::CEF_API_VERSION_LAST));
    }
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let is_main = !arguments
        .iter()
        .any(|argument| argument.to_string_lossy().starts_with("--type="));
    if is_main {
        redirect::prepare_main();
    } else {
        redirect::prepare_other(&arguments).map_err(EngineError::Protection)?;
    }
    let mut app = MeowApp::new();
    let helper = execute_process(Some(args.as_main_args()), Some(&mut app), sandbox);
    if helper >= 0 {
        return Ok(helper);
    }
    let config = config();
    run_browser(args, sandbox, config, &mut app)
}

/// The languages for pages, the preferred one first. Like Chrome, `de-DE` also accepts `de`, and
/// English is always the last resort.
fn accepted_languages(language: &str) -> String {
    let general = language.split('-').next().unwrap_or(language);
    let mut accepted: Vec<&str> = Vec::new();
    for language in [language, general, "en-US", "en"] {
        if !accepted.contains(&language) {
            accepted.push(language);
        }
    }
    accepted.join(",")
}

fn run_browser(
    args: &Args,
    sandbox: *mut u8,
    mut config: Config,
    app: &mut App,
) -> Result<i32, EngineError> {
    let profiles = config.profiles.to_string_lossy();
    let wants_sandbox = args
        .as_cmd_line()
        .is_none_or(|line| line.has_switch(Some(&CefString::from("no-sandbox"))) == 0);
    let settings = Settings {
        no_sandbox: i32::from(!wants_sandbox),
        // The context that CEF creates on its own belongs to no profile and stores nothing.
        root_cache_path: CefString::from(&*profiles),
        locale: CefString::from(&*config.language),
        accept_language_list: CefString::from(&*accepted_languages(&config.language)),
        chrome_app_icon_id: PROGRAM_ICON,
        // The log of Chromium contains addresses.
        log_severity: if cfg!(debug_assertions) {
            cef::LogSeverity::WARNING
        } else {
            cef::LogSeverity::DISABLE
        },
        ..Settings::default()
    };
    let protected = config.protected_profiles.clone();
    redirect::set_folders(&config.profiles, &protected);
    redirect::remove_reports(&protected);
    first_profile::prepare_unused(&config.profiles).map_err(EngineError::Folder)?;
    let folder = config.profiles.clone();
    let after_end = std::mem::replace(&mut config.after_end, Box::new(|| ()));
    state::prepare(config);
    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(app),
        sandbox,
    ) == 0
    {
        let code = get_exit_code();
        // A running Meow took over, which is a success.
        let handed_over = sys::cef_resultcode_t::CEF_RESULT_CODE_NORMAL_EXIT_PROCESS_NOTIFIED;
        return if code == handed_over as i32 {
            info!("a running Meow took over");
            Ok(0)
        } else {
            Err(EngineError::Start(code))
        };
    }
    run_message_loop();
    state::clear();
    shutdown();
    after_end();
    redirect::remove_reports(&protected);
    local_state::forget_removed_profiles(&folder);
    // Missing in the log after a crash.
    info!("ended");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_last_resort() {
        assert_eq!(accepted_languages("de-DE"), "de-DE,de,en-US,en");
        assert_eq!(accepted_languages("en-US"), "en-US,en");
        assert_eq!(accepted_languages("fr"), "fr,en-US,en");
    }
}
