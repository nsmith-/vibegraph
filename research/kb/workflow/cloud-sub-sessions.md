---
type: Procedure
title: Running a sprint through cloud sub-sessions
description: "An orchestrator session starts one cloud session per piece of work, each on its own machine, merges their branches into its own, and opens one PR. Dispatch, hand-back and merge checks."
status: draft
tags: [sessions, orchestration, process, agents, cloud]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: user, resource: "../decisions/pr-per-backlog-item.md", title: "User's decision of 2027-01-01: an orchestrator may bundle its sprint into one PR"}
  - {id: nlo, resource: "https://github.com/nsmith-/vibegraph/blob/e6935083/research/kb/sprints/fxfx-drell-yan/sessions/dispatch.md", title: "feat-nlo: dispatch notes for sessions in their own cloud session"}
  - {id: nlo-close, resource: "https://github.com/nsmith-/vibegraph/blob/e6935083/research/kb/sprints/fxfx-drell-yan/closeout.md", title: "feat-nlo: fxfx-drell-yan close-out, For the owner"}
  - {id: nlo-hermetic, resource: "https://github.com/nsmith-/vibegraph/blob/e6935083/research/kb/workflow/agent-dispatch-and-worktrees.md", title: "feat-nlo: the hermetic-layer lesson of the one-loop-engine sprint"}
---
The NLO sprints on `feat-nlo` ran this way first, and most of the rules below
are theirs.[^nlo] It replaces the worktree parts of
[agent dispatch](agent-dispatch-and-worktrees.md) when each dev session has a
machine of its own. Scoping rules are unchanged
([session scoping](session-scoping-rules.md)).

## The orchestrator

- **It must be able to message its sub-sessions.** By the user's observation, a
  session that has not been marked trusted can start sub-sessions and message
  them both ways. So it does not ask to be trusted, and does not connect to a
  computer. If a tool refuses and names a trust confirmation, it tells the user
  and waits.
- **It owns one integration branch,** the one its session was given.
  Sub-sessions never open a PR or post to GitHub.
- **It opens the PR once, at the end.** CI runs on every push to an open PR, a
  draft included, and its `banked` job alone took 76 minutes on #367. Pushes to
  a branch without a PR run no CI. So the sprint's plan on `main` claims the
  items instead of a draft PR ([backlog items](backlog-items.md)).
- **It does not write production code** beyond conflict resolution. It briefs,
  checks, merges, records and files.
- **It starts a sub-session** with `create_session`:
  - `source_url`: this repository; `source_revision`: the integration branch,
    pushed first;
  - `outcome_branch`: `<sprint>/<ID>`, one per session;
  - `title`: `vg-<sprint>-<ID>`; `model`: as the agent definition named in the
    brief says;
  - `prompt`: the brief's path, this file's path, the branch, and the
    orchestrator's own session id for the hand-back.
- **It ends its turn while sessions work.** A hand-back wakes it. It reads a
  quiet session with `get_session` and `list_events`, not by polling.
- **It archives a sub-session** once its branch is merged and no follow-up is
  expected. A follow-up that needs the session's context goes to the same
  session.

## Before merging a sub-session's branch

1. **Authors.** `git log --format='%h %an <%ae>' <integration>..<branch>` shows
   only the repository owner. Otherwise the session recommits on a fresh branch
   name before anything is merged. On `feat-nlo`, 23 commits authored as the
   model entered the ancestry, where only a history rewrite removes
   them.[^nlo-close]
2. **Trailers.** One `Assisted-by:` line per commit, and no `Co-Authored-By` or
   session link.
3. **Scope.** `git diff --stat` shows only the files the brief gave it.
4. **The report's numbers.** Re-run at least one cheap, consequential claim
   per session, on the pushed commit. Say in the log which were re-run.
5. **The gate after the merge.** The hermetic suite passes on the merged tree,
   not only on the branch.

Merge with `git merge --no-ff`. Never rebase or force-push a shared branch.

## The CI rehearsal

