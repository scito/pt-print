#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Update the dependencies, run the checks and build the release binaries for Linux and Windows
# (x86_64, cross-built with MinGW) on Linux; optionally install the Linux build.
# Windows natively: scripts/build-windows.ps1; macOS: scripts/build-macos.sh.
#
# Usage: scripts/build.sh [--no-update] [--no-test] [--no-windows] [--install | --install-user]

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/build.sh [OPTION...]

Updates the dependencies in Cargo.lock (cargo update, semver-compatible), runs fmt, clippy,
tests and cargo deny, and builds the release binaries:
  target/release/pt-print                               Linux
  target/x86_64-pc-windows-gnu/release/pt-print.exe     Windows x86_64 (MinGW cross build)

Options:
  --no-update     keep Cargo.lock as it is
  --no-test       skip fmt, clippy, tests and cargo deny
  --no-windows    skip the Windows build
  --install       install system-wide with sudo: /usr/bin/pt-print, man page, udev rule
  --install-user  install for the current user: ~/.local/bin/pt-print and the man page
  -h, --help      show this help
EOF
}

update=1 test=1 windows=1 install=
while [ $# -gt 0 ]; do
    case "$1" in
        --no-update) update= ;;
        --no-test) test= ;;
        --no-windows) windows= ;;
        --install) install=system ;;
        --install-user) install=user ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
    shift
done

cd "$(dirname "$0")/.."

step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }

windows_target=x86_64-pc-windows-gnu
windows_available() {
    [ -d "$(rustc --print target-libdir --target "$windows_target" 2>/dev/null)" ] &&
        command -v x86_64-w64-mingw32-gcc >/dev/null
}
if [ -n "$windows" ] && ! windows_available; then
    warn "Windows target not installed, skipping the Windows build" \
        "(sudo dnf install rust-std-static-x86_64-pc-windows-gnu mingw64-gcc mingw64-winpthreads-static," \
        "or rustup target add $windows_target)"
    windows=
fi

if [ -n "$update" ]; then
    step "Updating dependencies (cargo update)"
    # Resolver 3 picks only versions whose rust-version fits the MSRV (NFR-03).
    cargo update
    git --no-pager diff --stat -- Cargo.lock || true
fi

if [ -n "$test" ]; then
    step "Checks"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    if [ -n "$windows" ]; then
        cargo clippy --workspace --all-targets --all-features --target "$windows_target" -- -D warnings
    fi
    cargo test --workspace
    cargo test --workspace --all-features
    if cargo deny --version >/dev/null 2>&1; then
        cargo deny check
    else
        warn "cargo-deny not installed, skipping license/advisory check (cargo install --locked cargo-deny)"
    fi
fi

step "Building Linux release"
cargo build --release --locked -p pt-print
scripts/check-runtime-deps.sh target/release/pt-print

if [ -n "$windows" ]; then
    step "Building Windows release ($windows_target)"
    cargo build --release --locked --target "$windows_target" -p pt-print
    if command -v x86_64-w64-mingw32-strip >/dev/null; then
        x86_64-w64-mingw32-strip "target/$windows_target/release/pt-print.exe"
    fi
fi

case "$install" in
    system)
        step "Installing system-wide"
        sudo install -Dm755 target/release/pt-print /usr/bin/pt-print
        sudo install -Dm644 man/pt-print.1 /usr/share/man/man1/pt-print.1
        sudo install -Dm644 udev/20-usb-pt-print-permissions.rules \
            /etc/udev/rules.d/20-usb-pt-print-permissions.rules
        sudo udevadm control --reload-rules
        sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
        ;;
    user)
        step "Installing for $USER"
        install -Dm755 target/release/pt-print "$HOME/.local/bin/pt-print"
        install -Dm644 man/pt-print.1 "$HOME/.local/share/man/man1/pt-print.1"
        echo "The udev rule needs root, see README 'USB access'."
        ;;
esac

step "Done"
ls -l target/release/pt-print
[ -z "$windows" ] || ls -l "target/$windows_target/release/pt-print.exe"
target/release/pt-print --version
