#!/bin/sh
# NFA-02: overview of requirement IDs -> tests; fails if an ID from scripts/fa-required.txt has
# no test. An ID counts as tested if a function name starts with it (fn fa_cli_01_…, fn v3_…)
# or if it is mentioned in a file under a tests/ directory.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
spec="$root/docs/spezifikation.md"
required="$root/scripts/fa-required.txt"

covered() {
    id="$1"
    snake=$(echo "$id" | tr 'A-Z-' 'a-z_')
    grep -rEq --include='*.rs' "fn ${snake}(_|\\()" "$root/crates" ||
        find "$root/crates" -path '*/tests/*' -name '*.rs' -print0 |
            xargs -0 grep -Eq "(^|[^A-Za-z0-9_])(${snake}|${id})([^0-9a-z]|$)"
}

echo "Requirement coverage (NFA-02)"
for id in $(grep -oE '^#{3,4} (FA|NFA)-[A-Z]*-?[0-9]+[a-z]?' "$spec" | sed 's/^#* //'); do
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
