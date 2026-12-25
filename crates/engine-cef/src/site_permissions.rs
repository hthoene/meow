//! What the user decided for websites, which Chromium keeps in the preferences of a profile.

use cef::{
    CefString, ContentSettingTypes as Setting, ContentSettingValues, ImplPreferenceManager,
    ImplRequestContext, RequestContext,
};
use meow_core::{Decision, Permission, PermissionSite, ProfileId, SitePermission, Storage};

use crate::{privacy, state::State};

/// Which settings belong to a permission, and their names in the preferences.
const STORED: [(Permission, Setting, &str); 27] = [
    (
        Permission::Camera,
        Setting::MEDIASTREAM_CAMERA,
        "media_stream_camera",
    ),
    (
        Permission::CameraMovement,
        Setting::CAMERA_PAN_TILT_ZOOM,
        "camera_pan_tilt_zoom",
    ),
    (
        Permission::Microphone,
        Setting::MEDIASTREAM_MIC,
        "media_stream_mic",
    ),
    (Permission::Location, Setting::GEOLOCATION, "geolocation"),
    (Permission::Location, PRECISE_LOCATION, LOCATION_DETAILS),
    (
        Permission::Notifications,
        Setting::NOTIFICATIONS,
        "notifications",
    ),
    (Permission::Popups, Setting::POPUPS, "popups"),
    (
        Permission::Clipboard,
        Setting::CLIPBOARD_READ_WRITE,
        "clipboard",
    ),
    (Permission::Midi, Setting::MIDI_SYSEX, "midi_sysex"),
    (
        Permission::Downloads,
        Setting::AUTOMATIC_DOWNLOADS,
        "automatic_downloads",
    ),
    (
        Permission::SharedTab,
        Setting::CAPTURED_SURFACE_CONTROL,
        "captured_surface_control",
    ),
    (
        Permission::EmbeddedData,
        Setting::STORAGE_ACCESS,
        "storage_access",
    ),
    (
        Permission::EmbeddedData,
        Setting::TOP_LEVEL_STORAGE_ACCESS,
        "top_level_storage_access",
    ),
    (Permission::Fonts, Setting::LOCAL_FONTS, "local_fonts"),
    (Permission::Hands, Setting::HAND_TRACKING, "hand_tracking"),
    (
        Permission::Presence,
        Setting::IDLE_DETECTION,
        "idle_detection",
    ),
    (
        Permission::Keyboard,
        Setting::KEYBOARD_LOCK,
        "keyboard_lock",
    ),
    (Permission::Pointer, Setting::POINTER_LOCK, "pointer_lock"),
    (
        Permission::ProtectedMedia,
        Setting::PROTECTED_MEDIA_IDENTIFIER,
        "protected_media_identifier",
    ),
    (Permission::AugmentedReality, Setting::AR, "ar"),
    (Permission::VirtualReality, Setting::VR, "vr"),
    (
        Permission::AppInstallation,
        Setting::WEB_APP_INSTALLATION,
        "web_app_installation",
    ),
    (
        Permission::Windows,
        Setting::WINDOW_MANAGEMENT,
        "window_placement",
    ),
    (
        Permission::LocalNetwork,
        Setting::LOCAL_NETWORK_ACCESS,
        "local_network_access",
    ),
    (
        Permission::LocalNetwork,
        Setting::LOCAL_NETWORK,
        "local_network",
    ),
    (
        Permission::ThisComputer,
        Setting::LOOPBACK_NETWORK,
        "loopback_network",
    ),
    (Permission::Sensors, Setting::SENSORS, "sensors"),
];

/// Its value has details, and the functions for plain values end the browser. It can only be removed.
const PRECISE_LOCATION: Setting = Setting::GEOLOCATION_WITH_OPTIONS;
const LOCATION_DETAILS: &str = "geolocation_with_options";

/// Whether Chromium keeps the answer about this. Otherwise it asks every time or remembers something else.
pub(crate) fn is_kept(permission: Permission) -> bool {
    STORED.iter().any(|(known, ..)| *known == permission)
}

/// The settings that exist on this system. Chromium ends if anyone asks for another one.
fn settings(
    context: &RequestContext,
) -> impl Iterator<Item = (Permission, Setting, String)> + use<'_> {
    let named = STORED.into_iter().map(|(permission, setting, name)| {
        let name = format!("profile.content_settings.exceptions.{name}");
        (permission, setting, name)
    });
    named.filter(|(_, _, name)| context.has_preference(Some(&CefString::from(&**name))) != 0)
}

fn decision(value: ContentSettingValues) -> Option<Decision> {
    match value {
        ContentSettingValues::ALLOW => Some(Decision::Allowed),
        ContentSettingValues::BLOCK => Some(Decision::Blocked),
        ContentSettingValues::ASK => Some(Decision::Ask),
        _ => None,
    }
}

/// The same for a rule in the preferences.
fn stored_decision(rule: &serde_json::Value) -> Option<Decision> {
    match rule.get("setting")?.as_u64()? {
        1 => Some(Decision::Allowed),
        2 => Some(Decision::Blocked),
        3 => Some(Decision::Ask),
        _ => None,
    }
}

/// The website that a rule names, such as `https://[*.]a.example:443`. None for rules about more than one.
fn address(pattern: &str) -> Option<String> {
    let (scheme, host) = match pattern.split_once("://") {
        Some((scheme @ ("http" | "https"), host)) => (scheme, host),
        Some(_) => return None,
        // Chromium leaves out the scheme of websites without encryption.
        None => ("http", pattern),
    };
    let host = host.strip_prefix("[*.]").unwrap_or(host);
    let host = host.strip_suffix(":*").unwrap_or(host);
    let is_one = !host.is_empty() && !host.contains('*');
    is_one.then(|| format!("{scheme}://{host}/"))
}

