#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Keep the dependencies up to date (NFR-11) and the MSRV at the Rust version of Fedora 45 (NFR-03).
#
# Usage: scripts/deps.sh status | update | upgrade [CRATE...] | msrv [--set]

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/deps.sh COMMAND

Commands:
  status            overview, changes nothing:
                    - MSRV (rust-version) against the Rust version of Fedora 45
                    - compatible updates (cargo update --dry-run)
                    - new major versions (cargo upgrade --dry-run, needs cargo-edit)
                    - docs/dependencies.md against Cargo.lock
  update            cargo update (compatible versions), versions in docs/dependencies.md,
                    scripts/check.sh
  upgrade [CRATE...]
                    new major versions of all or the given direct dependencies in Cargo.toml
                    (cargo upgrade --incompatible, needs cargo-edit), on a new branch
                    deps/upgrade-<date> (--no-branch: on the current one); then as update.
                    Nothing is committed. Review every new major version per NFR-11.
  msrv [--set]      compare rust-version with the Rust of Fedora 45; --set raises it
  -h, --help        show this help

Tools: cargo-edit (cargo install --locked cargo-edit) for "upgrade" and the major versions in
"status"; curl or dnf for the Fedora Rust version.
EOF
}

FEDORA_RELEASE=45 # FR-INS-04, NFR-03; also read by scripts/copr-chroots.sh

cd "$(dirname "$0")/.."

step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }
die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }

have_cargo_edit() { cargo upgrade --version >/dev/null 2>&1; }

# rust-version of [workspace.package]
msrv() { sed -n '/^\[workspace\.package\]/,/^\[/ s/^rust-version = "\(.*\)"/\1/p' Cargo.toml; }

# Rust version of Fedora $FEDORA_RELEASE incl. stable updates (not updates-testing): the newest
# stable update in Bodhi, Fedora's update system; else dnf on a Fedora $FEDORA_RELEASE host
fedora_rust() {
    local version=
    if command -v curl >/dev/null; then
        version=$(curl -fsS -m 30 -A "pt-print-deps-script" \
            "https://bodhi.fedoraproject.org/updates/?packages=rust&releases=F$FEDORA_RELEASE&status=stable&rows_per_page=1" \
            2>/dev/null | grep -o '"nvr": *"rust-[0-9][^"]*"' | head -n 1 |
            sed 's/.*"rust-\([0-9.]*\)-.*/\1/') || true
    fi
    if [ -z "$version" ] && command -v dnf >/dev/null &&
        [ "$(rpm -E %fedora 2>/dev/null)" = "$FEDORA_RELEASE" ]; then
        version=$(dnf repoquery -q --latest-limit 1 --qf '%{version}\n' rust 2>/dev/null |
            tail -n 1) || true
    fi
    echo "$version"
}

# major.minor of a version; version comparison with sort -V
minor_of() { echo "$1" | cut -d. -f1-2; }
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]; }

cmd_msrv() {
    local current fedora target
    current=$(msrv)
    fedora=$(fedora_rust)
    if [ -z "$fedora" ]; then
        warn "Rust version of Fedora $FEDORA_RELEASE unknown (no network, no dnf)"
        echo "MSRV $current"
        return 0
    fi
    target=$(minor_of "$fedora")
    if newer "$target" "$current"; then
        echo "MSRV $current, Fedora $FEDORA_RELEASE ships Rust $fedora: raise to $target"
        if [ "${1:-}" = --set ]; then
            sed -i.bak "/^\[workspace\.package\]/,/^\[/ s/^rust-version = \".*\"/rust-version = \"$target\"/" Cargo.toml
            rm -f Cargo.toml.bak
            [ "$(msrv)" = "$target" ] || die "could not set rust-version"
            echo "rust-version = \"$target\" set; the CI job MSRV reads it from Cargo.toml."
            echo "Commit: git commit -am 'chore: raise MSRV to $target (Rust of Fedora $FEDORA_RELEASE)'"
        else
            echo "Run: scripts/deps.sh msrv --set"
        fi
    elif newer "$current" "$target"; then
        warn "MSRV $current is newer than the Rust of Fedora $FEDORA_RELEASE ($fedora): building with dnf's Rust fails (FR-INS-04)"
        return 1
    else
        echo "MSRV $current = Rust of Fedora $FEDORA_RELEASE ($fedora)"
    fi
}

docs_check() {
    cargo test -q -p architecture-tests --test dependencies 2>&1 | grep -E '^- |test result' || true
}

docs_sync() {
    step "Versions in docs/dependencies.md"
    UPDATE_GOLDEN=1 cargo test -q -p architecture-tests --test dependencies 2>&1 |
        grep -E '^- |test result' || true
}

cmd_status() {
    step "MSRV (NFR-03)"
    cmd_msrv || true
    step "Compatible updates (cargo update --dry-run)"
    cargo update --dry-run --verbose 2>&1 | grep -E 'Updating|Adding|Removing|Unchanged|Locking' || true
    step "New major versions"
    if have_cargo_edit; then
        cargo upgrade --dry-run --incompatible allow --compatible ignore 2>&1 |
            grep -vE '^\s*(Checking|Updating|Locking|warning: aborting)' || true
    elif cargo outdated --version >/dev/null 2>&1; then
        cargo outdated --workspace --root-deps-only 2>&1 | grep -v '^$' || true
    else
        warn "install cargo-edit to list them (cargo install --locked cargo-edit)"
    fi
    step "docs/dependencies.md against Cargo.lock"
    docs_check
}

finish() {
    docs_sync
    step "Checks (scripts/check.sh)"
    scripts/check.sh || warn "checks failed: fix them before committing"
    step "Changes"
    git --no-pager diff --stat
    echo
    echo "Major versions and new crates: review per NFR-11 (docs/dependencies.md, ADR if needed)."
}

cmd_update() {
    step "cargo update"
    cargo update
    finish
}

cmd_upgrade() {
    local branch=1 crates=()
    for arg in "$@"; do
        case "$arg" in
            --no-branch) branch= ;;
            -*) die "unknown option: $arg" ;;
            *) crates+=(--package "$arg") ;;
        esac
    done
    have_cargo_edit || die "cargo-edit missing: cargo install --locked cargo-edit"
    [ -z "$(git status --porcelain)" ] || die "working tree not clean: commit or stash first"
    if [ -n "$branch" ]; then
        local name
        name="deps/upgrade-$(date +%Y-%m-%d)"
        step "Branch $name"
        git switch -c "$name"
    fi
    step "cargo upgrade --incompatible ${crates[*]:-}"
    # only requirements in Cargo.toml that exclude the newest version; versions that would
    # exceed the MSRV are not chosen (cargo-edit honours rust-version)
    cargo upgrade --incompatible allow --compatible ignore ${crates[@]+"${crates[@]}"}
    cargo update
    finish
}

case "${1:-}" in
    status) cmd_status ;;
    update) cmd_update ;;
    upgrade) shift; cmd_upgrade "$@" ;;
    msrv) shift; cmd_msrv "$@" ;;
    -h | --help | "") usage ;;
    *) die "unknown command: $1 (scripts/deps.sh --help)" ;;
esac
