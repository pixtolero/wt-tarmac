#!/usr/bin/env bash
set -euo pipefail

version=${1:?version argument is required}
dnf install -y rust cargo pkgconf gtk4-devel libadwaita-devel rpm-build git
git config --global --add safe.directory /work
mkdir -p /work/rpmbuild/BUILD /work/rpmbuild/RPMS /work/rpmbuild/SOURCES /work/rpmbuild/SPECS
cd /work
git archive --format=tar.gz --prefix="wt-tarmac-$version/" -o "rpmbuild/SOURCES/wt-tarmac-$version.tar.gz" HEAD
cp packaging/rpm/wt-tarmac.spec rpmbuild/SPECS/
rpmbuild --define "_topdir /work/rpmbuild" --define "pkgversion $version" -bb rpmbuild/SPECS/wt-tarmac.spec
