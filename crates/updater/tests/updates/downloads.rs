use std::{fs, ops::Range, sync::mpsc::channel};

use meow_updater::{
    Command, Error, Event, Installation, Mode, Release, Settings, Updater, Version,
};
use tempfile::TempDir;

use crate::publisher::{self, CHANNEL, Files, Publisher};

const OLD: Version = Version::new(1, 0, 0);
const NEW: Version = Version::new(1, 1, 0);

struct Scene {
    publisher: Publisher,
    installation: Installation,
    folder: TempDir,
}

/// Content that does not compress, so that downloads have a noticeable size.
fn noise(seed: u64) -> Vec<u8> {
    let mut value = seed;
    let mut next = || {
        value = value
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        value.to_be_bytes()[0]
    };
    (0..200_000).map(|_| next()).collect()
}

fn scene(files: Files) -> Scene {
    let publisher = Publisher::new();
    let folder = tempfile::tempdir().unwrap();
    let installation = publisher::install(folder.path(), &OLD, files);
    Scene {
        publisher,
        installation,
        folder,
    }
}

impl Scene {
    fn update(&self, mode: Mode) -> Result<Option<Event>, Error> {
        let keys = self.publisher.trusted_keys();
        let mut last = None;
        Updater::new(self.installation.clone(), OLD, keys, &self.publisher)
            .update(CHANNEL, mode, None, &|| false, |event| last = Some(event))
            .map(|_| last)
    }

    fn installed(&self, path: &str) -> Vec<u8> {
        fs::read(self.installation.version_folder(&NEW).join(path)).unwrap()
    }

    /// What the next start would switch to.
    fn pending(&self) -> Option<String> {
        let state = fs::read(self.folder.path().join("state.json")).unwrap();
        let state: serde_json::Value = serde_json::from_slice(&state).unwrap();
        state["pending"].as_str().map(str::to_owned)
    }

    fn requests(&self) -> Vec<Range<u64>> {
        self.publisher.requests.take()
    }
}

#[test]
fn downloads_only_what_changed() {
    let (engine, app) = (noise(1), noise(2));
    let mut new_engine = engine.clone();
    new_engine[1000..1100].fill(0);
    let old: Files = &[("engine.dll", &engine), ("locales/en-US.pak", &app)];
    let new: Files = &[("engine.dll", &new_engine), ("locales/en-US.pak", &app)];
    let scene = scene(old);
    scene.publisher.publish(&NEW, new, old);

    assert_eq!(
        scene.update(Mode::Automatic).unwrap(),
        Some(Event::Ready(NEW))
    );
    assert_eq!(scene.installed("engine.dll"), new_engine);
    assert_eq!(scene.installed("locales/en-US.pak"), app);
    assert_eq!(scene.requests().len(), 1);
    assert_eq!(scene.pending(), Some(NEW.to_string()));
    let running = scene.installation.version_folder(&OLD).join("engine.dll");
    assert_eq!(fs::read(running).unwrap(), engine);
}

#[test]
fn an_interrupted_download_continues_where_it_stopped() {
    let content = noise(3);
    let scene = scene(&[]);
    scene
        .publisher
        .publish(&NEW, &[("engine.dll", &content)], &[]);
    scene.publisher.cut_after.set(Some(150_000));
    assert!(matches!(
        scene.update(Mode::Automatic),
        Err(Error::Connection(_))
    ));
    assert_eq!(scene.pending(), None);

    assert!(scene.update(Mode::Automatic).is_ok());
    let positions: Vec<u64> = scene.requests().iter().map(|part| part.start).collect();
    assert_eq!(positions, [0, 150_000]);
    assert_eq!(scene.installed("engine.dll"), content);
}

#[test]
fn an_interrupted_download_starts_again_if_the_server_cannot_continue() {
    let content = noise(4);
    let scene = scene(&[]);
    scene
        .publisher
        .publish(&NEW, &[("engine.dll", &content)], &[]);
    scene.publisher.supports_ranges.set(false);
    scene.publisher.cut_after.set(Some(150_000));
    assert!(scene.update(Mode::Automatic).is_err());
    scene.publisher.cut_after.set(None);
    assert!(scene.update(Mode::Automatic).is_ok());
    assert_eq!(scene.installed("engine.dll"), content);
}

#[test]
fn a_changed_file_is_never_installed() {
    let content = noise(5);
    let scene = scene(&[]);
    scene
        .publisher
        .publish(&NEW, &[("engine.dll", &content)], &[]);
    let flip = |content: &mut Vec<u8>| content[500] ^= 1;
    scene.publisher.tamper("archive", flip);
    assert!(matches!(
        scene.update(Mode::Automatic),
        Err(Error::Damaged(_))
    ));
    assert_eq!(scene.pending(), None);

    scene.publisher.tamper("archive", flip);
    assert!(scene.update(Mode::Automatic).is_ok());
}

