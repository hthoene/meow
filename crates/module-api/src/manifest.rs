//! What a module declares about itself, and whether it fits this Meow.

use std::collections::HashSet;

use serde::Deserialize;

use crate::{
    contribute::Contributions, event::EventKind, pattern::UrlPattern, permission::Permission,
    settings::SettingKind, translation::Translation, version::ApiVersion,
};

names! {
    /// When a module starts.
    #[derive(Default)]
    pub enum StartMode {
        /// When it is first needed: a subscribed event, a command, an own page or the like. Meow may stop it
        /// again when it is idle.
        #[default]
        OnDemand = "on-demand",
        /// Shortly after the first window is shown, for modules that prepare something.
        AfterStartup = "after-startup",
        /// Before the first page loads. Delays the start of Meow, so only for modules that must see every
        /// request.
        BeforePages = "before-pages",
    }
}

manifest_record! {
    /// Describes a module: identity, needs and contributions.
    ///
    /// Built-in modules create it in code. External add-ons ship it as `meow-module.json`, where unknown
    /// keys are ignored:
    ///
    /// ```
    /// use meow_module_api::{ApiVersion, Manifest};
    ///
    /// let manifest = Manifest::from_json(
    ///     r#"{
    ///         "id": "example.notes",
    ///         "name": "Notes",
    ///         "version": "1.2.0",
    ///         "api": "1.0",
    ///         "permissions": ["tabs"],
    ///         "events": ["tab-activated"],
    ///         "contributes": {
    ///             "commands": [{ "id": "open", "title": "Open notes", "shortcut": "Mod+Shift+N" }]
    ///         }
    ///     }"#,
    ///     ApiVersion::CURRENT,
    /// )?;
    /// assert_eq!(manifest.contributes.commands[0].title, "Open notes");
    /// # Ok::<(), meow_module_api::Incompatible>(())
    /// ```
    pub struct Manifest {
        /// Permanent name: lower-case letters, digits, `-` and `.`. Storage and settings belong to it.
        id: String,
        /// Name shown to the user.
        name: String,
        /// Version of the module.
        version: String,
        /// Interface version it was built for. Every Meow with this or a newer minor version runs it.
        api: ApiVersion,
        ;
        /// One sentence for the user.
        description: String,
        /// Who made it, shown to the user.
        author: String,
        /// Permissions it cannot work without. The user grants them when enabling it.
        permissions: Vec<Permission>,
        /// Permissions it may ask for later with
        /// [`Context::request_permission`](crate::Context::request_permission).
        optional_permissions: Vec<Permission>,
        /// Web addresses it may work on with [`Permission::Network`], [`Permission::Pages`] and
        /// [`Permission::Fetch`].
        sites: Vec<UrlPattern>,
        /// Events it wants to receive.
        events: Vec<EventKind>,
        /// Names from [`feature`](crate::feature) it cannot work without.
        requires: Vec<String>,
        /// When it starts.
        start: StartMode,
        /// It asks to work in private windows too. Without the user's consent it never learns of them.
        private_windows: bool,
        /// What it adds to the browser's surface.
        contributes: Contributions,
        /// The texts of this manifest in further languages. The manifest itself is in English.
        translations: Vec<Translation>,
    }
}

/// Why a module cannot run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Incompatible {
    /// It was built for a newer Meow.
    #[error("needs module interface {needed}, this is {offered}")]
    NeedsApi {
        /// Interface version it needs.
        needed: ApiVersion,
        /// Interface version of this Meow.
        offered: ApiVersion,
    },
    /// It needs a feature this Meow does not have on this platform.
    #[error("needs the feature `{0}`")]
    NeedsFeature(String),
    /// Its manifest is wrong.
    #[error("invalid manifest: {0}")]
    Invalid(String),
}

