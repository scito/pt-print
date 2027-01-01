#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# A source archive inside another Git repository shows the version and the commit of pt-print, not
# those of that repository (NFR-03, FR-CLI-05). Checks the build script of the last commit, once
# with the archive below the other repository and once with the archive as its root.
#
# Usage: scripts/check-archive-version.sh

set -euo pipefail
cd "$(dirname "$0")/.."

commit=$(git log -1 --no-show-signature --format='%H (%cs)')
version=$(git show HEAD:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1)
[ -n "$version" ] || { echo "no version in Cargo.toml" >&2; exit 1; }
other=$(mktemp -d)
trap 'rm -rf "$other"' EXIT
# not the one of the project: Cargo would take its build scripts for those of the archive
unset CARGO_TARGET_DIR
git archive --prefix=below/source/ HEAD | tar -x -C "$other"
git archive --prefix=root/ HEAD | tar -x -C "$other"
# in a hook Git sets GIT_DIR, which would win over the directories below
# shellcheck disable=SC2046 # names of variables, one per line
unset $(git rev-parse --local-env-vars)

for repository in below root; do
    source=$other/$repository
    git -C "$source" init -q
    git -C "$source" -c user.name=test -c user.email=test@example.invalid \
        -c commit.gpgsign=false commit -q --allow-empty -m other
    git -C "$source" -c tag.gpgsign=false tag v99.0.0
    [ "$repository" = root ] || source=$source/source
    messages=$(cd "$source" && cargo check --locked -q -p pt-print --message-format=json)
    for expected in "[\"PT_PRINT_VERSION\",\"$version\"]" "[\"PT_PRINT_COMMIT\",\"$commit\"]"; do
        if ! grep -qF "$expected" <<<"$messages"; then
            echo "archive in another repository ($repository): expected $expected, got:" >&2
            grep -o '\["PT_PRINT_[VC][^]]*\]' <<<"$messages" >&2 || true
            exit 1
        fi
    done
done
echo "source archive: $version, $commit"
