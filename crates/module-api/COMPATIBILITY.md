# Compatibility of the module interface

A module or add-on built for one version of Meow keeps working on every later one. This file explains how
that is achieved, what may be changed, and how a new version is released.

## Two forms, one interface

|             | Built-in modules                           | External add-ons                             |
| ----------- | ------------------------------------------ | -------------------------------------------- |
| Form        | Rust crate in `modules/`, part of Meow     | WebAssembly component and `meow-module.json` |
| Contract    | Rust crate `meow-module-api`               | `wit/` and the manifest format               |
| Calls       | Ordinary function calls                    | Copied into and out of the add-on's memory   |
| Requests    | `RequestFilter`, called in place           | Rules, applied by the browser                |
| Warnings    | `NavigationGuard`, called in place         | None, because pages would have to wait       |
| Documents   | `DocumentViewer`, called in place          | None, because it shows local files, too      |
| Failure     | A panic ends the module                    | A crash, endless loop or full memory ends it |
| Permissions | The same                                   | The same                                     |

`meow-addon-runtime` turns an add-on into a `Module`. Everything behind it treats both alike.

```mermaid
flowchart LR
  module[Built-in module] --> api[meow-module-api]
  addon[Add-on built for 1.0] --> wit[wit 1.x] --> runtime[meow-addon-runtime] --> api
  api --> host[Host, implemented by meow-core]
```

## The file of an add-on

Users install an add-on from one file, `<name>.meow`. It is the WebAssembly component itself, with everything
else in custom sections:

| Section            | Content                                                                 |
| ------------------ | ----------------------------------------------------------------------- |
| `meow-module.json` | The manifest, exactly once                                              |
| `meow-file:<path>` | A file for pages, panels and icons, such as `meow-file:pages/list.html` |

Nothing is compressed and nothing gets unpacked. This command checks an add-on like Meow does and packs it. The
folder holds `meow-module.json` and the other files under the paths that the manifest and the pages use:

```sh
cargo xtask add-on add-on.wasm folder notes.meow
```

Limits that apply in addition to those of the manifest format:

- The file has at most 32 MiB, its manifest 256 KiB.
- Its code has at most 4 MiB, and each function 384 KiB. What takes longer to compile counts for more: every
  function 128 bytes extra, the values that calls and jumps pass on, and the code of a function with many
  variables, 256 of which double it. Typical code counts for about 1.5 times its size. A parser for HTML, one
  for JSON, regular expressions and a filter engine for ads fit together, a JavaScript engine does not.
- It has at most 32 core modules, 1000 functions of its interface and 10,000 types. Components inside the
  component may only describe an interface, so several components composed into one are refused.
- Name and author have at most 60 characters, the version 40 and the description 300, in every language.
  Control characters and invisible ones are refused.
- Websites are named as Chromium names them, so other letters as `xn--...`.
- The last part of the ID starts with a letter, and no part is a name that Windows reserves for devices.
- Files that the manifest names for pages and panels are in the file.

What an add-on may do while it runs has limits that are not part of its permissions:

- Its memories and tables have at most 128 MiB together, and it has at most 32 instances of modules.
- What Meow keeps for it has at most 64 MiB together: storage, timers, rules, scripts, menus, themes, settings,
  answers and events that wait for it, and messages on their way. Every entry counts 1 KiB in addition to its content,
  and a new value counts together with the old one until it has replaced it. 8 MiB are reserved for what is only on
  its way. A call beyond that fails with `limit-exceeded`, and an answer that does not fit arrives as that error.
  Other events that do not fit are lost.
- Its page scripts have at most 4 MiB together, because every tab gets a copy.
- With `tabs` it opens `http`, `https`, `about:blank` and its own pages, nothing else.
- Redirects of its requests only lead to its own websites.
- Its scripts run on its own websites only, even if the tab shows another page by then.
- Its pages and panels have no connection to the internet and no WebRTC. They lead to a website only after a
  click, and have no connection to it.
- Permissions are not a wall between it and the internet: with `tabs` or `downloads`, the addresses it opens
  can carry data to any website. Meow tells the user so before the installation.
- It loses its permissions as soon as the user switches it off or removes it.

Meow compiles an add-on when it starts for the first time, and keeps the compiled code in the folder
`<id>.compiled` next to the file. It belongs to exactly this file, this version of the runtime and this kind of
processor. Meow deletes it when one of them changes or the add-on is removed. Nothing is compiled before the user
agrees to the installation. A profile with a password keeps no compiled code, because it could not be encrypted.

A file with the ID of an installed add-on replaces it and keeps its data and settings. Meow compares versions such
as `1.10.2` by their numbers and points out older ones, so use numbers. `author` is optional and only shown.

## Why old add-ons keep running

- An add-on imports only the functions it uses. WebAssembly components are linked by compatible version, so
  an import of `meow:module/tabs@1.0.0` is satisfied by `1.7.0` as long as nothing was changed or removed.
- Events are an object with one function per kind of data. A new kind adds a function that old add-ons never
  call. They do not receive kinds they did not ask for either.
- Open sets such as kinds of errors are strings in WIT and `#[non_exhaustive]` enums in Rust.
- The manifest says which version an add-on was built for and which features it needs. Too new an add-on is
  refused with a clear reason. Unknown keys in a manifest are ignored.

## Rules for changes

Allowed at any time, with a new minor version:

- Add a function, a type, an area or a permission.
- Rust: add an optional field to a `record!`, a value at the end of a `names!`, a variant to a `#[non_exhaustive]` enum,
  or a method with a default body to a trait. In `Host` and the area traits that body returns `Unsupported`.
- WIT: add a function to an interface that the browser offers, an interface to the imports of the world, or a
  name to a set that is a string.
- Manifest: add an optional key.

Never:

- Remove or rename anything, or change a type, a default, a unit or the meaning of a value.
- WIT: change a `record`, `variant`, `enum` or a function that is released, not even by adding a field.
  Offer a second function with a new record instead, for example `get-details` beside `get`.
- WIT: add an export. Add-ons that exist do not have it.
- Send an event, an error kind or a value where the documentation ruled it out before.

To replace something, add the better version, mark the old one `#[deprecated]` (in WIT `@deprecated`) and
keep it working.

## How it is checked

`compat/<version>/` holds what was released, and is never edited:

| File               | Content                                            | Checked by                               |
| ------------------ | -------------------------------------------------- | ---------------------------------------- |
| `module-api.crate` | Source of this crate                               | `cargo xtask api-check`                  |
| `wit/`             | Interface description                              | `cargo test --package meow-addon-runtime` |
| `add-on.wasm`      | Add-on built from `compat/add-on` at that time     | `cargo test --package meow-addon-runtime` |
| `meow-module.json` | Its manifest                                       | `cargo test --package meow-addon-runtime` |
| `behaviour.txt`    | What that add-on received and caused               | `cargo test --package meow-addon-runtime` |
| `names.txt`        | All names that manifests and add-ons may contain   | `cargo test --package meow-addon-runtime` |

The tests run every stored add-on on the current code and compare what it does with what it did when it was
released.

## Releasing a version

1. Raise `version` in `Cargo.toml`, `ApiVersion::CURRENT` and the version in `wit/world.wit`.
2. Let `compat/add-on` use what is new.
3. Run `cargo xtask api-record`, which needs `wasm-tools` and the target `wasm32-unknown-unknown`, and commit the new folder in `compat/`.

Until the first public release of Meow, version 1.0 may be recorded again with `cargo xtask api-record`, if a
first feature shows a mistake in the interface. After that release, no recorded file changes any more.
