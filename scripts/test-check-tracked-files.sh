#!/usr/bin/env bash
# Exercises scripts/check-tracked-files.sh against throwaway repositories.
#
# Usage: bash scripts/test-check-tracked-files.sh
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
check="$here/check-tracked-files.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
n=0

new_repo() { # starts a repository ignoring target/, in $repo
  n=$((n + 1))
  repo="$work/r$n"
  git init -q "$repo"
  echo 'target/' > "$repo/.gitignore"
  echo 'fn main() {}' > "$repo/main.rs"
  git -C "$repo" add .
}

add_file() { # path bytes
  mkdir -p "$repo/$(dirname "$1")"
  head -c "$2" /dev/zero > "$repo/$1"
  git -C "$repo" add -f "$1"
}

expect_ok() { # why
  local out
  if out="$(bash "$check" "$repo" 2>&1)"; then
    echo "ok: accepted ($1)"
  else
    echo "FAIL: should be accepted ($1): $out"
    failures=$((failures + 1))
  fi
}

expect_refused() { # message why
  local out
  if out="$(bash "$check" "$repo" 2>&1)"; then
    echo "FAIL: should be refused ($2)"
    failures=$((failures + 1))
  elif grep -qF -- "$1" <<<"$out"; then
    echo "ok: refused ($2)"
  else
    echo "FAIL: refused for another reason ($2): $out"
    failures=$((failures + 1))
  fi
}

new_repo
expect_ok "sources only"
mkdir "$repo/target" && echo x > "$repo/target/untracked"
expect_ok "untracked build output"

new_repo
add_file crate/target/debug/app 10
expect_refused "crate/target/debug/app" "a tracked file under an ignored directory"

new_repo
add_file debug/app 1048577
expect_refused "debug/app is 1048577 bytes" "a file one byte over the limit that no rule ignores"

new_repo
add_file "with space.bin" 2000000
expect_refused "with space.bin is 2000000 bytes" "an oversized file whose name has a space"

new_repo
add_file table.json 1048576
expect_ok "a file exactly at the limit"

new_repo
add_file validation/nlo/fks/points.json 2000000
expect_ok "an oversized file on the allow list"
add_file validation/nlo/fks/points.json.bak 2000000
expect_refused "points.json.bak is 2000000 bytes" "a path that only starts like an allowed one"

[ "$failures" -eq 0 ] || { echo "$failures failure(s)"; exit 1; }
echo "all check-tracked-files cases passed"
