# SPDX-License-Identifier: GPL-3.0-only
# shellcheck shell=bash
#
# Sourced by build.sh, build-macos.sh and deps.sh: update of the dependencies with a commit
# (NFR-11). Works with the bash 3.2 of macOS. build-windows.ps1 does the same in PowerShell.

DEPS_FILES=(Cargo.lock docs/dependencies.md)
DEPS_MESSAGE="chore(deps): update compatible versions"

# empty: no update; pending: updated, not committed because of deps_reason; committed; current
deps_state= deps_reason=
deps_changed_before=

update_deps() {
    [ -z "$(git status --porcelain -- "${DEPS_FILES[@]}")" ] || deps_changed_before=1
    deps_state=pending deps_reason="the update or the checks failed"
    # Resolver 3 picks only versions whose rust-version fits the MSRV (NFR-03).
    scripts/deps.sh update --no-check
}

# commit_deps CHECKED: after the checks and before the release build, so that its version is not
# "-dirty"; CHECKED is empty if the checks were skipped. Other changes are left alone.
commit_deps() {
    if git diff --quiet HEAD -- "${DEPS_FILES[@]}"; then
        deps_state=current
    elif [ -z "$1" ]; then
        deps_reason="the checks were skipped (--no-test)"
    elif [ -n "$deps_changed_before" ]; then
        deps_reason="${DEPS_FILES[*]}: already changed before the update"
    elif git commit -m "$DEPS_MESSAGE" -- "${DEPS_FILES[@]}"; then
        deps_state=committed
    else
        deps_reason="git commit failed"
    fi
}

# at the end of the output, also after a failure
deps_hint() {
    case "$deps_state" in
        committed)
            printf '\n\033[1;97;44m DEPENDENCIES UPDATED AND COMMITTED \033[0m %s\n' \
                "$(git --no-pager log -1 --format='%h %s' -- "${DEPS_FILES[@]}")"
            echo "On $(git branch --show-current), not pushed."
            ;;
        current) printf '\nDependencies: already up to date, nothing to commit.\n' ;;
        pending)
            # e.g. cargo update without network
            ! git diff --quiet HEAD -- "${DEPS_FILES[@]}" || return 0
            printf '\n\033[1;30;43m DEPENDENCIES CHANGED, NOT COMMITTED \033[0m %s\n' "$deps_reason"
            echo "A build from this state has a \"-dirty\" version. Commit or discard the changes:"
            echo "  git commit -m '$DEPS_MESSAGE' -- ${DEPS_FILES[*]}"
            echo "  git restore --staged --worktree -- ${DEPS_FILES[*]}"
            ;;
    esac
}
