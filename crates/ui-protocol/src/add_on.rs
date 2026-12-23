use serde::{Deserialize, Serialize};

/// An installed add-on for Meow itself, with texts in the language of the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddOn {
    /// Also the identifier of its [`ModuleSettings`](crate::ModuleSettings), if it has any.
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// Empty if the add-on does not say it.
    pub author: String,
    pub access: AddOnAccess,
    pub state: AddOnState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AddOnState {
    Running,
    /// The user switched it off.
    Off,
    /// It ended because of an error.
    Failed,
    /// Its file is damaged, or this Meow cannot run it any more.
    Unusable,
}

/// What an add-on may do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddOnAccess {
    pub permissions: Vec<AddOnPermission>,
    /// Names of permissions that the interface has no words for.
    pub other: Vec<String>,
    /// Includes [`AddOnAccess::sites`], which is empty then.
    pub all_sites: bool,
    /// The websites that it may work on, where `*.example.org` includes the subdomains.
    pub sites: Vec<String>,
}

/// The most sensitive come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AddOnPermission {
    ChangePages,
    ChangeRequests,
    ControlTabs,
    ReadClipboard,
    ManageDownloads,
    UseInternet,
    NoticeCleanup,
    WriteClipboard,
    ChangeAppearance,
    ShowNotifications,
}

/// The add-on in a file that the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddOnOffer {
    /// Belongs to exactly this content of the file.
    pub number: u32,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    /// Everything that it may do, including [`ReplacedAddOn::added`].
    pub access: AddOnAccess,
    pub replaces: Option<ReplacedAddOn>,
}

/// The installed version of an offered add-on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplacedAddOn {
    pub version: String,
    /// The offered version compared with this one.
    pub order: VersionOrder,
    /// What the offered version may do in addition.
    pub added: AddOnAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum VersionOrder {
    Newer,
    Same,
    Older,
    /// The versions are no numbers that can be compared.
    Unknown,
}

/// What happens with the file of an add-on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AddOnInstallation {
    /// Nothing, or the user changed their mind.
    #[default]
    Idle,
    Checking,
    /// Waits for the user.
    Offered {
        offer: Box<AddOnOffer>,
    },
    Installing,
    /// Reported once. After that, it is idle again.
    Done {
        name: String,
        version: String,
    },
    /// Reported once, like [`AddOnInstallation::Done`].
    Failed {
        problem: AddOnProblem,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AddOnProblem {
    Unreadable,
    TooLarge,
    /// Preparing the code would take too long.
    CodeTooLarge,
    /// The file is damaged or something else.
    Invalid,
    NeedsNewerMeow,
    /// A part of Meow has the same identifier.
    IdTaken,
    /// This computer cannot run add-ons.
    Unavailable,
    /// The file could not be stored. An older version still works.
    NotStored,
}
