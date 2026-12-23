//! What pages may only do with the consent of the user. Chromium would ask in a window of its own.

use cef::{
    Browser, CefString, ContentSettingTypes as Setting, ImplBrowser, ImplBrowserHost, ImplFrame,
    ImplPermissionHandler, ImplPermissionPromptCallback, ImplRequestContext, PermissionHandler,
    PermissionPromptCallback, PermissionRequestResult, PermissionRequestTypes as Type,
    WrapPermissionHandler, rc::Rc, wrap_permission_handler,
};
use meow_core::{
    Permission, PermissionRequest, PermissionRequestId, PermissionSite, ProfileId, TabEvent, TabId,
};

use crate::{
    client::Role,
    state::{self, State},
};

/// What Chromium asks for, what that means, and where it keeps the answer. Without a setting, it asks
/// every time or remembers something else.
const KNOWN: [(Type, Permission, &[Setting]); 29] = [
    (
        Type::CAMERA_STREAM,
        Permission::Camera,
        &[Setting::MEDIASTREAM_CAMERA],
    ),
    (
        Type::CAMERA_PAN_TILT_ZOOM,
        Permission::CameraMovement,
        &[Setting::CAMERA_PAN_TILT_ZOOM],
    ),
    (
        Type::MIC_STREAM,
        Permission::Microphone,
        &[Setting::MEDIASTREAM_MIC],
    ),
    (
        Type::GEOLOCATION,
        Permission::Location,
        &[Setting::GEOLOCATION, Setting::GEOLOCATION_WITH_OPTIONS],
    ),
    (
        Type::NOTIFICATIONS,
        Permission::Notifications,
        &[Setting::NOTIFICATIONS],
    ),
    (
        Type::CLIPBOARD,
        Permission::Clipboard,
        &[Setting::CLIPBOARD_READ_WRITE],
    ),
    (Type::MIDI_SYSEX, Permission::Midi, &[Setting::MIDI_SYSEX]),
    (
        Type::MULTIPLE_DOWNLOADS,
        Permission::Downloads,
        &[Setting::AUTOMATIC_DOWNLOADS],
    ),
    (
        Type::CAPTURED_SURFACE_CONTROL,
        Permission::SharedTab,
        &[Setting::CAPTURED_SURFACE_CONTROL],
    ),
    (
        Type::STORAGE_ACCESS,
        Permission::EmbeddedData,
        &[Setting::STORAGE_ACCESS],
    ),
    (
        Type::TOP_LEVEL_STORAGE_ACCESS,
        Permission::EmbeddedData,
        &[Setting::TOP_LEVEL_STORAGE_ACCESS],
    ),
    (Type::DISK_QUOTA, Permission::Storage, &[]),
    (
        Type::LOCAL_FONTS,
        Permission::Fonts,
        &[Setting::LOCAL_FONTS],
    ),
    (
        Type::HAND_TRACKING,
        Permission::Hands,
        &[Setting::HAND_TRACKING],
    ),
    (Type::IDENTITY_PROVIDER, Permission::Identity, &[]),
    (
        Type::IDLE_DETECTION,
        Permission::Presence,
        &[Setting::IDLE_DETECTION],
    ),
    (
        Type::KEYBOARD_LOCK,
        Permission::Keyboard,
        &[Setting::KEYBOARD_LOCK],
    ),
    (
        Type::POINTER_LOCK,
        Permission::Pointer,
        &[Setting::POINTER_LOCK],
    ),
    (
        Type::PROTECTED_MEDIA_IDENTIFIER,
        Permission::ProtectedMedia,
        &[Setting::PROTECTED_MEDIA_IDENTIFIER],
    ),
    (Type::REGISTER_PROTOCOL_HANDLER, Permission::Links, &[]),
    (
        Type::AR_SESSION,
        Permission::AugmentedReality,
        &[Setting::AR],
    ),
    (Type::VR_SESSION, Permission::VirtualReality, &[Setting::VR]),
    (
        Type::WEB_APP_INSTALLATION,
        Permission::AppInstallation,
        &[Setting::WEB_APP_INSTALLATION],
    ),
    (
        Type::WINDOW_MANAGEMENT,
        Permission::Windows,
        &[Setting::WINDOW_MANAGEMENT],
    ),
    (Type::FILE_SYSTEM_ACCESS, Permission::Files, &[]),
    (
        Type::LOCAL_NETWORK_ACCESS_DEPRECATED,
        Permission::LocalNetwork,
        &[Setting::LOCAL_NETWORK_ACCESS],
    ),
    (
        Type::LOCAL_NETWORK,
        Permission::LocalNetwork,
        &[Setting::LOCAL_NETWORK],
    ),
    (
        Type::LOOPBACK_NETWORK,
        Permission::ThisComputer,
        &[Setting::LOOPBACK_NETWORK],
    ),
    (Type::SENSORS, Permission::Sensors, &[Setting::SENSORS]),
];

