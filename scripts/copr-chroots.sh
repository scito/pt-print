#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# New Fedora versions in COPR (FR-INS-05, Q-166): find the chroots (x86_64, aarch64) of released
# Fedora versions that the COPR project does not have yet. Prints them on stdout, one per line,
# messages on stderr. Only adds chroots, never removes one. Run by .github/workflows/copr.yml.
#
# Usage: scripts/copr-chroots.sh [--add [--config FILE]]
#   --add          enable the missing chroots in the COPR project (needs copr-cli and the API token)
#   --config FILE  configuration of copr-cli (default: ~/.config/copr)
# A version counts once Bodhi reports it as "current" (released, not a beta) and COPR offers its
# chroots; versions before the reference version (FEDORA_RELEASE in scripts/deps.sh) are ignored.
set -euo pipefail

cd "$(dirname "$0")/.."
owner=scit0 project=pt-print
copr=https://copr.fedorainfracloud.org/api_3

die() { echo "error: $*" >&2; exit 1; }
add= config=
while [ $# -gt 0 ]; do
    case "$1" in
        --add) add=1 ;;
        --config) config=${2:?--config needs a file}; shift ;;
        -h | --help) sed -n '4,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
    shift
done
command -v jq >/dev/null || die "jq missing"
get() { curl -fsS -m 60 --retry 3 -A pt-print-copr-script "$1"; }

oldest=$(sed -n 's/^FEDORA_RELEASE=\([0-9]*\).*/\1/p' scripts/deps.sh)
[ -n "$oldest" ] || die "no FEDORA_RELEASE in scripts/deps.sh"
released=$(get "https://bodhi.fedoraproject.org/releases/?rows_per_page=100&exclude_archived=true" |
    jq -r --argjson oldest "$oldest" '.releases[]
        | select(.id_prefix == "FEDORA" and .state == "current")
        | .version | select(test("^[0-9]+$")) | select(tonumber >= $oldest)' | sort -n)
[ -n "$released" ] || die "Bodhi reports no released Fedora version from $oldest"
enabled=$(get "$copr/project?ownername=$owner&projectname=$project" |
    jq -r '.chroot_repos | keys[]')
# without this check --add would replace the chroots by the new ones only
[ -n "$enabled" ] || die "no chroots in the COPR project $owner/$project"
available=$(get "$copr/mock-chroots/list" | jq -r 'keys[]')

missing=()
for version in $released; do
    for arch in x86_64 aarch64; do
        chroot=fedora-$version-$arch
        if grep -qxF "$chroot" <<<"$enabled"; then continue; fi
        if grep -qxF "$chroot" <<<"$available"; then
            missing+=("$chroot")
        else
            echo "$chroot: not offered by COPR yet" >&2
        fi
    done
done
if [ ${#missing[@]} -eq 0 ]; then
    echo "no new chroots; enabled: ${enabled//$'\n'/ }" >&2
    exit 0
fi

if [ -n "$add" ]; then
    # the list given to "modify" is the complete list: the enabled chroots must be in it
    args=()
    for chroot in $enabled "${missing[@]}"; do args+=(--chroot "$chroot"); done
    copr-cli ${config:+--config "$config"} modify "${args[@]}" "$owner/$project" >&2
    echo "enabled in $owner/$project: ${missing[*]}" >&2
fi
printf '%s\n' "${missing[@]}"
