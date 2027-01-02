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
* **Wave 1 dispatched** from f543d963, thirteen sessions, each on its own machine:

  | ID | session |
  |---|---|
  | G1 | `session_01Cw9Vet9uoa8ycKDt7cKQXS` |
  | G2 | `session_01Cw9VewRHMUvuJug8zFuNZt` |
  | R1 | `session_01Cw9VewsCKYPMd1rwfE4BQF` |
  | R2 | `session_01Cw9Vet8h8HreoHvg5QWMKY` |
  | M0 | `session_01Cw9VeuHVUjWuYbETEmKg4z` |
  | M2 | `session_01Cw9Vet1kAtSs71x7Nmj9vZ` |
  | M3 | `session_01Cw9Vesx2gAE6dG4UaodGCH` |
  | U1 | `session_01Cw9Vevv3CQq9DnGFPggXLb` |
  | C1 | `session_01Cw9VeuhPfo3NMa4AiFmS9S` |
  | S1 | `session_01Cw9Vet8t2nxJn9Tr1N7BBy` |
  | S2 | `session_01Cw9VeuRNW1TTMxDVjUa6kM` |
  | X1 | `session_01Cw9VevFQ1TyGE3isGEUoEC` |
  | H1 | `session_01Cw9Vev7aDAmySFujyRAav5` |
* **Validator request.** The message from the orchestrator to `vg-planner` was refused
  (the target needs a trusted device). Nothing was sent. The user was given the text
  to relay, as [validator inputs](validator-inputs.md) at f543d963.
* **Notice 1 to the NLO manager** given to the user to relay: M2, M3, M0, U1, G1 and
  H1, the two format numbers, and the two items annotated on `feat-nlo`.
* **Format layout agreed early (M0, M2).** The grid artifact goes 30 to 31 in M1, by one
  trailing field, so that `feat-nlo`'s `MatchedArtifact`, which embeds `StoredMaxima`, keeps
  its layout (checked on `origin/feat-nlo`). M1's ldjson fields are additions inside M2's
  version 4, and M2 keeps their names free. Working basis only: the decision waits for
  M0's measurements.
* **G1 may fetch the refdata bundle** through `pixi run fetch-refdata`, to run the new results
  check over every banked row.
* **Decision [P1](decisions/P1-result-record-drops-channel-rows.md)**: ldjson schema 4 drops the
  per-configuration and the per-channel rows.
* **M2's files widened** to `proton.rs`, `hadronic.rs`, their lane code, `config_share.rs` and
  `cuts.rs`. A flavour group can hold subprocesses of several process lines, so σ per
  line cannot be read from anything a run reports today. No other wave 1 session
  owns them.
* **X1 located its cause** outside its files: `FixedBeamIntegrand::select_event`
  (`hadronic.rs`) draws an event's labels at the sampling channel's clustered scale, while
  the weight and the record use the drawn configuration's. The orchestrator read the
  code and agrees; the per-event check is X1's to finish. X1 may change `select_event`,
  its callers and the audit message. M2 and S2 were told. Labels of unchanged
  mixed-order cards may move, so a decision record follows the measurement.
* **R2's early reading of MadGraph 3.7.1, not re-checked:** `cuts.f` counts only neutrinos
  (|PDG| 12, 14, 16) as missing ET, and skips `misset` when the final state has none. So
  `misset-cut-unimplemented` describes a rule ("the model's invisible particles") that 3.7.1 does
  not have, and its cards' measured 2.7–454× needs another explanation. R2 checks older
  versions and CMS's own patches. R2 may add one CLI test file as the σ reader.
* **Decision [P2](decisions/P2-refuse-empty-integrand-after-enough-points.md)**: a looser rule than the
  item's for refusing an integrand without a passing point.
* **M3's χ² finding.** On the starting commit the run value already reads 0.55–1.70 on the item's cut
  cell. What still blows up is the per-channel value (55 090 on a cut `e+ e- > mu+ mu- e+ e-`
  card). M3 may redefine `chi2_per_dof` as the stop rule's pooled factor, if a table shows that
  it still flags the runs the old value flags for a good reason.
* **Fetch consent** is allowed to every session for the three fetches CI makes.
* **U1's model-reader version** stays at 1 only if U1 shows that no artifact written before reads
  differently now. Otherwise the affected artifacts alone are refused by name. A bump would
  refuse every existing artifact. U1 also adds `rustpython-ast`'s `visitor` feature (already
  in the lock file) and refuses a model that ships `running.py`. Decision records follow
  its evidence.

## 2027-01-02

* **R2 pushed T1's references** (31ffb1d, not merged yet). Five MadEvent seeds a row:
  `p p > e+ ve` with `mmnl = 120` gives 20.459(9) pb at `ptl = 0` and at `ptl = 1`;
  `p p > vl vl~` without cuts 8586.5(2.1) pb; the MLM Z → νν̄ sum 111.40(15) pb, with
  exactly 0 on the 0-jet line. The orchestrator recomputed the means, spreads and χ²/dof
  (0.34–1.32) from the table, and the author and trailer are right.
* **How MadEvent bounds τ (R2's reading, not re-checked):** the cuts only set the scale
  of the 1/s map, and there is no hard lower limit. Without a cut, a resonance gives a
  Breit–Wigner map over the whole range. Without a resonance either, the edge is 1 GeV, so
  the 9.5e6 pb of `p p > e+ e- / z` measures that edge and is not a reference. T1 keeps
  refusing that last case, as today.
* **Decision [P3](decisions/P3-reproduce-isoem-nearest-neighbour-rule.md)**: photon isolation
  from leptons reproduces MadGraph's off-by-one.
* **Decision [P4](decisions/P4-misset-counts-neutrinos-and-refuses-other-invisibles.md)**: `misset`
  counts neutrinos, and dark-matter final states stay refused. The validator request
  gained fact 9 about the seven bbDM cards.
* **R1's D1 and V1 oracles (progress message; gate not run, not re-checked).** With the
  decay-chain refusal lifted in a scratch edit, every boson-stitched row and the HNL chains
  agree with MadGraph per diagram. Of the fermion-stitched rows, three agree, and the three in
  which the line must reverse across the stitch panic in `helas/eval/layout.rs:767`. So D1
  must fix the orientation before it lifts the refusal for fermion stitches. For V1, a `$` on
  a core beside identical particles already agrees in both pairings.
* **G1 merged** (b8be4c8c, as b0e4cc31). Authors, trailers and scope checked. Re-run by the
  orchestrator: the four scripts; the mutation that keeps the previous seed's `results.dat`
  (caught); a commit that tracks `target/junk` (refused); and a broken call at
  `validate_hadronic.rs:5832`, which the old clippy step passes and the new one fails. Not
  re-run: the 36 fresh MadGraph values and the census of the banked rows.
  - Closed: `ci-does-not-refuse-tracked-ignored-files`, `release-latest-flag-unset-across-lines`,
    `build-sh-reports-success-without-results`, `madevent-generators-accept-empty-results`.
  - Kept, `needs-user`: the two items that ask for a pull request that goes red.
  - Readings accepted: "the highest semver tag" is the highest *final* version; the size
    limit of 1 MiB covers every tracked file, with a list of exceptions by exact path. A
    new table over 1 MiB needs a line in `scripts/check-tracked-files.sh`.
  - Filed from Found: `release-v02-branch-lacks-latest-rule`,
    `hadronic-sigma-reference-lacks-unequal-beam-entry`; the `libgammaUPC` finding went into
    `madevent-seed-drivers-drop-failed-compiles`. `gen_pta_windows.sh` on the bundle was
    already filed (`pta-windows-need-full-mg-work-area`). The three copies of
    `silence_madgraph_ui` go to Y1.
* **Decision [P5](decisions/P5-chi2-per-dof-over-the-residuals-own-variance.md)**: the pooled χ²/dof fails
  the condition set for it (it drops the warning on all 13 flagged runs of a heavy-tailed
  card), so it is used for channels only. Runs and parts get a form with the residual's own
  variance. M2 writes the sentence into schema 4's notes.
* **Gate after G1's merge**, on b7274491 in a checkout without the submodule: format and both clippy
  lines clean, 2620 passed, 0 failed, 30 ignored, and the four scripts pass.
* **C1, U1 and R1 handed back.** Authors, trailers and scope checked; one claim of each is being
  re-run before its merge. R1's and U1's branches carry one merge commit each without an
  `Assisted-by` line (77af018f, bdc93194), and H1's has one too (146454b8). They hold no
  content of their own and were already pushed, so nothing was rewritten.
* **Decisions [P6](decisions/P6-undeclared-antiparticles-without-a-reader-bump.md) and
  [P7](decisions/P7-refuse-models-with-running-py.md)**, both from U1's work. U1 also adds the
  variable `VIBEGRAPH_CVMFS_SETS`, which its brief asked for; the default is unchanged.
* **C1 merged** (a3bc6f37). Re-run by the orchestrator: the whole census, 4.1e7 points, with 0 flat
  rungs and 0 lost points in all 14 rows, and the two tests. The worst gap of the uncut
  five-body row reads 8.0e-2 here and 2.5e-2 in the report, with `target-cpu=x86-64-v3`. It is
  5.0 roundings here and at most 11.4 there, so the reading as rounding stands. The
  mutations were not re-run. Closed: `ladder-draw-branches-on-rounding-residue`. Filed:
  `topology-ladder-constructors-accept-bare-massless-pole`.
* **P5 corrected.** M3 found that counting a run's empty iterations makes its χ²/dof read 35–74 on a
  card with a rare cut. They are left out of the run value again. M2 has the new sentence.
* **U1 merged** (6487c899). Re-run by the orchestrator: its 26 loader tests pass, and on the starting
  commit's sources 21 pass and the 5 named ones fail (one `match` on a new error variant had to be
  loosened for the old sources to compile). Not re-run: the CLI suite with a set at `/cvmfs`.
  Closed: its six items. Filed: `ufo-other-constructors-outside-read-statements`,
  `ufo-particle-with-only-a-negative-pdg-code`. Corrected here: the function names in
  `tooling/asset-resolution.md`. Open in P7: whether SMEFTatNLO 1.0.3 ships `running.py`.
