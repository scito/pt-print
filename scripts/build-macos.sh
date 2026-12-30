#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# macOS: update the dependencies, run the checks and build the release binary; optionally
# install it. Written for the bash 3.2 and BSD tools that come with macOS.
#
# Usage: scripts/build-macos.sh [--no-update] [--no-test] [--install [PREFIX]]

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/build-macos.sh [OPTION...]

Updates the dependencies in Cargo.lock (cargo update, semver-compatible) and their versions in
docs/dependencies.md, runs fmt, clippy and the tests, and builds target/release/pt-print for this Mac.

Options:
  --no-update        keep Cargo.lock and docs/dependencies.md as they are
  --no-test          skip fmt, clippy and tests
  --install [PREFIX] install PREFIX/bin/pt-print and PREFIX/share/man/man1/pt-print.1
                     (default PREFIX: the Homebrew prefix, else /usr/local; sudo if needed)
  -h, --help         show this help
EOF
}

if [ "$(uname -s)" != Darwin ]; then
    echo "This script is for macOS; on Linux use scripts/build.sh." >&2
    exit 1
fi

update=1 test=1 install= prefix=
while [ $# -gt 0 ]; do
    case "$1" in
        --no-update) update= ;;
        --no-test) test= ;;
        --install)
            install=1
            if [ $# -gt 1 ] && [ "${2#-}" = "$2" ]; then prefix=$2; shift; fi
            ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
    shift
done

cd "$(dirname "$0")/.."

step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }

if [ -n "$update" ]; then
    step "Updating dependencies (scripts/deps.sh)"
    scripts/deps.sh update --no-check
fi

if [ -n "$test" ]; then
    step "Checks"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace
    cargo test --workspace --all-features
    if cargo deny --version >/dev/null 2>&1; then
        cargo deny check
    fi
fi

step "Building macOS release"
cargo build --release --locked -p pt-print

if [ -n "$install" ]; then
    if [ -z "$prefix" ]; then
        prefix=$(brew --prefix 2>/dev/null || echo /usr/local)
    fi
    step "Installing to $prefix"
    sudo=
    if ! mkdir -p "$prefix/bin" "$prefix/share/man/man1" 2>/dev/null || [ ! -w "$prefix/bin" ]; then
        sudo=sudo
        sudo mkdir -p "$prefix/bin" "$prefix/share/man/man1"
    fi
    $sudo install -m 755 target/release/pt-print "$prefix/bin/pt-print"
    $sudo install -m 644 man/macos/pt-print.1 "$prefix/share/man/man1/pt-print.1"
    echo "Shell completion: see README 'Shell completion'."
fi

step "Done"
ls -l target/release/pt-print
target/release/pt-print --version
