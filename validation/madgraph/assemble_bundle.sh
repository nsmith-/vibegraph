#!/usr/bin/env bash
# Assemble the banked-reference bundle from the local MadGraph work area.
#
# The bundle is what lets the banked layer run on a machine that has never run
# MadGraph: it carries the frozen outputs the gates read — the unweighted event
# files and their banners and logs, the run and parameter cards, each
# subprocess's `leshouche.inc` and every `matrixN_orig.f` (one per diagram-group
# case, `#1`, `#2`, ...), the combined `results.dat`, and the fixed-grid
# amplitude tables, and the seeded sigma references under `seeded_sigma/` — and
# nothing that a build produces
# (objects, libraries, executables, generated Fortran beyond the two files the
# gates parse).
#
# It unpacks *into* `validation/madgraph/output/`, so a fetched checkout and a
# machine that generated the runs itself present the gates with identical paths.
#
# What it deliberately leaves out is `output/models/`: the work-area copies of the
# vendored UFO models a row may import. Those are staged by `build.sh` from
# `validation/ufo/` and `validation/madgraph/cards/`, both committed, so carrying
# them would put a second, drifting copy of committed files in the archive.
#
# The archive is byte-reproducible from a given work area: the member list is
# sorted in the C locale, every member is staged with the same timestamp, mode
# and (blank) ownership, event files are carried decompressed (so no gzip
# encoder's output is in the archive), and zstd runs single-threaded at a fixed
# level. Two runs over the same work area therefore hash the same, which is what
# makes the SHA-256 in `validation/manifest.toml` a pin rather than a snapshot —
# and a work area that was itself unpacked from a bundle re-assembles to that
# same bundle, which a gzipped-member archive could not promise.
#
# Beyond the work area, the bytes depend on two tools, and on nothing about the
# host (timezone, locale, operating system):
#   - the tar writer. The archive is bsdtar's (libarchive) ustar. GNU tar writes
#     the same members with different header bytes — seven-digit octal fields
#     ending in NUL where bsdtar writes six digits and a space — and pads to a
#     10240-byte record, so it is refused rather than accepted as equivalent.
#     The libarchive version does not enter: 3.7.4 and 3.8.11 write the same
#     archive.
#   - the zstd version. Encoders of different versions write different frames at
#     the same level; `[refdata].zstd` in the manifest names the version the
#     pinned archive was compressed with, and any other is refused.
# Both are on conda-forge; without them on PATH, run this script as
#   pixi exec --spec libarchive --spec zstd==<[refdata].zstd> -- bash validation/madgraph/assemble_bundle.sh
# Unpacking (fetch_common.sh) takes any zstd and any tar: only writing is pinned.
#
# Usage:
#   bash validation/madgraph/assemble_bundle.sh          # assemble + report
#   bash validation/madgraph/assemble_bundle.sh --check  # verify the pin only
set -euo pipefail

. "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/fetch_common.sh"

WORK_AREA="$VG_VALIDATION_DIR/madgraph/output"
BUNDLE_DIR="$WORK_AREA/bundle"
ARCHIVE_NAME="$(vg_manifest_value refdata archive)"
PINNED_SHA="$(vg_manifest_value refdata sha256)"
PINNED_ZSTD="$(vg_manifest_value refdata zstd)"
[ -n "$ARCHIVE_NAME" ] || vg_die "no [refdata] archive name in $VG_MANIFEST"
ARCHIVE="$BUNDLE_DIR/$ARCHIVE_NAME"

CHECK_ONLY=0
[ "${1:-}" = "--check" ] && CHECK_ONLY=1

if [ "$CHECK_ONLY" = 1 ]; then
  [ -f "$ARCHIVE" ] || vg_die "no bundle at $ARCHIVE to check"
  actual="$(vg_sha256 "$ARCHIVE")"
  if [ "$actual" = "$PINNED_SHA" ]; then
    vg_say "✓ $ARCHIVE_NAME matches the manifest pin ($actual)"
    exit 0
  fi
  vg_die "$ARCHIVE_NAME hashes $actual, manifest pins $PINNED_SHA"
fi

[ -d "$WORK_AREA" ] || vg_die "no MadGraph work area at $WORK_AREA"

[ -n "$PINNED_ZSTD" ] || vg_die "no [refdata] zstd version in $VG_MANIFEST"
PINNED_TOOLS="pixi exec --spec libarchive --spec zstd==$PINNED_ZSTD -- bash validation/madgraph/assemble_bundle.sh"
command -v bsdtar >/dev/null ||
  vg_die "bsdtar (libarchive) writes the archive and is not on PATH; run: $PINNED_TOOLS"
have_zstd="$({ zstd --version 2>/dev/null || true; } | sed -n 's/.* v\([0-9][0-9.]*\),.*/\1/p')"
[ "$have_zstd" = "$PINNED_ZSTD" ] ||
  vg_die "zstd is ${have_zstd:-not on PATH}, and the pinned archive was compressed by $PINNED_ZSTD, whose frames no other version reproduces; run: $PINNED_TOOLS"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/vg-refdata-XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

