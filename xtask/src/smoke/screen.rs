//! Looks at the screen. Pages without colours are transparent, and other windows can cover them, so only a
//! picture of the screen shows what the user sees.

use super::{Start, page::evaluate, profiles::target};
use crate::{error::Error, files};

/// Matches the names of screens, which are "Entire screen", or "Screen 1" if there are several.
pub(super) const SELECT_SCREEN: &str = "--auto-select-desktop-capture-source=creen";
/// The page without colours, as opposed to everything of Meow in the dark mode.
pub(super) const WHITE: &str = "255,255,255,255";
const SETTINGS: &str = r#"{ "appearance": { "mode": "dark", "language": "en" } }"#;
/// Takes a picture of the screen and returns its colours at these points of the page, but only if the page
/// knows that Meow is dark.
const READ_COLORS: &str = r"
(async (points) => {
  if (!matchMedia('(prefers-color-scheme: dark)').matches) return null;
  const stream = await navigator.mediaDevices.getDisplayMedia({ video: { displaySurface: 'monitor' } });
  const video = document.createElement('video');
  video.srcObject = stream;
  await video.play();
  const canvas = new OffscreenCanvas(video.videoWidth, video.videoHeight).getContext('2d');
  canvas.drawImage(video, 0, 0);
  for (const track of stream.getTracks()) track.stop();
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

/// `points` is an expression in the page.
pub(super) fn colors(start: &Start<'_>, page: &str, points: &str) -> Option<Vec<String>> {
    let page = target(start, page)?;
    let colors = evaluate(start.devtools, &page, &format!("{READ_COLORS}({points})"))?;
    serde_json::from_value(colors).ok()
}
