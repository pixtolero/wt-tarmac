#!/usr/bin/env bash
set -euo pipefail

version=${1:?version argument is required}
nix-channel --update nixpkgs
rm -f /work/result
nix-build /work/packaging/nix/default.nix --argstr version "$version" --out-link /work/result
store_path=$(readlink -f /work/result)
nix-store --export $(nix-store --query --requisites "$store_path") > "/work/wt-tarmac-${version}-x86_64-linux.nar"
