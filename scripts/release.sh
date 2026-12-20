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
     CHANGELOG.md has entries; scripts/check.sh
  2. commit "chore: release VERSION": Cargo.toml/Cargo.lock (if VERSION differs), CHANGELOG.md
     "## [Unreleased]" -> "## [VERSION] - <today>", Version in the RPM spec and man pages (if
     VERSION differs)
  3. annotated tag vVERSION; the annotation is "pt-print VERSION" and the changelog entries
     of the release, or the text of --message
  4. commit "chore: bump version to NEXT": Cargo.toml/Cargo.lock, RPM spec, man pages, new
     "## [Unreleased]"
  5. question whether to push the branch and the tag [Yn]; without a terminal it is not asked
     and nothing is pushed
Publishing the draft release stays manual. It starts the workflow that sets the Homebrew
formulas and commits them to the default branch.

Options:
  --next VERSION  version after the release (default: next minor, e.g. 0.2.0 -> 0.3.0)
  --no-check      skip scripts/check.sh
  --no-bump       no version bump after the tag
  --no-push       do not ask whether to push, and do not push
  -f, --force     release also without entries under "## [Unreleased]"; the changelog then says
                  "No notable changes." (all other checks stay)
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
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || die "tag $tag exists already"
# entries between "## [Unreleased]" and the next "## [" heading
entries=$(awk '/^## \[Unreleased\]/ {in_section = 1; next} /^## \[/ {in_section = 0}
    in_section && NF' CHANGELOG.md)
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
today=$(date +%Y-%m-%d)
sed -i.bak "0,/^## \[Unreleased\]\$/ s//## [$version] - $today${no_entries:+\\n\\n$entries}/" CHANGELOG.md
rm -f CHANGELOG.md.bak
git add Cargo.toml Cargo.lock CHANGELOG.md packaging/rpm/pt-print.spec man
git commit -q -m "chore: release $version"
annotation=$(mktemp)
trap 'rm -f "$annotation"' EXIT
if [ -n "$message" ]; then
    printf '%s\n' "$message" >"$annotation"
else
    printf 'pt-print %s\n\n%s\n' "$version" "$entries" >"$annotation"
fi
# --cleanup=verbatim keeps the "### Added" headings of the changelog (git drops '#' lines)
git tag -a "$tag" --cleanup=verbatim -F "$annotation" ${edit:+--edit}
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
step "Next steps"
cat <<EOF
1. Push:        git push origin $branch $tag
2. GitHub Actions builds the ZIPs, the Linux and macOS tarballs, .debs, the SRPM, SBOMs and
   SHA256SUMS and creates a draft release $tag; check it and publish it.
   COPR (Fedora): download pt-print-$version-1.*.src.rpm from the release and run
                copr-cli build scit0/pt-print pt-print-$version-1.*.src.rpm
3. Homebrew:    after publishing, a workflow commits the new formulas to the default branch;
                fetch that commit with: git pull --rebase
Undo before pushing: git reset --hard $tag~1 && git tag -d $tag   (drops both commits)
EOF

# only with a terminal: a script or CI run must neither hang nor push by accident
if [ -n "$push" ] && [ -t 0 ]; then
    while true; do
        printf '\n'
        # end of input (Ctrl-D) is no answer: do not push
        read -r -p "Push $branch and $tag to origin now? [Yn] " answer || answer=n
        case "$answer" in
            "" | [Yy] | [Yy][Ee][Ss])
                step "Push"
                git push origin "$branch" "$tag" ||
                    die "push failed; the release commits and the tag $tag are kept locally"
                break
                ;;
            [Nn] | [Nn][Oo]) printf 'Not pushed.\n'; break ;;
            *) echo "Please answer y or n." >&2 ;;
        esac
    done
fi
