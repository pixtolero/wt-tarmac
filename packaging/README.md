# Packaging and releases

The GitHub Actions workflows build packages when a `v*` tag is pushed. The release job uploads the following files to the GitHub release:

- Debian: `.deb` package;
- RPM: `.rpm` package;
- Arch Linux: `.pkg.tar.zst` package;
- NixOS: Nix archive (`.nar`) containing the package closure;
- Flatpak: `.flatpak` bundle.

Manual workflow runs can build and upload artifacts for testing. The release job creates a normal GitHub release by default. To publish an existing tag, run the workflow on `main` with `release_tag` set to the tag and choose `release` or `prerelease` as the `release_type`. The release job checks out the repository before using GitHub CLI. If the tag already has a release of the other type, delete that release or choose another tag.

Official AUR, nixpkgs, and Flathub submissions are separate maintainer actions. The CI builds and publishes packages to GitHub Releases; it does not submit changes to those upstream repositories.

The Flatpak manifest requests host filesystem access so the application can locate and modify the War Thunder `UserSkins` folder. Flathub review may require a permission rationale.

## Package recipes

- `rpm/wt-tarmac.spec` and `rpm/build.sh`: RPM spec file and Fedora build environment;
- `arch/PKGBUILD`: Arch Linux package recipe;
- `nix/default.nix`: NixOS package expression using `Cargo.lock` for dependency vendoring;
- `flatpak/io.github.pixtolero.wt_tarmac.yml`: Flatpak manifest;
- `desktop/` and `icons/`: desktop integration files shared by the packages.

## Regenerate Flatpak Cargo sources

The `flatpak/cargo-sources.json` file is generated from `Cargo.lock` with the official Flatpak Cargo generator. Regenerate and commit it whenever dependencies change:

```bash
curl -fsSL https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py -o /tmp/flatpak-cargo-generator.py
uv run --with 'aiohttp>=3.9.5,<4' --with 'tomlkit>=0.13.3,<1' \
  python /tmp/flatpak-cargo-generator.py Cargo.lock \
  -o packaging/flatpak/cargo-sources.json
```
