# one-loop-engine log

## 2026-12-31
* **Creation**: Sprint folder created.
* **Plan, stage A**: the manager (claude-code/claude-fable-5-2) wrote decision
  E1, the module skeleton with its conventions (`vibegraph-lib/src/oneloop/`),
  and the briefs of L1, L2 and R1, on the user's instruction to start a general
  one-loop engine and to run new feature work beside the nlo-fixed-order
  sprint's long validation runs. No person has approved E1; it stays `draft`.
  Stage B is planned when the survey of the amplitude code's seams is in.
* **Audit** written from an Explore survey of the amplitude code's seams.
* **Stage A dispatched**: L1 (scalar integrals) and L2 (tensor reduction) each
  in a cloud session of its own (branches `claude/one-loop-L1`,
  `claude/one-loop-L2`, forked at `bb38edb`), R1 (COLLIER tables) in a worktree
  on the manager's host.
* **R1 landed** and was merged; the manager re-ran the generator's `--check`
  on the merged branch (446 scalar and 99 tensor entries reproduced). The
  conversion to the module's normalisation is as the brief expected (constant
  plus `π²/6` times the double pole), verified against closed forms. COLLIER's
  own error estimates proved unreliable on some points (one regular box off by
  4.5e-6 with an estimate of 5e-20), so the tables choose between its two
  branches by an independent quadruple-precision reduction and OneLOop, and
  each tensor entry carries that measured error. L1 and L2 were told the tables
  are on the sprint branch, to compare against after their hermetic oracles.
* **Plan, stage B**: the design (`pipeline/one-loop-engine-design.md`) and the
  briefs of U1 and G1; both dispatched to cloud sessions of their own
  (`claude/one-loop-U1`, `claude/one-loop-G1`). The later sessions are briefed
  when these report.
* **L1 landed** (cloud session, `claude/one-loop-L1` at `981f1e8`) and was
  merged; the manager re-ran `oneloop::` (19 pass) and the COLLIER comparison
  (pass) on the merged branch. All 359 in-scope table entries agree to 1.9e-14
  except one at 5.8e-12 that the table itself flags; the 87 out-of-scope ones
  are refused. API: `oneloop::scalar::ClosedForm::new(mu2)`.
