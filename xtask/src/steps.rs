//! The list of checks. New checks are added here, so that they run locally and in CI alike.

use std::{fs, path::Path};

use crate::{
    cef::{self, Target},
    error::Error,
    rules,
    runner::{Step, report, run_chains},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Fast,
    Full,
    Host,
}

pub(crate) fn check(root: &Path, scope: Scope) -> Result<(), Error> {
    // Without CEF_PATH every build would load its own CEF, which takes minutes.
    let cef = cef::load(root, Target::host()?)?;
    let mut chains = vec![cargo_steps(scope, &cef)?];
    let mut failed = Vec::new();
    if scope != Scope::Host {
        if !ui_is_installed(root) {
            Step::new("ui install", "npm --prefix ui ci").run(root)?;
        }
        if !report("rules", || rules::check(root)) {
            failed.push("rules");
        }
        chains.extend(independent_steps(scope).into_iter().map(|step| vec![step]));
    }
    failed.extend(run_chains(root, &chains));
    if failed.is_empty() {
        Ok(())
    } else {
        Err(Error::Checks(failed))
    }
}

/// Runs one step of the checks for an operating system. CI spreads them over several machines.
pub(crate) fn check_host_step(root: &Path, name: &str) -> Result<(), Error> {
    let cef = cef::load(root, Target::host()?)?;
    let steps = cargo_steps(Scope::Host, &cef)?;
    let step = steps.iter().find(|step| step.name() == name);
    let step = step.ok_or_else(|| Error::Step(name.to_owned()))?;
    if report(step.name(), || step.run(root).map(drop)) {
        Ok(())
    } else {
        Err(Error::Checks(vec![step.name()]))
    }
}

/// Steps that share Cargo's build folder and would only wait for each other side by side.
fn cargo_steps(scope: Scope, cef: &Path) -> Result<Vec<Step>, Error> {
    let mut steps = vec![
        Step::new(
            "clippy",
            "cargo clippy --workspace --all-targets --all-features --locked --keep-going",
        )
        .env("CARGO_BUILD_WARNINGS", "deny"),
    ];
    if scope != Scope::Host {
        steps.push(
            Step::new(
                "clippy for Windows and macOS",
                "cargo clippy --package meow-platform --all-targets --locked \
                 --target x86_64-pc-windows-msvc --target aarch64-apple-darwin",
            )
            .env("CARGO_BUILD_WARNINGS", "deny"),
        );
    }
    let tests = if scope == Scope::Fast {
        "cargo test --workspace --lib --bins --tests --locked --no-fail-fast"
    } else {
        "cargo test --workspace --all-features --locked --no-fail-fast"
    };
    let (variable, folders) = cef::library_path(cef)?;
    steps.push(Step::new("tests", tests).env(variable, folders));
    if scope == Scope::Full {
        steps.push(
            Step::new("docs", "cargo doc --workspace --no-deps --locked")
                .env("RUSTDOCFLAGS", "--deny warnings"),
        );
    }
    Ok(steps)
}

fn independent_steps(scope: Scope) -> Vec<Step> {
    let mut steps = vec![
        Step::new("rustfmt", "cargo fmt --all --check"),
        Step::new("module interface", "cargo xtask api-check"),
        Step::new("prettier", "npm --prefix ui run --silent format:check"),
        Step::new("eslint", "npm --prefix ui run --silent lint:js"),
        Step::new("stylelint", "npm --prefix ui run --silent lint:css"),
        Step::new("typescript", "npm --prefix ui run --silent types"),
        Step::new("ui tests", "npm --prefix ui run --silent test"),
        Step::new("ui build", "npm --prefix ui run --silent build"),
        Step::new("secrets", "gitleaks git --no-banner --redact --verbose ."),
        Step::new(
            "licenses and sources",
            "cargo deny --locked check bans licenses sources",
        ),
    ];
    if scope == Scope::Full {
        steps.extend([
            Step::new(
                "rust vulnerabilities",
                "cargo deny --locked check advisories",
            ),
            Step::new("ui vulnerabilities", "npm --prefix ui audit"),
        ]);
    }
    steps
}

/// npm keeps a copy of the lock file it installed from, so an older copy means outdated packages.
fn ui_is_installed(root: &Path) -> bool {
    let modified = |path: &str| fs::metadata(root.join(path)).and_then(|file| file.modified());
    match (
        modified("ui/node_modules/.package-lock.json"),
        modified("ui/package-lock.json"),
    ) {
        (Ok(installed), Ok(locked)) => installed >= locked,
        _ => false,
    }
}
