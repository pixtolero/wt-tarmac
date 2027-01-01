%global debug_package %{nil}
%global _build_id_links none

Name:           wt-tarmac
Version:        %{pkgversion}
Release:        1%{?dist}
Summary:        War Thunder skin manager for Linux
License:        MIT
URL:            https://github.com/pixtolero/wt-tarmac
Source0:        wt-tarmac-%{version}.tar.gz
BuildRequires:  rust
BuildRequires:  cargo
BuildRequires:  pkgconf
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel
Requires:       gtk4
Requires:       libadwaita

%description
WT Tarmac is a GTK 4 and libadwaita skin manager for War Thunder on Linux.

%prep
%setup -q -n wt-tarmac-%{version}

%build
mkdir -p .cargo
cargo vendor --locked vendor > .cargo/config.toml
cargo build --offline --release --locked --package wt-tarmac

%install
rm -rf %{buildroot}
install -Dm755 target/release/wt-tarmac %{buildroot}%{_bindir}/wt-tarmac
install -Dm644 packaging/desktop/io.github.pixtolero.wt_tarmac.desktop %{buildroot}%{_datadir}/applications/io.github.pixtolero.wt_tarmac.desktop
install -Dm644 packaging/icons/io.github.pixtolero.wt_tarmac.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.pixtolero.wt_tarmac.svg

%files
%{_bindir}/wt-tarmac
%{_datadir}/applications/io.github.pixtolero.wt_tarmac.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.pixtolero.wt_tarmac.svg
%license LICENSE
%doc README.md CHANGELOG.md