* **M0 handed back its design.** All four recommendations accepted:
  [P8](decisions/P8-scan-maxima-command-and-one-stored-scan.md) the command and its defaults,
  [P9](decisions/P9-no-refusal-above-a-weight-threshold.md) no refusal,
  [P10](decisions/P10-two-numbers-in-the-event-file-comments.md) the event file's comments.
  The item's premise, that merged jobs under-count rare large weights, does not hold: M0 measured it on
  three grids, and a toy by the orchestrator agrees. To ask through the user: what `vg-simshop` saw, and
  whether something downstream drops repeated events.
* **R1 merged** (13f33c92). Re-run by the orchestrator: the chain oracle as pushed and the 12 charged
  rows pass. With the chain refusal lifted in scratch, 11 refused rows agree and the 3 that R1 names
  (`udx_to_lm_m_lxw`, `ud_to_ub_b_dz`, `udx_to_lmz_m_lxw`) panic at `helas/eval/layout.rs:767`.
  Not re-run: the HNL row, whose model is not committed. For D1: orient the glued fermion line as a whole,
  or keep refusing it by name; add `gen_chain_jamps.py` to `pixi.toml` and
  `validation/generate_references.sh`. For Y1: `toy-ufo-models.md` still calls the Majorana and FNV toys
  refusal fixtures without a MadGraph row, and `standalone_jamps.rs` has rows for both.
* **G2 merged** (05a6c7e4); the README conflict was resolved by keeping all three toy sections. Re-run by
  the orchestrator in MadGraph 3.7.1 itself, on the negative-order toy: `fw~ fw > xw xw xw` has 9 diagrams
  at `QED==1`, 12 at `QED<=1` and 16 at `QED>-1`, and `xw xw > xw xw QED==0` has 3. So G2's Found 1 is real:
  `==` gives a **wrong cross section without a message** on a model with negative orders. Not re-run: the
  mutations, and the amplitude gates. Closed: its five items. Filed:
  `order-equality-keeps-diagrams-madgraph-drops` (high), `order-above-negative-value-keeps-too-many`,
  `helicity-filter-keeps-vanishing-interferences`.
* **Added to the sprint:** the first two of those, given to G2, which already has the fix measured. D1 and
  V1 start from its branch, since they share `diagrams/`.
* **X1 merged.** Re-run by the orchestrator: `cli_reweight_fixed_beams` passes 3 of 3, and with
  `select_event` back on the sampling channel's scale all 3 fail, on 73 of 200, 98 of 198 and 95 of 199
  events, as reported. Not re-run: the label comparison behind
  [P11](decisions/P11-fixed-beam-labels-at-the-weights-scale.md). Four commit hashes in the report were
  off in the last digit and are corrected. Closed: `fixed-beam-reweight-audit-names-wrong-cause`.
* **M0's numbers re-run** with a release binary built here: of 10 000 events a job, 66, 59 and 100 are
  copies at today's recipe and 12, 11 and 11 at truncation 0 and `share*16`, as its report says.
* **Wave 2 started early for two sessions** whose inputs are merged: D1
  (`session_01Cw9VetUwnRo6PVumKAgsjL`) and A1 (`session_01Cw9Ves3ssgCTf6o6yp9FsY`).
  The `cut_decisions` re-run on R2's head 3f1556c6 passes, with 0 of 240 decisions different on both
  controls. R2 is merged when its own gate result is in.
* **S2 merged.** vibegraph is right, and the banked MadGraph sample is an unlucky draw
  ([P12](decisions/P12-exact-angle-reference-for-two-samples-rows.md)). Checked by the orchestrator with an
  amplitude of its own and the events of refdata-15: σ 7.196023 against 7.196024 pb, the bank at p 3.0e-3,
  and exact samples failing against it on 15.8 of 20 seeds. Not re-run: the census of vibegraph's own
  seeds. Conflict with X1 in `validate_samples.rs`: the deleted census stays deleted. Closed:
  `ee-to-wpwm-angular-shape-disagrees-with-madgraph-sample`. Filed: `banked-samples-share-one-random-stream`,
  `exact-references-for-two-body-rows`; the MadEvent reproducer is in `madevent-default-survey-bias.md`.
* **`smeftsim-charged-cp-odd-contacts-have-no-row` closed** by R1's two rows. Re-run by the orchestrator:
  `bg_to_twma_ctwim` and `bxg_to_txwpa_ctwim` agree with MadGraph, 2016 graph entries each, worst 6.9e-16.
* **R2 merged** at 3f1556c6, before its last gate result was in: it adds tests, tables and generators and
  changes no source file. Re-run by the orchestrator: `cut_decisions`. Not re-run: the MadEvent cross
  sections and R2's own σ readers. For T1: the comments on `refuse_misset_floor` call MadEvent's τ minimum a
  limit, and it is only a scale of the map. V1's brief is written.
* **A1 found that neutral vertices are wrong too,** at real coefficients. Filed and added to A1:
  `vertex-momentum-signs-wrong-on-neutral-fermion-vertices` (high). Not re-run by the orchestrator yet.
  V1 is running (`session_01Cw9Vet6AaWVCSvWZWZdXek`), and the briefs of T1, K1 and M1 are written.
* **Hermetic gate on 13f33c92** (G1, C1, U1, M0 and R1 merged), run by the orchestrator without the
  submodule: `cargo fmt` and both `clippy` forms clean, 2648 passed, 0 failed, 32 ignored, and the four
  script self-tests pass.
* **R2 is complete.** Its gate on b13f1859 passes in both checkouts, 2637 passed and 0 failed, and the three
  proton σ readers pass. Only its report changed since the merge.
* **H1 merged** (72caaf3c): the memory limits already held on the starting commit, and the session adds one
  heap test and no production change. The item is closed after the orchestrator's own run of
  `g g > g g g g g`. Not re-run here: card 986 (9.0 GB) and the mutation. For P1: the channels phase took 616 of
  805 s on `p p > 5j --check`, and adds no memory.
* **Hermetic gate on 4ff66068** (G2, X1, S2 and R2 added), run by the orchestrator without the submodule:
  `cargo fmt` and both `clippy` forms clean, 2690 passed, 0 failed, 32 ignored, script self-tests pass.
* **S1 merged** (08bf1e6c): the scale offset of `uux_to_ccx_emmm_qcd0` is MadEvent's, and
  `two-to-six-scale-spectrum-offset-vs-madevent` closes by its second branch. Checked by the orchestrator, in
  MadGraph's source: `super_auto_dsig_group_v4.inc:805` builds `P1` and line 842 passes `PP`; and `checkbw`
  clears only the flags of the current configuration, so those of another one survive. Not re-run: the
  numbers, which need a dump that takes 35 minutes, and the corrected MadEvent. Filed:
  `validation/event-record-scale-census-first-call`. S1 goes on with the defect register, its dump writer and a
  comment.
* **D1, interim.** Fermion stitches are in (85e2255) and being gated. The heavy-neutral-lepton model could not
  be downloaded there: the session's permission check refused it, and nobody worked around that. Its two rows
  become "unmeasured" and go on the close-out's list for the owner.
* **A1, interim, before its fix** (8bf79330). Re-run by the orchestrator: all 26 rows of the bilinear toy model disagree
  with MadGraph, the worst graph of each by 0.3 to 2.1 in relative terms, and `u d~ > s+ z`'s |M|² by 35%. The toy
  turns on many structures at random couplings, so this is the size of the error class and not of a
  published result. The fix, uncommitted there, is reported to bring all of them into agreement.
