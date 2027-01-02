#!/usr/bin/env bash
# Refuses build output and oversized files in the tree git tracks.
#
# Usage: bash scripts/check-tracked-files.sh [ROOT]
#
# Two rules, both read from the index, so a staged file is judged before it is
# committed:
#
#   1. No tracked file matches the ignore rules. `git add -f`, or an ignore rule
#      added after the files, leaves build output tracked.
#   2. No tracked file is over LIMIT unless ALLOWED names it. This catches
#      binaries that no ignore rule matches.
#
# ALLOWED is a list of exact paths, one reason each. A new reference table over
# the limit is a decision someone makes by adding its line here.
set -euo pipefail

LIMIT=$((1024 * 1024))

ALLOWED=(
  # README demo recording.
  assets/demo_pp.gif
  # MadGraph standalone per-diagram amplitudes, 2 -> 3 and 2 -> 4 vector bosons.
  validation/madgraph/standalone/ee_to_wpwmwpwm_cw.json
  validation/madgraph/standalone/wpwm_to_wpwma_cw.json
  validation/madgraph/standalone/wpwm_to_wpwmz_cw.json
  # Next-to-leading-order reference tables.
  validation/nlo/fks/points.json
  validation/nlo/mcatnlo/pp_to_lljj.json
)

root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
cd "$root"
failed=0

ignored="$(git -c core.quotePath=false ls-files -ci --exclude-standard)"
if [ -n "$ignored" ]; then
  count="$(wc -l <<<"$ignored" | tr -d ' ')"
  echo "tracked-files: $count tracked file(s) match .gitignore; untrack them with 'git rm --cached':" >&2
  sed -n '1,20s/^/  /p' <<<"$ignored" >&2
  [ "$count" -le 20 ] || echo "  ... and $((count - 20)) more" >&2
  failed=1
fi

# `<mode> <object> <stage>\t<path>` to `<object> <path>`; a submodule (160000)
# has no blob here.
blobs="$(git -c core.quotePath=false ls-files -s | sed -nE '/^160000 /d; s/^[0-9]+ ([0-9a-f]+) [0-9]\t/\1 /p')"
[ -n "$blobs" ] || { echo "tracked-files: git lists no tracked file in $root" >&2; exit 1; }
sizes="$(git cat-file --batch-check='%(objectsize) %(rest)' <<<"$blobs")"
while read -r size path; do
  [ "$size" -gt "$LIMIT" ] || continue
  for allowed in "${ALLOWED[@]}"; do
    [ "$path" = "$allowed" ] && continue 2
  done
  echo "tracked-files: $path is $size bytes, over the $LIMIT-byte limit; if it belongs in the repository, add it to ALLOWED in scripts/check-tracked-files.sh with a reason" >&2
  failed=1
done <<<"$sizes"

[ "$failed" = 0 ] || exit 1
echo "tracked-files: $(wc -l <<<"$blobs" | tr -d ' ') files, none ignored, none over $LIMIT bytes outside the allow list"
