#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Keep the dependencies up to date (NFR-11) and the MSRV at the Rust version of Fedora 45 (NFR-03).
#
# Usage: scripts/deps.sh status | update [--no-commit | --no-check]
#        | upgrade [--no-branch] [--no-commit] [CRATE...] | msrv [--set]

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
                    - embedded fonts (tests/fonts/README.md) against their newest releases
  update            cargo update (compatible versions), versions in docs/dependencies.md,
                    scripts/check.sh; then the question whether to commit Cargo.lock and
                    docs/dependencies.md (other changes are left alone)
  upgrade [CRATE...]
                    new major versions of all or the given direct dependencies in Cargo.toml
                    (cargo upgrade --incompatible, needs cargo-edit), on a new branch
                    deps/upgrade-<date> (--no-branch: on the current one); then as update.
                    The question covers all changes. Review every new major version per NFR-11.
  msrv [--set]      compare rust-version with the Rust of Fedora 45; --set raises it
  -h, --help        show this help

Options of "update" and "upgrade":
  --no-commit       do not ask whether to commit, and do not commit
  --no-check        only "update": without scripts/check.sh, and so without the question whether
                    to commit; for "--update" of the build scripts, which run the checks and
                    commit themselves
The question [Yn] comes only if the checks passed and something changed; without a terminal it is
not asked and nothing is committed. Nothing is ever pushed.

Tools: cargo-edit (cargo install --locked cargo-edit) for "upgrade" and the major versions in
"status"; curl or dnf for the Fedora Rust version; curl for the version of Noto Emoji.
EOF
}

FEDORA_RELEASE=45 # FR-INS-04, NFR-03; also read by scripts/copr-chroots.sh

cd "$(dirname "$0")/.."
. scripts/deps-common.sh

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

# The embedded fonts with version tags: name in tests/fonts/README.md|GitHub repository|tag prefix.
# The KaTeX fonts are a crate; Noto Emoji: noto_emoji_status
FONTS='Roboto|googlefonts/roboto-3-classic|v
Roboto Mono|googlefonts/RobotoMono|v
Noto Sans Symbols 2|notofonts/symbols|NotoSansSymbols2-v
Noto Sans Math|notofonts/math|NotoSansMath-v
Noto Sans Symbols|notofonts/symbols|NotoSansSymbols-v'

# embedded version of the font NAME: the first "| NAME <version>" in the table of the README
font_version() { sed -n "s/.*| $1 \([0-9][0-9]*\.[0-9][0-9]*\)[ ,].*/\1/p" tests/fonts/README.md | head -n 1; }

# without network a warning after 20 s at the latest; git must not ask for a password
font_status() {
    local name=$1 repository=$2 prefix=$3 current newest
    current=$(font_version "$name")
    newest=$(GIT_TERMINAL_PROMPT=0 git -c http.lowSpeedLimit=1 -c http.lowSpeedTime=20 \
        ls-remote --tags --refs "https://github.com/$repository" "refs/tags/$prefix*" 2>/dev/null |
        sed "s|.*refs/tags/$prefix||" | grep -E '^[0-9]+(\.[0-9]+)+$' | sort -V | tail -n 1) || true
    if [ -z "$current" ]; then
        warn "$name: no version in tests/fonts/README.md"
    elif [ -z "$newest" ]; then
        warn "$name $current: newest version unknown (no network?)"
    elif newer "$newest" "$current"; then
        echo "$name $current -> $newest: https://github.com/$repository/releases"
    else
        echo "$name $current is up to date"
    fi
}