/// Who a rule is for. It consists of the website and the page around it, and either can be anything.
fn site(rule: &str) -> Option<PermissionSite> {
    let (origin, page) = rule.split_once(',')?;
    let (origin, page) = (address(origin), address(page));
    Some(PermissionSite {
        origin: origin.clone().or_else(|| page.clone())?,
        page: page.or(origin)?,
    })
}

/// Whether pages of this website may open windows without a click. Chromium itself forbids it to all
/// that the user did not allow it.
pub(crate) fn may_open_windows(context: &RequestContext, page: &str) -> bool {
    let page = CefString::from(page);
    context.content_setting(Some(&page), Some(&page), Setting::POPUPS)
        == ContentSettingValues::ALLOW
}

/// What is decided about one of these permissions for a page and everything in it.
pub(crate) fn decided(
    context: &RequestContext,
    page: &str,
    permission: Permission,
) -> Option<Decision> {
    let mut stored = STORED.iter();
    let (_, setting, _) = stored.find(|(known, ..)| *known == permission)?;
    let page = CefString::from(page);
    decision(context.content_setting(Some(&page), Some(&page), *setting))
}

fn forget(context: &RequestContext, site: &PermissionSite, setting: Setting) {
    let (origin, page) = (&*site.origin, &*site.page);
    let (origin, page) = (CefString::from(origin), CefString::from(page));
    // Also works for settings with details, unlike `set_content_setting`.
    context.set_website_setting(Some(&origin), Some(&page), setting, None);
}

fn permissions_in(context: &RequestContext, page: &str) -> Vec<SitePermission> {
    let page = CefString::from(page);
    let mut permissions = Vec::<SitePermission>::new();
    for (permission, setting, _) in settings(context) {
        if setting == PRECISE_LOCATION
            || permissions
                .iter()
                .any(|known| known.permission == permission)
        {
            continue;
        }
        let value = context.content_setting(Some(&page), Some(&page), setting);
        if value != context.content_setting(None, None, setting)
            && let Some(decision) = decision(value)
        {
            permissions.push(SitePermission {
                permission,
                decision,
            });
        }
    }
    permissions
}

impl State {
    pub(crate) fn forget_permissions(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permissions: &[Permission],
    ) {
        if let Some(profile) = self.profile(profile) {
            profile.for_each_storage(|context| {
                for (permission, setting, _) in settings(context) {
                    if permissions.contains(&permission) {
                        forget(context, site, setting);
                    }
                }
            });
        }
    }

    pub(crate) fn decide_permission(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permission: SitePermission,
    ) {
        let SitePermission {
            permission,
            decision,
        } = permission;
        self.forget_permissions(profile, site, &[permission]);
        let value = match (permission, decision) {
            // Without a rule, Chromium does this anyway.
            (_, Decision::Ask) | (Permission::Popups, Decision::Blocked) => return,
            (_, Decision::Allowed) => ContentSettingValues::ALLOW,
            (_, Decision::Blocked) => ContentSettingValues::BLOCK,
        };
        let Some(profile) = self.profile(profile) else {
            return;
        };
        let (origin, page) = (&*site.origin, &*site.page);
        let (origin, page) = (CefString::from(origin), CefString::from(page));
        profile.for_each_storage(|context| {
            for (known, setting, _) in settings(context) {
                if known == permission && setting != PRECISE_LOCATION {
                    context.set_content_setting(Some(&origin), Some(&page), setting, value);
                }
            }
        });
    }

    pub(crate) fn permissions(
        &self,
        profile: ProfileId,
        storage: Storage,
        page: &str,
    ) -> Vec<SitePermission> {
        let profile = self.profile(profile);
        profile.map_or_default(|profile| {
            profile.with_context_of(storage, |context| permissions_in(context, page))
        })
    }

    pub(crate) fn decided_permissions(
        &self,
        profile: ProfileId,
    ) -> Vec<(PermissionSite, SitePermission)> {
        let Some(profile) = self.profile(profile) else {
            return Vec::new();
        };
        let context = profile.context();
        let mut decided = Vec::new();
        for (permission, setting, name) in settings(&context) {
            if setting == PRECISE_LOCATION {
                continue;
            }
            let usual = decision(context.content_setting(None, None, setting));
            let rules = privacy::read(&context, &name);
            for (sites, rule) in rules.as_object().into_iter().flatten() {
                let decision = stored_decision(rule).filter(|decision| usual != Some(*decision));
                if let (Some(decision), Some(site)) = (decision, site(sites)) {
                    let permission = SitePermission {
                        permission,
                        decision,
                    };
                    decided.push((site, permission));
                }
            }
        }
        decided
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_of_chromium_name_a_website_and_the_page_around_it() {
        let names = |rule| site(rule).map(|site| (site.origin, site.page));
        let both = |origin: &str, page: &str| Some((origin.to_owned(), page.to_owned()));
        let own = "https://a.example:443/";
        assert_eq!(names("https://a.example:443,*"), both(own, own));
        assert_eq!(names("https://[*.]a.example:443,*"), both(own, own));
        assert_eq!(
            names("https://a.example:443,https://[*.]b.example"),
            both(own, "https://b.example/")
        );
        assert_eq!(
            names("[*.]c.example,*"),
            both("http://c.example/", "http://c.example/")
        );
        for other in ["*,*", "chrome-extension://abc,*", "https://[*.],*", "x"] {
            assert_eq!(names(other), None, "{other}");
        }
    }
}
