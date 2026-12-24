//! What the system shows a window as: as one of Meow, or as a program of its own if it shows an app.

#[cfg(target_os = "linux")]
use std::mem::ManuallyDrop;

#[cfg(target_os = "linux")]
use cef::LinuxWindowProperties;
use cef::{
    BinaryValue, CefString, Image, ImplBinaryValue, ImplImage, ImplWindow, Window, base64_decode,
    image_create,
};
#[cfg(not(target_os = "macos"))]
use meow_core::app_system_name;
use meow_core::{AppWindow, WindowContent};

use super::BrowserWindow;
use crate::state;

impl BrowserWindow {
    pub(crate) fn app(&self) -> Option<&AppWindow> {
        match &self.content {
            WindowContent::App(app) => Some(app),
            WindowContent::Browser | WindowContent::ProfileChoice => None,
        }
    }

    /// Called for each new window of the system that belongs to this one.
    pub(crate) fn identify(&self, window: &Window) {
        let app = self.app();
        #[cfg(target_os = "windows")]
        if let Some(app) = app {
            let handle = window.window_handle().0.cast();
            let name = app_system_name(&app.id);
            if state::with(|state| (state.identify_window)(handle, &name)) == Some(false) {
                tracing::warn!("the taskbar shows an app as a window of Meow");
            }
        }
        let icon = app.and_then(|app| app.icon.as_deref());
        if let Some(mut icon) = icon.and_then(decode) {
            window.set_window_icon(Some(&mut icon));
            window.set_window_app_icon(Some(&mut icon));
        } else if cfg!(target_os = "linux") {
            // Windows and macOS take that of Meow from the program.
            set_own_icon(window);
        }
    }

    /// The desktop finds the entry of an app by this. Returns whether it is one.
    #[cfg(target_os = "linux")]
    pub(crate) fn describe(&self, properties: &mut LinuxWindowProperties) -> bool {
        let Some(app) = self.app() else { return false };
        let name = app_system_name(&app.id);
        // CEF frees what it gets, so every property needs a text of its own that is not freed here as well.
        let own = || {
            let text = ManuallyDrop::new(CefString::from(name.as_str()));
            CefString::clone(&text)
        };
        properties.wayland_app_id = own();
        properties.wm_class_class = own();
        properties.wm_class_name = own();
        properties.wm_role_name = own();
        true
    }
}

/// `address` is a `data:` address with a PNG file.
fn decode(address: &str) -> Option<Image> {
    let (_, encoded) = address.split_once(";base64,")?;
    let content: BinaryValue = base64_decode(Some(&CefString::from(encoded)))?;
    let mut png = vec![0; content.size()];
    let size = content.data(Some(&mut png), 0);
    png.truncate(size);
    load(&png)
}

fn load(png: &[u8]) -> Option<Image> {
    let image = image_create()?;
    (image.add_png(1.0, Some(png)) != 0).then_some(image)
}

fn set_own_icon(window: &Window) {
    if let Some([small, large]) = state::with(|state| state.icon) {
        window.set_window_icon(load(small).as_mut());
        window.set_window_app_icon(load(large).as_mut());
    }
}
