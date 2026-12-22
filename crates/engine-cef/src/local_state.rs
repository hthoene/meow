//! What Chromium remembers about its profiles outside of their folders.

use std::{collections::HashSet, fs, io, path::Path};

use serde_json::Value;
use tracing::warn;

const FILE: &str = "Local State";
/// Chromium's list of profiles, by the names of their folders.
const LIST: &str = "/profile/info_cache";

/// Forgets the profiles whose folders are gone. Chromium must not run.
pub(crate) fn forget_removed_profiles(profiles: &Path) {
    if let Err(cause) = try_forget(profiles) {
        warn!(kind = ?cause.kind(), "Chromium still knows the names of removed profiles");
    }
}

fn try_forget(profiles: &Path) -> io::Result<()> {
    let path = profiles.join(FILE);
    let mut state: Value = match fs::read(&path) {
        Ok(state) => serde_json::from_slice(&state)?,
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(cause) => return Err(cause),
    };
    let known = state.pointer(LIST).and_then(Value::as_object);
    let known = known.into_iter().flat_map(serde_json::Map::keys);
    let removed: HashSet<_> = known
        .filter(|name| !profiles.join(name).exists())
        .cloned()
        .collect();
    if removed.is_empty() {
        return Ok(());
    }
    forget(&mut state, &removed);
    let new = path.with_extension("new");
    fs::write(&new, serde_json::to_vec(&state)?)?;
    fs::rename(new, path)
}

/// Several parts of Chromium keep something for each profile here.
fn forget(value: &mut Value, removed: &HashSet<String>) {
    match value {
        Value::Object(entries) => {
            entries.retain(|name, _| !removed.contains(name));
            for entry in entries.values_mut() {
                forget(entry, removed);
            }
        }
        Value::Array(entries) => {
            entries.retain(|entry| entry.as_str().is_none_or(|name| !removed.contains(name)));
            for entry in entries {
                forget(entry, removed);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_removed_profiles_are_forgotten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(FILE);
        fs::create_dir(folder.path().join("profile-1")).unwrap();
        let state = json!({
            "profile": {
                "info_cache": { "profile-1": { "name": "a" }, "profile-2": { "name": "b" } },
                "profiles_order": ["profile-1", "profile-2"],
            },
            "groups": { "profile-2": [] },
            "other": 1,
        });
        fs::write(&path, state.to_string()).unwrap();
        forget_removed_profiles(folder.path());
        let state: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let expected = json!({
            "profile": {
                "info_cache": { "profile-1": { "name": "a" } },
                "profiles_order": ["profile-1"],
            },
            "groups": {},
            "other": 1,
        });
        assert_eq!(state, expected);
    }
}
