# Meow

A minimalist, fast desktop browser built on the Chromium Embedded Framework (CEF) and written in
Rust. Windows comes first, Linux and macOS are supported from the start.

Meow is in early development and not ready for use yet.

## Build

You need [rustup](https://rustup.rs) and Node.js 22.18 or later. The Rust version is pinned in
`rust-toolchain.toml` and installed on first use.

```sh
npm --prefix ui ci
npm --prefix ui run build
cargo build
```

## Contribute

Read [CONVENTIONS.md](CONVENTIONS.md) first. It describes the structure, the rules and the checks.

## License

[Apache-2.0](LICENSE)
