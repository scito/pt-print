#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Linux packages (FR-INS-05, Q-125): tarball, .deb and SRPM/RPM into dist/.
# Usage: scripts/package-linux.sh tarball|deb|srpm|rpm
#   tarball  pt-print-<name>-linux-<arch>.tar.gz from target/release/pt-print
#   deb      pt-print_<version>_<arch>.deb with cargo-deb from target/release/pt-print
#   srpm     pt-print-<version>-1.src.rpm (source archive of HEAD + vendored crates; needs rpmbuild)
#   rpm      srpm, then the binary RPM from it (as COPR does; needs the BuildRequires of the spec)
# <name> is $GITHUB_REF_NAME in the release workflow, otherwise v<version of Cargo.toml>.
# tarball and deb expect `cargo build --release --locked -p pt-print` before.
set -euo pipefail

cd "$(dirname "$0")/.."
version=$(sed -n '/^\[workspace\.package\]/,/^\[/ s/^version = "\(.*\)"/\1/p' Cargo.toml)
name=${GITHUB_REF_NAME:-v$version}
name=${name//\//-} # branch names may contain "/"
arch=$(uname -m)
dist=$PWD/dist
binary=target/release/pt-print

usage() { sed -n '3,9p' "$0" | sed 's/^# \{0,1\}//'; }
die() { echo "error: $*" >&2; exit 1; }
need_binary() { [ -x "$binary" ] || die "$binary missing: cargo build --release --locked -p pt-print"; }

tarball() {
    need_binary
    local dir="pt-print-$name-linux-$arch" work
    work=$(mktemp -d)
    trap 'rm -rf "$work"' RETURN
    mkdir -p "$work/$dir/licenses" "$work/$dir/completions" "$dist"
    install -m755 "$binary" "$work/$dir/pt-print"
    install -m644 man/pt-print.1 udev/20-usb-pt-print-permissions.rules docs/config.example.toml \
        README.md CHANGELOG.md "$work/$dir/"
    install -m644 packaging/completions/pt-print.bash packaging/completions/_pt-print \
        packaging/completions/pt-print.fish "$work/$dir/completions/"
    install -m644 LICENSE "$work/$dir/licenses/LICENSE-pt-print.txt"
    # the embedded fonts (FR-PLT-03, FR-TEX-03)
    install -m644 tests/fonts/LICENSE-Roboto.txt tests/fonts/LICENSE-RobotoMono.txt \
        tests/fonts/LICENSE-NotoSymbols.txt tests/fonts/LICENSE-NotoEmoji.txt \
        tests/fonts/LICENSE-KaTeX.txt LICENSES/Unicode-3.0.txt "$work/$dir/licenses/"
    tar -C "$work" --owner=0 --group=0 --sort=name -czf "$dist/$dir.tar.gz" "$dir"
    echo "$dist/$dir.tar.gz"
}

deb() {
    need_binary
    command -v cargo-deb >/dev/null || die "cargo-deb missing: cargo install --locked cargo-deb"
    mkdir -p "$dist"
    cargo deb -p pt-print --no-build --output "$dist/"
}

srpm() {
    command -v rpmbuild >/dev/null || die "rpmbuild missing: sudo dnf install rpm-build"
    local work
    work=$(mktemp -d)
    trap 'rm -rf "$work"' RETURN
    mkdir -p "$dist"
    git archive --format=tar.gz --prefix="pt-print-$version/" -o "$work/pt-print-$version.tar.gz" HEAD
    # the crates for the offline build in COPR, as directory vendor/ of the source tree
    cargo vendor --locked --versioned-dirs --quiet "$work/vendor" >/dev/null
    tar -C "$work" --owner=0 --group=0 --sort=name -czf "$work/pt-print-$version-vendor.tar.gz" vendor
    rpmbuild -bs --define "_sourcedir $work" --define "_srcrpmdir $dist" packaging/rpm/pt-print.spec
}

rpm() {
    srpm
    local work
    work=$(mktemp -d)
    trap 'rm -rf "$work"' RETURN
    rpmbuild --rebuild --define "_topdir $work" --define "_rpmdir $dist" \
        "$dist"/pt-print-"$version"-*.src.rpm
}

case "${1:-}" in
    tarball | deb | srpm | rpm) "$1" ;;
    -h | --help) usage ;;
    *) usage >&2; exit 64 ;;
esac
