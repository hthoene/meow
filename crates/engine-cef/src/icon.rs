//! Turns images into `data:` addresses, so that the interface shows them without the network.

use cef::{
    Browser, CefString, DownloadImageCallback, Image, ImplBinaryValue, ImplBrowser,
    ImplBrowserHost, ImplDownloadImageCallback, ImplImage, WrapDownloadImageCallback,
    base64_encode, rc::Rc, wrap_download_image_callback,
};
use meow_core::{EngineEvent, TabChange, TabId};

use crate::state;

/// The interface shows 16 CSS pixels, on sharp screens up to twice as many.
const MAX_SIZE_PIXELS: u32 = 32;

pub(crate) fn data_address(mime_type: &str, content: &[u8]) -> String {
    let encoded = CefString::from(&base64_encode(Some(content)));
    format!("data:{mime_type};base64,{encoded}")
}

pub(crate) fn download(browser: &Browser, tab: TabId, address: &str) {
    if let Some(host) = browser.host() {
        let mut callback = ShowIcon::new(tab);
        let address = CefString::from(address);
        host.download_image(Some(&address), 1, MAX_SIZE_PIXELS, 0, Some(&mut callback));
    }
}

wrap_download_image_callback! {
    struct ShowIcon {
        tab: TabId,
    }

    impl DownloadImageCallback {
        fn on_download_image_finished(
            &self,
            _address: Option<&CefString>,
            _status: i32,
            image: Option<&mut Image>,
        ) {
            let change = TabChange::Icon(image.and_then(|image| encode(image)));
            state::with(|state| {
                state.emit(EngineEvent::TabChanged { tab: self.tab, change });
            });
        }
    }
}

fn encode(image: &Image) -> Option<String> {
    let (mut width, mut height) = (0, 0);
    let png = image.as_png(1.0, 1, Some(&mut width), Some(&mut height))?;
    let mut content = vec![0; png.size()];
    let size = png.data(Some(&mut content), 0);
    content.truncate(size);
    (size > 0).then(|| data_address("image/png", &content))
}
