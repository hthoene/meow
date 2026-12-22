# Modules

Every feature is a crate of its own in this folder, named `meow-module-<name>` in
`modules/<name>`. The workspace picks up new folders by itself.

A module depends on `meow-module-api` and never on another module, `meow-core`, CEF or the platform
crate. One that downloads public lists gets them through `meow-module-lists`. `crates/app` registers the modules that ship with Meow.
