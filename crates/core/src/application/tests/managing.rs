//! Creating, switching, changing and deleting profiles, and the question at the start.

use std::{fs, rc::Rc};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    fixture::Fixture,
    profiles::{SECOND, two_open_profiles},
};
use crate::{ApplicationSettings, Folders, ProfileId, Store, WindowEvent};

const THIRD: ProfileId = ProfileId(3);
/// The one of the window that asks for a profile.
const CHOOSER: ProfileId = ProfileId(u32::MAX);

impl Fixture {
    pub(super) fn folders(&self) -> Folders {
        Folders::new(self.folder.path().to_owned())
    }

    /// The profiles in the newest message to a window.
    fn shown_profiles(&self) -> Value {
        let (_, messages) = self.take();
        let mut changes = messages.iter().rev();
        let newest = changes.find(|message| message["type"] == "profilesChanged");
        newest.unwrap()["profiles"].clone()
    }

    fn set_first(&mut self, first: &Value) {
        let options = json!({"first": first, "button": "always"});
        self.send(&json!({"type": "setProfileOptions", "options": options}));
    }

    /// Ends Meow and starts it again.
    pub(super) fn restart(self, arguments: &[&str]) -> Self {
        let (folder, folders) = (Rc::clone(&self.folder), self.folders());
        drop(self);
        folders.remove_deleted_profiles();
        Self::start(folder, arguments)
    }
}

fn stored(folder: &TempDir) -> ApplicationSettings {
    Store::read(&Folders::new(folder.path().to_owned()).application())
}

#[test]
fn a_new_profile_opens_and_every_window_knows_it() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "setAppearance", "appearance": {"mode": "pitchBlack"}}));
    fixture.take();
    let look = json!({"name": " Work ", "symbol": "briefcase", "color": "#a9cf97"});
    fixture.send(&json!({"type": "createProfile", "look": look}));
    let profiles = fixture.shown_profiles();
    assert_eq!(profiles["current"], 1);
    assert_eq!(profiles["all"][1]["id"], 2);
    assert_eq!(profiles["all"][1]["look"]["name"], "Work");
    fixture.ready(SECOND);
    assert!(fixture.calls().contains(&"open window in 2".to_owned()));

    // It looks like the profile that created it, but changes on its own.
    fixture.send_from(2, &json!({"type": "ready"}));
    let (_, messages) = fixture.take();
    let state = &messages[0]["state"];
    assert_eq!(state["profiles"]["current"], 2);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
    fixture.send_from(2, &json!({"type": "setAppearance", "appearance": {}}));
    assert_eq!(fixture.told("appearanceChanged"), [2]);

    let look = json!({"name": "Studio"});
    fixture.send(&json!({"type": "changeProfile", "id": 2, "look": look}));
    assert_eq!(fixture.told("profilesChanged"), [1, 2]);
    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    assert_eq!(stored(&folder).profiles[1].look.name.as_str(), "Studio");
}

#[test]
fn switching_shows_the_last_window_or_opens_one() {
    let mut fixture = two_open_profiles();
    fixture.send_from(2, &json!({"type": "switchProfile", "id": 1}));
    assert_eq!(fixture.calls(), ["close popup in 2", "focus window 1"]);
    fixture.window(2, WindowEvent::Closed);
    fixture.calls();
    fixture.send(&json!({"type": "switchProfile", "id": 2}));
    fixture.ready(SECOND);
    assert!(fixture.calls().contains(&"open window in 2".to_owned()));
    fixture.send(&json!({"type": "switchProfile", "id": 9}));
    assert_eq!(fixture.calls(), ["close popup in 1"]);
}

#[test]
fn an_open_profile_is_deleted_once_its_windows_are_gone() {
    let mut fixture = two_open_profiles();
    let folder = fixture.folders().profile(SECOND);
    let data = folder.engine().unwrap().data.join("Cookies");
    folder.own().create_folder("").unwrap();
    fs::write(&data, "secret").unwrap();
    fixture.focus(2);
    fixture.calls();

    fixture.send_from(2, &json!({"type": "deleteProfile", "id": 2}));
    assert_eq!(fixture.calls(), ["discard window 2"]);
    assert!(data.exists());
    // Until then, nothing may open in it, and it is not the last profile.
    fixture.focus(2);
    fixture.relaunch(&["https://a.example/"]);
    assert!(
        fixture
            .calls()
            .contains(&"open https://a.example/ in 1".to_owned())
    );
    fixture.window(2, WindowEvent::Closed);
    assert_eq!(fixture.calls(), ["close profile 2"]);

    let fixture = fixture.restart(&["--profile=2"]);
    assert!(!folder.engine().unwrap().data.exists());
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, ProfileId::FIRST);
}

