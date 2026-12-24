//! Looks at the screen. Pages without colours are transparent, and other windows can cover them, so only a
//! picture of the screen shows what the user sees.

use super::{Start, page::evaluate, profiles::target, wait};
use crate::{error::Error, files};

/// Matches the names of screens, which are "Entire screen", or "Screen 1" if there are several.
pub(super) const SELECT_SCREEN: &str = "--auto-select-desktop-capture-source=creen";
/// The page without colours, as opposed to everything of Meow in the dark mode.
pub(super) const WHITE: &str = "255,255,255,255";
const SETTINGS: &str = r#"{ "appearance": { "mode": "dark", "language": "en" } }"#;
/// Lets the page see the screen until it closes. Chromium shows a notice about that, which changes the order
/// of the windows, so it must not come and go with every look.
const WATCH: &str = r"
(async () => {
  const stream = await navigator.mediaDevices.getDisplayMedia({ video: { displaySurface: 'monitor' } });
  const video = document.createElement('video');
  video.srcObject = stream;
  await video.play();
  window.screenVideo = video;
  return true;
})()";
/// Returns the colours of the screen at these points of the page, but only if the page knows that Meow is
/// dark.
const READ_COLORS: &str = r"
((points) => {
  if (!matchMedia('(prefers-color-scheme: dark)').matches) return null;
  const video = window.screenVideo;
  const canvas = new OffscreenCanvas(video.videoWidth, video.videoHeight).getContext('2d');
  canvas.drawImage(video, 0, 0);
  const scale = video.videoWidth / screen.width;
  return points.map(([x, y]) =>
    canvas.getImageData((screenX + x) * scale, (screenY + y) * scale, 1, 1).data.join());
})";

/// Has to happen before Meow starts.
pub(super) fn use_dark_mode(start: &Start<'_>) -> Result<(), Error> {
    let settings = start.data.join("profiles/profile-1/Meow");
    files::create_folder(&settings)?;
    files::write(&settings.join("settings.json"), SETTINGS.as_bytes())
}

/// Waits for a page without colours, which has to be white, and lets it see the screen.
pub(super) fn watch(start: &Start<'_>, page: &str) -> Result<(), Error> {
    wait("a picture of the screen", || {
        evaluate(start.devtools, &target(start, page)?, WATCH).filter(|answer| *answer == true)
    })?;
    wait("a page without colours in white", || {
        // Not in the middle, because the mouse pointer is there and belongs to the picture.
        let colors = colors(start, page, "[[innerWidth / 4, innerHeight / 4]]")?;
        (colors == [WHITE]).then_some(())
    })
}

/// `points` is an expression in the page.
pub(super) fn colors(start: &Start<'_>, page: &str, points: &str) -> Option<Vec<String>> {
    let page = target(start, page)?;
    let colors = evaluate(start.devtools, &page, &format!("{READ_COLORS}({points})"))?;
    serde_json::from_value(colors).ok()
}
