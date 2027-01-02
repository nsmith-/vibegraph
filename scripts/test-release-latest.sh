#!/usr/bin/env bash
# Exercises scripts/release-latest.sh against fixed tag lists.
#
# Usage: bash scripts/test-release-latest.sh
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
script="$here/release-latest.sh"
failures=0

expect() { # expected tag why tags...
  local want="$1" tag="$2" why="$3" got
  shift 3
  got="$(printf '%s\n' "$@" | bash "$script" "$tag" 2>/dev/null)" || got=refused
  if [ "$got" = "$want" ]; then
    echo "ok: $tag -> $got ($why)"
  else
    echo "FAIL: $tag -> $got, expected $want ($why)"
    failures=$((failures + 1))
  fi
}

expect false v0.2.5 "a patch on the older line after v0.3.0" v0.2.3 v0.2.4 v0.2.5 v0.3.0
expect true v0.3.0 "the newer line beside an older one" v0.2.3 v0.2.4 v0.3.0
expect true v0.3.1 "a patch on the newest line" v0.2.5 v0.3.0 v0.3.1
expect true v0.10.0 "minor versions compare as numbers" v0.9.0 v0.10.0
expect false v0.9.1 "minor versions compare as numbers" v0.9.0 v0.9.1 v0.10.0
expect true v0.9.10 "patch versions compare as numbers" v0.9.9 v0.9.10
expect true v1.0.0 "the major version leads" v0.10.3 v1.0.0
expect false v0.4.0-rc1 "a prerelease of the highest version" v0.3.0 v0.4.0-rc1
expect false v0.1.0-rc1 "a prerelease with no final release" v0.1.0-rc1
expect true v0.3.1 "a future version's prerelease is not a release" v0.3.0 v0.3.1 v0.4.0-rc1
expect true v0.4.0 "the final release after its own candidate" v0.3.0 v0.4.0-rc1 v0.4.0
expect true v0.3.0 "tags that are not versions" v0.3.0 refdata-99 archive/v9.0.0 v9
expect refused v0.3.0 "the tag is missing from the list" v0.2.0
expect refused v0.3.0 "an empty tag list" ""
expect refused refdata-9 "not a version tag" refdata-9 v0.3.0

[ "$failures" -eq 0 ] || { echo "$failures failure(s)"; exit 1; }
echo "all release-latest cases passed"
