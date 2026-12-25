use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{AccountName, PageAddress, Password, WebsiteName};

/// Identifies a question for as long as the browser runs. An answer to another one has no effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct QuestionId(pub u32);

/// Something that a page wants and the user decides, shown in a card at the address. The answer is
/// [`UiCommand::AnswerQuestion`](crate::UiCommand::AnswerQuestion).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PageQuestion {
    pub id: QuestionId,
    /// Who asks, or none if the page belongs to no website.
    pub website: Option<WebsiteName>,
    /// The website of the tab, if the one that asks is embedded there.
    pub around: Option<WebsiteName>,
    pub topic: QuestionTopic,
}

/// What the page wants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QuestionTopic {
    Permissions {
        permissions: Vec<Permission>,
        /// Whether the user can choose between always and only this visit.
        can_remember: bool,
    },
    /// Open an address with another program.
    Program {
        /// The name of the program, or none if the system knows no program for the address.
        program: Option<String>,
        address: PageAddress,
    },
    /// Read a text. The page waits until then.
    Message { text: PageText, reply: MessageReply },
    /// Keep the user, who would lose what they changed there.
    Leave,
    /// Meow itself asks before `to` takes the place of `from`, because the user started something in a tab
    /// that would load again.
    SwitchAccount { from: AccountName, to: AccountName },
    /// The name and the password of the user, before anything else appears.
    SignIn {
        /// Whether the server between Meow and the internet asks, not a website.
        is_proxy: bool,
    },
}

/// What the user can answer to a [`QuestionTopic::Message`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MessageReply {
    /// They can only close it.
    Nothing,
    YesOrNo,
    Text {
        suggestion: PageText,
    },
}

/// What a page writes or gets. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PageText(pub String);

impl fmt::Debug for PageText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageText(..)")
    }
}

/// What the user decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QuestionAnswer {
    Decline,
    Accept,
    Permission {
        allow: bool,
        /// Whether it stays decided after this visit.
        remember: bool,
    },
    Text {
        text: PageText,
    },
    SignIn {
        name: PageText,
        password: Password,
    },
}

/// Something that websites may only do if the user agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Camera,
    /// Turn and zoom the camera.
    CameraMovement,
    Microphone,
    Location,
    Notifications,
    /// Read what the user copied.
    Clipboard,
    /// Musical instruments and other MIDI devices.
    Midi,
    /// Download several files in a row.
    Downloads,
    /// Scroll and zoom a tab that the user shares.
    SharedTab,
    /// Use cookies and other data of the website while it is embedded in another one.
    EmbeddedData,
    /// More space than usual.
    Storage,
    Fonts,
    Hands,
    /// Sign the user in on other websites.
    Identity,
    /// Know whether someone uses the computer.
    Presence,
    /// Receive keys that otherwise belong to the browser or the system.
    Keyboard,
    /// Hide and hold the pointer.
    Pointer,
    /// Identify the computer to play protected media.
    ProtectedMedia,
    /// Open links of a certain kind, such as mail addresses.
    Links,
    AugmentedReality,
    VirtualReality,
    AppInstallation,
    /// Place windows on all screens.
    Windows,
    /// Change files that the user opened with the website.
    Files,
    LocalNetwork,
    /// Reach other programs on this computer.
    ThisComputer,
    Sensors,
    /// Open windows without a click. No page can ask for it.
    Popups,
}
