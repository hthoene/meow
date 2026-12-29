# Conventions

These rules apply to all code in this repository. Rules marked ✓ are enforced by `cargo xtask check`,
where every warning is an error. The others are part of every review.

## Checks

| Command                  | What it does                                                        |
| ------------------------ | ------------------------------------------------------------------- |
| `cargo xtask check`      | Fast checks, run before every push                                  |
| `cargo xtask check full` | Adds doc tests, documentation and known vulnerabilities, runs in CI |
| `cargo xtask check host` | Clippy and tests only, for the systems that CI checks besides Linux |
|                          | `clippy` or `tests` behind it runs just that one                    |
| `cargo xtask rules`      | Only the rules of this file that no existing tool knows             |
| `cargo xtask smoke`      | Extensions, profiles, private windows, installed Meow, in CI        |

The checks need [rustup](https://rustup.rs), Node.js 22.18 or later,
[gitleaks](https://github.com/gitleaks/gitleaks) and
`cargo install --locked cargo-deny cargo-semver-checks`.
`cargo fmt --all` and `npm --prefix ui run format` format everything.

The environment variable `CEF_PATH` names a folder for builds of CEF, best shared by all clones.
`cargo xtask cef` loads the build from `cef.toml` into it.

The official builds of CEF cannot play H.264 and AAC, so Meow has
[its own ones](https://github.com/hthoene/meow-cef). They differ in the flags of the build only and
follow every official one by themselves, which takes about a day. `cargo xtask cef check` looks for newer
builds of both kinds and ends with exit code 2 if there are any. `cargo xtask cef update` writes the
newest own build of the same branch into `cef.toml`, once it is there for the platforms that Meow is
released for, Windows and Linux on x64. The others take longer. Until they are there, they have no
checksum and `cargo xtask cef` fails for them. `check` then reports them, and `update` adds them.

`cargo xtask cef imports` writes down which functions of the system a new build calls. Look at every new
one: if it opens, reads, writes, maps, lists, moves or removes files, `engine-cef/src/redirect` has to
replace it, because the files of profiles with a password are encrypted. Test the update with
`cargo xtask smoke` before you commit it.

Meow uses the Extended branches of Chromium only (156, 160 and so on), because they get security fixes
for the longest. A new one is reported, but not taken over: it needs an own build, the matching versions
of the crates `cef` and `cef-dll-sys`, `crate_version` in `cef.toml` and possibly changes in
`engine-cef`.

A new check goes into `xtask/src/steps.rs`, so that it runs locally and in CI alike. A check may be
made faster, but not weaker.

## Structure

| Folder                 | Crate                | Responsibility                                                      |
| ---------------------- | -------------------- | ------------------------------------------------------------------- |
| `crates/app`           | `meow`               | Starts Meow and connects all parts                                  |
| `crates/core`          | `meow-core`          | Profiles, windows, tabs, settings, commands. Knows no CEF           |
| `crates/engine-cef`    | `meow-engine-cef`    | The only place that uses CEF, which keeps it replaceable            |
| `crates/files`         | `meow-files`         | Files of profiles, encrypted if these have a password               |
| `crates/other-browsers` | `meow-other-browsers` | Finds other browsers and reads their bookmarks and history          |
| `crates/platform`      | `meow-platform`      | Windows, Linux and macOS specifics                                  |
| `crates/sqlite`        | `meow-sqlite`        | Reads SQLite databases that belong to someone else                  |
| `crates/updater`       | `meow-updater`       | Installed versions, updates and the launcher. Knows no other crate  |
| `crates/module-api`    | `meow-module-api`    | Interface for all features                                          |
| `crates/module-lists`  | `meow-module-lists`  | Loads and stores the public lists that several modules use          |
| `crates/ui-protocol`   | `meow-ui-protocol`   | Messages between core and interface, source of the TypeScript types |
| `crates/addon-file`    | `meow-addon-file`    | The file of an external add-on and all checks before it is used     |
| `crates/addon-runtime` | `meow-addon-runtime` | Runs external WebAssembly add-ons as modules                        |
| `modules/<name>`       | `meow-module-<name>` | One feature each                                                    |
| `ui`                   |                      | Interface in HTML, CSS and TypeScript, slop2gether theme            |
| `packaging`            |                      | Installers and the icon                                             |
| `xtask`                | `xtask`              | Checks and automation, never shipped                                |

Dependencies point in one direction ✓:

```mermaid
flowchart LR
  app --> engine-cef & platform & core & modules & addon-runtime & updater
  engine-cef & platform --> core
  core --> addon-file
  core & engine-cef --> files
  core --> other-browsers
  other-browsers & engine-cef --> sqlite
  core & modules & addon-file & addon-runtime & module-lists --> module-api
  modules --> module-lists
  xtask --> updater & addon-file
  core & engine-cef & platform & other-browsers --> ui-protocol
```

- `core` defines traits for what it needs from the engine and the system. `engine-cef` and `platform`
  implement them, `app` passes them in. Both may also use the types of `module-api`.
- Modules know `module-api` and `module-lists` only: not CEF, not `core`, not each other. ✓
- Code for one operating system lives in `crates/platform`, in a file per system (`windows.rs`,
  `linux.rs`, `macos.rs`). Elsewhere `cfg(target_os)` is used only where CEF itself differs, in
  `engine-cef/src/redirect` for the calls that it replaces, and in `updater` for the permissions of
  files.

### Where new code goes

- A feature that users could switch off is a module. If `module-api` lacks something for it, extend
  `module-api` instead of going around it.
- What every module or tab relies on belongs in `core`.
- A new crate in `crates/` needs a responsibility of its own that fits none of the existing ones.

### Profiles

The application has profiles, a profile has windows, and a window has tabs. Each part keeps only what
belongs to itself. `crates/core/src/folders.rs` describes the folders. Everything about a profile is in
its own one, above all what tells which websites someone visits, so that it can be deleted or locked as
a whole. Only what applies to every profile, such as updates, goes into `application.json`.

A profile can have a password. Its files are encrypted then, also while it is open. Meow's own code
reads and writes them with `meow_files::Files`, never with `std::fs`. The calls of Chromium lead there
through `engine-cef/src/redirect`. A call that nobody thought of has to fail, never to write readable
data. `crates/files/src/lib.rs` describes the format.

Chromium never closes the profile that it starts with. Meow starts it with the one that opens first,
which is the fastest, and has to restart if that one gets a password. The new process receives the
password through its standard input.

### Updates

`crates/updater/src/lib.rs` describes how an installation is laid out. Launchers, installed versions and
published releases of different age work together: fields of `state.json` and of release descriptions are
only added, with a default, and the launcher keeps its arguments.

### Module API

Modules written for an older Meow keep working on a newer one. The interface only grows: nothing is
removed, renamed or changed in meaning. A better replacement is added next to the old item, which is
marked `#[deprecated]` and keeps working. Public enums and structs that may grow are
`#[non_exhaustive]`, new trait methods have a default. Every public item is documented ✓.
`cargo xtask api-check` and the tests of `addon-runtime` compare with every released version ✓.
[COMPATIBILITY.md](crates/module-api/COMPATIBILITY.md) has the details, also for external add-ons.

## Size and naming

- At most 400 lines per file ✓ and 60 per function ✓. Split by responsibility, not by line count. Only
  the generated `ui/src/protocol.ts` may be longer.
- Rust follows the [API guidelines](https://rust-lang.github.io/api-guidelines/naming.html) ✓. A file
  is named after the one thing it contains. No `mod.rs` ✓, `utils`, `helpers` or `common`.
- TypeScript: `camelCase` for values, `PascalCase` for types, `kebab-case.ts` for files. CSS classes
  start with `meow-` ✓.
- Names are whole words. Units are part of the name or the type: `Duration`, `size_bytes`.
- Code, comments and documentation are in English.

## Rust

- The toolchain is pinned in `rust-toolchain.toml`. rustfmt and Clippy with `pedantic` apply ✓. Every
  crate inherits the lints of the workspace ✓.
- An exception to a lint is as local as possible and says why:
  `#[expect(clippy::name, reason = "...")]`. `#[allow]` is rejected ✓.
- `unsafe` is used only in `engine-cef` and `platform` ✓. Every block has a `// SAFETY:` comment that
  explains why it is sound ✓. Wrap it in a safe function as close to the foreign call as possible.
- Items are private or `pub(crate)` unless another crate needs them ✓.
- Never block the UI thread: file, network and database access run elsewhere.

### Errors

- No `unwrap`, `expect`, `panic!`, `todo!`, `unreachable!` or unchecked indexing outside tests ✓.
- Every crate has its own error type built with `thiserror`, with a variant per cause a caller can
  tell apart. No `Box<dyn Error>` or `String` as an error in a public function.
- Errors are handled or passed on, never dropped silently. Whoever handles an error logs it, once.
- A failing module must not take down the browser.

### Logging

- Log with `tracing`, never with `println!` or `console` ✓.
- `error`: something the user asked for failed. `warn`: Meow recovered. `info`: rare milestones such
  as startup. `debug` and `trace`: for development.
- Never log addresses, page titles, search terms, form content, file names of the user or account
  data, at any level. Types that hold them do not reveal them in `Debug`.

## Interface

- TypeScript is `strict` ✓ and uses no framework. ESLint, Stylelint and Prettier apply ✓.
- `ui/src/protocol.ts` is generated from `crates/ui-protocol` ✓. After a change there, run
  `MEOW_UPDATE_PROTOCOL=1 cargo test -p meow-ui-protocol`.
- `npm --prefix ui run dev` shows the interface in a browser with a stand-in for the core.
- Colours, spacing, font sizes and radii come from the variables of the theme ✓. Raw colours are
  allowed only in `ui/src/theme`, which defines the modes and the colours users can configure ✓.
- Copies of third-party files are kept unmodified in `ui/vendor`, with their license. Its
  [README](ui/vendor/README.md) explains how to update the theme.
- Everything works with the keyboard and has an accessible name.
- The icon of Meow is drawn in `packaging/icon/*.svg`, with an own drawing for each small size. Run
  `cargo xtask icon` after a change ✓.

## Tests

- The logic in `core` and the modules is tested. Every fixed bug gets a test that fails without the
  fix.
- Rust unit tests are in `mod tests` at the end of the file, or in `<file>/tests.rs` if the file would
  get too long. Tests of a public interface are in `tests/`. UI tests are next to the code as
  `<file>.test.ts`.
- A test is named after the behaviour it shows: `closing_the_last_tab_closes_the_window`.
- Tests do not use the network, fixed ports, the real profile or waiting times.

## Comments

- Comments explain why, not what. Public items get a sentence about their purpose.
- No commented-out code, no change history and no `TODO` without an issue number.

## Dependencies

- A new dependency needs a reason in the commit message: what it saves, and that it is maintained.
  Prefer the standard library and what is already there. Switch off default features you do not use.
- Versions are fixed: `Cargo.lock` and `package-lock.json` are committed and checks use them as they
  are ✓. npm packages have exact versions ✓. Crate versions are declared once, in the root
  `Cargo.toml`.
- Unused dependencies ✓, unknown sources ✓, known vulnerabilities ✓ and licenses outside the list in
  `deny.toml` ✓ are rejected.

## Performance

Speed comes first, then memory. Changes to startup, tabs or page loading are measured before and
after, and the numbers belong in the commit message.

## Commits

- The subject says what changes in the imperative, the body gives the technical reason.
- Never commit keys ✓, personal data, addresses of servers, or files that do not belong to Meow.
