//! What the user has to know before they agree to an add-on.

use std::cmp::Ordering;

use meow_module_api::{Manifest, Permission};
use meow_ui_protocol::{AddOnAccess, AddOnOffer, AddOnPermission, ReplacedAddOn, VersionOrder};
use semver::Version;

use crate::site_access::SiteAccess;

pub(crate) fn describe_offer(
    number: u32,
    offered: &Manifest,
    installed: Option<&Manifest>,
    language: &str,
) -> AddOnOffer {
    let shown = offered.localized(language);
    AddOnOffer {
        number,
        name: shown.name,
        version: shown.version,
        description: shown.description,
        author: shown.author,
        access: describe_access(offered),
        replaces: installed.map(|installed| ReplacedAddOn {
            version: installed.version.clone(),
            order: compare(&offered.version, &installed.version),
            added: access(offered, Some(installed)),
        }),
    }
}

/// Everything that an add-on may do. Optional permissions are missing, because Meow never grants them.
pub(crate) fn describe_access(manifest: &Manifest) -> AddOnAccess {
    access(manifest, None)
}

/// What the manifest asks for, without what `known` does as well.
fn access(manifest: &Manifest, known: Option<&Manifest>) -> AddOnAccess {
    let mut access = AddOnAccess::default();
    for permission in &manifest.permissions {
        if known.is_some_and(|known| known.permissions.contains(permission)) {
            continue;
        }
        match name(*permission) {
            Some(known) => access.permissions.push(known),
            None => access.other.push(permission.to_string()),
        }
    }
    access.permissions.sort_unstable();
    access.permissions.dedup();
    let sites = known.map_or_else(
        || sites(manifest),
        |known| sites(manifest).without(&sites(known)),
    );
    access.all_sites = sites.is_all();
    access.sites = sites.into_hosts();
    access
}

fn sites(manifest: &Manifest) -> SiteAccess {
    let mut sites = SiteAccess::default();
    for pattern in &manifest.sites {
        sites.add(pattern.as_str());
    }
    sites
}

fn name(permission: Permission) -> Option<AddOnPermission> {
    Some(match permission {
        Permission::Tabs => AddOnPermission::ControlTabs,
        Permission::Network => AddOnPermission::ChangeRequests,
        Permission::Pages => AddOnPermission::ChangePages,
        Permission::Fetch => AddOnPermission::UseInternet,
        Permission::Downloads => AddOnPermission::ManageDownloads,
        Permission::Notifications => AddOnPermission::ShowNotifications,
        Permission::ClipboardRead => AddOnPermission::ReadClipboard,
        Permission::ClipboardWrite => AddOnPermission::WriteClipboard,
        Permission::Themes => AddOnPermission::ChangeAppearance,
        Permission::BrowsingData => AddOnPermission::NoticeCleanup,
        _ => return None,
    })
}

fn compare(offered: &str, installed: &str) -> VersionOrder {
    if offered == installed {
        return VersionOrder::Same;
    }
    let versions = parse(offered).zip(parse(installed));
    match versions.map(|(offered, installed)| offered.cmp_precedence(&installed)) {
        Some(Ordering::Greater) => VersionOrder::Newer,
        Some(Ordering::Less) => VersionOrder::Older,
        Some(Ordering::Equal) => VersionOrder::Same,
        None => VersionOrder::Unknown,
    }
}

/// Also understands short versions such as `1.2` and `1.2-beta`.
fn parse(version: &str) -> Option<Version> {
    let end = version.find(['-', '+']).unwrap_or(version.len());
    let (numbers, rest) = version.split_at_checked(end)?;
    let missing = 2_usize.checked_sub(numbers.matches('.').count())?;
    Version::parse(&format!("{numbers}{}{rest}", ".0".repeat(missing))).ok()
}

#[cfg(test)]
mod tests {
    use meow_module_api::ApiVersion;

    use super::*;

    fn manifest(permissions: &[Permission], sites: &[&str]) -> Manifest {
        let sites: Vec<_> = sites.iter().map(|site| site.parse().unwrap()).collect();
        Manifest::new("notes", "Notes", "1.0", ApiVersion::CURRENT)
            .permissions(permissions)
            .sites(sites)
    }

    #[test]
    fn every_permission_has_words_in_the_interface() {
        let access = describe_access(&manifest(Permission::ALL, &[]));
        assert_eq!(access.permissions.len(), Permission::ALL.len());
        assert!(access.other.is_empty());
    }

    #[test]
    fn an_update_tells_what_it_wants_in_addition() {
        let added = |old: &[&str], new: &[&str]| {
            let old = manifest(&[Permission::Tabs], old);
            let new = manifest(&[Permission::Pages, Permission::Tabs], new);
            let replaces = describe_offer(1, &new, Some(&old), "en").replaces;
            let added = replaces.unwrap().added;
            assert_eq!(added.permissions, [AddOnPermission::ChangePages]);
            (added.all_sites, added.sites)
        };
        let example = "https://*.example.org/*";
        assert_eq!(added(&[example], &[example]), (false, vec![]));
        let covered = ["*://example.org/*", "https://a.example.org/*"];
        assert_eq!(added(&[example], &covered), (false, vec![]));
        let others = ["*://badexample.org/*", example];
        let new = vec!["badexample.org".to_owned()];
        assert_eq!(added(&[example], &others), (false, new));
        assert_eq!(added(&[example], &["<all_urls>"]), (true, vec![]));
        assert_eq!(added(&["<all_urls>"], &[example]), (false, vec![]));
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        for (offered, installed, order) in [
            ("1.10", "1.9", VersionOrder::Newer),
            ("1.9.9", "1.10", VersionOrder::Older),
            ("2", "2.0.0", VersionOrder::Same),
            ("2.0-beta", "2.0", VersionOrder::Older),
            ("spring", "winter", VersionOrder::Unknown),
            ("1.2.3.4", "1.2.3", VersionOrder::Unknown),
            ("spring", "spring", VersionOrder::Same),
        ] {
            assert_eq!(compare(offered, installed), order, "{offered} {installed}");
        }
    }
}
