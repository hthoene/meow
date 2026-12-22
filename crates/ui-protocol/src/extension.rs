use serde::{Deserialize, Serialize};

/// The identifier Chrome gives an extension.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ExtensionId(pub String);

/// The icon of an extension in the toolbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExtensionAction {
    pub id: ExtensionId,
    pub title: String,
    /// A `data:` or `meow:` address, like [`Tab::icon`](crate::Tab::icon).
    pub icon: Option<String>,
    /// A few characters shown on the icon. Empty for none.
    pub badge: String,
    pub enabled: bool,
}

/// An extension that another program on the computer added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExternalExtension {
    pub id: ExtensionId,
    pub name: String,
    /// A `data:` address.
    pub icon: Option<String>,
    pub access: ExtensionAccess,
    pub enabled: bool,
    /// The user has not decided yet, and Meow is configured to ask.
    pub is_question: bool,
    /// The last decision of the user could not be carried out.
    pub has_failed: bool,
}

/// What an extension may read and change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExtensionAccess {
    /// Includes [`ExtensionAccess::sites`], which is empty then.
    pub all_sites: bool,
    /// Hosts, where `*.example.org` includes the subdomains.
    pub sites: Vec<String>,
    pub permissions: Vec<ExtensionPermission>,
    /// Chrome's names of permissions that Meow does not know.
    pub other: Vec<String>,
}

/// Something that an extension may do besides changing websites. The most sensitive come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ExtensionPermission {
    /// Full control over pages through the developer tools.
    DebugPages,
    ControlNetwork,
    ManageExtensions,
    TalkToPrograms,
    AnswerPasskeys,
    CaptureScreen,
    ReadHistory,
    ReadClipboard,
    WriteClipboard,
    ReadLocation,
    ChangePrivacy,
    ManageDownloads,
    ManageBookmarks,
    ReadEmailAddress,
    BlockContent,
    ShowNotifications,
}

/// How Meow treats extensions. This is also the stored form, so new fields need a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct ExtensionSettings {
    /// Asks whether to use an extension that another program added. It stays off in any case until
    /// the user switches it on.
    pub ask_about_external: bool,
}

impl Default for ExtensionSettings {
    fn default() -> Self {
        Self {
            ask_about_external: true,
        }
    }
}
