//! Plays a video in the formats that the official builds of CEF leave out. Meow has its own ones for them.

use super::{Start, inspected::starting_with, page::evaluate, supervise, wait, wait_for_end};
use crate::error::Error;

/// One second of H.264 and AAC, made with ffmpeg from its sources `testsrc` and `sine`. It is
/// fragmented, so that pages can also pass it on in pieces.
const VIDEO: &[u8] = include_bytes!("../../fixtures/video.mp4");
/// Returns what went wrong, first for the file and then for Media Source Extensions.
const PLAY: &str = r#"(async (bytes) => {
    const type = 'video/mp4; codecs="avc1.42c00a, mp4a.40.2"';
    const play = (video) => new Promise((resolve) => {
        const isDecoded = () => video.webkitDecodedFrameCount > 0 && video.webkitAudioDecodedByteCount > 0;
        video.onerror = () => resolve(video.error.message);
        video.onended = () => resolve(isDecoded() ? '' : 'nothing was decoded');
        video.play().catch(({ message }) => resolve(message));
    });
    const file = document.createElement('video');
    file.src = URL.createObjectURL(new Blob([bytes], { type }));
    const pieces = document.createElement('video');
    const source = new MediaSource();
    pieces.src = URL.createObjectURL(source);
    const isPassedOn = new Promise((resolve) => {
        source.onsourceopen = () => {
            try {
                const buffer = source.addSourceBuffer(type);
                buffer.onupdateend = () => source.endOfStream();
                buffer.appendBuffer(bytes);
            } catch ({ message }) {
                resolve(message);
            }
        };
    });
    const results = await Promise.all([play(file), Promise.race([play(pieces), isPassedOn])]);
    return results.filter(Boolean).join(' and ');
})"#;

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    let page = format!("{address}/videos");
    let script = format!("{PLAY}(new Uint8Array({VIDEO:?}))");
    let meow = start.meow(std::slice::from_ref(&page))?;
    supervise(meow, |meow| {
        let failure = wait("the end of a video", || {
            let result = evaluate(start.devtools, &starting_with(start, &page)?, &script)?;
            result.as_str().map(str::to_owned)
        })?;
        if !failure.is_empty() {
            return Err(Error::Smoke(format!(
                "videos with H.264 and AAC, but got {failure}"
            )));
        }
        super::close(start.devtools, "url", &page)?;
        wait_for_end(meow)
    })
}