* **P1, interim.** The channels phase is the group draw's calibration: |M|² of every flavour group at 2000 fixed
  points, one at a time on one thread. Nothing is computed twice. It may evaluate them in lanes and on all
  threads, in `calibrate_group_draw_in_scope` only, with artifacts byte-identical. Fewer points would cut more
  but move every fixed-seed number, so that is not done.
* **H1's item closed.** The orchestrator's own run of `integrate --check` on `g g > g g g g g`, release build of
  72caaf3c at `-j 4`, ends with rc 0 after the channels phase at a peak RSS of 1 070 224 kB, against 1 037 736 kB in
  H1's report and the limit of 2 GB. The heap test reads 21.7 MB over 18.3 MB, as reported.
* **V1, interim.** Item 1 is pushed (528f71a2) and not merged: each process line vetoes its own `$` list, where
  such cards were refused. Its numbers, not re-run yet: `dy_two_lists` 481.93(24) against MadEvent's 481.89(34)
  pb over 5 seeds a side; 96 other cards enumerate to identical artifacts. Read by the orchestrator: the flat
  list that the reweighting still takes only feeds its refusal of every `$` card.
* **V1, interim.** Item 2 is pushed (712cae98): each pairing amplitude of identical decay products has its own veto, and
  the cut weights are shares of the vetoed amplitudes. Its numbers, not re-run yet: `cut_decays = T` gives
  124.46 ab over 5 seeds, where R2 measured 124.4; `zev_veto` in single mode pulls by -0.32, and in the default mode it
  deviates by +0.67%, as the registered deviation without the veto does (+0.82%). Its full gate has started.
* **G2, second part, merged** (4cd48a13): `ORDER==v` spends its value vertex by vertex, and a negative value under
  `==` or `>` is refused ([P14](decisions/P14-refuse-negative-values-under-equals-and-above.md)). Both items are
  closed. The counts 9, 3, 12 and 16 are the ones the orchestrator read from MadGraph before. Re-run
  by the orchestrator: both test files pass as merged, and without the change the three named tests fail, on the
  eight rows of the report. Releases v0.2.2 to v0.5.1 are affected, only on a model with a negative
  order; no banked row has one.
* **The orchestrator's mistake, found by G2:** merge 05a6c7e4 committed a MadGraph model cache,
  `py3_model.pkl`. It is removed and such files are now ignored. No other merge added a file that is in
  neither parent.
* **A1, interim.** Its matching of charged vertices to their conjugates now leaves 11 model families unmatched, from 73
  models before. A refusal by name for the rest is declined: `d~ s a` alone would stop every new-physics Drell–Yan
  card of SMEFTsim's general model, which is right today at real coefficients. Vertices whose partner is
  split over two couplings get the sum; those with no partner in the model are refused. One public model that is
  wrong at its default card, 2HDM, is to be compared with MadGraph before and after.
* **For the owner's list.** MadGraph runs a UFO's Python when it imports it, so the sessions' permission checks refuse
  to run downloaded models. Not measured for that reason: 2HDM_UFO, Vector_Triplet and X53 (A1), and the
  heavy-neutral-lepton model (D1). Nobody worked around it. A1 uses its own toys, and the MSSM of the pinned
  MadGraph with complex mixing matrices.
* **S1's follow-ups merged.** The stale on-shell flags are in the defect register with a MadGraph-only reproducer, and
  their outcome is [P13](decisions/P13-do-not-reproduce-stale-on-shell-flags.md). Filing upstream is the owner's, and the
  reproducer must first run on MadGraph's latest release. The dump writer is about 17 times faster on one
  channel, with an identical dump. Read by the orchestrator, not re-run.
* **D1 merged** (a3ab9487): decay chains that stitch a boson, a Dirac fermion or a Majorana run, where they were
  refused. The refusal had hidden a double-counted diagram (`n n Z` with both decaying: 4 where MadGraph has 3),
  also fixed. The item stays open for the heavy-neutral-lepton rows and the 38 private cards. Filed:
  `validation/c-odd-structure-on-identical-dirac-pair-accepted`. D1 goes on with colour flows through epsilon and
  sextet vertices, which run now without a check and are refused if that fails, and a committed σ gate. V1 may start
  its third item. The orchestrator is re-running the rows, with and without the re-orientation.
* **A1, interim.** The fix is committed (7901e1ff): 137 standalone rows agree with the list of known disagreements
  empty, by its report. A vertex whose partner is split over two couplings will take the partner's own terms, which
  needs no change in `helas/eval/run.rs`. The orchestrator asked for tests with one of the couplings switched off.
* **A1 corrects its census:** `MSSM_SLHA2` has the defect at its default card, on the pseudoscalar Higgs coupling to
  two different charginos, where the sign is wrong. Its first message said none, and the orchestrator had passed
  that on. It measures `b b~ > x1+ x2-` against MadGraph, before and after, on the model's own card.
* **M3 merged** (dde9e44f): an integrand that no point passes is refused early (P2), and one iteration can no longer set
  χ²/dof (P5). `vegas-printed-chi2-overflows` is closed; `zero-weight-integrand-runs-to-point-cap` waits for the user's
  wording. Filed: `validation/quoted-error-too-small-when-a-spike-is-missed` (high) and
  `performance/reported-stage-sized-from-empty-pilot-iterations`. The orchestrator re-runs the command-line tests with and
  without the rule.
* **D1 checked** on a3ab9487 by the orchestrator: 9 chain tests pass, with the worst graph of every printed row below 1e-13;
  without `orient_fermion_lines` three of them fail, as reported. Not re-run: the two MSSM cross sections.
* **M3 checked** on dde9e44f by the orchestrator: both command-line tests, the 6 support refusals and 121 budget and VEGAS
  tests pass; with the give-up test disabled both command-line tests fail, as reported.
* **I1 dispatched early.** It was planned after M1, but it owns `support.rs` and the report in `budget.rs`, which neither M2
  nor M1 touches. The private cards are not in valdb, so it works on public signed cards.
* **A1, interim: the charged-coupling defect is worth 37%** on `b b~ > x1+ x2-` with the MSSM of MadGraph's own tree at its
  default card (9.365 against 6.816 fb; 6.818 after the fix). Split partners now bind, on 12 rows of a new toy.
  Filed: `validation/one-directional-vertex-loses-diagrams` (high). The compile refusal covers what remains, and a
  warning names models whose vertex has no conjugate. The orchestrator re-runs the cross section itself.
* **The 37% is confirmed** by the orchestrator, from its own MadGraph directory and cards: `b b~ > x1+ x2-`, 1500 GeV, 5 seeds
  a side, 9.3609(20) fb here before the fix and 6.8162(28) in MadGraph 3.7.1. Which releases have the error is for A1 to say. For the
  release notes, and for the owner to judge whether it needs a patch release before v0.6.
