# Meow

A minimalist, fast desktop browser built on the Chromium Embedded Framework (CEF) and written in
Rust. Windows comes first, Linux and macOS are supported from the start.

Meow is in early development and not ready for use yet.

## Build

You need [rustup](https://rustup.rs) and Node.js 22.18 or later. The Rust version is pinned in
`rust-toolchain.toml` and installed on first use. The environment variable `CEF_PATH` names a folder
where the build of CEF is stored, up to 600 MB per system.

```sh
cargo xtask bundle
```

The command prints the folder with everything that Meow needs to run. Start `meow` there. With
`cargo xtask bundle release` you get the fast version. For Windows, `cargo xtask bundle release
x86_64-pc-windows-msvc` also works on Linux if [cargo-xwin](https://github.com/rust-cross/cargo-xwin),
clang and lld are installed.

Google Safe Browsing needs a key for Google's service of that name. Put it into the environment variable
`MEOW_GOOGLE_API_KEY` while you build. Without one, Safe Browsing stays off and the free lists of dangerous
websites still work.

Linux needs the libraries of Chromium: on Debian and Ubuntu `libnss3 libatk-bridge2.0-0 libcups2
libxkbcommon0 libxcomposite1 libxdamage1 libxrandr2 libgbm1 libasound2 libpango-1.0-0 libgtk-3-0`.

`cargo xtask package` builds the installer for Windows. This needs Windows with
[Inno Setup 6](https://jrsoftware.org/isinfo.php). The workflow "Package" does the same on GitHub.

## Release

Raise `version` in `Cargo.toml`, bring that commit to `main` and push the tag `v<version>`. The workflow
"Release" builds and signs everything and publishes it as a beta. It describes the secrets it uses.
Started by hand on `dev`, it does the same with throwaway keys and publishes nothing.

Once the beta is tested, start the workflow "Release as stable" by hand and choose the tag of the version
instead of a branch. It offers the same files to everyone.

## Contribute

Read [CONVENTIONS.md](CONVENTIONS.md) first. It describes the structure, the rules and the checks.

## License

[Apache-2.0](LICENSE)
