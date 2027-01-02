#!/usr/bin/env bash
# Whether a release tag should carry GitHub's "Latest" flag.
#
# Usage: git tag --list | bash scripts/release-latest.sh TAG
#
# Reads the repository's tags on stdin, one per line, and prints `true` when
# TAG is the highest final version among them, `false` otherwise. Left to
# itself GitHub may flag the newest-dated release, so a patch on an older line
# (v0.2.5 after v0.3.0) would become "Latest".
#
# Only final version tags (`vX.Y.Z`) are compared, as numbers, so v0.10.0 is
# above v0.9.0. A prerelease (`vX.Y.Z-suffix`) is never the latest, and one of a
# future version does not hold the flag back from the newest final release.
#
# Fails when TAG is not in the list: a shallow checkout has no tags, and an
# empty list would make any tag the highest.
set -euo pipefail

fail() {
  printf 'release-latest: %s\n' "$1" >&2
  exit 1
}

tag="${1:-}"
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z][0-9A-Za-z.-]*)?$ ]] ||
  fail "'$tag' is not a version tag (vX.Y.Z or vX.Y.Z-suffix)"

tags="$(cat)"
grep -qxF -- "$tag" <<<"$tags" ||
  fail "$tag is not among the tags read (a checkout without tags?)"

highest="$(grep -xE 'v[0-9]+\.[0-9]+\.[0-9]+' <<<"$tags" |
  sed 's/^v//' | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)" || highest=""

if [ "$tag" = "v$highest" ]; then echo true; else echo false; fi
