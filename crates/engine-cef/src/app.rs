//! The settings every process of Chromium starts with.

use std::{path::PathBuf, sync::Arc, thread};

use cef::{
    App, BrowserProcessHandler, CefString, Client, CommandLine, ImplApp, ImplBrowserProcessHandler,
    ImplCommandLine, ImplSchemeRegistrar, RenderProcessHandler, SchemeRegistrar, WrapApp,
    WrapBrowserProcessHandler, rc::Rc, wrap_app, wrap_browser_process_handler,
};
use meow_core::{Arguments, EngineEvent};
use tracing::warn;

use crate::{
    bridge::Bridge,
    client::{MeowClient, Role},
    features,
    hooks::Hooks,
    interface, page_scheme, privacy, redirect, sleep, sound,
    state::{self, Job, State, post},
};

wrap_app! {
    pub(crate) struct MeowApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let is_main_process = process_type.is_none_or(|kind| kind.to_string().is_empty());
            if let Some(command_line) = command_line.filter(|_| is_main_process) {
                configure(command_line);
            }
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                registrar.add_custom_scheme(
                    Some(&CefString::from(interface::SCHEME)),
                    interface::SCHEME_OPTIONS,
                );
                registrar.add_custom_scheme(
                    Some(&CefString::from(page_scheme::SCHEME)),
                    page_scheme::SCHEME_OPTIONS,
                );
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(BrowserProcess::new())
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(Bridge::new())
        }
    }
}

fn configure(command_line: &mut CommandLine) {
    let set = |name: &str, value: &str| {
        let name = CefString::from(name);
        command_line.append_switch_with_value(Some(&name), Some(&CefString::from(value)));
    };
    // Wayland does not let a program place its windows, which the tabs need. X11 programs work there.
    let platform = CefString::from("ozone-platform");
    if cfg!(target_os = "linux") && command_line.has_switch(Some(&platform)) == 0 {
        set("ozone-platform", "x11");
    }
    // `blocked_popups` takes its place.
    command_line.append_switch(Some(&CefString::from("disable-popup-blocking")));
    // `dialogs` asks for logins. CEF would not hear of them otherwise.
    command_line.append_switch(Some(&CefString::from("disable-chrome-login-prompt")));
    state::with(|state| {
        privacy::configure(command_line, state.send_opt_out);
        state.first_profile.configure(command_line);
    });
    sleep::configure(command_line);
    features::configure(command_line);
}

wrap_browser_process_handler! {
    struct BrowserProcess;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            state::with(State::start);
        }

        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            let Some(command_line) = command_line else {
                return;
            };
            sound::notice_process(command_line);
            if let Some((switch, value)) = redirect::switch()
            {
                let (switch, value) = (CefString::from(switch), CefString::from(&*value));
                command_line.append_switch_with_value(Some(&switch), Some(&value));
            }
        }

        /// Chrome uses this client for windows it opens on its own, for example for an extension.
        fn default_client(&self) -> Option<Client> {
            Some(MeowClient::new(Role::Chrome, Hooks::default()))
        }

        /// The user started Meow again. The new process hands its arguments over and ends.
        fn on_already_running_app_relaunch(
            &self,
            command_line: Option<&mut CommandLine>,
            current_directory: Option<&CefString>,
        ) -> i32 {
            let mut arguments = cef::CefStringList::new();
            if let Some(command_line) = command_line {
                command_line.argv(Some(&mut arguments));
            }
            // The first one is the program.
            let arguments: Vec<_> = arguments.into_iter().skip(1).collect();
            let folder = PathBuf::from(current_directory.map_or_default(CefString::to_string));
            // Looking for files can take a while, for example on another computer.
            let started = thread::Builder::new().spawn(move || {
                let arguments = Arguments::new(arguments, &folder);
                post(Job::Emit(Arc::new(move || {
                    EngineEvent::Relaunched(arguments.clone())
                })));
            });
            if let Err(cause) = started {
                warn!(kind = ?cause.kind(), "cannot start a thread");
            }
            1
        }
    }
}
