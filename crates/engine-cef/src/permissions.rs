//! What pages may only do with the consent of the user. Chromium would ask in a window of its own.

use cef::{
    Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame, ImplPermissionHandler,
    ImplPermissionPromptCallback, MediaAccessCallback, PermissionHandler, PermissionPromptCallback,
    PermissionRequestResult, PermissionRequestTypes as Type, WrapPermissionHandler, rc::Rc,
    wrap_permission_handler,
};
use meow_core::{
    Permission, PermissionRequest, PermissionRequestId, PermissionSite, TabEvent, TabId,
};

use crate::{
    client::Role,
    media_access::MediaPrompt,
    site_permissions,
    state::{self, State},
};

/// What Chromium asks for, and what that means.
const KNOWN: [(Type, Permission); 29] = [
    (Type::CAMERA_STREAM, Permission::Camera),
    (Type::CAMERA_PAN_TILT_ZOOM, Permission::CameraMovement),
    (Type::MIC_STREAM, Permission::Microphone),
    (Type::GEOLOCATION, Permission::Location),
    (Type::NOTIFICATIONS, Permission::Notifications),
    (Type::CLIPBOARD, Permission::Clipboard),
    (Type::MIDI_SYSEX, Permission::Midi),
    (Type::MULTIPLE_DOWNLOADS, Permission::Downloads),
    (Type::CAPTURED_SURFACE_CONTROL, Permission::SharedTab),
    (Type::STORAGE_ACCESS, Permission::EmbeddedData),
    (Type::TOP_LEVEL_STORAGE_ACCESS, Permission::EmbeddedData),
    (Type::DISK_QUOTA, Permission::Storage),
    (Type::LOCAL_FONTS, Permission::Fonts),
    (Type::HAND_TRACKING, Permission::Hands),
    (Type::IDENTITY_PROVIDER, Permission::Identity),
    (Type::IDLE_DETECTION, Permission::Presence),
    (Type::KEYBOARD_LOCK, Permission::Keyboard),
    (Type::POINTER_LOCK, Permission::Pointer),
    (Type::PROTECTED_MEDIA_IDENTIFIER, Permission::ProtectedMedia),
    (Type::REGISTER_PROTOCOL_HANDLER, Permission::Links),
    (Type::AR_SESSION, Permission::AugmentedReality),
    (Type::VR_SESSION, Permission::VirtualReality),
    (Type::WEB_APP_INSTALLATION, Permission::AppInstallation),
    (Type::WINDOW_MANAGEMENT, Permission::Windows),
    (Type::FILE_SYSTEM_ACCESS, Permission::Files),
    (
        Type::LOCAL_NETWORK_ACCESS_DEPRECATED,
        Permission::LocalNetwork,
    ),
    (Type::LOCAL_NETWORK, Permission::LocalNetwork),
    (Type::LOOPBACK_NETWORK, Permission::ThisComputer),
    (Type::SENSORS, Permission::Sensors),
];

/// A question that waits for an answer.
pub(crate) struct Prompt {
    pub(crate) id: PermissionRequestId,
    pub(crate) asker: Asker,
}

/// Who wants to know it.
pub(crate) enum Asker {
    Chromium(PermissionPromptCallback),
    /// The page wants to record, which Chromium leaves to Meow.
    Media(MediaPrompt),
}

/// The permissions in a request, and whether Chromium keeps the answer. None if there is something that
/// Meow cannot name.
fn read(request: u32) -> Option<(Vec<Permission>, bool)> {
    let mut rest = request;
    let mut permissions = Vec::new();
    let mut is_kept = true;
    for (kind, permission) in KNOWN {
        if request & bits(kind) != 0 {
            rest &= !bits(kind);
            is_kept &= site_permissions::is_kept(permission);
            if !permissions.contains(&permission) {
                permissions.push(permission);
            }
        }
    }
    (rest == 0 && !permissions.is_empty()).then_some((permissions, is_kept))
}