* **Hermetic gate on 9ad76251** (H1, S1, G2's second part, D1 and M3 added), run by the orchestrator without the submodule:
  `cargo fmt` and both `clippy` forms clean, 2710 passed, 0 failed, 32 ignored, script self-tests pass.
* **V1's first two parts merged** (7e0a80eb as 2a57b2a8): each process line vetoes its own `$` list, and a vetoed card's
  pairings are weighted by their vetoed amplitudes. Its gate: 2698 passed, 0 failed. Closed:
  `onshell-veto-lists-differing-per-line-refused`. `onshell-veto-with-pairing-weighted-cut-refused` waits only for two private
  cards. Filed: `feature/same-process-number-with-different-veto-lists-refused`. Part 3, a veto on a decay, is running.
* **I1, interim.** The effective sample is the relative error in disguise, so it refuses cancelling cards whose errors are honest.
  Decision [P15](decisions/P15-accept-cancelling-cross-sections-with-a-warning.md): count on |w|, accept with a warning,
  no early end. `effective_points` and `support_points` go into the result record after M2. `feat-nlo` has
  signed weights and inherits this: for the next NLO notice.
* **The user answered (2027-01-02).** P3 is confirmed: reproduce, and write an upstream report. P4: a run-card flag may add
  dark-matter codes if CMS patches MadGraph to count them. MadGraph has no such list for cuts; MadWeight has one.
  **The validator request has been relayed by the user;** its answer comes on `steering/sprint-p-inputs` of valdb.
* **V1 checked** on 2a57b2a8 by the orchestrator: 22 veto and pairing tests pass, and every required row of
  `cli_onshell_veto` agrees with MadEvent, as do the four rows of `onshell_veto_list_rows` (`dy_two_lists` 481.93(24) against
  481.89(34) pb). Not re-run: `zev_veto`. The orchestrator's first try failed on a full disk, and then on a PDF set
  missing from its checkout.
* **The validator has answered,** through `vg-planner`: 79 cards, 11 models and the facts
  ([summary](validator-inputs.md#the-answer)). The orchestrator read the `setcuts.f` diff, the per-subprocess σ and three cards. One line of
  the message was wrong: stock MadGraph does not reject every bbDM event, it skips the cut. **P4's flag will be built:** CMS does
  patch MadGraph. Wave 3 starts: L1–L4 dispatched.
* **M2 merged** (81334f8f as 081e2a93): **wave 1 is complete.** Its gate on 86b77650: 2710 passed, 0 failed, 32 ignored; its banked
  layer (`validation/validate.sh`) is still running. One conflict, the import list of `integrate.rs`, resolved by the
  orchestrator. Closed: its four items. Filed: `hygiene/second-signal-test-races-under-load`,
  `feature/diagram-artifact-lacks-a-sets-process-line`, `hygiene/zeroed-part-prints-140-decimal-zeros`. For the owner:
  valdb's `gpdb/parse.py` has to read schema 4 before the next campaign. T1 and M1 dispatched.

* **L4, interim.** MadGraph's rule for a decay without nested parentheses, from its source and 23 cards. Decisions
  [P16](decisions/P16-drop-a-decay-without-a-parent-with-a-warning.md) (drop with a warning) and
  P17 (sum equal lines with a warning; reversed below). L4 commits after D1 and V1.
* **I1: the four CMS cards missed a region.** Their refusals were right. P15 is amended so that it does not accept such a run.
  The orchestrator unfolded the four tables itself and found the same single iterations.

* **L1, interim:** MadGraph 3.7.1 repeats 0.3748(20) pb on card 408, as vibegraph reads; 3.5.7 reads low like the 2.9.18
  reference. Suspected: a false Z pole in the older `get_channel_cut` (`genps.f`). One seed each so far. Allowed: the
  upstream tag v2.9.18, in scratch.
* **The user reversed P17 (2027-01-02):** [two lines that give one process stay an error](decisions/P17-refuse-two-lines-that-give-one-process.md),
  which says that MadGraph counts the process twice. L4 was told before it built anything. The LQLQ cards stay refused, with this reason.
* **Hermetic gate on 081e2a93** (all of wave 1, D1's first part, V1's first two), run by the orchestrator: fmt and both clippy
  forms clean, 2732 passed, 0 failed, 32 ignored, script self-tests pass. **M2 checked** by hand: on `p p > z j` with `p p > z j j`
  and `ptj2min = 30` the record gives line 1 as zero, "ptj2min = 30 needs 2 jets and the final state has 1". Z0 rehearses CI.
* **L3, interim: the 4% on the vector-like-lepton cards is gone at head.** Card 787, 5 seeds a side: 8.593(10)e-4 pb against MadGraph
  3.7.1's 8.574(11)e-4. Probably fixed by #321 (v0.4.1), which is being tested by reverting its line. The readings in
  the item are from v0.2.2 and v0.3.0. L2 is told to read the current head first.
* **A1, interim:** the charged-coupling defect also hits vertices of bosons alone (`W H+ A` in every 2HDM type model). Fixed on
  its branch, 14 rows. Asked for: one σ before and after, no silent four-fermion contact, and a trial cherry-pick onto v0.5.1.
* **M2's banked layer is green** on 86b77650 (`validation/validate.sh`): 3283 passed, 0 failed, 120 ignored. Of 220 measured cells 215 pass
  and 5 are warnings that the manifest does not enforce. The samples row of `ee_to_mumua` (KS p = 0.004) is a standing one: the
  manifest's own diagnosis puts the error in the banked sample. M2 archived.
* **L4, interim:** built and tested, waiting for D1 and V1 in `chain.rs`. Card 98 without its duplicate lines reads 610.5(5) zb, and half of
  MadGraph 3.7.1's double count is 610.8(4): the dropped W decay and the factor of two are both confirmed. For the merge of D1 and V1: both
  texts of the `chain-jamps` entry in `validation/manifest.toml` are kept.
* **L3 merged** (5cc03b6b, the report only). The 4% on the vector-like-lepton cards was the floor on the decay window's width, which
  #321 removed in v0.4.1: head agrees with MadGraph 3.7.1 at 1.0022(17) and 1.0017(15) on cards 787 and 142, and putting the floor back gives
  3.4%. Closed: `vlferm-4321-to-4b-reads-high`. Checked by the orchestrator: its public top chain reads 975.6, 976.8 and 975.5(1.1) µb on
  three seeds, MadGraph 977.1(5). Two follow-ups go to L3 after D1 is merged: the σ row, and four concepts that still describe the floor. For the
  close-out: cards with a very narrow forced line, last read before v0.4.1, are worth reading again.
* **L2, interim:** on card 195 the diagrams (21456) and |M|² (four classes, 1e-12) equal MadGraph 3.7.1's. The current code still reads about 6.19 pb
  (one short seed). 3.7.1 on the whole card is running. Allowed: MadGraph 2.6.5 and Python 2.7, in scratch.
* **I1, interim: the spike of the refused VBS card 709 comes from the automatic τ map.** `--map-tau log` gives 10⁵ effective points where the
  default gives about 12. The limit in [P15](decisions/P15-accept-cancelling-cross-sections-with-a-warning.md) is now max(1/2, 3/(k+2)). A change of the automatic rule is a
  separate piece after I1's hand-back. The orchestrator repeats the comparison with another PDF set.
* **The orchestrator repeated I1's comparison** on the reduced 709, with PDF 247000 and 300k × 8: seed 1 reads −169.9(1.0) ab with
  `--map-tau log`, and 0.0 effective points (refused) with the default. Seeds 2 and 3: see the entry below.
* **V1 item 3 merged** (c0123e5c): a `$` on a decay vetoes that decay's own lines. Authors, trailers and scope checked; no private
  content. Its gate: 2735 passed, 0 failed. Closed: `onshell-veto-on-decay-refused`, and `onshell-veto-with-pairing-weighted-cut-refused`,
  since cards 54 and 53 integrate with their own PDF at −1.1% (error 2.4%) and +0.3% (2.7%) of MadGraph's σ. `zh_h4l_veto` stays in plain `cargo test`
  although its test takes 210 s: it is the item's oracle. Its five seeds sit at +2.4 and twenty others at +0.7.
* **D1's last part merged** (75737434): test rows, references and a toy model only, no library code. Its own gate is still running, so the
  orchestrator gates the merge. D1's MadGraph runs on the private chain cards were refused by its permission check and left. L4 and L3 may now finish.
* **V1 checked and archived.** E1 dispatched: enumeration of the large cards.
* **The reduced 709, three seeds by the orchestrator** (PDF 247000, 300k × 8): −169.9(1.0), −169.6(0.9) and −171.3(1.1) ab with `--map-tau log`. The
  default is refused on all three, with 0.0, 9.5 and 6.4 effective points. Seeds agreeing do not show that the value is right: I1's MadGraph number does.
* **V1 item 3, checked on the merge:** the two new toy rows with a veto inside a decay agree with MadGraph per graph and helicity to 5e-14, in every
  pairing, and 4 tests pass.
* **E1, interim:** card 703 now enumerates in 95 s (65 minutes when the item was filed). What follows is slow and large: the reweight verdicts per
  parameter, and a result record that repeats the 327 MB summary. Decided:
  [P18, the record drops the rows per diagram](decisions/P18-enumerate-record-drops-per-diagram-rows.md). E1 may edit `reweight/poly.rs` after A1.
* **Hermetic gate on 219c146f** (V1's item 3 and D1's last part in), run by the orchestrator: fmt and both clippy forms clean, 2735 passed,
  0 failed, 32 ignored, script self-tests pass.
* **A1, interim: `b b~ > w+ h-` in the MSSM is 41 times too high in every release up to v0.5.1**, and right on A1's branch
  ([item](../../sprints/v06-backlog-sweep/decisions/P22-charged-vertices-follow-madgraphs-reading.md)). The orchestrator repeats it. The user is asked about a patch release.
* **The orchestrator repeated A1's `b b~ > w+ h-`:** 713.3, 714.3 and 713.6(4) fb on three seeds of the sprint's code without A1's fix; MadGraph 3.7.1
  gives 17.43, 17.41 and 17.43(2) fb. The user was asked about a v0.5.2.
* **L1 merged** (48343a93, the report only). The 9% and 7% on cards 408 and 410 come from MadGraph 2.9.18, whose channel weight at
  `sde_strategy = 2` has a false Z pole at 9.55 GeV. vibegraph over a refined 3.7.1: 1.0020(9) and 1.0010(14). The three lines exchanged between the
  releases move the loss with them. Closed: `dy1j-low-mass-reads-high`. For the validator: 27 of the sprint's cards have a reference from a release
  with that weight, 25 of them with an unmeasured loss.
* **L1's register entry merged** (38d557d2), with a caution on `sde_strategy = 1` as a cross-check. Left unexplained there: card 411's gridpack
  σ is 1.4% above 3.7.1's. The orchestrator ran card 408 once: 377.21(36) fb, L1's number for that seed. L1 archived.
* **P1 merged** (2b2c5ddb): the channels phase takes 3.2 times fewer instructions on `p p > 4j`, and 1.7 to 1.8 times less CPU on 5j; artifacts unchanged on its
  four cards. Authors, trailers and scope checked. Its gate: 2740 passed; its run without the submodule had 1 failure, the known race of the
  second-signal test, to whose item a second cause was added. Closed: `channels-phase-dominates-five-jet-setup`.
* **P1 checked on the merge:** `p p > j j j` with the per-event scale, built before and after: the same `grid.bin.zst` digest (538105fe…) at `-j 1` and
  `-j 4`, and the channels phase goes from 0.27 s to 0.15 and 0.10 s. With fixed scales the phase does not run, so a check there shows nothing.
* **A1, interim:** its seven production commits apply to v0.5.1 without a conflict in production code, and the library compiles there; nothing was tested there.
  New and high: [some four-fermion contacts are silently wrong](sessions/A1-report.md#contacts-of-four-fermions), neutral tensor
  contacts included. A second piece for A1, after its hand-back.
* **L3's second part merged** (703d593e): the σ row `ttx_wb_narrow`, which reads +0.014(52)% of MadEvent at head and +3.5% (pull 66, failed) with #321's line
  reverted; five concepts corrected. Test code, references and bundle only. Authors and trailers checked; the process is the one the orchestrator ran
  for L3's first part. The banked run in the next rehearsal covers the row. L3 archived.
* **Hermetic gate on 1fc82623** (P1 and L1 in), run by the orchestrator: fmt and both clippy forms clean, 2743 passed, 0 failed, 32 ignored.
* **L2, interim: on card 195 the 2.6.5 reference looks low, not vibegraph high.** MadGraph 3.7.1 on the full card, one survey seed: 6.05(12) pb; vibegraph at head, one
  cheap seed: 6.37(16); the gridpack's 2.6.5: 4.454(82). Diagrams agree for all 255 subprocesses, and |M|² of 2.6.5, 3.7.1 and vibegraph agree on `uu` and `ud`.
  Not closed: seeds on both sides, and the reason in 2.6.5.
* **L4 merged** (d66de91c): P16 and P17 as decided. Authors, trailers and scope checked; nothing private. Its gate: 2739 passed, 0 failed, with and without the
  submodule. σ: the public card with a dropped decay 526.53(27) fb against MadEvent's 526.24(14). Closed: `decay-chain-without-nested-parentheses-refused`.
  Its last clause, a run of an LQLQ card as shipped, is replaced by the user's decision that such a card is refused. L4's own find: a dropped decay's `$` list still
  counted among the card's lists; fixed.
* **Z0's first rehearsal is green,** on 48f38d29 (all of wave 1). Every `ci.yml` and `docs.yml` command that a cloud machine can run passes: fmt, kb-lint, the scripts
  job, both clippy forms, `cargo test --locked` without the submodule (2732 passed, 0 failed), the `banked` job (3305 passed, 0 failed, 120 ignored; 215
  of 220 measured cells pass and 5 are informational), and the docs build. The PR will trigger `banked`, which took about 100 minutes here. Not run: `release.yml`, which the
  sprint changed (G1), apart from its self-test.
* **From Z0's audit of the diff:** authors right on all 228 commits; three merge commits without the trailer, as known; no file of valdb. **For the user before the
  PR opens:** the bundle describes what the private inputs say (card numbers, σ values, the one line that CMS adds to `setcuts.f`, the branch and its layout). `main`
  already names cards, σ values and the repository, but not the patch.
* **D1 finished** (370c67cb, the report only). All 38 private chain cards set up, and ten readings are on record. **The suu cards read 13% and 6.5% low.** Filed, and given to a new session **D2**:
  the event scale of that shape (high), lost resonance lines with a diquark (high), and the merged parameter (medium). Decided meanwhile: such events are still written, with today's warning,
  since σ and the final state are right. `majorana-in-decay-chain-refused` stays open. The HNL amplitude rows and the readings with PDF 325500 are done by the orchestrator, from the private inputs.
* **The user decided (2027-01-02): no v0.5.2.** The charged-coupling fix ships with v0.6. Its release notes name the defect near the top: the processes, the sizes and the releases
  affected. A1's trial showed that seven production commits apply to v0.5.1, should that change.
* **Hermetic gate on 04a70365** (L3's row and L4 in), run by the orchestrator: fmt and both clippy forms clean, 2747 passed, 0 failed, 32 ignored. **L4 checked** with that build:
  the nested-parentheses warning on a public card, and the refusal of card 98, which
  names lines 1 and 2, the 56 shared subprocesses and both dropped decays. Card 98 ran from a scratch copy, because its `import model` is a path on its author's disk.
* **D1 checked, and its main worry is gone.** The orchestrator ran five of its cards on their own PDF set, 325500, which D1 had replaced by 325300. The suu cards go from 0.872 and 0.935 to
  **0.961(19) and 0.996(12)**, VLQ from 1.040 and 1.048 to 1.013(15) and 1.005(7), HNL from 1.017 to 1.005(9). The event scale item goes from high to medium, since only the toy shows it, and
  D2 takes the resonance lines first. The HNL amplitude rows agree with MadGraph to 1.6e-14 with the privately supplied model. Five seeds a family are running.
* **Five seeds on the chain cards,** run by the orchestrator on their own PDF sets: HNL 84 1.008(8), LQ 100 1.000(5), VLQ 498 1.012(14), suu 555 0.998(6), suu 114 0.958(17). The last is 2.5 standard
  errors low. Its error is the survey's (1.7%), ours is 0.3%, so only a refined MadGraph run can settle it. TypeIII 112 follows, with a stand-in for the restriction file that the inputs lack.
* **D2: the event scale of the sextet shape is not our error.** It replayed 10 000 MadEvent events in each of two setups. With `first-call-unpermuted-momenta.patch` applied to MadEvent, all 10 000 agree
  in merge sequence and scale. Against stock MadEvent the rest is the registered deviation on permuted first calls (H1) and stale on-shell flags (P13). So `coupling/` stays as it is, and D2 adds a per-event
  test and the size of the effect. D1's own pair of mean scales (0.550, 0.523) is not reproduced, because its setup is not on record.
* **T1 merged** (a85809c6). Authors and trailers checked; its report's claim about MadEvent's `smin` read in the source by the orchestrator, and true for proton beams. [P19](decisions/P19-integrate-a-card-without-an-energy-floor.md),
  [P20](decisions/P20-drop-three-refusals-that-rest-on-madevents-smin.md) recorded. Its two items stay open until cards 58, 199 and 351 have run at their full multiplicity. K1 dispatched.
* **E1 handed back** (ba523e5f): card 703 enumerates in 1.3 GiB instead of 3.5, byte for byte the same files; the W + 4 jets walk does a twelfth of the work. **Not merged yet:** P18 is missing (the record is
  streamed, not smaller), and A1 merges first. Both asked for.
* **I1 merged** (66380af8), [P15](decisions/P15-accept-cancelling-cross-sections-with-a-warning.md) with it. 709 and 764 are a missed region at high ŝ, which `--map-tau log` cures. **Open: MadGraph reads 709's subprocess 4% below
  `log`** (−182.6 ± 0.5 against −189.74 ± 0.24 ab); a folding of σ̂ with the PDFs gives −188.0 ± 0.7. I1 thinks MadGraph's own 1/τ² draw is low. The orchestrator asked for the same comparison in slices of ŝ, where the
  draw cannot miss the top, and for the same test on card 195 (L2). Five items filed; the automatic rule is I1's next piece.
* **Card 114, allowed by the user.** MadGraph 3.7.1 run by the orchestrator, stock and with the first-call patch. First seeds: 17.06(2) and 16.88(3) zb, against 16.78(4) here and 17.52(30) on record.
  So the record was high, and 1% is the registered deviation.
* **E1 built P18** (81fc84bb, not merged): card 703's record is 628 KB instead of 134 MB, its peak 1.3 GiB instead of 3.6. The merge with A1 is rehearsed, with a test. It waits for A1.
* **D2, interim:** 180 MadEvent events replay with the same intermediate lines, mothers and colours, and the joint distributions agree over five seeds. [P21](decisions/P21-leave-out-a-nested-diquark-line-that-showers-reject.md):
  one line is left out where Pythia 8 rejects MadEvent's own file.
* **TypeIII 112, five seeds:** 489.9 ± 1.2 fb against 492.6 ± 0.2 on record, 0.994(2). Every chain family now has five seeds. What is left of `majorana-in-decay-chain-refused` is the campaign run.
* **A1, interim: the four-fermion contacts matter for a real model.** SMEFTsim's charged `O_lequ3` fills helicities that should be zero. So the fix is required for v0.6. A1's first piece waits for one gate line.
* **I1's slices disagree, and its explanation of the 4% is withdrawn.** In four slices of ŝ, `log` agrees with the folding of σ̂ to 0.6%, and MadGraph (2 seeds so far) is 1 to 4% lower in every slice. Slicing recovers a third to a
  half of the gap. Ruled out by I1: PDF knots and interpolation, the scales, the η cut, and the matrix element at a fixed 4 TeV. Open: MadEvent's 1/σ² weights, its statistics, or a real difference with proton beams.
* **Gate on 1761d9b1** (T1 and I1 in), run by the orchestrator: 2771 passed, 0 failed, 32 ignored; fmt, both clippy forms and the script tests clean. T1's claims rerun with a release build: Z to neutrinos without cuts integrates at 8.53 nb on
  three seeds (default scale), and `p p > e+ e-` without cuts is refused with the photon named.
* **D2 merged** (d846465d). Authors, trailers and scope checked. [P21](decisions/P21-leave-out-a-nested-diquark-line-that-showers-reject.md) extended to what was built. Its items stay open for: card 114's
  tighter seeds, a TypeIII card as supplied, and the gluon pair nested on both sides, where 13 of 100 events still fail in Pythia.
* **D2 corrects itself** (590b5ed7, merged): a pair of heavy quarks with nested diquark decays on both sides fails in Pythia on the public toy too, 173 of 300 events, and listing neither inner diquark makes it worse. What decides it is
  whether the two outer particles share a colour line. Decided: where they do not, the event leaves out all four of these lines, as the starting commit did, and is counted in the warning. D2 builds it.
* **`shat-floor-ignores-mmnl` closed.** The orchestrator ran CMS card 58 whole, with all its multiplicities (W and up to four jets, MLM): **472.4 ± 6.1 pb against 472.7 on record.** Cards 57, 328 and 329 are the same process list
  in other `mmnl` slices, and T1 showed that they set up. Cards 199 and 351 follow; the job that held them ran into its two-hour limit.
* **D2 finds the cause one level up: our colour flows.** With two epsilon pairs, the colour reduction (`helas/color/factor.rs`) can pair an epsilon of one decay with an anti-epsilon of the other, so events carry colour lines that
  MadGraph's never have. |M|² does not see it. With the order corrected, Pythia reads 300 of 300 where 173 failed, with all intermediate lines but P21's. So the orchestrator's decision to leave out four lines is **withdrawn**, and D2
  makes the fix, with MadGraph's own flow set as the oracle.
* **`sextet-to-four-body-event-scale-differs` closed.** On the toy the scale agrees with the patched MadEvent on 10 000 of 10 000 events (D2). On card 114 three more seeds at 0.2% were run before a time limit ended the job:
  all eight give 16.82 ± 0.05 zb against 16.89 ± 0.02 for the patched MadGraph 3.7.1, 1.3 standard errors.
* **M1, interim:** `scan-maxima` and grid format 31 are built, with the full gate and the banked layer green on c1cb130e (3342 passed). It has resolved the conflicts with T1, I1 and D2 and repeats the gate. Merges into `integrate.rs`
  and `generate.rs` wait for its hand-back.
* **A1's first piece merged** (2403120f): charged vertices take the coupling and the structure MadGraph binds. [P22](decisions/P22-charged-vertices-follow-madgraphs-reading.md). Authors, trailers, scope and file sizes checked. Three items closed:
  `charged-non-vector-vertices-bind-own-coupling`, `conjugate-vector-current-fallback-silent` (refused by name now), `fermion-vertex-momentum-parity-compensation-unexplained` (the counterexample was found and fixed).
  `vertex-momentum-signs-wrong-on-neutral-fermion-vertices` lacks its row on a public model, which needs MadGraph to import a download. A1's full `validate` ended with 11 failures from two stray directories of its own; without
  them the four binaries pass. The rehearsal repeats that layer.
* **The contacts are larger than thought:** SMEFTsim's scalar and tensor operators together are off by 10% in σ since v0.2.3 ([item](sessions/A1-report.md#contacts-of-four-fermions)).
* E1 is told to merge and hand back.
* **Gate on 861ebadd** (D2 in), run by the orchestrator: 2784 passed, 0 failed, 32 ignored, the rest clean. **`param-card-without-the-merged-parameter-refused` closed:** TypeIII cards 540, 541 and 543 pass `integrate --check` with
  their param cards as supplied, where the build before D2 refuses 541 for `mtrm`. Their restriction files are stand-ins, since the inputs lack them. The gate on A1's merge is running, then both MSSM cross sections.
* **I1, the gap on card 709's operator is explained:** MadGraph reads low, because it weights iterations by (mean/error)². With fixed points and the survey combined by points it gives 299.2 ± 0.3 ab where we have 298.7 ± 0.4
  (Σ|w|, one seed a slice on its side, five running). The orchestrator confirmed the weighting in 3.7.1's `dsample.f`. I1's runs used 3.5.7, the version of the pixi environment; one run with 3.7.1 is asked for. Its part on refinement is an
  inference. Next for I1: a proposal for the automatic τ rule.
* All six TypeIII cards (112's siblings 113, 539–543) pass `integrate --check` as supplied, with stand-ins for their restriction files.
* **Gate on 2b602d25** (A1 in), run by the orchestrator: 2858 passed, 0 failed, 33 ignored, the rest clean. Private cards 154 and 870 (`Pseudoscalar_2HDM`): 12 vertices between bosons change, no Yukawa one. Card 894 (`g2HDM`): 18 between
  bosons and 6 Yukawa.
* **M1 merged** (499accf3): `scan-maxima`, one stored scan, grid format 31 ([design](../../events/production-maxima-scan.md)). Authors, trailers and scope checked. Closed: `stored-maxima-scan-chosen-once`,
  `new-subcommand-reorders-global-options`. Its `validate.sh` still runs on 38d055fe (green before on c1cb130e). Grid files hold nothing in the order of colour flows, so D2's coming fix needs no format change. For a revert of
  P10 (59169c4) two checks in later tests go with it.
* **A1's cross sections repeated** by the orchestrator, release build of 2b602d25, MSSM default card, 1500 GeV, three seeds: `b b~ > x1+ x2-` 6.813, 6.810, 6.812 (±0.004) fb against MadGraph's 6.816 ± 0.005; `b b~ > w+ h-` 17.427, 17.428,
  17.428 (±0.011) fb against 17.42 ± 0.02.
* **The private two-Higgs-doublet cards do not move with A1's fix**, on the processes tried: card 154 (one seed, its missing-energy cut left out because K1's work is not in) and the zero- and one-jet lines of 894 for h+ give the same σ to
  every printed digit before and after. Cards 155 and 870–874 have 154's process. Not tried: 894's two-jet line and its h- lines. So no CMS card in hand is known to change; the vertices that change need a pseudoscalar beside a charged Higgs boson.
* **A1, contacts, interim:** the fix agrees with MadGraph 3.7.1 in σ where v0.5.1 is 8.4% high and 7.6% low ([numbers](sessions/A1-report.md#contacts-of-four-fermions)). Told to hand back without the two rows
  on downloaded models, which wait for the user.
* **Gate on f4c04b45** (A1 and M1 in), run by the orchestrator: 2879 passed, 0 failed, 33 ignored, the rest clean.
* **Correction.** The orchestrator had said, here and to A1 and the user, that format 31 makes every older grid unusable. It does not: grids back to format 24 are read. What protects users is the stored |M|² of each grid. Two MSSM grids from
  before A1's fix are refused by `generate` and `scan-maxima` with "this build computes a different matrix element"; a format 30 grid of an unaffected process is accepted.
* **`scan-maxima` tried by the orchestrator** on `b b~ > x1+ x2-`, 20 000 events: with integrate's scan the largest weight is 2.377 times its maximum and 85 records repeat an event; after `--max-truncation 0 --scan-points share*16`, which took
  3 s, 0.997 times and no repeat, at 19.6% acceptance instead of 45.8%.
* **D2's colour-flow fix merged** (f5c927ab). Two pairs of diquark decays gave 20 colour flows where MadGraph has 8; the epsilon tensors of one decay are now paired with each other, and both tables agree per flow and helicity. |M|² and σ do
  not change; events of such processes since v0.2.0 could carry colour lines between the two decays. Of 1213 processes compiled by the tests only the two in question change. `events-with-a-diquark-lose-their-resonance-lines` closed.
  Authors, trailers, scope and the code of the rule read by the orchestrator. Two hashes in its message have a wrong last digit: the commits are 13f2eafa and e4c1b474.
* **E1 merged** (dd02023c): `enumerate` deduplicates each side of a process line before it walks the product, writes its files as they are serialized, and its record counts diagrams where it listed them
  ([P18](decisions/P18-enumerate-record-drops-per-diagram-rows.md)). 141 cards: 136 identical files, 5 refused alike. Closed: `ssww-enumerate-oom-in-teardown`, `four-jet-enumeration-walk-serial`. Filed: the single-thread encode. Authors,
  trailers and scope checked. The orchestrator's gate runs on D2 and E1 together.
* A1: grids of v0.5.1 with the contact defect are refused by the probe too (off by 3.4e-1 with both operators, 2.9e-3 for the tensor alone). Grids hold the probe since v0.2.1 (format 24), and older formats are not read, so no old grid of an
  affected process is usable. Its final gate on the contacts is running.
* **Gate on 5b50a09e** (A1, M1, D2, E1 in), run by the orchestrator: 2886 passed, 0 failed, 33 ignored, the rest clean. D2's two chain rows print 8 flows. **E1 on private cards**, before against after: 154, 703 and one line of 894 give the
  same files, drawings included; only the build's version differs in `parameters.json` (checked on 154). Card 703: peak 4.48 → 4.01 GB, CPU 657 → 520 s. D2 and E1 archived.
* **I1's proposal for the automatic τ rule:** `log` in place of inverse-square from four final-state legs on, with a table of 20 processes. Two measurements asked for before a decision: growing operators at two and three legs, and one blended
  map in place of any rule. Its claim of a σ at half its value on `u u > u u g g` was not reproduced by the orchestrator at MadGraph's default cuts (auto is 2 to 8 times noisier there, and agrees); its card is asked for.
* **Card 199 whole** (Z to neutrinos with up to four jets, HT above 600), one seed of the orchestrator, stopped at one hour before its 3% target: 29.9 ± 1.5 pb, MadGraph's record 32.42(5). 1.7 standard errors low; its iterations scatter from
  23 to 34 pb. Automatic chose the logarithmic map already, because the card bounds HT from above. Card 351 follows.
* **K1 merged** (6e31a990): `misset`, `missetmax`, photon isolation, and the run-card entry `pdgs_as_neutrinos`, which the user allowed in P4. All 26 families of cut decisions agree with `cuts.f`, and five σ rows. Card 154 is 0.9989(18) of
  MadGraph 3.7.1 over five seeds. Closed: `misset-cut-unimplemented`. Two refusals of P20 stay until rows with a capped `smin` are banked ([P23](decisions/P23-two-smin-rows-compare-with-madevent-capped.md)); K1 does that next. Filed: the
  sampling of 425 and 427, and the modulus that `madevent_seeds.sh` records. The upstream draft on isoEM is ready for the user.
* **`u u > u u g g` against MadGraph 3.7.1,** 13.6 TeV, default cuts: 157.5(4) nb. Here at a small budget over three seeds: automatic 162(10), `log` 159.8(30).
* **The automatic τ rule is decided** (P24, I1 writes it with the code): `log`, with inverse-square kept for exactly two final-state legs without a whole-state resonance. I1's second table withdrew the line at four legs: a dominating
  operator makes `log` 1.8 to 4 times better at three legs already, and no two-leg process loses on inverse-square, a contact included. Rejected: `log` everywhere, which takes about 1.5 times as long on `b b~` for no gain; and an even blend of the two maps, which
  falls to 0.31 of the better one on card 709's operator.
* **`u u > u u g g` is settled:** I1's card has `mmjj = 100`, and on the orchestrator's card I1 gets the orchestrator's numbers. With the pair-mass cut, inverse-square at a small budget is refused on some seeds and reads low by up to 4 to 5 of
  its own errors on the worst. The code does not use such a cut for the floor of ŝ (item).
* M1's `validate.sh` on 38d055fe (with T1, I1 and D2's first part): 3379 passed, 0 failed, 120 ignored; 215 of 220 cells pass, 5 are warnings not enforced. M1 archived.
* **K1's second part merged** (1849b9ca): the two refusals of [P23](decisions/P23-two-smin-rows-compare-with-madevent-capped.md) are gone, with references from the capped runs (pulls +0.4 and 0.0), each removal a commit of its own. The seed
  records name σ and the modulus and refuse a run where they differ. All 602 results files of the reference bundle pass, so no committed reference is affected, and `madevent-seeds-records-the-modulus-for-signed-processes` is closed on the
  day it was filed. `extract_sigma.py` still reads the modulus column; `build.sh` refuses a signed row before it.
* **The pair-mass floor joins the sprint** (orchestrator, on I1's request): dijets with `mmjj ≥ 1000` are refused on today's default, so inverse-square for two legs is safe only with it. One commit, before the new rule. The rule stands on the
  weak-boson cards: there the bound alone leaves inverse-square 20% low or refused. Seven banked rows change map, all with a lepton pair and a jet or a matched top pair.
* **Gate on 0b5413ab** (K1's first part in), run by the orchestrator: 2898 passed, 0 failed, 33 ignored, the rest clean.
* **Card 351 whole** (Z to neutrinos with up to four jets, MLM), one seed stopped at one hour: 23.92 ± 0.43 nb against 25.19(6) on record, 2.9 standard errors low. By jet count 10.464(36), 6.24(11), 3.72(19), 2.41(25), 1.08(27) nb. The
  two-jet line alone gives 4.073(16) nb, so the merged run seems to undersample the high multiplicities. Under study, with MadGraph 3.7.1 on single lines.
* Card 425 does not gain from the τ map: automatic is `log` already ([item](../../backlog/performance/two-photon-two-jet-interference-samples-badly.md)). Card 351's three-jet line alone gives 2.553(45) nb, in agreement with the merged run's
  2.41(25).
* **Card 351, the two-jet line alone:** 4.073(16) nb here, 4.072(15) nb in MadGraph 3.7.1 with the card's own run card and parameters. The matrix elements and cuts are right; the merged run's low two-jet part is sampling. MadGraph's three-jet
  line follows.
* Card 351's three-jet line in MadGraph 3.7.1: 2.439(9) nb, one seed; here 2.553(45), one seed, 2.5 standard errors high. More seeds are running, and the one-jet line on both sides.
* **Gate on 6934c8a2** (K1's second part in), run by the orchestrator under load: 2897 passed, **1 failed**, 33 ignored, the rest clean. The failure is `a_second_signal_takes_the_default_action`, a known race between two signals
  (item closed since); alone it passes 2 of 2. To be fixed in this sprint by Y1. K1 archived.
* **I1: the pair-mass floor is done** as its own commit, not yet gated. With the rule on top 8 banked rows draw new points. Old grids are refused where the floor moved, by the map digest. mmjj 1000 and 2000 dijets run on the default on five seeds; `u u > d d e+ mu+ ve vm` still needs the rule.
* **L2 so far:** in five-seed surveys by slices in ŝ, 2.6.5 reads 0.87 and 0.86 of ours on ud and uu, 3.7.1 0.98 and 0.97, against 0.6 and 0.8 over the full range: most of card 195's gap is MadGraph's survey. A remainder of 2–4% in refined runs is open. L2 is asked for a
  point-by-point comparison, which tells ours from theirs without trusting a sampler.
* Card 351 by single lines: one jet 6.494(34) nb here, 6.424(27) in 3.7.1; three jets 2.553(45), 2.534(36) against 2.439(9); four jets 1.546(93), stopped. With the merged run's zero-jet part the sum is 25.12(11) nb against 25.19(6) on record.
* **A1's contacts merged** (2dfeb706). Authors, trailers and scope checked. The item on four-fermion contacts is closed: every toy structure agrees with MadGraph or is refused, the operators are listed, the release paragraph is in the report. Filed:
  two rows that wait for the owner (answered below).
* **Card 351's three-jet line is high:** four seeds 2.576(21) nb against MadGraph's 2.439(9); MadGraph's iterations weighted by points give 2.492. By class, quark-quark to gluon and two quarks differs most, 478(11) against 417(3) pb. Two jets agree in every
  class. Single flavours are running; `u u~ > ve ve~ g d d~` agrees within 1%, 361 against 357.5 fb.
* **Gate on 9477de89** (A1's contacts in), run by the orchestrator under load: 2912 passed, 1 failed, 34 ignored; the failure is the known signal race. The contact σ repeated: 111.86(3), 131.20(4), 120.91(4) pb against MadGraph's 111.90(3), 131.22(4), 120.96(3).
* **The three-jet gap on one subprocess.** `u d > ve ve~ g u d` with card 351's cuts: 10.78(3) pb here (three seeds), 10.31(2) in MadGraph 3.7.1, 10.42 with its iterations weighted by points. With jets cut at a rapidity of 5: 9.776(50) against 9.477(14), 9.519 by points.
  Three known MadGraph effects are being tested: the iteration weighting, [the default survey](../../validation/madevent-default-survey-bias.md), and, for grouped flavours only, [the unpermuted first call](../../validation/madgraph-permuted-first-call.md).
* **The gap needs neither matching nor densities.** The same subprocess with fixed scales, jets above 10 GeV and no matching: 8.116(32) here, 7.819(14) in MadGraph. With fixed beams at 500 GeV: 1.169(5), the mean of two seeds, against 1.148(2). An integral of MadGraph's own
  matrix element over a fixed density, by neither sampler, is running.
* **I1's rule and bound are written, not landed:** the check set is accepted on five seeds throughout. `pp_to_ll_0j2j_mlm` scatters 1.4 times its quoted error with the bound, over 40 seeds; 80 more a side decide.
* **L2 merged** (a2af4293), no source change. Card 195 is explained: the record is a 2.6.5 survey without a refine. Our integrand equals 3.7.1's at 3000 of our own points (3e-11), a flat Monte Carlo agrees (0.7202(68) against 0.7188(22) pb on a slice), and so does 3.7.1 once it takes a
  fixed number of points, 0.9549(14) against 0.9562(9). Its refined runs keep 2–3% of bias. Item closed. Repeated by the orchestrator on K1's build: `u d > z z u d` with `--map-tau log` 1.4074(48) pb, as reported.
* **The three-jet gap, a third estimate:** `u d > ve ve~ g u d` at 500 GeV by flat phase space over MadGraph's own matrix element, 48 million points: 365.8(13) fb with jets above 20 GeV and 151.6(3) above 30, against 365.8(8) and 151.4(3) here. Our side is right there. Above 10 GeV
  it is too noisy to decide, 1.150(11) pb. MadEvent with fixed points is running on the card's own cuts.
* **The three-jet gap is MadEvent's adaptive sampling,** at fixed beams: with a fixed number of points (20 000 × 5, no refine, last three iterations by points) 3.7.1 gives 1.1644(5) pb at 500 GeV, against 1.148(2) from its normal run and 1.169(3) here. The same recipe on the card's own cuts is running.
* **Owner's decision:** sessions may run MadGraph on models downloaded from the CMS generator model store, and from no other site. A1 is asked for rows on SMEFTsim with a CKM phase, dim6top, `SM_Composite_Top_Ops_UFO` and, if cheap, `2HDM_UFO`; the store has all four.
* **The three-jet gap is closed on the card's own cuts.** `u d > ve ve~ g u d`, MadGraph 3.7.1 with fixed points: 10.817(14) pb, against 10.78(3) here and 10.31(2) from its normal run. Without matching and at fixed scales 8.099(13) against 8.116(32) and 7.819(14). MadEvent's normal
  run reads this process 3–5% low.
* A1's permission check refused to import the CMS store's models. The owner gave the permission to the orchestrator, who runs the MadGraph part; A1 prepares the rows.
* **MadGraph on the CMS store's models,** run by the orchestrator with A1's generator: nine rows on SMEFTsim U35, `SM_Composite_Top_Ops_UFO` and `2HDM_UFO`, all in agreement per helicity and flow, eight at 3e-15 and `t g > t g` at 2.4e-12. The amplitudes are committed (11727405), the models are not. A σ beside them: `2HDM_UFO`, `b b~ > w+ h-`
  at 1500 GeV gives 1.3590(8) pb now, 1.357(1) in MadGraph and 40.845(25) before A1. The CKM phase is thereby measured. dim6top's tensor contacts turn out to be refused, not wrong: [new item](../../backlog/feature/dim6top-tensor-contacts-refused.md).
* **A1 finished** (54ef7174 merged). The 2.4e-12 on `t g > t g` was no rounding, as the orchestrator had guessed: one point failed to conserve momentum by 6e-13 of the energy. The generator now draws such a point again. With the new point all nine rows agree within 4e-15, repeated by the orchestrator. Closed:
  `vertex-momentum-signs-wrong-on-neutral-fermion-vertices`.
* **The hygiene review starts** while I1's gate runs, in two halves because the diff has 54 000 lines: [Y1](sessions/Y1.md) and [Y2](sessions/Y2.md).
* **Y1's first commit merged** (5f5352f): the second-signal test waits for the run's own messages and has no sleep. Y1 shows 20 of 20 under load and the old failure reproduced; the orchestrator repeated 6 of 6 at load 7. Item closed.
* **Y2's findings are in,** 30 rows on its branch. Seven needed an answer, and all are accepted. The two that matter: a model whose structure names a missing leg panics since A1's work where it was refused before, and a full rebuild of the reference diagrams would stop at a signed process. Y2 fixes both.
* **Card 351 whole, second seed:** 24.59(26) nb, target met, against 25.19(6). Every part agrees with its line run alone except the four-jet one, 1.03(12) against 1.546(93): [the known weakness of parts with a thousand channels](../../backlog/performance/sampler-under-trains-thousand-channel-multiplicities.md),
  not the change that lets the card run. Card 199 cut to three jets is next, both programs.
* **Gate on 98aa6be1** (A1 finished, the signal test mended), run by the orchestrator: 2913 passed 0 failed 35 ignored, the rest clean.
* **The close-out is begun** as a [draft](closeout.md), with every decision in one list.
* **I1's gate on 1618371b:** 2920 passed, 2 failed. Both compare lanes with the scalar path share by share at 1e-9, and the new map draws points where some shares cancel and differ by up to 1.07e-8, about what one to four rounding units on one input do. No point's whole value differs by more than 4.6e-10.
  **Orchestrator's decision:** the two tests keep their limit and name the map they were written on, and a new test checks the default map's points against the point's whole value, which is what enters σ.
* **Y1's findings are in.** Three questions answered. One is about behaviour: a stop signal that reaches `scan-maxima` after its scan, while it writes, warns that nothing will be written, and then writes. **Decision:** the finished scan is kept and the message is made true.
* **I1 merged** (5161a7f8), before its `validate.sh` and `validate-mlm-sigma` runs end, so that Y1 can finish. A red row there is repaired on the integration branch. Closed: `pair-mass-cuts-give-no-shat-floor` (all three parts met) and
  `interference-only-vbs-card-refused-on-effective-sample` (709 and 764 are a region the map missed; the cost of a run that is refused late is accepted). `auto-tau-map-misses-growing-eft-terms` stays open at low priority with the two parts of its `closes_when` that are not met.
  **Repeated by the orchestrator**, 13.6 TeV, 20000 × 8, seeds 1 and 2: `p p > j j` with `mmjj = 1000` 1.2820(13), 1.2788(12) µb on the default. The older build gives 1.2797(12), 1.2787(14) on `log`, and on its default a refusal and 1.24(12). `u u > d d e+ mu+ ve vm` with lepton cuts 2.314(29), 2.341(22) fb, against 2.26(19), 2.82(60) before.
* **Card 199 to three jets:** one jet 56.3(5) fb against MadGraph's 56.35(10), two jets 1.763(36) pb against 1.764(2); three jets is running in MadGraph.
* **Waves 2 and 3 are complete.** The orchestrator's gate on 32695731: 2923 passed, 0 failed, 35 ignored; fmt, both clippy forms and the script checks clean. The second rehearsal by Z0 runs on that commit. Open until they end: I1's `validate.sh` and `validate-mlm-sigma` on 1618371b.
* **Card 199 cut to one to three jets agrees with MadGraph,** per line, two merged seeds here against a fixed-point survey there:

  | jets | vibegraph | MadGraph 3.7.1 |
  |---|---|---|
  | 1 | 56.3(5) fb | 56.35(10) fb |
  | 2 | 1.763(36) pb | 1.764(2) pb |
  | 3 | 8.01(13) pb | 8.134(7) pb |
  | sum | 9.83(13) pb | 9.954(7) pb |

  MadGraph's three-jet run hit the 2 h limit with 1 of 123 channels to go; that one was run alone (0.002 pb). Closed: `zero-tau-floor-refuses-finite-cross-sections`. Both kinds of card integrate and agree, and T1 re-read the eight scan cards. What is left of cards 199 and 351 is the
  four-jet part, which is [the sampler's item](../../backlog/performance/sampler-under-trains-thousand-channel-multiplicities.md).
* **The owner approved a warning at the top of the v0.5.1 release page** (charged couplings and four-fermion contacts, with their sizes). This session may not edit releases (HTTP 403), so the page is unchanged and the owner has the text to paste.
