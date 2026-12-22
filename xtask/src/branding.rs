//! Gives Windows programs the icon and the version details of Meow.
//!
//! This happens after building, because `meow.exe` comes with CEF.

use std::path::Path;

use editpe::{
    Image, ResourceDirectory, ResourceEntry, ResourceEntryName, ResourceError, VersionInfo,
    VersionStringTable, constants,
    types::{VersionU16, VersionU32},
};
use meow_updater::Version;

use crate::{error::Error, files, icon, package};

pub(crate) const COPYRIGHT: &str = "Copyright (C) 2026 The Meow Authors";
const PRODUCT: &str = "Meow";
/// `engine-cef` passes it to CEF, which loads the icon of its windows from the program.
const ICON_ID: u32 = 1;
/// American English in Unicode, as a key for the texts and as two numbers.
const LANGUAGE: (&str, VersionU16) = (
    "040904b0",
    VersionU16 {
        major: constants::LANGUAGE_ID_EN_US,
        minor: constants::CODE_PAGE_ID_EN_US,
    },
);

/// `file_name` is what Windows shows as the original name.
pub(crate) fn apply(
    root: &Path,
    program: &Path,
    file_name: &str,
    description: &str,
) -> Result<(), Error> {
    let failed = |cause: String| Error::Branding {
        path: program.to_owned(),
        cause,
    };
    let mut image =
        Image::parse(files::read_bytes(program)?).map_err(|error| failed(error.to_string()))?;
    let mut resources = image.resource_directory().cloned().unwrap_or_default();

    if program
        .extension()
        .is_some_and(|extension| extension == "exe")
    {
        replace_icon(&mut resources, icon::load(root)?)
            .map_err(|error| failed(error.to_string()))?;
    }
    let details = details(&package::version()?, file_name, description);
    resources
        .set_version_info(&details)
        .map_err(|error| failed(error.to_string()))?;
    image
        .set_resource_directory(resources)
        .map_err(|error| failed(error.to_string()))?;
    files::write(program, image.data())
}

fn replace_icon(resources: &mut ResourceDirectory, icon: Vec<u8>) -> Result<(), ResourceError> {
    let icons = ResourceEntryName::ID(constants::RT_ICON.into());
    let groups = ResourceEntryName::ID(constants::RT_GROUP_ICON.into());
    resources.root_mut().remove(&icons);
    resources.root_mut().remove(&groups);
    resources.set_main_icon(icon)?;
    // The crate gives it a name, but CEF finds icons by number only.
    if let Some(ResourceEntry::Table(table)) = resources.root_mut().get_mut(&groups)
        && let Some(group) = table.remove(ResourceEntryName::from_string("MAINICON"))
    {
        table.insert(ResourceEntryName::ID(ICON_ID), group);
    }
    Ok(())
}

fn details(version: &Version, file_name: &str, description: &str) -> VersionInfo {
    let text = version.to_string();
    let strings = [
        ("CompanyName", PRODUCT),
        ("FileDescription", description),
        ("FileVersion", &text),
        ("InternalName", file_name),
        ("LegalCopyright", COPYRIGHT),
        ("OriginalFilename", file_name),
        ("ProductName", PRODUCT),
        ("ProductVersion", &text),
    ];
    let part = |value: u64| u32::from(u16::try_from(value).unwrap_or(u16::MAX));
    let number = VersionU32 {
        major: part(version.major) << 16 | part(version.minor),
        minor: part(version.patch) << 16,
    };
    let mut details = VersionInfo {
        strings: vec![VersionStringTable {
            key: LANGUAGE.0.to_owned(),
            strings: strings
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .into_iter()
                .collect(),
        }],
        vars: vec![LANGUAGE.1],
        ..VersionInfo::default()
    };
    details.info.file_version = number;
    details.info.product_version = number;
    details
}
