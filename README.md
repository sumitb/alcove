# Alcove

A fast file manager for macOS, built in Rust with [egui](https://github.com/emilk/egui).

![Alcove showing the Home folder](docs/screenshot.png)

Alcove keeps the Mac conventions you know from Finder and stays responsive: folder listing and
search run off the UI thread, so a large folder never freezes the window.

## Features

- **Four views:** Icons, List, Columns and Gallery (Cmd+1 to Cmd+4)
- **Tabs:** each tab keeps its own history, search, selection, scroll position and view
- **Sidebar:** Favorites, Recents, Locations, mounted volumes and Trash
- **Search:** filter the current folder by name, or search the whole Mac with Spotlight
- **Tags:** read, add and remove Finder tags, and browse tagged files
- **File operations:** new folder, rename, copy and paste, move to Trash
- **Mac integration:** system icons and Quick Look thumbnails, AirDrop, light and dark mode

## Requirements

- macOS (Intel or Apple silicon)
- A recent stable [Rust](https://rustup.rs/), and the Xcode Command Line Tools (`xcode-select --install`)

## Build and run

```sh
git clone https://github.com/sumitb/alcove.git
cd alcove
cargo run --release
```

Run the tests with `cargo test`.

## Made with Craft Anything

Alcove was built with [Craft Anything](https://github.com/storytold/craft-anything). Its code is
original; it does not copy code from Finder or any other file manager.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT),
at your option.

## Packaging (macOS)

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
SIGN_IDENTITY="Developer ID Application: <Name> (<TEAMID>)" NOTARY_PROFILE=<profile> ./packaging/package-macos.sh
```

Produces a universal, signed and notarized `dist/Alcove-<version>-macos-universal.dmg` plus `SHA256SUMS.txt`. Without `SIGN_IDENTITY` it makes an ad-hoc signed build for local testing.
