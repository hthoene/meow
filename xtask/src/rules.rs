//! Rules of CONVENTIONS.md that no existing tool checks.

mod dependencies;
mod files;
mod ui_packages;

use std::path::Path;

use serde_json::Value;

use crate::error::Error;

pub(crate) fn check(root: &Path) -> Result<(), Error> {
    let mut broken = files::check(root)?;
    broken.extend(dependencies::check(root)?);
    broken.extend(ui_packages::check(root)?);
    if broken.is_empty() {
        Ok(())
    } else {
        Err(Error::Rules(broken))
    }
}

fn parse(origin: &str, text: &str) -> Result<Value, Error> {
    serde_json::from_str(text).map_err(|source| Error::Json {
        origin: origin.to_owned(),
        source,
    })
}

/// The entries of a JSON array, or none if the value is something else.
fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The entries of a JSON object, or none if the value is something else.
fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}
