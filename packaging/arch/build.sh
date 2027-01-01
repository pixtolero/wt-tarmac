#!/usr/bin/env bash
set -euo pipefail

pacman -Syu --noconfirm base-devel pacman-contrib rust pkgconf gtk4 libadwaita curl
if ! id builder &>/dev/null; then
  useradd -m builder
fi
chown -R builder:builder /work
su builder -s /bin/bash -c 'cd /work/packaging/arch && updpkgsums && makepkg -f --clean --noconfirm'
