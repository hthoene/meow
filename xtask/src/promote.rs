//! Offers a published version in another channel: the same files with a new signature.

use std::path::Path;

use meow_updater::{Release, SignedRelease, TrustedKeys};

use crate::{error::Error, files, package, release, update_keys};

/// `tested` is the signed description of this version. `current` is the one that the channel has now, if
/// there is any.
pub(crate) fn create(
    root: &Path,
    tested: &str,
    channel: &str,
    current: Option<&str>,
) -> Result<(), Error> {
    let tested = Path::new(tested);
    let signed: SignedRelease = release::from_json(tested, &files::read(tested)?)?;
    let keys = update_keys::load(root)?.unwrap_or_default();
    let mut offered = signed.verify(&TrustedKeys::parse(&keys)?)?;
    let version = package::version()?;
    if offered.version != version {
        return Err(Error::OtherVersion(offered.version, version));
    }
    if let Some(current) = current.map(Path::new) {
        let signed: SignedRelease = release::from_json(current, &files::read(current)?)?;
        let current: Release = release::from_json(current, &signed.release)?;
        check_order(&offered, &current)?;
    }
    channel.clone_into(&mut offered.channel);

    let output = root.join("target/promoted");
    files::remove_folder(&output)?;
    files::create_folder(&output)?;
    let path = output.join(format!("{}.json", offered.target));
    let signed = release::sign(root, &offered)?;
    files::write(&path, release::to_json(&signed)?)?;
    println!("{}", path.display());
    Ok(())
}

/// Nobody would get an older version, because Meow never goes back. The same one again is fine, so that
/// a release that failed halfway can be repeated.
fn check_order(offered: &Release, current: &Release) -> Result<(), Error> {
    if offered.version < current.version {
        return Err(Error::OlderVersion(
            offered.version.clone(),
            current.version.clone(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use meow_updater::Version;

    use super::*;

    #[test]
    fn a_channel_never_goes_back() {
        let release = |minor| {
            let version = Version::new(1, minor, 0);
            Release::new("beta", "windows-x86_64", version, "v1/archive", Vec::new())
        };
        assert!(check_order(&release(2), &release(1)).is_ok());
        assert!(check_order(&release(1), &release(1)).is_ok());
        assert!(check_order(&release(1), &release(2)).is_err());
    }
}
