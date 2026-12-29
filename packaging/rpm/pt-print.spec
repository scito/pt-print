# SPDX-License-Identifier: GPL-3.0-only
# RPM for Fedora (FR-INS-05, Q-125): built in COPR from the SRPM of the release workflow
# (scripts/package-linux.sh srpm). Source1 holds the vendored crates: COPR builds without network.
# Version follows Cargo.toml (scripts/release.sh); a test checks it (FR-INS-05).

# no debuginfo subpackage: the binary carries no extra debug information worth shipping
%global debug_package %{nil}

Name:           pt-print
Version:        0.4.0
Release:        1%{?dist}
Summary:        Print labels on Brother P-Touch printers via USB, Bluetooth or lp

# pt-print: GPL-3.0-only; embedded fonts: Roboto, Roboto Mono, the Noto
# fonts and the KaTeX fonts (OFL-1.1), names of the symbols (Unicode-3.0);
# the statically linked crates are under GPL-3.0-compatible licenses (NFR-11, SBOM of the release)
License:        GPL-3.0-only AND OFL-1.1 AND Unicode-3.0
URL:            https://github.com/scito/pt-print
Source0:        pt-print-%{version}.tar.gz
Source1:        pt-print-%{version}-vendor.tar.gz

ExclusiveArch:  x86_64 aarch64
# the minimum version is rust-version in Cargo.toml, the Rust of Fedora 45 (NFR-03)
BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  systemd-rpm-macros

Recommends:     bluez
Recommends:     cups-client
Recommends:     xdg-utils

%description
pt-print prints labels on Brother P-Touch printers via USB, Bluetooth (RFCOMM)
or lp (CUPS), or writes them as PNG. Text (multi-line, Markdown), images,
marks and QR codes; the command line of ptouch-print is kept. Includes the
udev rule that gives the user at the local seat access to the printer.

%prep
%autosetup -n pt-print-%{version} -a 1
mkdir -p .cargo
cat > .cargo/config.toml <<'CONFIG'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CONFIG

%build
%{?build_rustflags:export RUSTFLAGS="%{build_rustflags}"}
cargo build --release --locked --offline -p pt-print --target-dir target

%install
install -Dm755 target/release/pt-print %{buildroot}%{_bindir}/pt-print
install -Dm644 man/pt-print.1 %{buildroot}%{_mandir}/man1/pt-print.1
install -Dm644 udev/20-usb-pt-print-permissions.rules \
    %{buildroot}%{_udevrulesdir}/20-usb-pt-print-permissions.rules
install -Dm644 packaging/completions/pt-print.bash %{buildroot}%{bash_completions_dir}/pt-print
install -Dm644 packaging/completions/_pt-print %{buildroot}%{zsh_completions_dir}/_pt-print
install -Dm644 packaging/completions/pt-print.fish %{buildroot}%{fish_completions_dir}/pt-print.fish

%post
%udev_rules_update

%postun
%udev_rules_update

%files
%license LICENSE tests/fonts/LICENSE-Roboto.txt tests/fonts/LICENSE-RobotoMono.txt tests/fonts/LICENSE-NotoSymbols.txt tests/fonts/LICENSE-NotoEmoji.txt LICENSES/Unicode-3.0.txt tests/fonts/LICENSE-KaTeX.txt
%doc README.md CHANGELOG.md docs/config.example.toml
%{_bindir}/pt-print
%{_mandir}/man1/pt-print.1*
%{bash_completions_dir}/pt-print
%{zsh_completions_dir}/_pt-print
%{fish_completions_dir}/pt-print.fish
%{_udevrulesdir}/20-usb-pt-print-permissions.rules
