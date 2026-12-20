#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
#
# Prepare a release (docs/code-style.md "Versions and releases"): checks, release commit with the
# changelog, tag vX.Y.Z, then the commit that bumps the version for the next release.
# At the end the script asks whether to push the branch and the tag (--no-push: do not ask).
#
# Usage: scripts/release.sh [VERSION] [--next VERSION] [--no-check] [--no-bump] [--no-push]
#        [--force]

set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/release.sh [VERSION] [OPTION...]

Releases VERSION (default: the version in Cargo.toml):
  1. checks: clean working tree, tag vVERSION does not exist yet, "## [Unreleased]" in
     CHANGELOG.md has entries (both: see --force); scripts/check.sh
  2. commit "chore: release VERSION": Cargo.toml/Cargo.lock (if VERSION differs), CHANGELOG.md
     "## [Unreleased]" -> "## [VERSION] - <today>", Version in the RPM spec and man pages (if
     VERSION differs)
  3. annotated tag vVERSION; the annotation is "pt-print VERSION" and the changelog entries
     of the release, or the text of --message
  4. commit "chore: bump version to NEXT": Cargo.toml/Cargo.lock, RPM spec, man pages, new
     "## [Unreleased]"
  5. question whether to push the branch and the tag [Yn]; without a terminal it is not asked
     and nothing is pushed
Publishing the draft release stays manual. It starts the workflows that build the RPMs in COPR
and that set the Homebrew formulas and commit them to the default branch.
Before the question the script shows until when the COPR API token in ~/.config/copr is valid.

Options:
  --next VERSION  version after the release (default: next minor, e.g. 0.2.0 -> 0.3.0)
  --no-check      skip scripts/check.sh
  --no-bump       no version bump after the tag
  --no-push       do not ask whether to push, and do not push
  -f, --force     release also without entries under "## [Unreleased]"; the changelog then says
                  "No notable changes."; and replace an existing tag vVERSION, also on origin
                  when pushing: new commits on top of the branch, the entries under
                  "## [Unreleased]" move into the existing section of VERSION. Only for the
                  latest version in CHANGELOG.md (all other checks stay)
  -m, --message TEXT  annotation of the tag instead of the changelog entries
  -e, --edit      edit the annotation in the editor (git tag -e) before tagging
  -h, --help      show this help
EOF
}

version= next= run_check=1 bump=1 push=1 message= edit= force=
while [ $# -gt 0 ]; do
    case "$1" in
        --next) next=${2:?--next needs a version}; shift ;;
        --no-check) run_check= ;;
        --no-bump) bump= ;;
        --no-push) push= ;;
        -f | --force) force=1 ;;
        -m | --message) message=${2:?--message needs a text}; shift ;;
        -e | --edit) edit=1 ;;
        -h | --help) usage; exit 0 ;;
        -*) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
        *) [ -z "$version" ] || { echo "only one VERSION" >&2; exit 64; }; version=${1#v} ;;
    esac
    shift
done

cd "$(dirname "$0")/.."

die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }
step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }

semver='^[0-9]+\.[0-9]+\.[0-9]+$'
# version of [workspace.package] in Cargo.toml
cargo_version() {
    sed -n '/^\[workspace\.package\]/,/^\[/ s/^version = "\(.*\)"/\1/p' Cargo.toml
}
set_cargo_version() {
    sed -i.bak "/^\[workspace\.package\]/,/^\[/ s/^version = \".*\"/version = \"$1\"/" Cargo.toml
    rm -f Cargo.toml.bak
    cargo update --workspace --quiet
    [ "$(cargo_version)" = "$1" ] || die "could not set the version in Cargo.toml"
    # RPM spec (FR-INS-05)
    sed -i.bak "s/^Version:\( *\).*/Version:\1$1/" packaging/rpm/pt-print.spec
    rm -f packaging/rpm/pt-print.spec.bak
    # the man pages name the version (FR-DOC-01)
    UPDATE_GOLDEN=1 cargo test --quiet -p pt-print --test man >/dev/null ||
        die "could not regenerate the man pages"
}