# Per process directory, the files the banked gates read. Everything else in a
# process directory is build product: a fetching checkout never compiles it.
vg_say ">>> selecting banked files under $WORK_AREA"
(
  cd "$WORK_AREA"
  for proc in */; do
    proc="${proc%/}"
    [ -d "$proc/SubProcesses" ] || continue
    find "$proc/Cards" "$proc/Events" -type f 2>/dev/null || true
    find "$proc/SubProcesses" -maxdepth 1 -type f -name results.dat 2>/dev/null || true
    find "$proc/SubProcesses" -maxdepth 2 -type f \
      \( -name leshouche.inc -o -name 'matrix[0-9]*_orig.f' \) 2>/dev/null || true
    # The matched rows' channel forests and process characteristics, which
    # validate_mlm_dumps parses beside the per-event dumps.
    case "$proc" in
      pp_to_llj_mlm|pp_to_llj_mlm_alps2|pp_to_llj_xqcut_only|pp_to_ll_0j2j_mlm|pp_to_ttx_0j1j_mlm|\
        pp_to_aj_0j2j_mlm)
        find "$proc/SubProcesses" -maxdepth 2 -type f \
          \( -name nexternal.inc -o -name configs.inc -o -name config_nqcd.inc \
             -o -name config_subproc_map.inc \) 2>/dev/null || true ;;
    esac
    # Per-channel integration logs: where MadGraph prints the alpha_s source rule
    # and its own alpha_s at the scales the run evaluated.
    find "$proc/SubProcesses" -maxdepth 3 -type f -name 'run_*_log.txt' 2>/dev/null || true
    # The generation log. For a row generated against a UFO model rather than
    # MadGraph's built-in `sm` it is the only record of how many interactions
    # MadGraph's own splitting and restriction arrived at, which is what
    # extract_interactions.py reads back; for every other row it is the record of
    # which generator version wrote the directory.
    find "$proc" -maxdepth 1 -type f -name build.log 2>/dev/null || true
  done
  # The fixed-grid amplitude tables sit beside the process directories.
  find . -maxdepth 1 -type f -name '*_amplitude.csv' 2>/dev/null | sed 's|^\./||'
  # The seeded sigma references (bank_seeded_sigma.sh): per row its
  # seed_record.json, which the sigma gates read, and per seed the files the
  # record was computed from. No process directory, so the loop above skips it.
  find seeded_sigma -type f \
    \( -name seed_record.json -o -regex 'seeded_sigma/[^/]*/s[0-9]*/.*' \) 2>/dev/null || true
) | LC_ALL=C sort > "$STAGE/members.txt"

count="$(wc -l < "$STAGE/members.txt" | tr -d ' ')"
[ "$count" -gt 0 ] || vg_die "the work area holds no banked files"
vg_say "    $count files"

vg_say ">>> staging with normalised metadata"
mkdir -p "$STAGE/root"
# Through a file rather than a pipe: bsdtar reports a write error when the
# extracting side closes the pipe before the trailing end-of-archive blocks
# are flushed, and `pipefail` would make that a failed assembly of a complete
# stage.
tar -cf "$STAGE/stage.tar" -C "$WORK_AREA" -T "$STAGE/members.txt"
tar -xf "$STAGE/stage.tar" -C "$STAGE/root"
rm -f "$STAGE/stage.tar"
staged="$(find "$STAGE/root" -type f | wc -l | tr -d ' ')"
[ "$staged" = "$count" ] || vg_die "staged $staged files of $count selected"

# The event files travel as plain Les Houches text. MadGraph writes them gzipped
# and every gate reads them gzipped — `vg_ensure_refdata` gzips them back as it
# unpacks — but an already-gzipped member is incompressible, so archiving them as
# they sit spends most of the archive on bytes zstd cannot touch. Decompressed
# first, the same events cost about a third less. What a gate reads does not
# change, and neither does what the byte-for-byte round-trip gate compares
# against: gzip is lossless, so those are these bytes, one encoding layer nearer.
vg_say ">>> decompressing the event files"
find "$STAGE/root" -type f -name '*.lhe.gz' -exec gzip -d {} +
sed 's/\.lhe\.gz$/.lhe/' "$STAGE/members.txt" | LC_ALL=C sort > "$STAGE/archive.txt"

find "$STAGE/root" -type d -exec chmod 755 {} +
find "$STAGE/root" -type f -exec chmod 644 {} +
# 21600 s past the epoch, as an absolute instant: `touch -t` reads its argument
# in local time, so the zone is fixed here. The value is what every cut since
# refdata-13 carries (that cut was stamped at UTC-6 local midnight); a zone east
# of UTC would put midnight before the epoch, which GNU tar refuses to archive.
find "$STAGE/root" -exec env TZ=UTC0 touch -t 197001010600 {} +

vg_say ">>> writing $ARCHIVE"
mkdir -p "$BUNDLE_DIR"
COPYFILE_DISABLE=1 bsdtar -cf "$STAGE/bundle.tar" \
  --format ustar --uid 0 --gid 0 --uname '' --gname '' --no-mac-metadata \
  -C "$STAGE/root" -T "$STAGE/archive.txt"
zstd -19 -q -f --single-thread --no-progress -o "$ARCHIVE" "$STAGE/bundle.tar"

sha="$(vg_sha256 "$ARCHIVE")"
size="$(wc -c < "$ARCHIVE" | tr -d ' ')"
printf '%s  %s\n' "$sha" "$ARCHIVE_NAME" > "$BUNDLE_DIR/SHA256SUMS"

vg_say "✓ $ARCHIVE_NAME  $size bytes"
vg_say "  sha256 = $sha"
if [ "$sha" != "$PINNED_SHA" ]; then
  vg_say ""
  vg_say "!!! the manifest pins $PINNED_SHA"
  vg_say "    The work area's contents changed. Update [refdata].sha256 in"
  vg_say "    $VG_MANIFEST and publish the new archive before the fetch path works."
fi
