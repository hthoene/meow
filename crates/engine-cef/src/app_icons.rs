//! Loads the icon of a website that becomes an app, in all sizes that the system shows.

use std::{cell::RefCell, rc::Rc as Shared};

use cef::{
    CefString, DownloadImageCallback, Image, ImplBrowser, ImplBrowserHost,
    ImplDownloadImageCallback, WrapDownloadImageCallback, rc::Rc, wrap_download_image_callback,
};
use meow_core::{AppIcon, AppIcons, TabEvent, TabId};

use crate::{
    icon::{data_address, encode},
    state::{self, State},
};

/// The sizes in which systems show programs. The website may only have smaller ones.
const SIZES_PIXELS: [u32; 5] = [256, 128, 48, 32, 16];
/// The interface shows up to 48 CSS pixels, on sharp screens twice as many.
const SHOWN_PIXELS: u32 = 128;

impl State {
    /// Always answers, even if there is no such icon.
    pub(crate) fn load_app_icons(&self, tab: TabId, address: &str) {
        let host = self.tab_browser(tab).and_then(|browser| browser.host());
        let Some(host) = host.filter(|_| !address.is_empty()) else {
            return self.emit_for_tab(tab, TabEvent::AppIcons(AppIcons::default()));
        };
        let found = Shared::new(RefCell::new(Vec::new()));
        let address = CefString::from(address);
        for size in SIZES_PIXELS {
            let mut callback = CollectIcon::new(tab, Shared::clone(&found));
            // Without cookies, like the small icons.
            host.download_image(Some(&address), 1, size, 0, Some(&mut callback));
        }
    }
}

wrap_download_image_callback! {
    struct CollectIcon {
        tab: TabId,
        found: Shared<RefCell<Vec<Option<AppIcon>>>>,
    }

    impl DownloadImageCallback {
        fn on_download_image_finished(
            &self,
            _address: Option<&CefString>,
            _status: i32,
            image: Option<&mut Image>,
        ) {
            let mut found = self.found.borrow_mut();
            found.push(image.and_then(|image| encode(image)));
            if found.len() == SIZES_PIXELS.len() {
                let sizes = sorted(found.drain(..).flatten().collect());
                drop(found);
                let icons = AppIcons {
                    shown: shown(&sizes).map(|icon| data_address("image/png", &icon.png)),
                    sizes,
                };
                state::with(|state| state.emit_for_tab(self.tab, TabEvent::AppIcons(icons)));
            }
        }
    }
}

fn sorted(mut sizes: Vec<AppIcon>) -> Vec<AppIcon> {
    sizes.sort_by_key(|icon| std::cmp::Reverse(size(icon)));
    sizes.dedup_by_key(|icon| size(icon));
    sizes
}

/// The one for the interface, from sorted sizes.
fn shown(sizes: &[AppIcon]) -> Option<&AppIcon> {
    sizes.iter().find(|icon| size(icon) <= SHOWN_PIXELS)
}

fn size(icon: &AppIcon) -> u32 {
    icon.width_pixels.max(icon.height_pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_appears_once() {
        let icon = |size| AppIcon {
            width_pixels: size,
            height_pixels: size,
            png: Vec::new(),
        };
        // A small one of the website is there several times.
        let sizes = sorted([16, 48, 48, 32, 48].map(icon).into());
        assert_eq!(sizes, [48, 32, 16].map(icon));
        assert_eq!(shown(&sizes), Some(&icon(48)));
        assert_eq!(shown(&sorted(Vec::new())), None);
    }
}
