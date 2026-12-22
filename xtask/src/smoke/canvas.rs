//! Checks the colour behind a page that sets none while Meow is dark. The page itself is transparent, so
//! only a picture of the screen shows what the user sees.

use super::{Start, page::evaluate, supervise, targets, wait};
use crate::{error::Error, files};

/// Matches the names of screens, which are "Entire screen", or "Screen 1" if there are several.
const SELECT_SCREEN: &str = "--auto-select-desktop-capture-source=creen";
const SETTINGS: &str = r#"{ "appearance": { "mode": "dark", "language": "en" } }"#;
/// Takes a picture of the screen and returns the pixel in the middle of the page, but only if the page
/// knows that Meow is dark.
const READ_PIXEL: &str = r"
(async () => {
  if (!matchMedia('(prefers-color-scheme: dark)').matches) return 'not dark';
  const stream = await navigator.mediaDevices.getDisplayMedia({ video: { displaySurface: 'monitor' } });
  const video = document.createElement('video');
  video.srcObject = stream;
  await video.play();
  const canvas = new OffscreenCanvas(1, 1).getContext('2d');
  const scale = video.videoWidth / screen.width;
  canvas.drawImage(video, -(screenX + innerWidth / 2) * scale, -(screenY + innerHeight / 2) * scale);
  for (const track of stream.getTracks()) track.stop();
  return canvas.getImageData(0, 0, 1, 1).data.join();
})()";
const WHITE: &str = "255,255,255,255";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let data = start.data.join("canvas");
    let settings = data.join("profiles/profile-1/Meow");
    files::create_folder(&settings)?;
    files::write(&settings.join("settings.json"), SETTINGS.as_bytes())?;
    let start = Start {
        data: &data,
        ..*start
    };
    let page = format!("{address}/canvas");
    let meow = start.meow(&[SELECT_SCREEN.to_owned(), page.clone()])?;
    supervise(meow, |meow| {
        wait("a page without colours in white", || {
            let targets = targets(start.devtools);
            let target = targets.iter().find(|target| target["url"] == *page)?;
            let pixel = evaluate(start.devtools, target, READ_PIXEL)?;
            (pixel == WHITE).then_some(())
        })?;
        super::close(start.devtools, "url", &page)?;
        super::wait_for_end(meow)
    })
}