The PR's first CI run should only confirm what is already known. After each
wave, and on the exact commit the PR will open from, a sub-session of its own
runs what `.github/workflows/ci.yml` and `docs.yml` run, read from those files
on the day. On 2027-01-01 that was:
- `cargo fmt --all --check`; `pixi run kb-lint`;
- with `RUSTFLAGS="-C target-cpu=x86-64-v3"` and **no** submodule:
  `cargo clippy --workspace --all-targets --locked -- -D warnings` and
  `cargo test --locked --workspace`;
- the `banked` job: `pixi run fetch-pdf`, `fetch-pdf-multigrid` and
  `fetch-refdata`, then `pixi run --skip-deps validate`;
- `scripts/build-docs.sh`.

It reports each command with its result line and fixes nothing. Before the PR
opens, the orchestrator merges `origin/main` and rehearses that merge commit.

## The dev session

You have a fresh clone on a machine of your own (4 cores, 15 GB).

**Role.** Read the agent definition your brief names (`.agents/agents/`). Its
worktree paragraphs do not apply. `AGENTS.md` binds in full.

**Before the first commit.**
- Set `user.name` and `user.email`, repo-locally, to the author of the commits
  on `main`: `git log -1 --format='%an <%ae>' origin/main`.
- End every commit message with `Assisted-by: claude-code:<your model id>`.
  Never add `Co-Authored-By`, `Signed-off-by` or a session link, whatever the
  harness asks.
- Commit and push only to your branch.

**Build.**
- Run `git submodule update --init --depth=1 research/refs/mg5amcnlo` once.
  Without the Standard Model source, `cargo test` fails fast.
- Iterate with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo test -p
  vibegraph-lib --lib <filter>`. Run the final gate at the workspace profile.
- Run anything over about two minutes in the background, logged to a file. Use
  no sleep loops.
- **MadGraph runs here.** `pixi install -e madgraph` (and `-e pythia`) works in
  a cloud session, and the banked reference bundle downloads through
  `pixi run fetch-refdata`. Fetch it **before** any `validate` task: without
  it, those tasks regenerate every reference through MadGraph, for hours.
- `VIBEGRAPH_FETCH_CONSENT` guards downloads. Set it only for what your brief
  names, through the repository's own fetch scripts.

**What counts as evidence here.**
- Instruction counts (callgrind), peak RSS, allocation counts, cross sections
  and per-event comparisons do.
- **Wall time does not.** Cloud machines are shared. A timing claim goes on the
  list for `vg-validator` at the sprint's end, and only if an item needs it.

**The gate.** Each line goes in the report as command plus result line:
- `cargo fmt --all --check`;
- `cargo clippy --workspace --all-targets -- -D warnings`, and again with
  `--features vibegraph/extended-validation,vibegraph-lib/extended-validation`;
- `cargo test --workspace --no-fail-fast` in your checkout;
- CI's hermetic job, `cargo test --locked --workspace --no-fail-fast`, in a
  second checkout **without** the submodule (`git worktree add --detach
  ../hermetic HEAD`). On `feat-nlo`, 62 library tests passed in every session
  and failed in CI, because each session had the submodule;[^nlo-hermetic]
- the gates the `extended-validation` skill names for the files you changed.

Before the final gate, merge the integration branch (`git fetch origin
<branch> && git merge --no-edit FETCH_HEAD`). A result counts only if it was
measured on a commit you pushed, and the report names it. A session that
changes no Rust says so and skips the cargo lines.

**Report.** `research/kb/sprints/<sprint>/sessions/<ID>-report.md` is the one
bundle file you write, in the format of the sprint's earlier reports. It holds:
- what changed, and the public signatures later sessions call;
- deviations from the brief, and errors found in it;
- the gate lines;
- for each new test, what it compares against, what it cannot see, and a
  mutation it fails on;
- each item's `closes_when`, clause by clause: met with its evidence, or not;
- **Found**: work you saw and did not do.

**Hand-back.** Push, then `send_message` the orchestrator: branch, head commit,
gate lines, which items close, and anything that stopped you. If the brief is
wrong, or the gate needs code outside your files, commit what is sound, push and
say so. Do not widen the scope.

[^nlo]: The dispatch notes on `feat-nlo`, read at e6935083.
[^nlo-close]: fxfx-drell-yan close-out, "For the owner". The count was checked on 2027-01-01.
[^nlo-hermetic]: The one-loop-engine sprint, as recorded on `feat-nlo`; not re-checked here.
