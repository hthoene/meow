//! The settings every process of Chromium starts with.

use cef::{
    App, BrowserProcessHandler, CefString, Client, CommandLine, ImplApp, ImplBrowserProcessHandler,
    ImplCommandLine, ImplSchemeRegistrar, RenderProcessHandler, SchemeRegistrar, WrapApp,
    WrapBrowserProcessHandler, rc::Rc, wrap_app, wrap_browser_process_handler,
};
use meow_core::EngineEvent;

use crate::{
    bridge::Bridge,
    client::{MeowClient, Role},
    interface,
    state::{self, State},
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
    if cfg!(debug_assertions) {
        // Lets developers start Meow with an unpacked extension.
        let name = CefString::from("disable-features");
        // CEF already put features here that crash without Chrome's own window.
        let existing = CefString::from(&command_line.switch_value(Some(&name)));
        command_line.remove_switch(Some(&name));
        set(
            "disable-features",
            &format!("{existing},DisableLoadExtensionCommandLineSwitch"),
        );
    }
}

wrap_browser_process_handler! {
    struct BrowserProcess;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            state::with(State::start);
        }

        /// Chrome uses this client for windows it opens on its own, for example for an extension.
        fn default_client(&self) -> Option<Client> {
            Some(MeowClient::new(Role::Chrome))
        }

        /// The user started Meow again. The new process hands its arguments over and ends.
        fn on_already_running_app_relaunch(
            &self,
            command_line: Option<&mut CommandLine>,
            _current_directory: Option<&CefString>,
        ) -> i32 {
            let mut arguments = cef::CefStringList::new();
            if let Some(command_line) = command_line {
                command_line.arguments(Some(&mut arguments));
            }
            state::with(|state| {
                state.bring_to_front();
                for address in arguments {
                    state.emit(EngineEvent::TabRequested {
                        address,
                        foreground: true,
                    });
                }
            });
            1
        }
    }
}