#[test]
fn deleting_the_only_open_profile_opens_another_one_first() {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.draw(1);
    fixture.take();
    fixture.send(&json!({"type": "deleteProfile", "id": 1}));
    assert_eq!(fixture.calls(), ["discard window 1"]);
    assert_eq!(fixture.engine.0.borrow().profiles[1].id, SECOND);
    fixture.window(1, WindowEvent::Closed);
    fixture.ready(SECOND);
    assert!(fixture.calls().contains(&"open window in 2".to_owned()));

    // The last profile stays.
    fixture.send_from(2, &json!({"type": "deleteProfile", "id": 2}));
    assert!(fixture.calls().is_empty());
}

#[test]
fn a_profile_that_is_still_opening_can_be_deleted() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "createProfile", "look": {}}));
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["close profile 2"]);
    assert_eq!(messages.last().unwrap()["profiles"]["all"][0]["id"], 1);
    assert!(messages.last().unwrap()["profiles"]["all"][1].is_null());
}

#[test]
fn numbers_are_never_used_again() {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    fixture.send(&json!({"type": "createProfile", "look": {}}));
    assert_eq!(fixture.shown_profiles()["all"][1]["id"], THIRD.0);

    // Not even if the list of profiles was lost.
    let folder = fixture.folders().profile(ProfileId(4));
    folder.own().create_folder("").unwrap();
    fixture.send(&json!({"type": "createProfile", "look": {}}));
    assert_eq!(fixture.shown_profiles()["all"][2]["id"], 5);
}

#[test]
fn what_is_left_of_a_deleted_profile_disappears_at_the_next_start() {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    let data = fixture.folders().profile(SECOND);
    let (folder, path) = (Rc::clone(&fixture.folder), data.own().path("").unwrap());
    drop(fixture);
    // The engine wrote something after the removal.
    fs::create_dir_all(&path).unwrap();
    drop(Fixture::start(Rc::clone(&folder), &[]));
    assert!(!path.parent().unwrap().exists());
    drop(Fixture::start(Rc::clone(&folder), &[]));
    assert!(stored(&folder).deleted_profiles.is_empty());
}

#[test]
fn a_fixed_profile_opens_at_the_start_until_it_is_deleted() {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.set_first(&json!({"type": "fixed", "id": 2}));
    let mut fixture = fixture.restart(&[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, SECOND);
    fixture.ready(SECOND);
    fixture.send(&json!({"type": "createProfile", "look": {}}));
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    let options = &fixture.shown_profiles()["options"];
    assert_eq!(
        *options,
        json!({"first": {"type": "last"}, "button": "always"})
    );
}

#[test]
fn the_user_can_choose_the_profile_at_the_start() {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.send(&json!({"type": "setAppearance", "appearance": {"mode": "light"}}));
    fixture.set_first(&json!({"type": "ask"}));
    let mut fixture = fixture.restart(&["https://a.example/"]);
    fixture.ready(CHOOSER);
    assert_eq!(fixture.calls()[1..], ["ask for a profile"]);
    fixture.send(&json!({"type": "ready"}));
    let (_, messages) = fixture.take();
    assert_eq!(messages[0]["choice"]["suggested"], 1);
    assert_eq!(messages[0]["choice"]["appearance"]["mode"], "light");
    fixture.draw(1);
    assert_eq!(fixture.calls(), ["show window 1", "focus interface 1"]);

    // Links arrive in the chosen profile, however they came.
    fixture.relaunch(&["https://b.example/"]);
    assert_eq!(fixture.calls(), ["focus window 1"]);
    fixture.send(&json!({"type": "switchProfile", "id": 2}));
    assert_eq!(fixture.calls(), ["close window 1"]);
    fixture.window(1, WindowEvent::Closed);
    assert_eq!(fixture.calls(), [format!("close profile {}", CHOOSER.0)]);
    fixture.ready(SECOND);
    fixture.draw(2);
    let calls = fixture.calls();
    for address in ["a", "b"] {
        assert!(calls.contains(&format!("open https://{address}.example/ in 2")));
    }

    // An argument answers the question.
    let fixture = fixture.restart(&["--profile=1"]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, ProfileId::FIRST);
}

#[test]
fn nobody_is_asked_with_a_single_profile() {
    let mut fixture = Fixture::new();
    fixture.set_first(&json!({"type": "ask"}));
    let fixture = fixture.restart(&[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, ProfileId::FIRST);
}

#[test]
fn settings_open_at_the_requested_place() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openSettings", "place": "profiles"}));
    let calls = fixture.calls();
    assert_eq!(
        calls[..2],
        ["close popup in 1", "open meow://settings/#profiles in 1"]
    );
    let address = crate::TabChange::Address("meow://settings/#profiles".to_owned());
    fixture.tab(2, crate::TabEvent::Changed(address));
    fixture.send(&json!({"type": "openSettings", "place": "newProfile"}));
    let address = "navigate 2 meow://settings/#profiles/new";
    assert!(fixture.calls().contains(&address.to_owned()));
    // Without a place, the page stays where the user left it.
    fixture.send(&json!({"type": "openSettings"}));
    assert!(
        !fixture
            .calls()
            .iter()
            .any(|call| call.starts_with("navigate"))
    );
}
