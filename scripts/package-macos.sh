#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# macOS package (FR-PLT-06, Q-161): pt-print-<name>-macos-<arch>.tar.gz in dist/ from
# target/release/pt-print. Not signed with a Developer ID and not notarized (Q-35).
# <name> is $GITHUB_REF_NAME in the release workflow, otherwise v<version of Cargo.toml>.
# Expects `cargo build --release --locked -p pt-print` before. Written for the bash 3.2 and BSD
# tools that come with macOS.
# Usage: scripts/package-macos.sh
set -euo pipefail

cd "$(dirname "$0")/.."
die() { echo "error: $*" >&2; exit 1; }
[ $# -eq 0 ] || die "usage: scripts/package-macos.sh"
[ "$(uname -s)" = Darwin ] || die "this script is for macOS; on Linux use scripts/package-linux.sh"
binary=target/release/pt-print
[ -x "$binary" ] || die "$binary missing: cargo build --release --locked -p pt-print"

version=$(sed -n '/^\[workspace\.package\]/,/^\[/ s/^version = "\(.*\)"/\1/p' Cargo.toml)
name=${GITHUB_REF_NAME:-v$version}
name=${name//\//-} # branch names may contain "/"
dir="pt-print-$name-macos-$(uname -m)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/$dir/licenses" "$work/$dir/completions" dist
install -m 755 "$binary" "$work/$dir/pt-print"
install -m 644 man/macos/pt-print.1 docs/config.example.toml README.md CHANGELOG.md "$work/$dir/"
install -m 644 packaging/completions/pt-print.bash packaging/completions/_pt-print \
    packaging/completions/pt-print.fish "$work/$dir/completions/"
install -m 644 LICENSE "$work/$dir/licenses/LICENSE-pt-print.txt"
# the embedded fonts (FR-PLT-03, FR-TEX-03)
install -m 644 tests/fonts/LICENSE-Roboto.txt tests/fonts/LICENSE-RobotoMono.txt \
    tests/fonts/LICENSE-NotoSymbols.txt tests/fonts/LICENSE-NotoEmoji.txt \
    tests/fonts/LICENSE-KaTeX.txt LICENSES/Unicode-3.0.txt "$work/$dir/licenses/"
# COPYFILE_DISABLE: no "._*" files with extended attributes
COPYFILE_DISABLE=1 tar -C "$work" --uid 0 --gid 0 --uname root --gname wheel \
    -czf "dist/$dir.tar.gz" "$dir"
echo "dist/$dir.tar.gz"
