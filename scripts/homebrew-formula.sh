#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Set the release in the Homebrew formula (FR-PLT-06): source URL and sha256 of the archive that
# GitHub generates for the tag. The release workflow runs it and commits the result.
# Usage: scripts/homebrew-formula.sh vX.Y.Z   (the tag must be on GitHub)
set -euo pipefail

cd "$(dirname "$0")/.."
tag=${1:?usage: scripts/homebrew-formula.sh vX.Y.Z}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "error: tag '$tag' is not vX.Y.Z" >&2; exit 1; }
formula=packaging/homebrew/pt-print.rb
url="https://github.com/scito/pt-print/archive/refs/tags/$tag.tar.gz"

archive=$(mktemp)
trap 'rm -f "$archive"' EXIT
curl --silent --show-error --fail --location --retry 5 --output "$archive" "$url"
tar -tzf "$archive" >/dev/null # an archive, not an error page
sum=$(sha256sum "$archive" | cut -d' ' -f1)

sed -i "s|^  url \".*\"|  url \"$url\"|; s|^  sha256 \".*\"|  sha256 \"$sum\"|" "$formula"
grep -qF "  url \"$url\"" "$formula" && grep -qF "  sha256 \"$sum\"" "$formula" ||
    { echo "error: url or sha256 not found in $formula" >&2; exit 1; }
echo "$formula: $tag $sum"
