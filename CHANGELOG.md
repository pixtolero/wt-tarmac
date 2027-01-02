# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- MIT license for the new wt-tarmac code, with a separate attribution note for the original project and third-party assets.
- Initial Rust workspace with a GTK 4/libadwaita interface.
- Automatic War Thunder detection through standard Steam and Flatpak library folders.
- Game installation validation and an installed `UserSkins` browser with search.
- Creation and opening of the `UserSkins` folder from the interface.
- Unit tests for the core crate and Linux build documentation.
- GitHub Actions CI for formatting, Clippy, and workspace tests.
- Tag-driven package builds and GitHub Releases publication for Debian, RPM, Arch Linux, NixOS, and Flatpak.
- Installation instructions for every package format and GitHub release publication.
- Fix the prerelease job checkout and support publishing an existing tag through `workflow_dispatch`.

## [0.3.0] - 2027-01-02

### Added

- Show thumbnails in the WT Live browser.

### Fixed

- Fix the Arch Linux package build by disabling LTO.

## [0.2.1] - 2027-01-02

### Fixed

- Stop cutting off WT Live downloads that take longer than 30 seconds.
- Keep the displayed search and sort when loading more WT Live results.
- Apply a new search or sort made while a page is still loading.

## [0.2.0] - 2027-01-01

### Added

- Add the public WT Live feed with search, sorting, pagination, publication links, and skin details.
- Add official-host download validation and safe ZIP installation into `UserSkins` without overwriting existing skins.

### Changed

- Publish normal GitHub releases by default, with optional prereleases for manual workflow runs.

### Fixed

- Support nested skin folders and open a skin folder when its row is clicked.

## [0.1.1] - 2027-01-01

### Fixed

- Fix RPM builds by running `rpmbuild` in Fedora with native build dependencies.
