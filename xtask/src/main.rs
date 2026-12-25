//! Automation for Meow. Run it as `cargo xtask <command>`.
#![allow(dead_code, unused)]
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command line tool talks through its output"
)]

mod add_on;
mod api;
mod branding;
mod bundle;
mod cef;
mod error;
mod files;
mod icon;
mod package;
mod promote;
mod release;
mod rules;
mod runner;
mod smoke;
mod steps;
mod theme;
mod update_keys;

use std::{env, path::Path, process::ExitCode};

use bundle::Profile;
use cef::Target;
use error::Error;
use steps::Scope;

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  check         fast checks, run before every push
  check full    everything, including doc tests and known vulnerabilities
  check host [clippy | tests]
                only what depends on the operating system: Clippy and tests, or one of them
  rules         only the structure rules of CONVENTIONS.md
  cef [target]  loads the build of CEF from cef.toml into the folder CEF_PATH
  cef check     only lists newer builds of CEF, with exit code 2 if there are any
  cef update    writes the newest build of the same branch into cef.toml
  cef imports   writes down which functions of the system CEF calls, see CONVENTIONS.md
  bundle [release] [target]
                builds a folder with Meow that is ready to start
  package [program | installer] [target]
                builds a release for Windows and its installer, or only one of them. Signs both if
                MEOW_SIGN_SCRIPT names a script like packaging/windows/sign.ps1
  release <target> <channel> [folder with the files of an older release]...
                turns the package into the files that updates are loaded from, with patches for
                those who have an older version. Signs them with MEOW_UPDATE_SECRET_KEY
  promote <description> <channel> [description that the channel has now]
                offers a published version in another channel. Only signs its description again
  add-on <component> <folder> <file>
                packs an add-on into the file that users install. The folder holds its
                meow-module.json and the files of its pages, see COMPATIBILITY.md of module-api
  smoke [args]  starts a bundle with these arguments and checks pages, extensions and the launcher
  icon          renders the drawings in packaging/icon after a change
  theme         updates the copy of the slop2gether theme in ui/vendor
  theme check   only lists the used files that differ, with exit code 2 if there are any
  api-check     only whether the module interface is compatible with its last release
  api-record    store the module interface as released, see COMPATIBILITY.md of module-api";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            error.exit_code()
        }
    }
}

fn run(args: &[&str]) -> Result<(), Error> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or(Error::Usage(USAGE))?;
    match args {
        ["check"] => steps::check(root, Scope::Fast),
        ["check", "full"] => steps::check(root, Scope::Full),
        ["check", "host"] => steps::check(root, Scope::Host),
        ["check", "host", step] => steps::check_host_step(root, step),
        ["rules"] => rules::check(root),
        ["cef"] => cef::load(root, Target::host()?).map(drop),
        ["cef", "check"] => cef::check(root),
        ["cef", "update"] => cef::update(root),
        ["cef", "imports"] => cef::imports::record(root),
        ["cef", target] => cef::load(root, Target::find(target)?).map(drop),
        ["bundle", "release", target @ ..] => bundle(root, target, Profile::Release),
        ["bundle", target @ ..] => bundle(root, target, Profile::Debug),
        ["package", "program", target @ ..] => package::create_program(root, find(target)?),
        ["package", "installer", target @ ..] => package::create_installer(root, find(target)?),
        ["package", target @ ..] => package::create(root, find(target)?),
        ["release", target, channel, older @ ..] => {
            release::create(root, Target::find(target)?, channel, older)
        }
        ["promote", tested, channel] => promote::create(root, tested, channel, None),
        ["promote", tested, channel, current] => {
            promote::create(root, tested, channel, Some(current))
        }
        ["add-on", component, folder, target] => {
            add_on::pack(Path::new(component), Path::new(folder), Path::new(target))
        }
        ["smoke", args @ ..] => smoke::check(root, args),
        ["icon"] => icon::update(root),
        ["theme"] => theme::update(root),
        ["theme", "check"] => theme::check(root),
        ["api-check"] => api::check(root),
        ["api-record"] => api::record(root),
        _ => Err(Error::Usage(USAGE)),
    }
}

fn bundle(root: &Path, target: &[&str], profile: Profile) -> Result<(), Error> {
    let folder = bundle::create(root, find(target)?, profile)?;
    println!("{}", folder.display());
    Ok(())
}

/// The target of a command, which is this system unless one is named.
fn find(target: &[&str]) -> Result<&'static Target, Error> {
    match target {
        [] => Target::host(),
        [target] => Target::find(target),
        _ => Err(Error::Usage(USAGE)),
    }
}