fn bits(kind: Type) -> u32 {
    *kind.as_ref() as u32
}

impl State {
    /// Asks the user, and keeps the question until there is an answer.
    pub(crate) fn ask_for_permission(
        &self,
        tab: TabId,
        browser: &Browser,
        request: PermissionRequest,
        asker: Asker,
    ) {
        let id = request.id;
        if let Some(tab) = self
            .tabs
            .borrow_mut()
            .iter_mut()
            .find(|known| known.id == tab)
        {
            tab.prompts.push(Prompt { id, asker });
        }
        // The user could not see who asks.
        if let Some(host) = browser.host()
            && host.is_fullscreen() != 0
        {
            host.exit_fullscreen(1);
        }
        self.emit_for_tab(tab, TabEvent::PermissionRequested(request));
    }

    /// The question of the tab, if it still waits.
    fn take_prompt(&self, tab: TabId, id: PermissionRequestId) -> Option<Prompt> {
        let mut tabs = self.tabs.borrow_mut();
        let prompts = &mut tabs.iter_mut().find(|known| known.id == tab)?.prompts;
        let position = prompts.iter().position(|prompt| prompt.id == id)?;
        Some(prompts.remove(position))
    }

    pub(crate) fn answer_permission(&self, tab: TabId, id: PermissionRequestId, allow: bool) {
        match self.take_prompt(tab, id).map(|prompt| prompt.asker) {
            Some(Asker::Chromium(callback)) => callback.cont(if allow {
                PermissionRequestResult::ACCEPT
            } else {
                PermissionRequestResult::DENY
            }),
            Some(Asker::Media(prompt)) => self.answer_media(tab, &prompt, allow),
            None => {}
        }
    }
}

wrap_permission_handler! {
    pub(crate) struct Permissions {
        role: Role,
    }

    impl PermissionHandler {
        /// Only if Meow decides about it, CEF tells later whether the page still records.
        fn on_request_media_access_permission(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> i32 {
            let (Role::Tab(tab), Some(browser), Some(callback)) = (self.role, browser, callback)
            else {
                return 0;
            };
            let decides = state::with(|state| {
                state.request_media(tab, browser, requested_permissions, callback)
            });
            (decides == Some(true)).into()
        }

        fn on_show_permission_prompt(
            &self,
            browser: Option<&mut Browser>,
            prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> i32 {
            let (Role::Tab(tab), Some(browser), Some(callback)) = (self.role, browser, callback)
            else {
                return 0;
            };
            let page = browser.main_frame().map(|frame| CefString::from(&frame.url()));
            let Some((permissions, is_kept)) = read(requested_permissions) else {
                return 0;
            };
            let request = PermissionRequest {
                id: PermissionRequestId(prompt_id),
                site: PermissionSite {
                    origin: requesting_origin.map_or_default(CefString::to_string),
                    page: page.map_or_default(|page| page.to_string()),
                },
                permissions,
                is_kept,
            };
            let asker = Asker::Chromium(callback.clone());
            state::with(|state| state.ask_for_permission(tab, browser, request, asker));
            1
        }

        fn on_dismiss_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            prompt_id: u64,
            _result: PermissionRequestResult,
        ) {
            let Role::Tab(tab) = self.role else { return };
            let id = PermissionRequestId(prompt_id);
            state::with(|state| {
                drop(state.take_prompt(tab, id));
                state.emit_for_tab(tab, TabEvent::PermissionWithdrawn(id));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_become_permissions() {
        let both = bits(Type::MIC_STREAM) | bits(Type::CAMERA_STREAM);
        let expected = vec![Permission::Camera, Permission::Microphone];
        assert_eq!(read(both), Some((expected, true)));
        assert_eq!(
            read(bits(Type::DISK_QUOTA)),
            Some((vec![Permission::Storage], false))
        );
        assert_eq!(read(both | 1 << 31), None);
        assert_eq!(read(0), None);
    }
}
