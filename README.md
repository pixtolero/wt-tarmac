# wt-tarmac

Linux version of **WT Skin Studio / TarmacWT**, built with **GTK 4** and **libadwaita**.

> Based on [WT Skin Studio](https://github.com/Chirooon/wt-skin-studio) by [Chirooon](https://github.com/Chirooon).

## Project status

This initial version lays the foundation for a skin manager:

- Automatic War Thunder detection in Steam, including additional Steam libraries;
- Support for native and Flatpak Steam installations;
- Game folder validation before making changes;
- Browsing direct and nested skin folders in `UserSkins`, with search and click-to-open;
- Creating and opening the `UserSkins` folder;
- Browsing the public WT Live feed with search, sorting, and pagination;
- Opening WT Live publications and downloading skins into `UserSkins`.

WT Live downloads use official HTTPS hosts and validate redirects and ZIP archives before installation. Cockpit editing will be added progressively.

## Prerequisites

- Rust with Cargo;
- GTK 4.10 or newer;
- libadwaita 1.5 or newer;
- `xdg-open` to open folders from the interface.

On Debian or Ubuntu:

```bash
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

## Installation

Packages for Debian, RPM, Arch Linux, NixOS, and Flatpak are available on the [releases page](https://github.com/pixtolero/wt-tarmac/releases). The current release is `v0.2.1`.

Set the release tag to download:

```bash
RELEASE=v0.2.1
```

Download the packages into an empty directory. These commands use [GitHub CLI](https://cli.github.com/).

### Debian / Ubuntu

```bash
gh release download "$RELEASE" --repo pixtolero/wt-tarmac --pattern '*.deb'
sudo apt install ./wt-tarmac_*.deb
```

### Fedora / RPM

```bash
gh release download "$RELEASE" --repo pixtolero/wt-tarmac --pattern '*.rpm'
sudo dnf install ./wt-tarmac-*.rpm
```

### Arch Linux

```bash
gh release download "$RELEASE" --repo pixtolero/wt-tarmac --pattern '*.pkg.tar.zst'
sudo pacman -U ./wt-tarmac-*.pkg.tar.zst
```

### NixOS

Build and install the package from the Nix recipe:

```bash
git clone https://github.com/pixtolero/wt-tarmac.git
cd wt-tarmac
nix-build packaging/nix/default.nix
nix profile install ./result
```

### Flatpak

```bash
gh release download "$RELEASE" --repo pixtolero/wt-tarmac --pattern '*.flatpak'
flatpak install --user ./wt-tarmac.flatpak
flatpak run io.github.pixtolero.wt_tarmac
```

## Build from source

```bash
cargo run -p wt-tarmac
```

The application first looks for an installation in the usual Steam folders. If none is found, use **Choose game folder** and select the `War Thunder` folder.

## WT Live

Click **Browse WT Live** to open the public skin feed with thumbnails. Type in the search field and press Enter, choose a sort order, or use **Load more** to fetch additional pages. **Open on WT Live** opens the publication in your browser.

Choose your game folder before using **Download & install**. The application downloads the official archive, checks its paths and contents, and installs it in a new folder under `UserSkins` without overwriting an existing skin. Return to the main window and click **Refresh** to see the installed skins.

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

- `crates/core`: Steam detection, installation validation, WT Live feed/download support, and `UserSkins` handling;
- `crates/app`: GTK/libadwaita interface.

WT Tarmac is an independent project with no affiliation with Gaijin.

## CI and packages

GitHub Actions runs formatting, Clippy, and workspace tests on every push and pull request. Pushing a `v*` tag builds Debian, RPM, Arch Linux, NixOS, and Flatpak packages and uploads them to the GitHub release.

See [Packaging and releases](packaging/README.md) for package recipes and release details.