# stdin: changelog; stdout: entries below the heading "## [$1]", without blank lines
changelog_section() {
    awk -v heading="## [$1]" '/^## \[/ {in_section = index($0, heading) == 1; next}
        in_section && NF'
}
# CHANGELOG.md with "## [Unreleased]" and the section of $version merged into one section of today
merged_changelog() {
    awk -v version="$version" -v today="$(date +%Y-%m-%d)" '
        function flush(    i, count) {
            print "## [" version "] - " today "\n"
            for (i = 1; i <= n; i++) if (order[i] in text) count++
            # the text of an earlier --force without entries is wrong once there are entries
            if (count && intro == "No notable changes.\n") intro = ""
            if (!count && intro == "") intro = "No notable changes.\n"
            if (intro != "") print intro
            for (i = 1; i <= n; i++)
                if (order[i] in text) print order[i] "\n\n" text[order[i]]
            merging = 0
        }
        BEGIN {
            n = split("Added Changed Deprecated Removed Fixed Security", order, " ")
            for (i = 1; i <= n; i++) { order[i] = "### " order[i]; known[order[i]] = 1 }
        }
        /^## \[/ {
            if (index($0, "## [Unreleased]") == 1 || index($0, "## [" version "]") == 1) {
                merging = 1; part = ""; next
            }
            if (merging) flush()
        }
        !merging { print; next }
        /^### / { part = $0; if (!(part in known)) { known[part] = 1; order[++n] = part }; next }
        NF && part == "" { intro = intro $0 "\n"; next }
        NF { text[part] = text[part] $0 "\n" }
        END { if (merging) flush() }
    ' CHANGELOG.md
}

current=$(cargo_version)
version=${version:-$current}
[[ $version =~ $semver ]] || die "version '$version' is not X.Y.Z"
if [ -z "$next" ]; then
    IFS=. read -r major minor _ <<<"$version"
    next="$major.$((minor + 1)).0"
fi
[[ $next =~ $semver ]] || die "next version '$next' is not X.Y.Z"
tag="v$version"

step "Release $tag (next: $next) on branch $(git branch --show-current)"
[ -z "$(git status --porcelain)" ] || die "working tree not clean: commit or stash first"
# object of the existing tag that --force replaces
old_tag=$(git rev-parse -q --verify "refs/tags/$tag" || true)
if [ -n "$old_tag" ]; then
    [ -n "$force" ] || die "tag $tag exists already (replace it: --force)"
    # the new tag is on the current commit: for an older version it would contain later releases
    latest=$(sed -n 's/^## \[\([0-9][^]]*\)\].*/\1/p' CHANGELOG.md | sed -n 1p)
    [ "$latest" = "$version" ] ||
        die "tag $tag exists already; --force replaces only the latest version in CHANGELOG.md ($latest)"
    printf '\033[33mwarning:\033[0m replacing the existing tag %s (%s)\n' \
        "$tag" "$(git rev-parse --short "$tag^{commit}")" >&2
    entries=$(merged_changelog | changelog_section "$version")
else
    entries=$(changelog_section Unreleased <CHANGELOG.md)
fi
no_entries=
if [ -z "$entries" ]; then
    [ -n "$force" ] ||
        die "CHANGELOG.md: no entries under '## [Unreleased]' (release anyway: --force)"
    no_entries=1
    entries="No notable changes."
fi
case "$(git branch --show-current)" in
    main | master) ;;
    *) printf '\033[33mwarning:\033[0m releasing from a branch other than main/master\n' >&2 ;;
esac

if [ -n "$run_check" ]; then
    step "Checks (scripts/check.sh)"
    scripts/check.sh
fi

step "Release commit"
[ "$version" = "$current" ] || set_cargo_version "$version"
if [ -n "$old_tag" ]; then
    merged_changelog >CHANGELOG.md.new
    mv CHANGELOG.md.new CHANGELOG.md
else
    today=$(date +%Y-%m-%d)
    sed -i.bak "0,/^## \[Unreleased\]\$/ s//## [$version] - $today${no_entries:+\\n\\n$entries}/" CHANGELOG.md
    rm -f CHANGELOG.md.bak
fi
git add Cargo.toml Cargo.lock CHANGELOG.md packaging/rpm/pt-print.spec man
# a replaced release may change nothing, e.g. after --no-bump
git commit -q ${old_tag:+--allow-empty} -m "chore: release $version"
annotation=$(mktemp)
trap 'rm -f "$annotation"' EXIT
if [ -n "$message" ]; then
    printf '%s\n' "$message" >"$annotation"