/// A question of Chromium that waits for an answer.
pub(crate) struct Prompt {
    id: PermissionRequestId,
    callback: PermissionPromptCallback,
}

/// The permissions in a request, and whether Chromium keeps the answer. None if there is something that
/// Meow cannot name.
fn read(request: u32) -> Option<(Vec<Permission>, bool)> {
    let mut rest = request;
    let mut permissions = Vec::new();
    let mut is_kept = true;
    for (kind, permission, settings) in KNOWN {
        if request & bits(kind) != 0 {
            rest &= !bits(kind);
            is_kept &= !settings.is_empty();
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
    /// Returns whether Meow asks the user.
    fn ask_for_permission(
        &self,
        tab: TabId,
        browser: &Browser,
        site: PermissionSite,
        request: u32,
        prompt: Prompt,
    ) -> bool {
        let Some((permissions, is_kept)) = read(request) else {
            return false;
        };
        let request = PermissionRequest {
            id: prompt.id,
            site,
            permissions,
            is_kept,
        };
        let previous = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.iter_mut().find(|known| known.id == tab) else {
                return false;
            };
            tab.prompt.replace(prompt)
        };
        drop(previous);
        // The user could not see who asks.
        if let Some(host) = browser.host()
            && host.is_fullscreen() != 0
        {
            host.exit_fullscreen(1);
        }
        self.emit_for_tab(tab, TabEvent::PermissionRequested(request));
        true
    }

    /// The question of the tab, if it is still this one.
    fn take_prompt(&self, tab: TabId, id: PermissionRequestId) -> Option<Prompt> {
        let mut tabs = self.tabs.borrow_mut();
        let tab = tabs.iter_mut().find(|known| known.id == tab)?;
        tab.prompt.take_if(|prompt| prompt.id == id)
    }

    pub(crate) fn answer_permission(&self, tab: TabId, id: PermissionRequestId, allow: bool) {
        let result = if allow {
            PermissionRequestResult::ACCEPT
        } else {
            PermissionRequestResult::DENY
        };
        if let Some(prompt) = self.take_prompt(tab, id) {
            prompt.callback.cont(result);
        }
    }

    pub(crate) fn forget_permissions(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permissions: &[Permission],
    ) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let (origin, page) = (&*site.origin, &*site.page);
        let (origin, page) = (CefString::from(origin), CefString::from(page));
        for (_, permission, settings) in KNOWN {
            for setting in settings
                .iter()
                .filter(|_| permissions.contains(&permission))
            {
                // Also works for settings with details, unlike `set_content_setting`, which ends the browser.
                let context = profile.context();
                context.set_website_setting(Some(&origin), Some(&page), *setting, None);
            }
        }
    }
}

wrap_permission_handler! {
    pub(crate) struct Permissions {
        role: Role,
    }

    impl PermissionHandler {
        /// Requests for the camera and the microphone arrive here as well, after Chromium looked for an
        /// earlier answer.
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
            let site = PermissionSite {
                origin: requesting_origin.map_or_default(CefString::to_string),
                page: page.map_or_default(|page| page.to_string()),
            };
            let prompt = Prompt {
                id: PermissionRequestId(prompt_id),
                callback: callback.clone(),
            };
            let asks = state::with(|state| {
                state.ask_for_permission(tab, browser, site, requested_permissions, prompt)
            });
            (asks == Some(true)).into()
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
