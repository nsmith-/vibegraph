---
type: Backlog Item
title: "assemble_bundle.sh's bytes depend on the host timezone and tar implementation"
description: "touch -t reads local time, and GNU tar formats headers and pads records unlike bsdtar, so refdata-13 does not re-assemble to its pinned bytes on a Linux host, despite the script's claim."
area: hygiene
state: open
priority: medium
closes_when: "assemble_bundle.sh writes the same archive bytes for the same work area under any TZ and on macOS and Linux, shown by assembling one work area under two timezones and with both tar implementations, and its comment states what the bytes depend on."
blocked_by: []
opened: 2026-11-30
tags: [refdata, bundle, reproducibility, validation]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-30}
sources:
  - {id: bundle, resource: "../../validation/refdata-bundle.md", title: "The fetched reference-data bundle"}
---
On 2026-11-30 `vg-validator` tried to re-assemble refdata-13 on a Linux host in
CET, as the first step of assembling refdata-14. It hit three problems.

- **Timezone.** `touch -t 197001010000` (`assemble_bundle.sh:131`) reads local
  time. refdata-13 was assembled at UTC−6, so its members carry mtime 21600. In
  CET the same line gives −3600, which GNU tar refuses as out of `time_t` range.
- **Tar implementation.** The comment at lines 136–140 says either tar gives the
  same bytes. It does not.
  - bsdtar writes octal header fields as six digits ending in a space
    (`000644 `). GNU tar writes seven digits ending in NUL (`0000644\0`).
  - GNU tar also pads the archive to a 10240-byte record.
  - Over 17968 members whose names, modes, ids, mtimes and content all agree,
    the archives differ from byte 104 onward.
- **zstd version.** Possibly also a factor; this was not tested.

refdata-14 was assembled with bsdtar and a pinned TZ to keep refdata-13's
conventions. Its round trip was checked on the assembling host only.

To resolve:
- Set the mtime from an absolute epoch: `touch -d @0`, or `TZ=UTC`.
- Make the header format explicit. Either pin one tar, or pass the options that
  make GNU tar match bsdtar: `--format=ustar` or `pax` with fixed numeric
  formatting, and no record padding beyond the end blocks.
- Record the zstd version the bundle was compressed with.
- See [refdata-bundle](../../validation/refdata-bundle.md) for the round-trip gate.