else
    printf 'pt-print %s\n\n%s\n' "$version" "$entries" >"$annotation"
fi
# --cleanup=verbatim keeps the "### Added" headings of the changelog (git drops '#' lines)
git tag -a ${old_tag:+--force} "$tag" --cleanup=verbatim -F "$annotation" ${edit:+--edit}
git --no-pager tag -n99 -l "$tag"
git --no-pager log --oneline -1

if [ -n "$bump" ]; then
    step "Bump to $next"
    set_cargo_version "$next"
    # new empty "## [Unreleased]" before the first version heading
    sed -i.bak "0,/^## \[/ s/^## \[/## [Unreleased]\n\n&/" CHANGELOG.md
    rm -f CHANGELOG.md.bak
    git add Cargo.toml Cargo.lock CHANGELOG.md packaging/rpm/pt-print.spec man
    git commit -q -m "chore: bump version to $next"
    git --no-pager log --oneline -1
fi

branch=$(git branch --show-current)
tag_ref=$tag
undo="git tag -d $tag"
if [ -n "$old_tag" ]; then
    # "+" forces only the tag, never the branch
    tag_ref="+refs/tags/$tag"
    undo="git update-ref refs/tags/$tag $old_tag"
fi
step "Next steps"
[ -z "$old_tag" ] || cat <<EOF
0. Replaced tag: if GitHub already has a release or draft $tag, delete it before pushing
                (keep the tag): gh release delete $tag
EOF
cat <<EOF
1. Push:        git push origin $branch $tag_ref
2. GitHub Actions builds the ZIPs, the Linux and macOS tarballs, .debs, the SRPM, SBOMs and
   SHA256SUMS and creates a draft release $tag; check it and publish it.
3. COPR:        after publishing, a workflow builds the RPMs for Fedora
4. Homebrew:    after publishing, a workflow commits the new formulas to the default branch;
                fetch that commit with: git pull --rebase
Undo before pushing: git reset --hard $tag~1 && $undo   (drops both commits)
EOF

# The workflow copr.yml uses a copy of this file, the secret COPR_CONFIG (README "COPR"). COPR writes
# the date as a comment "# expiration date: YYYY-MM-DD"; nothing else of the file is shown.
copr_token_expiry() {
    local config=$HOME/.config/copr expires today soon
    local renew='renew it and the secret COPR_CONFIG, see "COPR" in README.md'
    expires=$(sed -n 's/^# *expiration date: *\([0-9-]\{10\}\).*/\1/p' "$config" 2>/dev/null |
        sed -n 1p) || true
    today=$(date +%Y-%m-%d)
    # GNU date, else BSD date (macOS)
    soon=$(date -d '+30 days' +%Y-%m-%d 2>/dev/null || date -v+30d +%Y-%m-%d)
    # ISO dates sort as text
    if [ -z "$expires" ]; then
        printf '\033[33mwarning:\033[0m COPR API token: no expiration date in %s\n' "$config" >&2
    elif [[ $expires < $today ]]; then
        printf '\033[33mwarning:\033[0m COPR API token expired on %s: %s\n' "$expires" "$renew" >&2
    elif [[ $expires < $soon ]]; then
        printf '\033[33mwarning:\033[0m COPR API token expires on %s: %s\n' "$expires" "$renew" >&2
    else
        printf 'COPR API token valid until %s\n' "$expires"
    fi
}
printf '\n'
copr_token_expiry

# only with a terminal: a script or CI run must neither hang nor push by accident
if [ -n "$push" ] && [ -t 0 ]; then
    while true; do
        printf '\n'
        # end of input (Ctrl-D) is no answer: do not push
        read -r -p "Push $branch and $tag to origin now? [Yn] " answer || answer=n
        case "$answer" in
            "" | [Yy] | [Yy][Ee][Ss])
                step "Push"
                git push origin "$branch" "$tag_ref" ||
                    die "push failed; the release commits and the tag $tag are kept locally"
                break
                ;;
            [Nn] | [Nn][Oo]) printf 'Not pushed.\n'; break ;;
            *) echo "Please answer y or n." >&2 ;;
        esac
    done
fi
