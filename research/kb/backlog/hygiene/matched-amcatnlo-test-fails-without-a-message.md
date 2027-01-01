---
type: Backlog Item
title: "validate_matched_amcatnlo fails without saying why"
description: "When the command it spawns fails the test prints the empty standard error; with --output-ldjson the error is a JSON line on standard output, so a missing PDF set fails in 0.1 s with no message."
area: hygiene
state: open
priority: low
closes_when: "A failing spawn in validate_matched_amcatnlo (and the tests built like it) shows the command's error object, and a missing reference PDF set is named."
blocked_by: []
opened: 2027-01-01
tags: [nlo, validation, diagnostics, tests]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: log, resource: "../../sprints/fxfx-drell-yan/log.md", title: "fxfx-drell-yan manager's log"}
---
`vibegraph-cli/tests/validate_matched_amcatnlo.rs` asserts the spawned command's
success with `stderr_of(&output)` as the message. The command runs with
`--output-ldjson`, which writes the error as an object on standard output, so the
assertion's message is empty.

Seen in the banked layer on the manager's host: `NNPDF30_nlo_as_0118_nf_4` was not in
the worktree's `validation/pdf`, both tests failed in 0.1 s with a blank panic
message, and the cause had to be found by reading the test. `validate_fxfx_sigma`
and the other tests that spawn the command with line-JSON output are built the same
way.