#[test]
fn a_broken_patch_is_replaced_by_the_whole_file() {
    let (old, new) = (noise(6), noise(7));
    let scene = scene(&[("engine.dll", &old)]);
    scene
        .publisher
        .publish(&NEW, &[("engine.dll", &new)], &[("engine.dll", &old)]);
    // The patch comes first in the archive.
    scene
        .publisher
        .tamper("archive", |content| content[500] ^= 1);
    assert!(scene.update(Mode::Automatic).is_ok());
    assert_eq!(scene.installed("engine.dll"), new);
    assert_eq!(scene.requests().len(), 2);
}

#[test]
fn a_release_with_a_wrong_signature_is_refused() {
    let scene = scene(&[]);
    scene.publisher.publish(&NEW, &[("engine.dll", b"x")], &[]);
    scene.publisher.tamper(".json", |content| {
        let text = String::from_utf8(content.clone()).unwrap();
        *content = text.replace("1.1.0", "9.9.9").into_bytes();
    });
    assert!(matches!(
        scene.update(Mode::Automatic),
        Err(Error::UntrustedRelease)
    ));

    let stranger = Publisher::new();
    let keys = stranger.trusted_keys();
    scene.publisher.publish(&NEW, &[("engine.dll", b"x")], &[]);
    let updater = Updater::new(scene.installation.clone(), OLD, keys, &scene.publisher);
    assert!(matches!(
        updater.update(CHANNEL, Mode::Automatic, None, &|| false, drop),
        Err(Error::UntrustedRelease)
    ));
}

#[test]
fn an_older_release_or_one_for_another_system_is_not_installed() {
    let scene = scene(&[]);
    let older = Version::new(0, 9, 0);
    scene
        .publisher
        .publish(&older, &[("engine.dll", b"x")], &[]);
    assert_eq!(scene.update(Mode::Automatic).unwrap(), None);

    let foreign = Release::new(CHANNEL, "amiga-m68k", NEW, "v1/archive", Vec::new());
    scene.publisher.publish_release(CHANNEL, &foreign);
    assert!(matches!(
        scene.update(Mode::Automatic),
        Err(Error::InvalidRelease(_))
    ));
    assert_eq!(scene.pending(), None);
}

#[test]
fn notifies_without_downloading_if_the_user_wants_to_decide() {
    let scene = scene(&[]);
    scene.publisher.publish(&NEW, &[("engine.dll", b"x")], &[]);
    assert_eq!(scene.update(Mode::Off).unwrap(), None);
    assert_eq!(
        scene.update(Mode::Notify).unwrap(),
        Some(Event::Available(NEW))
    );
    assert!(scene.requests().is_empty());
    assert_eq!(scene.pending(), None);
}

#[test]
fn the_same_files_move_from_beta_to_stable() {
    let scene = scene(&[]);
    let stable = scene.publisher.publish(&NEW, &[("engine.dll", b"x")], &[]);
    let mut beta = stable.clone();
    beta.channel = "beta".to_owned();
    scene.publisher.publish_release(CHANNEL, &beta);
    assert!(matches!(
        scene.update(Mode::Automatic),
        Err(Error::InvalidRelease(_))
    ));
    scene.publisher.publish_release(CHANNEL, &stable);
    assert!(scene.update(Mode::Automatic).is_ok());
    assert_eq!(scene.pending(), Some(NEW.to_string()));
}

#[test]
fn changed_settings_do_not_stop_a_download_that_the_user_started() {
    let content = noise(8);
    let scene = scene(&[]);
    scene
        .publisher
        .publish(&NEW, &[("engine.dll", &content)], &[]);
    let keys = scene.publisher.trusted_keys();
    let updater = Updater::new(scene.installation.clone(), OLD, keys, &scene.publisher);
    let (sender, commands) = channel();
    sender.send(Command::Install).unwrap();
    let mut sender = Some(sender);
    let mut events = Vec::new();
    updater.run(Settings::default(), &commands, |event| {
        if event == Event::Downloading(NEW) && events.is_empty() {
            let mode = Mode::Off;
            let settings = Settings {
                mode,
                ..Settings::default()
            };
            sender
                .as_ref()
                .unwrap()
                .send(Command::Configure(settings))
                .unwrap();
        }
        if event == Event::Ready(NEW) {
            sender = None;
        }
        events.push(event);
    });
    let (started, stopped) = (Event::Downloading(NEW), Event::Available(NEW));
    assert_eq!(
        events,
        [started.clone(), stopped, started, Event::Ready(NEW)]
    );
    assert_eq!(scene.installed("engine.dll"), content);
}
