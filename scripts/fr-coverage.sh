#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# NFR-02: overview of requirement IDs -> tests; fails if an ID from scripts/fr-required.txt has
# no test. An ID counts as tested if a function name starts with it (fn fr_cli_01_…, fn v3_…)
# or if it is mentioned in a file under a tests/ directory.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
spec="$root/docs/specification.md"
required="$root/scripts/fr-required.txt"

covered() {
    id="$1"
    snake=$(echo "$id" | tr 'A-Z-' 'a-z_')
    grep -rEq --include='*.rs' "fn ${snake}(_|\\()" "$root/crates" ||
        find "$root/crates" -path '*/tests/*' -name '*.rs' -print0 |
            xargs -0 grep -Eq "(^|[^A-Za-z0-9_])(${snake}|${id})([^0-9a-z]|$)"
}

echo "Requirement coverage (NFR-02)"
for id in $(grep -oE '^#{3,4} (FR|NFR)-[A-Z]*-?[0-9]+[a-z]?' "$spec" | sed 's/^#* //'); do
    if covered "$id"; then echo "  tested   $id"; else echo "  -        $id"; fi
done

missing=0
for id in $(grep -vE '^(#|$)' "$required"); do
    if ! covered "$id"; then
        echo "MISSING test for required $id"
        missing=1
    fi
done
exit $missing
