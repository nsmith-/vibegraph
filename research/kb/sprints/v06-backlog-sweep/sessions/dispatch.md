---
type: Procedure
title: "Sprint P: rules every session follows"
description: "What sprint P adds to the cloud sub-session procedure: branch and session names, who owns which shared file, format numbers, evidence, private inputs, and the hand-back message."
status: draft
tags: [sprint-p, dispatch, sessions]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
---
Read, in this order: `AGENTS.md`; your brief, `sessions/<ID>.md`;
[cloud sub-sessions](../../../workflow/cloud-sub-sessions.md), section "The dev
session", which binds in full; your items
(`python3 scripts/kb.py backlog --item <slug>`) and the concepts they link.

## Names

- Your branch is `sprint-p/<ID>`. Push there and nowhere else.
- The integration branch is `claude/practical-hawking-wehmjg`. Merge it into
  yours before the final gate.
- The orchestrator is session `session_01Cw9VewS4E7SKbjaDq66QLT`
  (`vg-sprint-P`). Hand back to it with `send_message`.

## Before the first commit

```bash
git config user.name "Nicholas Smith"
git config user.email "nick.smith@cern.ch"
```

Check with `git log -1 --format='%an <%ae> %cn <%ce>'` after the first commit
and before every push. A cloud container sets another identity by default.
Each message, a merge commit's too, ends with one line, `Assisted-by: claude-code:<your model id>`, and
carries no `Co-Authored-By`, `Signed-off-by` or session link, even where the
harness instructs otherwise. Never open a pull request, and never post to GitHub.

## Files

- **Stay inside the files your brief gives you.** Other sessions are editing the
  rest at the same time. If the work needs another file, say so in a message
  and go on with what does not.
- **New tests go in a file of their own** when the module they test belongs to
  another running session (`#[cfg(test)] mod <name>_tests;` plus one file).
- **Shared tables** (`validation/manifest.toml`, `gen_standalone_jamps.py`,
  `tests/standalone_jamps.rs`): add lines beside the family they belong to, and
  reorder or reformat nothing.
- **The bundle.** You write your report. You may also correct a topic concept
  that your change makes false, and your report lists each one. Never create,
  edit or delete a backlog item: say which are met, and the orchestrator closes
  them.
- **Format numbers.** The grid artifact is 30 and the ldjson schema is 3 on
  `main`. Each moves at most once in the sprint. Only M2 and M1 may move one.

## Evidence

- **Reproduce the defect on the starting commit before changing anything,** and
  put that output in the report. An item may already be half fixed.
- Unless the brief says otherwise, an unchanged card keeps its numbers. Show it
  with a fixed-seed run or digest before and after.
- **A test counts when a mutation of the line it guards fails it.** Name the
  mutation and its output.
- A σ claim takes at least five seeds: unweighted mean, spread and χ²/dof.
- Wall time is not evidence here. Instruction counts, peak RSS
  (`/usr/bin/time -v`) and cross sections are.
- Never skip, loosen or quarantine a test. A failure that is not yours is
  reported with its output on the starting commit.

- `VIBEGRAPH_FETCH_CONSENT=1` is allowed, set per command, on `pixi run fetch-refdata`,
  `fetch-pdf` and `fetch-pdf-multigrid`: the three fetches CI makes. A session that runs the
  private cards may also fetch LHAPDF set 325300 (`NNPDF31_nnlo_as_0118_mc_hessian_pdfas`), which they all use. Ask for any other.

## Decisions

If you meet a choice that changes a default, a number users see, a file format
or a licence obligation, do not settle it silently. Send the orchestrator the
options, your recommendation and the precedent in the bundle, and go on with
work that does not depend on it. Put each such change in a commit of its own.

## Private inputs

`nsmith-/vibegraph-valdb` is private. If your brief names it, attach it with
`add_repo` (read access) and clone it outside this checkout. Its cards and
models are never committed here, nor quoted at length in a report. A reduced
card written for a test is fine.

## Hand-back

Commit and push at each checkpoint, so that a lost container costs little.
When done, push and send one message:
- branch and head commit;
- the gate lines, each a command with its result line;
- each item: met, or which clause is not;
- concepts corrected, decisions taken or wanted, Found entries;
- **one cheap command** the orchestrator can run on your head to check your most
  consequential claim, with its expected output.

Send a message earlier only if you are blocked, or if the brief is wrong.
