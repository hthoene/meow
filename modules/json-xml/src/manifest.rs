//! What Meow shows of the module: its setting.

use meow_module_api::{
    ApiVersion, Manifest, Permission, StartMode, UrlPattern,
    contribute::{Contributions, Setting},
    feature,
    settings::SettingKind,
};

use crate::german::german;

pub(crate) const ENABLED: &str = "enabled";

pub(crate) fn manifest() -> Manifest {
    let is_enabled = Setting::new(
        ENABLED,
        "Show JSON and XML with colours",
        SettingKind::Toggle { default: true },
    )
    .description(
        "Otherwise they appear as plain text. Pages that are already open stay as they are.",
    );
    Manifest::new(
        "json-xml",
        "JSON and XML",
        env!("CARGO_PKG_VERSION"),
        ApiVersion::new(1, 0),
    )
    .description(
        "Shows JSON and XML with colours and line numbers. Parts can be folded, searched and copied.",
    )
    .permissions([Permission::Pages])
    .sites([UrlPattern::all()])
    .requires([feature::DOCUMENT_VIEWER.to_owned()])
    .start(StartMode::BeforePages)
    .private_windows(true)
    .contributes(Contributions::new().settings([is_enabled]))
    .translations([german()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_is_valid_and_complete_in_german() {
        let manifest = manifest();
        assert_eq!(manifest.validate(), Ok(()));
        assert_eq!(manifest.untranslated("de"), Vec::<String>::new());
    }
}