impl Manifest {
    /// Reads and checks a manifest file. `offered` is the interface version of this Meow.
    ///
    /// The version is compared first. A manifest with names only a newer interface knows is therefore
    /// reported as [`Incompatible::NeedsApi`], not as invalid.
    pub fn from_json(text: &str, offered: ApiVersion) -> Result<Self, Incompatible> {
        #[derive(Deserialize)]
        struct Head {
            api: ApiVersion,
        }

        let invalid = |error: serde_json::Error| Incompatible::Invalid(error.to_string());
        let needed = serde_json::from_str::<Head>(text).map_err(invalid)?.api;
        if !offered.supports(needed) {
            return Err(Incompatible::NeedsApi { needed, offered });
        }
        let manifest: Self = serde_json::from_str(text).map_err(invalid)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks that the manifest is complete and free of contradictions.
    pub fn validate(&self) -> Result<(), Incompatible> {
        self.find_problem()
            .map_or(Ok(()), |problem| Err(Incompatible::Invalid(problem)))
    }

    /// Whether it asks for `permission`, now or later.
    pub fn mentions(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission) || self.optional_permissions.contains(&permission)
    }

    fn find_problem(&self) -> Option<String> {
        if !is_name(&self.id) {
            return Some(format!("`{}` is not a valid id", self.id));
        }
        if self.name.trim().is_empty() || self.version.trim().is_empty() {
            return Some("name and version must not be empty".to_owned());
        }
        self.find_event_problem()
            .or_else(|| find_contribution_problem(&self.contributes))
    }

    fn find_event_problem(&self) -> Option<String> {
        self.events
            .iter()
            .find_map(|event| match event.permission() {
                Some(permission) if !self.mentions(permission) => Some(format!(
                    "event `{event}` needs the permission `{permission}`"
                )),
                _ => None,
            })
    }
}

fn is_name(text: &str) -> bool {
    let allowed =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-.".contains(&byte);
    (1..=64).contains(&text.len()) && text.bytes().all(allowed) && !text.starts_with(['-', '.'])
}

fn find_contribution_problem(contributes: &Contributions) -> Option<String> {
    let commands = unique(
        "command",
        contributes.commands.iter().map(|command| &command.id),
    );
    let panels = unique("panel", contributes.panels.iter().map(|panel| &panel.id));
    let settings = unique(
        "setting",
        contributes.settings.iter().map(|setting| &setting.key),
    );
    let (commands, panels) = match (commands, panels, settings) {
        (Ok(commands), Ok(panels), Ok(_)) => (commands, panels),
        (Err(problem), ..) | (_, Err(problem), _) | (.., Err(problem)) => return Some(problem),
    };
    let used = contributes.menus.iter().map(|entry| &entry.command);
    let used = used.chain(contributes.toolbar.iter().map(|button| &button.command));
    let unknown_command = used
        .into_iter()
        .find(|command| !commands.contains(command.as_str()));
    if let Some(command) = unknown_command {
        return Some(format!("command `{command}` is used but not declared"));
    }
    let opened = contributes
        .toolbar
        .iter()
        .filter_map(|button| button.panel.as_ref());
    if let Some(panel) = opened
        .into_iter()
        .find(|panel| !panels.contains(panel.as_str()))
    {
        return Some(format!("panel `{panel}` is used but not declared"));
    }
    let is_switch = |key: &String| {
        let mut settings = contributes.settings.iter();
        settings.any(|other| other.key == *key && matches!(other.kind, SettingKind::Toggle { .. }))
    };
    let mut needed = contributes
        .settings
        .iter()
        .filter_map(|setting| setting.needs.as_ref());
    if let Some(key) = needed.find(|key| !is_switch(key)) {
        return Some(format!(
            "setting `{key}` is needed but not declared as a switch"
        ));
    }
    let wrong_default = contributes
        .settings
        .iter()
        .find(|setting| !setting.kind.accepts(&setting.kind.default_value()));
    wrong_default.map(|setting| format!("the default of setting `{}` is not allowed", setting.key))
}

fn unique<'a>(
    what: &str,
    names: impl Iterator<Item = &'a String>,
) -> Result<HashSet<&'a str>, String> {
    let mut seen = HashSet::new();
    for name in names {
        if !is_name(name) {
            return Err(format!("`{name}` is not a valid {what} name"));
        }
        if !seen.insert(name.as_str()) {
            return Err(format!("{what} `{name}` is declared twice"));
        }
    }
    Ok(seen)
}
