# Sprint P log

## 2027-01-01
* **Creation**: `vg-planner` wrote the plan on the user's instruction to form a
  sizeable sprint that one session orchestrates through cloud sub-sessions. The
  choice of items is the planner's. The user set three rules: validator work
  last or not at all, one early request for information, and one PR whose single
  CI run should be close to passing when it opens.
* **Decision rule**: the user asked that the orchestrator make its own design
  decisions from prior experience in the bundle, note each one, and collect
  them in the close-out for confirmation. This replaced a list of questions to
  put to the user during the sprint.
* **Start** (orchestrator, `vg-sprint-P`): wave 1 briefed from main 776b77f4. The
  integration branch is `claude/practical-hawking-wehmjg`, and session branches are
  `sprint-p/<ID>`. What holds for every session is in
  [dispatch](sessions/dispatch.md).
* **M2 split.** The plan's M2 held six items. The two that live in `vegas.rs`
  (`zero-weight-integrand-runs-to-point-cap`, `vegas-printed-chi2-overflows`) became
  session M3, so that each session has one deliverable and one owner per file.
* **L1 is mostly answered already.** `dy1j-low-mass-reads-high` (2026-12-06) reports
  cards 408 and 410 at 1.090 and 1.073 against the gridpacks' MadGraph 2.9.18.
  [MadGraph defects](../../validation/madgraph-defects.md) records, from
  2026-11-22, that MadGraph 3.7.1 on the same two cards agrees with vibegraph to
  1.0016 and 1.0010, which puts 2.9.18 at fault. Not re-checked yet. L1 is left with the
  item's own clauses, per subprocess and the `m_ll` cut path. L2 and L3 must ask
  the same question first: which MadGraph version made the reference.
* **Two CI items ask for a red pull request** (`ci-never-compiles-extended-validation-targets`,
  `feature-gated-test-code-not-compiled-in-ci`). The sprint opens one PR, which should be
  green, so G1 shows the failing step locally, and the close-out asks the user
  whether that meets the clause.