* **Open, for the owner: the dilogarithm crate's licence.** E1 named `polylog`
  without checking its licence, which is LGPL-3.0-only against the workspace's
  MIT OR Apache-2.0 (the manager's error; found by L1). It is used for the real
  and the complex `Li₂`. The alternatives the manager looked at:
  `scirs2-special` (Apache-2.0, has a complex dilogarithm, 18 direct
  dependencies), `so-special` (MIT OR Apache-2.0, real Spence function only,
  so the complex case would need the three-mass triangle rewritten or an
  in-tree continuation), or an in-tree complex dilogarithm against the
  no-hand-written-primitives rule. Until the owner decides, `polylog` stays on
  the sprint branch and nothing here is a release.
* **L2 landed** (cloud session, `claude/one-loop-L2` at `a4f6f9d`) and was
  merged. API: `tensor::reduction::reduce`, `tensor::contraction::contract`,
  values with an error bound. It did not compare with COLLIER (no table at
  hand when it finished); L3 does, and measures the bound against real error:
  L2 reports it overstating by 10² to 10⁵ at rank four. Brief correction (from
  L2's report): the shift-covariance oracle cannot see the metric tensor's
  sign or symmetry factor in the contraction; the propagator-cancellation
  tests do.
* **L3 dispatched** to a cloud session of its own (`claude/one-loop-L3`).
* **G1 landed** (cloud session, `claude/one-loop-G1` at `15f521c`) and was
  merged. `oneloop::diagrams::enumerate_loops`; the counts equal MadLoop's own
  generation before its Furry and flavour-merging steps on nine processes, and
  a second enumeration in the tests agrees diagram by diagram. It left one
  convention open for N1: the sign of an open fermion line that runs through
  the loop.
* **N1 briefed and dispatched** to a cloud session of its own
  (`claude/one-loop-N1`).
* **L2's COLLIER comparison landed** (`claude/one-loop-L2` at `d32f33a`): it
  acted on the manager's note about the tables after its first hand-back and
  wrote `tests/oneloop_tensor_reference.rs`, the file L3 was briefed to write.
  No disagreement with the table: worst relative error by rank 1 to 4 is
  9e-13, 2e-11, 3e-10, 1.3e-8; the seven full tensors agree to 2.2e-14; on the
  Gram sequences the error never exceeds the bound. L3 was told to build on
  that file and keep to what remains: the joining constructor, the recommended
  stability cut with its rejected fractions, and the coefficients L2's test
  cannot see (massive boxes' low ranks).
* **L3 reported** (`claude/one-loop-L3` at `127a910`): the joined library
  agrees with COLLIER everywhere compared; `oneloop::tensor_integrals`; a
  stability cut of 1e-2 on the relative error bound rejects under 1% of
  massless-box points. Not merged yet: its test file collides with L2's of the
  same name, and the L3 session was asked to fold the two.
* **U1 landed** (cloud session, `claude/one-loop-U1` at `82e778c`) and was
  merged. `ufo::loop_model::LoopModel`. Its findings that shape the rest: a
  counterterm coupling is a vertex factor with `g²/16π²` inside, multiplying
  the same `(4π)^ε r_Γ` as the loop integrals at `μ = MU_R` (read from
  MadGraph, not yet tested by a pole cancellation); a coupling counts once per
  allowed loop content; counterterm vertices attach to a loop's external
  structure, so their evaluation reuses the loop's attached currents; the
  counterterm vertices need `loop_sm`'s own tree model, not the interned `sm`;
  `loop_sm`'s four-gluon `R2` exists only in the 't Hooft–Veltman scheme.
* **Q1 (colour) briefed and dispatched** to a cloud session of its own
  (`claude/one-loop-Q1`). C1 (counterterm attachments) now waits for N1, whose
  attached-current driver it reuses.
* **L3 landed** (`claude/one-loop-L3` at `879e003`, folded with L2's test) and
  was merged. It corrected its own first figure: the 1e-2 cut loses under 1%
  only on the massless box; a one-mass box with a fixed first propagator loses
  36% at rank four. Taking the best of the four cyclic choices of first
  propagator brings every scan to at most 1.1%. No rescue method is needed
  next; the missing piece is a library function making that choice: **L4**,
  briefed and dispatched to a cloud session (`claude/one-loop-L4`). L3 also
  found that L2's table test passed with a NaN finite part in every `C_0`; the
  folded test catches it.
* **The dilogarithm licence is decided.** The owner answered in the L1
  session: keep `polylog`, extend `THIRD-PARTY-NOTICES`. L1 did that
  (`claude/one-loop-L1` at `9722644`: the notice, the relink recipe, both GNU
  texts, the `--version` test, one README sentence), merged. Recorded in
  [E1](decisions/E1-in-tree-tensor-integrals.md). For close-out:
  `tooling/licensing.md` describes only the MadGraph material and needs a
  section on this dependency.
* **Q1 landed** (cloud session, `claude/one-loop-Q1` at `6c1dc05`) and was
  merged. `oneloop::color`: `BornColor::loop_diagram` / `.counterterm` give
  `⟨C_f|C_choice⟩` exactly (complex rationals: each `f` brings an `i`), equal
  to explicit SU(3) contractions on all 319 loop diagrams of nine processes
  and on every counterterm attachment; `attach_counterterms` reproduces
  MadLoop's own attachment list on the same nine (banked from its generation
  code, `validation/madgraph/loop_counterterms.json`). The overlaps carry no
  symmetry factor, closed-line or pairing sign, nor counterterm multiplicity.
  The leg-order convention of a counterterm vertex is fixed here and binds the
  session that evaluates its Lorentz structure: `attachment.roots[s]` stands
  in slot `s`. Nothing yet checks that a colour chain is paired with the right
  kinematics; the assembled amplitude's first gauge check must.
  Deviation: `helas/color/colorize.rs` was refactored (the walk takes vertices
  and propagators, so that a cyclic graph can use it), not only added to. The
  manager re-ran the 98 colour unit tests on the merged branch; the banked
  colour gates (`validate-color-cf`, `validate-color-flow-tags`,
  `validate-amplitudes`) are owed and run with the banked layer on this host
  once the MadGraph reference queue has finished.
* **L4 landed** (cloud session, `claude/one-loop-L4` at `2efccf2`) and was
  merged. `oneloop::integrate_numerator(mu2, &propagators, &offsets,
  &numerator, Accuracy { target, cut })` reduces from the first cyclic choice
  of first propagator whose bound meets `target` and returns
  `Unstable { best, cut }` when none meets `cut`. Through it L3's table is
  reproduced cell by cell (one-mass box at 100 GeV, rank four, cut 1e-2: 36.3%
  lost with a fixed first propagator, 0.9% with the best). For the assembly:
  use `Accuracy { target: 1e-2, cut: 1e-2 }`; in a sum of diagrams do not drop
  a point at the first `Unstable` (the cut is relative to that one integral):
  take `best.estimate`, add up the errors and compare with the amplitude; add
  up numerators over the same propagators before integrating, since every call
  reduces anew.
* **R2 briefed and dispatched** on the manager's host: MadLoop points for the
  first-scope processes with b and t forbidden, per helicity where MadLoop
  gives it. The nlo-fixed-order sprint's M1 banked MadLoop points with the
  heavy loops in; those serve its pole comparison but not this engine's finite
  parts. V1 is now the comparison alone.
* **N1 landed** (cloud session, `claude/one-loop-N1` at `caae4ff`) and was
  merged (one conflict, the visibility of `used_color_indices`, which Q1's
  refactor and N1 both touched). `oneloop::numerator::LoopWalk::compile` /
  `.evaluate` give each diagram's numerators per colour chain as polynomials in
  `q`, in the tree evaluator's convention, so that the loop amplitude is
  `i/(16π²)·(4π)^ε/Γ(1−ε)·Σ colour·Σ_r N·T`. The open fermion line through the
  loop takes no extra sign (derived, then tested by one rule on 844 opened
  loops, 7.5e-13). First physics out of the engine: the vertex correction of
  `e+ e- > u u~` reproduces the analytic provider's poles per diagram and
  helicity (2.3e-15), and its finite part once `−2 C_F` is added, which is the
  rational term the counterterm session must supply. The ghost box has no
  oracle of its own. The manager re-ran `oneloop::` (82 passed) and `helas::`
  (310 passed) on the merged branch.
* **C1 and P1 briefed and dispatched** to cloud sessions
  (`claude/one-loop-C1`, `claude/one-loop-P1`), in parallel. P1's first stage
  needs no counterterms: the unrenormalised loop sum's poles against the
  insertion operator on every first-scope process, which for the four-parton
  processes is the first test pairing the engine with the colour-correlated
  Borns. Its second stage waits for C1's merge.
* The banked validation layer is running on the merged branch (`e491858`) in a
  worktree of its own on the manager's host (`/home/user/wt/validate`), so that
  merges into the main checkout do not change its sources mid-run. A first
  attempt in the main checkout was stopped for that reason.
* **R2 landed** (manager's host) and was merged:
  `validation/oneloop/madloop_reference.json`, MadLoop with b and t forbidden
  on the seven first-scope processes (four massless flavours) and with a
  massless b on four of them, eight points each, summed and per helicity, and
  **split into loop part, `R2` and UV counterterm** per point and helicity
  (keys `loop_single_pole`, `loop_finite`, `r2_finite`, `uv_single_pole`;
  MadLoop's own `SKIPLOOPEVAL` build reproduces `R2 + UV` to 8.1e-14). The
  split parts are not gauge invariant separately: compare them only with HELAS
  polarisations at the banked momenta. Forbidding b and t removes their
  counterterms with their loops; the UV pole is exactly `−n β₀(4)`. The
  manager recomputed each process's finite part from its helicity rows and the
  UV pole from `n β₀`. Two corrections to the brief: `u u~ > g g` and
  `u g > u g` see no quark loop at all, so only `g g > g g` and the four-quark
  processes test the size of a light-quark loop (hence four-quark points at
  five flavours); and the brief's pole measurement of what `/ b t` does was
  blind, the UV part alone shows it. `u u~ > z g` needs complete light
  doublets (one flavour's axial triangle is anomalous); its finite part
  differs from M1's by the b–t splitting (inferred, not measured). The next
  finer oracle, not banked: MadLoop's per-loop-group interference
  (`ML5_0_LOOPRES`).
* **C1 landed** (cloud session, `claude/one-loop-C1` at `fc96ffc`) and was
  merged. `oneloop::counterterm::Counterterms::compile(..).bind(..)
  .evaluate(momenta, helicities)` gives `[diagram][chain]` Laurent amplitudes
  that multiply `(4π)^ε/Γ(1−ε)` with factor exactly one (no `i/(16π²)`, no
  loop symmetry factor, no closed-line sign). **U1's normalisation claim now
  has its test**: the UV poles cancel on the three-gluon vertex with off-shell
  currents (in `g²/16π²ε` times the tree vertex: loops `+2/3`, counterterm
  `−25/6`, three `½δZ` `+7/2`). Against R2's MadLoop split, `r2_finite` and
  `uv_single_pole` agree per helicity at all eight points of all eleven
  configurations (worst 9.9e-12 and 1.5e-11). Brief corrections: `loop_sm` has
  no `UVtree` vertices (its coupling renormalisation is type `UV`, attached to
  loops); `−2 C_F` is the interference ratio, the amplitude ratio is `−C_F`.
  Blind spot: the gluons' own rational couplings are seen only by the MadLoop
  comparison, which cannot see an imaginary part or colour outside the Born's.
  The manager re-ran `oneloop::` on the merged branch (95 passed). P1 was told
  that its second stage can start.
* **P1 reported its first stage** (`claude/one-loop-P1` at `00edb6f`, not yet
  merged: the session is on its second stage). The assembled, unrenormalised
  loop sum has the insertion operator's poles on all seven first-scope
  processes at two points and two scales, worst deviation 5.3e-14, and per
  helicity and Born flow as complex numbers to 1.4e-14; every test passed the
  first time the assembled amplitude ran, with no fix in an earlier module.
  The relation, in `(αs/2π)(4π)^ε/Γ(1−ε)` for a Born with `αs^n`:
  `2 Re⟨M₀|M₁^bare⟩ = −⟨I⟩ + n γ_g/ε · B`, `γ_g = 11/6 C_A − 2/3 T_R n_f`
  (the brief's `β₀` must be read as `γ_g`). MadLoop's 28 banked pole points
  are reproduced to 1.5e-12. The Ward identity holds on the poles to 1e-15
  (6e-14 on `g g > g g`); its finite part is nonzero without the rational
  terms, as expected, except on `u u~ > z g`. Fraction of flat points with an
  error bound above 1e-6: at most 0.75%; none above 1e-4. Blind spots the
  session names: dropping the ghost box passes the pole tests and is caught
  only per flow and by the Ward identity; `n_f` cancels from the bare single
  pole except on `g g > g g` and the four-quark processes. Cost: 1.6 s per
  point for `g g > g g`, 0.29 s for `u u~ > z g`: a performance session on the
  numerator walk follows P1. A failed point becomes a typed error on the
  engine's own method and NaN through the `VirtualAmplitude` trait, which has
  no error channel (manager's answer; the trait is the other sprint's).
* **The banked layer passed on `e491858`** (the sprint tip with Q1's colour
  refactor and N1's evaluator changes in): `pixi run validate` in
  `/home/user/wt/validate`, exit 0 after 96 minutes (cold build), 111 test
  binaries ok, and the collator's verdict "the measured cells are exactly the
  cells the manifest declares, every gate cell passed" over 79 rows × 4
  categories (220 measured: 213 ✅, 7 ⚠️ informational). That discharges the
  colour gates owed after Q1. It predates the later merges (X2, A1, the NLO
  CLI, C1, and P1 when it lands), so it is run again on the final tip.
* **P1 landed** (cloud session, `claude/one-loop-P1` at `93d4f93`) and was
  merged: `oneloop::amplitude::{LoopAmplitude, RenormalisedAmplitude,
  OneLoopProvider}`. **The renormalised one-loop amplitude agrees with MadLoop
  per helicity on every banked configuration**: finite parts on all eleven
  (seven processes at four flavours, four at five), worst 1.2e-10 on
  `g g > g g` (MadLoop's own accuracy there) and 1e-11 or better elsewhere,
  enforced at 1e-9; poles equal `−⟨I⟩` per flow and helicity on ten processes
  at two scales (6.5e-13), also at one and three flavours; the Ward identity's
  finite part vanishes to 2e-15 once the rational terms are in (1.7e-2
  without); the provider reproduces `QuarkLineProvider` on eight processes to
  4.7e-14, which pins the scheme (the loop UFO's 't Hooft–Veltman rational
  terms read as conventional dimensional regularisation: `−8 + π²` and `−8`).
  Every physics test passed the first time the amplitude ran. That is oracle
  rows 5–8 of the design; the separate comparison session (V1) is not needed.
  The manager re-ran on the merged branch: `oneloop::` 113 passed, `nlo::` 91
  passed, the CLI's NLO and hard-error tests, `cargo fmt --check`, `cargo
  clippy --workspace --all-targets -- -D warnings`.
  Carried forward: the numerator walk is 95% or more of a point
  (`g g > g g`: 1530 ms of 1.6 s); the virtual trait has no error channel (a
  failed point is NaN through it, a typed `PointError` on the engine's own
  method); the provider refuses any model but its `LoopModel`'s own, the
  interned SM included; with a massless b and no t, the b triangle of
  `u u~ > z g` has no partner for its axial part and nothing refuses or tests
  it (0.17% of the finite part at one point; the anomaly reading is the
  session's inference).
* **Next**: F1, a performance session on the numerator walk, and W1, the
  engine as the virtual of the NLO integrand on the rows the analytic provider
  already covers, both to cloud sessions; then hygiene and close-out.
* **F1 landed** (cloud session, `claude/one-loop-F1` at `f1c9b09`) and was
  merged: a renormalised `g g > g g` point takes 4.2 ms instead of 1698 ms on
  one core (×400 against a target of ×10); `u u~ > z g` 322.7 → 0.78 ms,
  `u u~ > g g` 179.3 → 0.95 ms, `e+ e- > u u~` 5.99 → 0.117 ms. About 90% of
  the old time was the allocation of monomial index lists, not vertex
  evaluation. No tolerance changed and the deviations from MadLoop are as
  before. Nothing dominates now (`g g > g g`: about 2.0 ms numerators, 1.0
  integrals, 0.9 counterterms); the next gains are in `reduce` and in
  `LoopModel::evaluate`, which reruns at every point although it depends only
  on `μR` and the parameters. No threads: the integrators are parallel over
  points. The per-helicity and per-diagram entry points remain slow; an
  integrator uses `interference`. The manager re-ran `oneloop::` on the merged
  branch (115 passed, the enforced MadLoop comparison among them) and the
  timing table on its own host: `g g > g g` 3.3 ms, `u u~ > z g` 0.65 ms,
  `u u~ > g g` 0.78 ms.
* **W1 handed back** (cloud session, `claude/one-loop-W1` at `9d9ee5a`), not
  yet merged. Its results, as reported: the engine's `V` against the analytic
  provider's on 9376 Born points from the integrands' own sampling, worst
  2.4e-15, none failed or flagged; `e+ e- > j j` and the Z-window Drell–Yan
  cross sections identical with either provider (largest shift 5.8e-14 of a
  part's error); `loop_sm`'s tree model has the interned SM's parameters
  exactly and 14 Borns are bit-identical, so the whole integrand runs on it;
  a design for a CLI option, not wired. Found: the engine's error bound is
  about 1e6 too large in collinear limits (NaN below `y ≈ 5e-6`); nothing
  counts NaN points in the integrand.
  **It does not build on the sprint tip**: the session gated on its fork point,
  and its two integration tests use items the NLO hygiene review made
  `pub(crate)`. The manager's merge was aborted and the session sent back to
  merge the tip, adapt, re-measure the cost with F1's numerator and gate again.
* **The hermetic layer is red on this branch** (W1's finding, confirmed by the
  manager): `cargo test --locked --workspace` in a worktree with no submodule
  at `deea508` gives 2836 passed, 62 failed, all library unit tests of
  `ufo::loop_model` and `oneloop::{counterterm, color, amplitude, diagrams}`
  that read `loop_sm` from the submodule with no feature gate. The manager's
  dispatch notes told every cloud session to populate the submodule, so each
  session's gate passed; no one ran CI's own job. Nothing of the NLO sprint
  fails there. The fix goes first in H1's brief; from now on a session's gate
  includes the hermetic job in a checkout without the submodule.
* **W1 landed** (`claude/one-loop-W1` at `bf28741`, gated on the sprint tip
  `deea508`) and was merged. After F1 the physics is unchanged (9376 points,
  worst 2.0e-15, none failed or flagged; cross sections digit for digit) and
  the virtual costs 0.11–0.12 ms per point, 88–89% of an `e+ e- > j j` run
  (0.4 s against 0.05 s) and about 75% of a `p p > e+ e-` run. The tests that
  need the insertion operator moved into the crate
  (`nlo/integrand/loop_accuracy_tests.rs`, behind `extended-validation`). The
  manager re-ran on the merged branch: `fmt`, clippy with and without the
  feature, `nlo::` (92 passed), `nlo::integrand` with the feature (30 passed),
  and the banked `nlo_loop_provider` (4 passed): `V` worst 1.7e-15 over the
  two-jet points, the Born 4.4e-16, and the two-jet cross section identical
  to every printed digit with the form factor on the interned SM, the form
  factor on `loop_sm`, and the engine.
* **H1 dispatched** to a cloud session (`claude/one-loop-H1`), the hermetic
  layer first.
* **H1 landed** (cloud session, `claude/one-loop-H1` at `8c9f2e3`) and was
  merged at `e5757c0`. The hermetic layer: of the 62 failing tests 18 are
  hermetic again and 44 are behind `extended-validation`; the session's bare
  worktree reads 2861 passed, 0 failed. Counterterms, the renormalised
  amplitude and the provider now have no hermetic test (bundling the loop
  model would restore them: Found 1). Also fixed: tests that could pass on a
  NaN; `color`, `counterterm`, `diagrams`, `numerator` made crate-private;
  duplicated helpers merged; the slow entry points state their cost. Every
  design oracle row has a test that a mutation breaks; one surviving mutant
  (a counterterm vertex with too few legs) got a test. The "10–37 s" tests
  are three at about 2 s each; the larger times were load. The engine's error
  bound exceeds the true error by 7–67 at rank 1 and up to 4e5 at rank 4: it
  always held, so it costs points, not correctness. With the submodule and
  the feature the session could not run 80 tests for want of MadGraph runs
  and PDF sets (79 in `validate_*`, and `color_cf_oracle`'s reference bundle,
  which covers the `colorize.rs` the sprint changed): the manager's banked
  run on `e5757c0` is what covers them, with CI's hermetic job in a worktree
  without the submodule beside it. Both started.
* **Close-out draft** given to a local Opus agent in its own worktree.
* **Close-out drafted** (a local Opus agent in its own worktree, reviewed by
  the manager, merged): the sprint record, four measurement concepts, the
  design, the licensing concept's `polylog` section and five other concepts,
  fourteen items filed and notes on nine existing ones;
  `loop-level-ufo-models-unsupported` kept and rewritten, since its condition
  (a loop-UFO process from a process card, gated against aMC@NLO) is not met.
  Statements of this log that the draft corrects or qualifies:
  - the hermetic baseline is 2836 passed, 62 failed at `deea508` (the
    manager's run) and 2837, 62 at `c78eff6` (H1's): different commits, both
    right;
  - the bare-pole comparison of P1's first stage ran on eight processes, not
    seven (the crossing `u u~ > e+ e-` is the eighth);
  - W1's point-by-point worst is 2.0e-15 after the merge with F1; the 2.4e-15
    of the hand-back entry is the earlier measurement;
  - "no value below `y ≈ 5e-6`" includes `5e-6` itself in W1's table;
  - `g g > g g` before F1 reads 1597 ms in P1's session and 1698 ms in F1's;
  - the sprint plan's exit criterion on scalar integrals says "any external
    virtualities"; the box with four off-shell legs is refused by name, and
    the record says "met but for one configuration". The plan's stage-B
    criteria were never fixed beyond the outline and are read as written; the
    MadLoop table used is R2's, not the sibling sprint's, which has heavy
    quarks in its loops.
  `tooling/licensing.md` went from `stable` to `draft` with the new section:
  a person reviewed the rest in October, nobody has read the addition.
* **The final runs on `e5757c0`** (the last commit that changes code or tests),
  each in its own worktree. CI's hermetic job without the submodule: exit 0,
  2861 passed, 0 failed, 37 ignored. The banked layer: exit 0 after 90
  minutes, 122 test binaries, 3492 passed, 0 failed; 84 rows, 225 cells
  measured, 218 passing and the same 7 informational as at `40777b7`, every
  gate cell passed; `color_cf_oracle` 127 passed, `nlo_loop_provider` 4, and
  143 gated library tests of the engine, the loop model and the integrand's
  loop accuracy. Exit criterion 6 is met. **The sprint is closed.**
