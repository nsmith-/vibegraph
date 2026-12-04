---
type: Backlog Item
title: "PDF refusal tests fail on hosts that mount /cvmfs"
description: "The CVMFS tier (CVMFS_LHAPDF_SETS) is read whenever /cvmfs/sft.cern.ch is mounted, so tests expecting a missing set to be refused find it there. 10 fail on a CERN host; CI has no cvmfs."
area: hygiene
state: open
priority: medium
closes_when: "The CLI tests isolate the CVMFS tier the way they already isolate HOME and LHAPDF_DATA_PATH (a test-only root override or switch), and the affected tests pass on a host with /cvmfs mounted."
blocked_by: []
opened: 2026-12-05
tags: [tests, hermeticity, pdf, cvmfs]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
**Seen in** sprint M's local `validate.sh` on #259 (9f8c10ee), run on a host
that mounts `/cvmfs/sft.cern.ch`.

**Affected tests:**
- `cli_first_run`: 3 tests
- `cli_pdf_cache`: 6 tests
- `cli_output_ldjson::refusals_carry_the_kind_of_what_failed`
- probably `cli_generate_proton::generate_locates_the_recorded_pdf_set_by_name`,
  which failed with "a set the data path lacks was found"

**Confirmation.** The same binaries were rerun with `/cvmfs` hidden under a
tmpfs, in a user namespace (`unshare -rm`). `cli_first_run`,
`cli_output_ldjson` and the six `cli_pdf_cache` failures then all pass. Two
other `cli_pdf_cache` tests, the "without a home directory" ones, then fail
with a spawn EINVAL. That is an artefact of the fake-root namespace.

**Mechanism.** `cache/lhapdf.rs` resolves sets through a CVMFS tier rooted at
the constant `CVMFS_LHAPDF_SETS`, with no override, so a test cannot take that
tier away. CI runners don't mount cvmfs, so CI never sees this.
