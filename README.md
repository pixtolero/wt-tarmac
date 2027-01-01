# wt-tarmac

Linux version of **WT Skin Studio / TarmacWT**, built with **GTK 4** and **libadwaita**.

> Based on [WT Skin Studio](https://github.com/Chirooon/wt-skin-studio) by [Chirooon](https://github.com/Chirooon).

## Project status

This initial version lays the foundation for a skin manager:

- Automatic War Thunder detection in Steam, including additional Steam libraries;
- Support for native and Flatpak Steam installations;
- Game folder validation before making changes;
- Browsing folders in `UserSkins`, with search;
- Creating and opening the `UserSkins` folder.

Skin downloading, importing, and cockpit editing will be added progressively.

## Prerequisites

- Rust with Cargo;
- GTK 4.10 or newer;
- libadwaita 1.5 or newer;
- `xdg-open` to open folders from the interface.

On Debian or Ubuntu:

```bash
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

## Run the application

```bash
cargo run -p wt-tarmac
```

The application first looks for an installation in the usual Steam folders. If none is found, use **Choose game folder** and select the `War Thunder` folder.

## Tests

The core does not depend on GTK and can be tested separately:

```bash
cargo test -p wt-tarmac-core
```

To check the entire interface on a machine with the GTK libraries installed:

```bash
cargo check --workspace
```

## Structure

- `crates/core`: Steam detection, installation validation, and `UserSkins` reading;
- `crates/app`: GTK/libadwaita interface.

WT Tarmac is an independent project with no affiliation with Gaijin.

## CI and packages

GitHub Actions runs formatting, Clippy, and workspace tests on every push and pull request. Pushing a `v*` tag builds Debian, RPM, Arch Linux, NixOS, and Flatpak packages and uploads them to the GitHub Release.

See [Packaging and releases](packaging/README.md) for package recipes and release details.
