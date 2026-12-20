#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Set the release in both Homebrew formulas (FR-PLT-06, Q-162): pt-print (macOS tarball of the
# release) and pt-print-source (source archive that GitHub generates for the tag). The workflow
# homebrew.yml runs it when a release is published and commits the result.
# Usage: scripts/homebrew-formula.sh vX.Y.Z   (the release must be published)
set -euo pipefail

cd "$(dirname "$0")/.."
tag=${1:?usage: scripts/homebrew-formula.sh vX.Y.Z}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "error: tag '$tag' is not vX.Y.Z" >&2; exit 1; }
binary=HomebrewFormula/pt-print.rb
source=HomebrewFormula/pt-print-source.rb
repo=https://github.com/scito/pt-print

# publishing an older release must not downgrade the formulas
current=$(sed -n 's/^  version "\(.*\)"/v\1/p' "$binary")
if [ "$(printf '%s\n' "$current" "$tag" | sort -V | tail -1)" != "$tag" ]; then
    echo "$tag is older than $current of the formulas: nothing to do"
    exit 0
fi

archive=$(mktemp)
trap 'rm -f "$archive"' EXIT

# sha256 of the archive at the URL $1
checksum() {
    curl --silent --show-error --fail --location --retry 5 --output "$archive" "$1"
    tar -tzf "$archive" >/dev/null # an archive, not an error page
    sha256sum "$archive" | cut -d' ' -f1
}

# set the value of the line `  $2 "…"` in the formula $1 to $3
set_value() {
    sed -i "s|^  $2 \".*\"|  $2 \"$3\"|" "$1"
    grep -qxF "  $2 \"$3\"" "$1" || { echo "error: $2 not found in $1" >&2; exit 1; }
}

# both downloads first, so that a failure changes neither formula
binary_url="$repo/releases/download/$tag/pt-print-$tag-macos-arm64.tar.gz"
source_url="$repo/archive/refs/tags/$tag.tar.gz"
binary_sum=$(checksum "$binary_url")
source_sum=$(checksum "$source_url")

set_value "$binary" url "$binary_url"
set_value "$binary" version "${tag#v}"
set_value "$binary" sha256 "$binary_sum"
set_value "$source" url "$source_url"
set_value "$source" sha256 "$source_sum"
echo "$binary: $tag $binary_sum"
echo "$source: $tag $source_sum"
