#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Print the notes of a GitHub release as Markdown (FR-PLT-06): what pt-print is, the changes (text
# of the tag annotation, the merged pull requests and the commit log since the previous tag) and the
# installation.
# The release workflow runs it for the draft release. Reads only, changes nothing on GitHub.
# Usage: scripts/release-notes.sh vX.Y.Z
# Needs the full history with the annotated tags, the tag on GitHub, and gh with write access to
# the repository (GitHub asks for it to generate the list of pull requests).
set -euo pipefail

cd "$(dirname "$0")/.."
tag=${1:?usage: scripts/release-notes.sh vX.Y.Z}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "error: tag '$tag' is not vX.Y.Z" >&2; exit 1; }
version=${tag#v}
repo=scito/pt-print
# the COPR owner differs from the GitHub owner: "scito" was taken in the Fedora accounts
copr=scit0/pt-print
url="https://github.com/$repo"

# the changelog entries of the release (scripts/release.sh), without the title "pt-print X.Y.Z"
entries=$(git tag -l --format='%(contents)' "$tag" | sed "1{/^pt-print /d}" | sed '/./,$!d')

# The previous tag is named explicitly: GitHub would take the last *published* release.
previous=$(git describe --tags --abbrev=0 --match 'v*' "$tag^" 2>/dev/null || true)
generated=$(gh api "repos/$repo/releases/generate-notes" -f tag_name="$tag" \
    ${previous:+-f previous_tag_name="$previous"} --jq .body)
# only the list under "What's Changed", not "New Contributors" and "Full Changelog"
pulls=$(awk '/^## / {in_list = /^## What.s Changed/; next} in_list && /^\* /' <<<"$generated")

# scripts/release.sh --force writes this text; with pull requests it would be wrong
[ -z "$pulls" ] || [ "$entries" != "No notable changes." ] || entries=
[ -n "$pulls$entries" ] || entries="No notable changes."

cat <<NOTES
pt-print prints labels on Brother P-Touch printers over USB or Bluetooth, or saves them as PNG.

## Changes
${entries:+
$entries
}${pulls:+
### Merged pull requests

$pulls
}${previous:+
**Commit log**: $url/compare/$previous...$tag
}
## Installation

| System | How |
|---|---|
| Fedora 45 | \`sudo dnf copr enable $copr && sudo dnf install pt-print\` |
| Debian, Ubuntu (untested) | \`pt-print_${version}_amd64.deb\` or \`pt-print_${version}_arm64.deb\`, then \`sudo apt install ./<file>\` |
| Other Linux (glibc 2.39 or newer) | \`pt-print-$tag-linux-<arch>.tar.gz\` |
| Windows 11 | \`pt-print-$tag-windows-<arch>.zip\`; not signed, so SmartScreen may warn |
| macOS 27.2 or newer, Apple Silicon | \`brew tap scito/pt-print https://github.com/scito/pt-print\`, then \`brew install scito/pt-print/pt-print\` (\`pt-print-source\` builds from source), or \`pt-print-$tag-macos-arm64.tar.gz\`; not notarized, see the [README]($url#macos) |

Details for every system are in the [README]($url#installation), all changes in the [changelog]($url/blob/$tag/CHANGELOG.md).

Verify a download with \`sha256sum -c SHA256SUMS --ignore-missing\` (PowerShell: \`Get-FileHash -Algorithm SHA256 <file>\`). The \`*.cdx.json\` files are SBOMs (CycloneDX 1.5).
NOTES
