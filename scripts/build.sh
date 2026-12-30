#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Update the dependencies, run the checks and build the release binaries for Linux and Windows
# (x86_64, cross-built with MinGW) on Linux; optionally install the Linux build.
# Windows natively: scripts/build-windows.ps1; macOS: scripts/build-macos.sh.
#
# Usage: scripts/build.sh [--no-update] [--no-test] [--no-windows] [--install | --install-user]
#        scripts/build.sh --outdated | --upgrade [CRATE...] | --clean | --clean-dev

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/build.sh [OPTION...]

Updates the dependencies in Cargo.lock (cargo update, semver-compatible) and their versions in
docs/dependencies.md, runs fmt, clippy, tests and the other checks of scripts/check.sh, and
builds the release binaries:
  target/release/pt-print                               Linux
  target/x86_64-pc-windows-gnu/release/pt-print.exe     Windows x86_64 (MinGW cross build)

Options:
  --no-update     keep Cargo.lock and docs/dependencies.md as they are
  --no-test       skip scripts/check.sh (fmt, clippy, tests, cargo deny, ...)
  --no-windows    skip the Windows build
  --install       install system-wide with sudo: /usr/bin/pt-print, man page, udev rule,
                  shell completion
  --install-user  install for the current user: ~/.local/bin/pt-print, man page,
                  completion for Bash and Fish
  --outdated      only show outdated dependencies and the MSRV (scripts/deps.sh status)
  --upgrade [CRATE...]
                  only upgrade to new major versions on a new branch (scripts/deps.sh upgrade,
                  also with its options, e.g. --no-commit)
  --clean         only delete all build output in target/ (cargo clean)
  --clean-dev     only delete the debug build in target/debug (cargo clean --profile dev)
  -h, --help      show this help
EOF
}

cd "$(dirname "$0")/.."

update=1 test=1 windows=1 install=
while [ $# -gt 0 ]; do
    case "$1" in
        --no-update) update= ;;
        --no-test) test= ;;
        --no-windows) windows= ;;
        --install) install=system ;;
        --install-user) install=user ;;
        --outdated) exec scripts/deps.sh status ;;
        --upgrade) shift; exec scripts/deps.sh upgrade "$@" ;;
        --clean) exec cargo clean ;;
        --clean-dev) exec cargo clean --profile dev ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
    shift
done

current_step=start built=
step() {
    current_step=$*
    printf '\n\033[1m==> %s\033[0m\n' "$*"
}
# last line of the output: a failure must not get lost in the output of cargo
banner() {
    local status=$? note=
    if [ "$status" -eq 0 ]; then
        printf '\n\033[1;97;42m ✓ BUILD OK \033[0m\n'
    else
        [ -n "$built" ] || note=' (release build not finished)'
        printf '\n\033[1;97;41m ✗ BUILD FAILED: %s \033[0m%s\n' "$current_step" "$note"
    fi
}
trap banner EXIT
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
    step "Updating dependencies (scripts/deps.sh)"
    # Resolver 3 picks only versions whose rust-version fits the MSRV (NFR-03).
    scripts/deps.sh update --no-check
fi

if [ -n "$test" ]; then
    step "Checks (scripts/check.sh)"
    if [ -n "$windows" ]; then scripts/check.sh; else scripts/check.sh --no-windows; fi
fi

step "Building Linux release"
cargo build --release --locked -p pt-print
scripts/check-runtime-deps.sh target/release/pt-print

if [ -n "$windows" ]; then
    step "Building Windows release ($windows_target)"
    cargo build --release --locked --target "$windows_target" -p pt-print
fi
built=1

case "$install" in
    system)
        step "Installing system-wide"
        sudo install -Dm755 target/release/pt-print /usr/bin/pt-print
        sudo install -Dm644 man/pt-print.1 /usr/share/man/man1/pt-print.1
        sudo install -Dm644 packaging/completions/pt-print.bash \
            /usr/share/bash-completion/completions/pt-print
        sudo install -Dm644 packaging/completions/_pt-print /usr/share/zsh/site-functions/_pt-print
        sudo install -Dm644 packaging/completions/pt-print.fish \
            /usr/share/fish/vendor_completions.d/pt-print.fish
        sudo install -Dm644 udev/20-usb-pt-print-permissions.rules \
            /etc/udev/rules.d/20-usb-pt-print-permissions.rules
        sudo udevadm control --reload-rules
        sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
        ;;
    user)
        step "Installing for $USER"
        install -Dm755 target/release/pt-print "$HOME/.local/bin/pt-print"
        install -Dm644 man/pt-print.1 "$HOME/.local/share/man/man1/pt-print.1"
        install -Dm644 packaging/completions/pt-print.bash \
            "$HOME/.local/share/bash-completion/completions/pt-print"
        install -Dm644 packaging/completions/pt-print.fish \
            "$HOME/.local/share/fish/vendor_completions.d/pt-print.fish"
        echo "Zsh completion: see README 'Shell completion'."
        echo "The udev rule needs root, see README 'USB access'."
        ;;
esac

step "Done"
ls -l target/release/pt-print
[ -z "$windows" ] || ls -l "target/$windows_target/release/pt-print.exe"
target/release/pt-print --version
