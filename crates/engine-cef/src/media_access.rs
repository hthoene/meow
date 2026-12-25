//! Which pages may use the camera and the microphone.
//!
//! Chromium would decide that on its own, but then CEF never tells whether a page records.

use cef::{
    Browser, CefString, ImplBrowser, ImplFrame, ImplMediaAccessCallback, MediaAccessCallback,
    MediaAccessPermissionTypes as Type,
};
use meow_core::{
    Decision, Permission, PermissionRequest, PermissionRequestId, PermissionSite, SitePermission,
    TabEvent, TabId,
};

use crate::{permissions::Asker, site_permissions, state::State};

/// Chromium counts its own questions from one.
const FIRST_ID: u64 = 1 << 63;

/// A page that waits for a camera or a microphone.
pub(crate) struct MediaPrompt {
    page: String,
    requested: u32,
    /// What the user has not decided yet.
    permissions: Vec<Permission>,
    callback: MediaAccessCallback,
}

fn bits(kind: Type) -> u32 {
    *kind.as_ref() as u32
}

/// None if the page wants something else, such as the picture of the screen.
fn read(requested: u32) -> Option<Vec<Permission>> {
    let known = [
        (Type::DEVICE_VIDEO_CAPTURE, Permission::Camera),
        (Type::DEVICE_AUDIO_CAPTURE, Permission::Microphone),
    ];
    let rest = known
        .iter()
        .fold(requested, |rest, (kind, _)| rest & !bits(*kind));
    let wanted = known
        .into_iter()
        .filter(|(kind, _)| requested & bits(*kind) != 0);
    let wanted: Vec<_> = wanted.map(|(_, permission)| permission).collect();
    (rest == 0 && !wanted.is_empty()).then_some(wanted)
}

impl State {
    /// Returns whether Meow decides about this.
    pub(crate) fn request_media(
        &self,
        tab: TabId,
        browser: &Browser,
        requested: u32,
        callback: &MediaAccessCallback,
    ) -> bool {
        let (Some(permissions), Some(frame)) = (read(requested), browser.main_frame()) else {
            return false;
        };
        // A frame only gets here if the page around it lets it record, and what the user decided counts
        // for the page.
        let page = CefString::from(&frame.url()).to_string();
        let prompt = MediaPrompt {
            page: page.clone(),
            requested,
            permissions,
            callback: callback.clone(),
        };
        let Some(undecided) = self.settle(tab, &prompt) else {
            return true;
        };
        let number = self.last_prompt.get() + 1;
        self.last_prompt.set(number);
        let request = PermissionRequest {
            id: PermissionRequestId(FIRST_ID | number),
            site: PermissionSite {
                origin: page.clone(),
                page,
            },
            permissions: undecided.clone(),
            is_kept: true,
        };
        let prompt = MediaPrompt {
            permissions: undecided,
            ..prompt
        };
        self.ask_for_permission(tab, browser, request, Asker::Media(prompt));
        true
    }

    /// Answers with what the user decided before. Returns the rest, if there is something to ask.
    fn settle(&self, tab: TabId, prompt: &MediaPrompt) -> Option<Vec<Permission>> {
        let profile = self.window_of(tab).map(|window| window.profile.clone())?;
        let storage = self.storage_of(tab);
        let decided = |permission| {
            profile.with_context_of(storage, |context| {
                site_permissions::decided(context, &prompt.page, permission)
            })
        };
        let mut undecided = Vec::new();
        for permission in &prompt.permissions {
            match decided(*permission) {
                Some(Decision::Allowed) => {}
                Some(Decision::Blocked) => {
                    prompt.callback.cancel();
                    return None;
                }
                _ => undecided.push(*permission),
            }
        }
        if undecided.is_empty() {
            prompt.callback.cont(prompt.requested);
            return None;
        }
        Some(undecided)
    }

    /// Keeps the answer as Chromium would.
    pub(crate) fn answer_media(&self, tab: TabId, prompt: &MediaPrompt, allow: bool) {
        let Some(window) = self.window_of(tab) else {
            return;
        };
        let site = PermissionSite {
            origin: prompt.page.clone(),
            page: prompt.page.clone(),
        };
        let decision = if allow {
            Decision::Allowed
        } else {
            Decision::Blocked
        };
        for permission in &prompt.permissions {
            let permission = SitePermission {
                permission: *permission,
                decision,
            };
            self.decide_permission(window.profile.id, &site, permission);
        }
        if allow {
            prompt.callback.cont(prompt.requested);
        } else {
            prompt.callback.cancel();
        }
        self.settle_others(tab);
    }

    /// Pages can ask for the same several times before the user answers.
    fn settle_others(&self, tab: TabId) {
        for (id, prompt) in self.take_media_prompts(tab) {
            if self.settle(tab, &prompt).is_none() {
                self.emit_for_tab(tab, TabEvent::PermissionWithdrawn(id));
            } else if let Some(tab) = self.tabs.borrow_mut().iter_mut().find(|it| it.id == tab) {
                let asker = Asker::Media(prompt);
                tab.prompts.push(crate::permissions::Prompt { id, asker });
            }
        }
    }

    /// The page that asked is gone.
    pub(crate) fn withdraw_media_prompts(&self, tab: TabId) {
        for (id, _) in self.take_media_prompts(tab) {
            self.emit_for_tab(tab, TabEvent::PermissionWithdrawn(id));
        }
    }

    fn take_media_prompts(&self, tab: TabId) -> Vec<(PermissionRequestId, MediaPrompt)> {
        let mut tabs = self.tabs.borrow_mut();
        let Some(tab) = tabs.iter_mut().find(|known| known.id == tab) else {
            return Vec::new();
        };
        let mut media = Vec::new();
        let mut others = Vec::new();
        for prompt in tab.prompts.drain(..) {
            match prompt.asker {
                Asker::Media(asker) => media.push((prompt.id, asker)),
                Asker::Chromium(_) => others.push(prompt),
            }
        }
        tab.prompts = others;
        media
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cameras_and_microphones_are_decided_here() {
        let both = bits(Type::DEVICE_AUDIO_CAPTURE) | bits(Type::DEVICE_VIDEO_CAPTURE);
        let expected = vec![Permission::Camera, Permission::Microphone];
        assert_eq!(read(both), Some(expected));
        assert_eq!(read(both | bits(Type::DESKTOP_VIDEO_CAPTURE)), None);
        assert_eq!(read(0), None);
    }
}
