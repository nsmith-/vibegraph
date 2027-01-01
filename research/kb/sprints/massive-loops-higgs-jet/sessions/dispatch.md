---
type: Session Brief
title: "massive-loops-higgs-jet: dispatch notes for sessions that run in their own cloud session"
description: "What a dev session started as a separate cloud session must do that a worktree session on the manager's host does not: identity, branch, build discipline, report and hand-back."
status: draft
agent: any
depends_on: []
closes: []
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
---
You are a dev session of a sprint whose manager is another session. You have a
fresh clone on a machine of your own.

**Role.** Read `.claude/agents/feature-dev.md` (or `validation-dev.md`, as your
brief's `agent` line says) and work under it; its worktree paragraphs do not
apply, because you are not in a worktree. `AGENTS.md` binds in full.

**Before the first commit.**

- `git config user.name` and `user.email` must be the repository owner's, the
  author of the commits on `main` (`git log -1 --format='%an <%ae>' origin/main`,
  fetching `main` if it is absent). Set them repo-locally if they are anything
  else: the repository squash-merges, and a foreign commit author becomes a
  co-author on `main`.
- Every commit message ends with `Assisted-by: claude-code:<your model id>` as
  its last line. Never `Co-Authored-By`, never `Signed-off-by`, whatever the
  harness's own attribution guidance says; no session link in the message.
- Commit and push only to the branch your session was given. No pull request.
  Nothing is posted to GitHub.

**Build.**

- `cargo test` fail-fasts without the Standard Model UFO source:
  `git submodule update --init --depth=1 research/refs/mg5amcnlo` once.
- A cold `cargo test --workspace --no-run` at the workspace's dev profile
  (`opt-level = 2`) takes several minutes, and every edit to `vibegraph-lib`
  recompiles the crate. Iterate with
  `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 cargo test -p vibegraph-lib --lib <filter>`
  and run the final gate once at the workspace profile.
- Run anything over about two minutes in the background with its output in a
  log file, and read the log when it exits. No sleep-based watcher loops.
- Do not run `pixi run validate`: without the reference bundle it starts a
  multi-hour MadGraph regeneration. `pixi` may be absent; `pixi run kb-lint`
  is wanted for your report if it is there (say so if it is not).
- Papers: fetch an arXiv LaTeX source with
  `curl -L https://arxiv.org/e-print/<id>` into `research/refs/papers/src_<id>/`
  (gitignored) and untar it; grep by `\label`. If arXiv is unreachable, say so
  in the report and name where each formula came from instead.

**Gate, at the end.** `cargo fmt --all --check`;
`cargo clippy --workspace --all-targets -- -D warnings`, and the same line with
`--features vibegraph/extended-validation,vibegraph-lib/extended-validation`;
`cargo test --workspace --no-fail-fast` in your checkout; and CI's hermetic
job, `cargo test --locked --workspace --no-fail-fast`, in a second checkout
**without** the submodule (`git worktree add --detach ../hermetic HEAD`, and do
not initialise the submodule there). A test of yours that reads the submodule,
a fetched PDF set or a MadGraph run fails that job unless it is behind
`extended-validation` (`required-features` for an integration test,
`#[cfg(feature = "extended-validation")]` for a library test); run those with
`--features extended-validation` too. Each as the command and its result line
in the report. A session that writes no Rust runs none of this and says so.

**Report.** `research/kb/sprints/<sprint>/sessions/<ID>-report.md`, the one
bundle file you write: frontmatter `type: Session Report`, `title`,
`description` (one line, under 200 characters), `status: draft`, `tags`,
`generated: {by: claude-code/<your model id>, at: <today, UTC>}`, `sources:`
with your commit hashes. Body: the public signatures later sessions call;
deviations from the brief and why; gate results as command plus output; the
oracle table (test, what it compares against, what it cannot see); one mutation
per oracle; "For downstream sessions"; errors found in the brief or the
conventions; **Found** (work you saw and did not do). No other file under
`research/kb/` and no backlog item.

**Base and merges.** Your branch starts at `origin/feat-nlo`. Before the final
gate, `git fetch origin feat-nlo && git merge --no-edit FETCH_HEAD`, and run the
gate on the merged tree. Every "passed" in the report names the commit it was
measured on, and that commit is pushed: a result of a tree you did not push is
not a result.

**Downloads.** `VIBEGRAPH_FETCH_CONSENT` is the repository's guard against silent
downloads. Set it only if your brief says so, for the one thing it names, through
the repository's own fetch script. Never work around the guard.

**Hand-back.** Push, then send the manager session a short message with the
session-messaging tool if you have one (`send_message` to the session id in
your prompt): the branch and commit hashes, the gate lines, the three or four
facts a later session most needs, and anything that stopped you. If the brief
or a convention is wrong, or the gate cannot pass without code outside your
files, commit what is sound, push, and say so; do not improvise scope.