# Google Fonts has no version tags: compares the Git hash of the file
noto_emoji_status() {
    local current newest
    current=$(git hash-object tests/fonts/NotoEmoji.ttf)
    newest=$(curl -fsS -m 20 -A "pt-print-deps-script" \
        "https://api.github.com/repos/google/fonts/contents/ofl/notoemoji" 2>/dev/null |
        tr -d ' \n' | grep -o '"name":"NotoEmoji\[wght\]\.ttf"[^}]*' |
        sed -n 's/.*"sha":"\([0-9a-f]*\)".*/\1/p') || true
    if [ -z "$newest" ]; then
        warn "Noto Emoji $(font_version "Noto Emoji"): newest version unknown (no network?)"
    elif [ "$newest" != "$current" ]; then
        echo "Noto Emoji $(font_version "Noto Emoji") -> new file: https://github.com/google/fonts/tree/main/ofl/notoemoji"
    else
        echo "Noto Emoji $(font_version "Noto Emoji") is up to date"
    fi
}

# all at the same time, every line is written at once
fonts_check() {
    local name repository prefix
    while IFS='|' read -r name repository prefix; do
        font_status "$name" "$repository" "$prefix" &
    done <<<"$FONTS"
    noto_emoji_status &
    wait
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
    step "Embedded fonts (update: tests/fonts/README.md)"
    fonts_check
}

# finish COMMIT MESSAGE [FILE...]: docs, checks, and the question whether to commit the FILEs
# (default: all tracked files); no question if COMMIT is empty
finish() {
    local commit=$1 message=$2 checks=1
    shift 2
    docs_sync
    step "Checks (scripts/check.sh)"
    scripts/check.sh || checks=
    step "Changes"
    git --no-pager diff --stat
    echo
    echo "Major versions and new crates: review per NFR-11 (docs/dependencies.md, ADR if needed)."
    if [ -z "$checks" ]; then
        warn "checks failed: fix them before committing"
    elif [ -n "$commit" ]; then
        ask_commit "$message" "$@"
    fi
}

# only with a terminal: a script or CI run must neither hang nor commit by accident
ask_commit() {
    local message=$1 answer
    shift
    [ -t 0 ] || return 0
    if git diff --quiet HEAD -- "$@"; then
        echo "Nothing to commit."
        return 0
    fi
    while true; do
        printf '\n'
        # end of input (Ctrl-D) is no answer: do not commit
        read -r -p "Commit ${*:-all changes} on $(git branch --show-current) as \"$message\"? [Yn] " answer ||
            answer=n
        case "$answer" in
            "" | [Yy] | [Yy][Ee][Ss])
                if [ $# -gt 0 ]; then
                    git commit -m "$message" -- "$@"
                else
                    git commit -a -m "$message"
                fi || die "commit failed; the changes are kept"
                break
                ;;
            [Nn] | [Nn][Oo]) echo "Not committed."; break ;;
            *) echo "Please answer y or n." >&2 ;;
        esac
    done
}

cmd_update() {
    local commit=1 check=1 files=("${DEPS_FILES[@]}")
    for arg in "$@"; do
        case "$arg" in
            --no-commit) commit= ;;
            --no-check) check= commit= ;;
            *) die "unknown argument: $arg" ;;
        esac
    done
    if [ -n "$commit" ] && [ -n "$(git status --porcelain -- "${files[@]}")" ]; then
        warn "${files[*]}: already changed before the update, so there will be no question whether to commit"
        commit=
    fi
    step "cargo update"
    cargo update
    if [ -z "$check" ]; then
        docs_sync
        git --no-pager diff --stat -- "${files[@]}"
        return 0
    fi
    finish "$commit" "$DEPS_MESSAGE" "${files[@]}"
}

cmd_upgrade() {
    local branch=1 commit=1 names= crates=()
    for arg in "$@"; do
        case "$arg" in
            --no-branch) branch= ;;
            --no-commit) commit= ;;
            -*) die "unknown option: $arg" ;;
            *) crates+=(--package "$arg"); names+="${names:+, }$arg" ;;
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
    finish "$commit" "chore(deps): upgrade ${names:-major versions}"
}

case "${1:-}" in
    status) cmd_status ;;
    update) shift; cmd_update "$@" ;;
    upgrade) shift; cmd_upgrade "$@" ;;
    msrv) shift; cmd_msrv "$@" ;;
    -h | --help | "") usage ;;
    *) die "unknown command: $1 (scripts/deps.sh --help)" ;;
esac
