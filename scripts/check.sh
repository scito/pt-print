#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Run the checks of the CI locally (ci.yml) before a push or a release: fmt, clippy (Linux, without
# default features, Windows if the MinGW target is installed), tests, rustdoc, requirement
# coverage, design rules, version of a source archive, runtime libraries of the release binary, Linux
# packages, cargo deny, reuse lint.
# Runs every check and prints a summary, which repeats the errors of the failed checks; the full
# output of every check is in target/check/. The exit code is 1 if one failed.
#
# Usage: scripts/check.sh [--quick] [--no-windows]

set -uo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/check.sh [OPTION...]

Runs the checks of the CI locally and prints a summary with the errors of the failed checks and
the commands to repeat them. The full output of every check is in target/check/.

Options:
  --quick       only fmt, clippy, the tests and the design rules
  --no-windows  skip clippy for the Windows target
  -h, --help    show this help

Optional tools (skipped with a warning if missing): cargo-deny (cargo install --locked
cargo-deny), reuse (pipx install reuse), MinGW target for the Windows clippy run
(sudo dnf install rust-std-static-x86_64-pc-windows-gnu mingw64-gcc).
EOF
}

quick= windows=1
while [ $# -gt 0 ]; do
    case "$1" in
        --quick) quick=1 ;;
        --no-windows) windows= ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
    shift
done

cd "$(dirname "$0")/.."

# as in CI: new or changed snapshots fail (NFR-14)
export INSTA_UPDATE=no

passed=() failed=() skipped=()
# of the failed checks, same index as in failed
failed_logs=() failed_commands=()

log_dir=target/check
rm -rf "$log_dir"
mkdir -p "$log_dir"

# the output goes through a pipe into the log: keep the colors of cargo on a terminal
cargo_color=${CARGO_TERM_COLOR:-auto}
[ ! -t 1 ] || [ "$cargo_color" != auto ] || cargo_color=always

check() {
    local name=$1 log color=()
    shift
    log=$log_dir/$(printf '%s' "$name" | tr -cs '[:alnum:]' '-' | sed 's/^-//; s/-$//').log
    [ "$1" != cargo ] || color=(env "CARGO_TERM_COLOR=$cargo_color")
    printf '\n\033[1m==> %s\033[0m\n' "$name"
    # pipefail: the exit code of the check, not of tee
    if "${color[@]}" "$@" 2>&1 | tee "$log"; then
        passed+=("$name")
    else
        printf '\033[31mFAILED:\033[0m %s\n' "$name" >&2
        failed+=("$name")
        failed_logs+=("$log")
        failed_commands+=("$(printf ' %q' "$@")")
    fi
}

max_details=60
# The lines of a log that explain the failure: the details of failed tests, else the blocks that
# start with "error", else the end of the log
failure_details() {
    local text details count
    text=$(sed $'s/\033\\[[0-9;]*m//g' "$1")
    # libtest prints "failures:" twice: first the output of the failed tests, then their names
    details=$(awk '
        /^failures:$/ { show = !seen; seen = 1; next }
        /^test result:/ { show = 0; seen = 0 }
        show' <<<"$text" | cat -s)
    [ -n "$details" ] ||
        details=$(awk '/^error/ { show = 1 } /^$/ { if (show) print; show = 0 } show' <<<"$text")
    [ -n "$details" ] || details=$(tail -n 30 <<<"$text")
    count=$(wc -l <<<"$details")
    head -n "$max_details" <<<"$details"
    [ "$count" -le "$max_details" ] || echo "... ($((count - max_details)) more lines in the log)"
}

skip() {
    printf '\n\033[33mskipped:\033[0m %s (%s)\n' "$1" "$2" >&2
    skipped+=("$1")
}

windows_target=x86_64-pc-windows-gnu
windows_available() {
    [ -d "$(rustc --print target-libdir --target "$windows_target" 2>/dev/null)" ] &&
        command -v x86_64-w64-mingw32-gcc >/dev/null
}

check "fmt" cargo fmt --all --check
check "clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings
check "clippy without default features" \
    cargo clippy --workspace --all-targets --no-default-features -- -D warnings
if [ -z "$windows" ]; then
    skip "clippy Windows" "--no-windows"
elif windows_available; then
    check "clippy Windows" cargo clippy --workspace --all-targets --all-features \
        --target "$windows_target" -- -D warnings
else
    skip "clippy Windows" "target $windows_target or mingw64-gcc not installed"
fi
# no second run without --all-features: on Linux it has the same test binaries and doc tests
# --no-fail-fast: show the failed tests of all test binaries, not only of the first one
check "tests" cargo test --workspace --all-features --no-fail-fast
# without --clippy, as in CI: the numbers of violations must not grow (Q-246)
check "design rules (NFR-10)" .claude/skills/code-health/scripts/health.py

if [ -z "$quick" ]; then
    check "rustdoc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
    check "requirement coverage (NFR-02)" scripts/fr-coverage.sh
    check "version of a source archive (NFR-03)" scripts/check-archive-version.sh
    check "release build" cargo build --release --locked --all-features -p pt-print
    check "runtime libraries (NFR-15)" scripts/check-runtime-deps.sh target/release/pt-print
    check "tarball (FR-INS-05)" scripts/package-linux.sh tarball
    if command -v cargo-deb >/dev/null; then
        check ".deb (FR-INS-05)" scripts/package-linux.sh deb
    else
        skip ".deb (FR-INS-05)" "cargo-deb not installed"
    fi
    if command -v rpmbuild >/dev/null; then
        check "RPM (FR-INS-05)" scripts/package-linux.sh rpm
    else
        skip "RPM (FR-INS-05)" "rpm-build not installed"
    fi
    if cargo deny --version >/dev/null 2>&1; then
        check "cargo deny" cargo deny check
    else
        skip "cargo deny" "cargo-deny not installed"
    fi
    if command -v reuse >/dev/null; then
        check "reuse lint" reuse lint
    else
        skip "reuse lint" "reuse not installed"
    fi
fi

printf '\n\033[1mSummary\033[0m: %d passed, %d failed, %d skipped\n' \
    "${#passed[@]}" "${#failed[@]}" "${#skipped[@]}"
for name in "${skipped[@]}"; do printf '  \033[33mskipped\033[0m  %s\n' "$name"; done
for i in "${!failed[@]}"; do
    printf '\n\033[1;31m── failed: %s ──\033[0m\n' "${failed[i]}"
    failure_details "${failed_logs[i]}"
    printf '\033[1mlog:\033[0m   %s\n' "${failed_logs[i]}"
    printf '\033[1mrerun:\033[0m%s\n' "${failed_commands[i]}"
done

if [ ${#failed[@]} -gt 0 ]; then
    names=$(printf ', %s' "${failed[@]}")
    printf '\n\033[1;97;41m ✗ CHECKS FAILED: %s \033[0m\n' "${names:2}"
    exit 1
fi
printf '\n\033[1;97;42m ✓ CHECKS PASSED \033[0m\n'
