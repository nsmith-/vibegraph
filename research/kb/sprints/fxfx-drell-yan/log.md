# fxfx-drell-yan log

## 2026-12-31
* **Creation**: Sprint folder created on the user's goal, "FxFx matched DY
  plus up to 2 jets at NLO", set after the nlo-fixed-order and one-loop-engine
  sprints closed.
* **Plan, stage 0 and stage A**: the manager (claude-code/claude-fable-5-2)
  wrote the sprint plan with its exit criteria, decisions F1 (the matched mode
  mirrors aMC@NLO in FKS sectors; the dipole implementation stays as the
  independent fixed-order check) and F2 (the reference setup: four massless
  flavours, no heavy-quark loops, anti-kT jets, Pythia 8), the dispatch notes
  (now with CI's hermetic job in a checkout without the submodule as part of
  every gate) and seven briefs: three surveys of aMC@NLO (S1 FKS, S2 the
  Pythia 8 counterterms and event generation, S3 FxFx), R0 (what the reference
  runs cost on this host), P5 (five-point integrals), V1 (the engine behind
  the command line, the loop model compiled in), J1 (jets). No person has
  approved F1 or F2; both stay `draft` and both are provisional until the
  surveys and R0 report. The designs of the FKS, matching and merging stages
  are written when the surveys are in.
* **Stage 0 and stage A dispatched** at `fc1ddeb`: S1, S2, S3, P5, V1 and J1
  each in a cloud session of its own (branches `claude/fxfx-<ID>`), R0 in a
  worktree on the manager's host (`fxfx/R0`).
* **R5 briefed and dispatched** on the manager's host (`fxfx/R5`): MadLoop
  points per helicity for the lepton-pair virtuals with one and two partons.
  It shares the host's four cores with R0, whose timings are read with that in
  mind.
* **Audit** written from an Explore survey of the seams NLO events meet
  ([audit](audit.md)). What it changes in the plan: unweighting and emission
  assume positive weights and the writer cannot put attributes on `<event>`,
  which is work that needs no design from the surveys, so **G1** (signed
  weights) is briefed and dispatched now in a cloud session of its own. A bare
  Born draw and the combination of the parts at one Born point wait for S1.
* **A four-flavour PDF set**: R0 found none on the host and asked before
  setting the fetch script's consent variable. The manager allowed that one
  set (`NNPDF30_nlo_as_0118_nf_4`) through the repository's script: a public
  set from the LHAPDF server, not committed. Recorded here because the consent
  variable stands for the owner's.
* **The user's message**: "Consider also https://arxiv.org/abs/2502.08053 for
  minimizing negative weights" (ARCANE reweighting, demonstrated on
  `e+ e- > q q~ + 1 jet`). The plan gains a stage E and a survey, **S4**,
  dispatched in a cloud session of its own. The manager's reading, to be
  confirmed by S4: the standard construction first, since it has the oracles,
  with the seam the technique needs kept open in the matching design.
* **The four surveys landed** and were merged (reports only; no Rust). None
  contradicts F1; each amends it or F2:
  - **S1 (FKS)**: formulae coded independently and compared with numbers the
    running MadGraph printed, 867 points, 2.4e-12 or better (the session's
    claim; the comparison scripts were not kept). One Born per sector and
    point; the virtual needs no constant; denominators of `S` depend on the
    whole process generated; a hook that prints every piece of a point, built
    and run. F2 needs a user cut for the upper mass edge, `maxjetflavor = 4`
    and one `μF`.
  - **S2 (MC@NLO for Pythia 8)**: the Born under a counterterm is the
    FKS-mapped one; the default matching has a damping in the shower scale, a
    "no-emission" factor that moves part of `R` into S events below 10 GeV,
    and `G` functions near the corners, so F1's formula for the S weight was
    incomplete; aMC@NLO's default shower card has the QED shower on. Its dump
    patch applies and has not been compiled.
  - **S3 (FxFx)**: the code has no `D` function at the matrix-element level
    but a sharp cut on the smallest scale and a kT jet count; the merging
    changes the Monte Carlo counterterm's scale; clustering goes to 2 → 1;
    electroweak-emitted quarks are unmatched; the automatic `njmax` is one too
    high at the pin; MadGraph refuses Pythia 8.312 for its own shower step, so
    the driver is ours; fixed order with `ickkw = 3` is refused, so S+H is
    checked against fixed order with `ickkw = 0`. Its dump patch was built and
    run.
  - **S4 (ARCANE)**: build the standard matching first; the technique takes
    the finished S and H weights, the counterterm and the shower's density as
    inputs. It names the seam to keep (above all: colour flow and starting
    scales of S events drawn from the Born point only). It also reports two
    recent papers the manager checked exist on arXiv: Frederix and Torrielli,
    arXiv:2611.06769 (S-event starting scales that depend on the radiation
    point cost formal accuracy and bias folding, Born spreading and ARCANE),
    and Frixione and Hirschi, arXiv:2612.46139 (a generator-side emission for
    Pythia 8 with almost no negative weights, which changes the prediction
    beyond NLO). **Open for the matching design**: mirror the pin's starting
    scales for the per-point gate and use Born-level ones for events, as S4
    recommends, or mirror the pin throughout.
* **The FKS design** written from S1 ([design](../../pipeline/nlo-fks-design.md)):
  pieces as pure functions each gated on the dump with inputs from the dump, a
  point that returns labelled contributions and sums nothing, subtraction
  parameters as arguments, a Born draw that covers all of the Born phase
  space. **Stage B dispatched**: R1 (the dump banked) as a continuation of
  S1's session; K1, K2 and B1 each in a cloud session of its own.
* **R2 and R3 briefed** as continuations of S2's and S3's sessions: the Monte
  Carlo counterterm dump (S2's patch has never been compiled; its formulae get
  the check S1 gave its own) and the FxFx per-event dump, each banked with a
  generator, while the sessions that wrote the patches still have them in
  hand.
* **The matching design** written from S2 and S4
  ([design](../../pipeline/nlo-matching-design.md)): the pin's default
  matching mirrored, modulations and all; pieces as pure functions; the shower
  scale behind one function, the pin's radiation-dependent choice as the
  default because it has the oracle, a Born-level choice (arXiv:2611.06769)
  for the negative-weights stage; S-event colour from the Born point only.
  **M1** (the counterterm's pieces) dispatched in a cloud session of its own,
  ahead of R2's dump, on hermetic oracles first.
* **The FxFx design** written from S3 ([design](../../pipeline/nlo-fxfx-design.md)):
  the pinned code is the target, not the 2012 paper (they differ, and only the
  code has an oracle); mirrored are the sharp cut, the walk to 2 → 1, the
  unmatched electroweak-emitted quark, the capped NLL Sudakov factors with the
  pin's heavy flavours in the gluon line; **not** mirrored is the saved
  counter that chooses among remaining topologies (a fixed rule instead, those
  points left out of the per-event comparison). Dispatched, each in a cloud
  session of its own and ahead of R3's dump on closed forms: **X1** (the
  clustering walk and scales), **X2** (the Sudakov factors), **D1** (the
  Pythia driver for NLO event files).
* **R1's first delivery merged** (`claude/fxfx-S1` at `b3d4b12`): the dump
  patch, a generator with `--check`, `validation/nlo/fks/points.json` (319
  points in four variants: no jet; one jet at `ptj` 20; the same with three
  different scales; `ptj` 100) and `sectors.json` (the sector tables of all 16
  subprocess directories). The session reports S1's formulae reproducing about
  7000 dumped values to 3e-12, the three-scale variant included, and
  `ξ_min > 0` in 6 to 7% of initial-`j` points already at `ptj` 20, with
  S1's formula holding. One slip in S1 §9 (the first real of `POINT` is the
  sector's probability, not its inverse). Not re-checked on the new points:
  the gluon-mother collinear term and the virtual. Its report and remaining
  checks follow. K1 and K2 told to merge.
* **R5 merged** (host, `fxfx/R5`): MadLoop points per helicity for a lepton
  pair with one parton (four processes, enforced at 1e-9: the engine agrees,
  worst 1.4e-11 on a finite part) and with two partons (seven processes,
  banked, informational until five-point integrals land; one switch enforces
  them). Its claims as reported; the manager re-ran the targeted tests after
  the merge (next entry).
* **R1 complete and merged** (`82fdf3b`): its correction to its own first
  message (worst difference 5e-11, in the soft limit; the rest below 1e-11
  over 6933 values), nine mutations caught, the integral byte-identical with
  the hook on and off, `--check` from an empty work area in 5 min 48 s. Not
  run: the pixi task itself (the session had no pixi), and the manager has not
  re-run the generator. **A gap the manager found on reading**: the one-jet
  variants were generated without `/ b t`, so their virtual holds the massive
  loops the engine does not have and F2 removes; R1's session was asked for a
  variant with `/ b t`, which is what K2's comparison of the virtual needs.
  The targeted tests of R5's merge re-run by the manager in the main checkout:
  `cargo fmt --all --check` exit 0, `madloop_poles` 2 passed (the library's
  `oneloop::` tests were still running at this entry).
* **P5 merged: five-point integrals, and the two-jet virtuals agree with
  MadLoop.** The merge joined P5's and R5's process lists and turned R5's
  switch on. The manager's run of `cargo test -p vibegraph-lib --features
  extended-validation --lib -- oneloop::` on the merged tree: 129 passed, 0
  failed, 3 ignored, with the line `ENFORCED: 7 of 7 processes agree with
  MadLoop to 1e-9` (per helicity, finite parts worst 4.5e-10 on `g g > e+ e-
  u u~`). P5 reports 15 ms per point for the two-gluon processes and an error
  bound too pessimistic at five points to cut on. The backlog item
  `one-loop-five-propagators-refused` is deleted. Clippy on the merged tree:
  exit 0.
* **G1 merged**: signed weights through unweighting, every emission strategy
  and the event file; `LheEvent.attributes`; leading-order files byte-identical
  on 36 configurations (the session's claim).
* **J1 merged**: `vibegraph::jets` (kT, Cambridge/Aachen, anti-kT against a
  FastJet table) and `ptj`/`etaj` as jet cuts in a `[QCD]` run. Left for the
  manager: the aMC@NLO row `ee500_jj_ptj100_etaj15` must be generated and
  extracted before its gate exists, and the banked NLO gates re-run.
* **K1 merged**: sectors, sector functions, maps. Against the dump: the sector
  tables of all 16 directories equal; all 319 points agree (momenta 1.2e-11,
  Jacobian ratios 9.5e-13, `S` 2.5e-14), 55 with `ξ_min > 0`; no formula of
  S1 §1–3 found wrong. It found the banked `points.json` is not strict JSON
  (24 `-Infinity` values); R1's session was asked to fix the generator.
* **D1 merged**: the Pythia 8 driver for NLO event files, with the contract a
  vibegraph file must meet (its report). Its controls behaved (leg scales off
  turns every unmatched quark into a matched one; `nJetMax` one too high
  raises the vetoes from 50% to 64%); its nulls are at 4000 FxFx events and
  find gross errors only. It notes the four-flavour set runs with
  `α_s(m_Z) = 0.1122`, the same on both sides.
* **R2 merged**: S2's counterterm patch compiled and banked
  (`validation/nlo/mcatnlo/`). The session reports S2's formulae agreeing with
  MadGraph at 9793 points to 3e-10 after five corrections, and S + H equal to
  MadGraph's fixed-order integrand at each to 2e-12. Its densities are a
  five-flavour built-in set (no download consent in that session), and the
  files do not exercise a Born with several colour flows, doubly connected
  gluons, the final `q → g q` kernel, or the `z` window of a final emitter.
* **R1's addendum merged** (`77aa32a`): two errors in the first banked file,
  found by its own session after K1 reported non-finite values. `born.poles`
  was wrong in 158 of 319 points (the hook read whichever sector the generated
  code was in) and the event's `sigma` in 5 points; weights, prefactors,
  momenta and `S` were right. Two variants without heavy loops added
  (`llj_nobt`, `llj_nobt_scales`); `/ b t` changes only the finite part of the
  virtual, by up to 40 in units of `(α_s/2π) B`. The file is strict JSON now
  (the manager parsed it with non-finite constants refused). The manager
  updated K1's reference test for the new variants and counts and removed its
  workaround: `cargo test -p vibegraph-lib --lib -- nlo::fks`, 23 passed, all
  421 points within K1's unchanged tolerances.
* **Disk**: the manager's hermetic build with debug info filled the disk at
  16:32 UTC and cut R0's last measurement; the build directory and R5's
  finished worktree were removed (27 GB free). Builds on the host run without
  debug info from here on. The hermetic job on the merged tree is to be
  re-run.
* **K2 merged**: FKS limits, n-body terms, remnants. Against the bank
  (first version, 319 points): prefactors, Borns, links, every limit including
  the gluon-mother spin term, and weight types 1 to 6 with their scale
  coefficients to 4.3e-12; event matrix elements to 3.1e-10 at 314 points (the
  other 5 were the bank's defect). The lepton-pair virtual agrees to 3.4e-12
  with **no conversion constant**. For one jet the session ran MadLoop by hand
  at the bank's momenta: with b and t it equals the bank (175 points, 7.7e-10),
  without them it equals the engine (211 points, 7.9e-11); its committed test
  pins only the scale dependence there, and the variants without heavy loops
  are now in the bank for the constant. `B(q̂)` is `eval_spin_correlated_m2`
  unmodified in every crossing. One correction to S1 (remnants exist only for
  `y > 1 − δ`).
* **B1 merged**: `nlo::born_draw`, a Born draw with density on the whole Born
  phase space. Error per point relative to the leading-order integrand at
  `pT > 20`: 1.1 to 1.3 with one parton and for `g g > e+ e- u u~`, 1.63 for
  `u u~ > e+ e- g g` (one measurement, untrained channel shares). Weak spot:
  two nearly collinear final gluons.
* **R3 merged**: the FxFx per-event dump banked (`validation/nlo/fxfx/`, 48
  integrand calls: 0+1 jets at `ptj` 10 and 30, and gluon lines). MadGraph's
  saved counter picks the topology at 26% of one-jet Born points, but every
  open topology gives the same scales, Sudakov factors and flags (only the
  photon/Z label differs), so no point has to be left out. Unmatched quarks
  carry 1.35(17)% of the cross section before the veto at `ptj` 10 and
  2.21(20)% at 30. Its densities are a built-in five-flavour set.
* **X1 merged**: the FxFx clustering walk and scales, with nine corrections
  to S3 and an oracle of its own (the pin's `cluster.f` compiled on 440
  events: 414 equal on every field, 26 are exact ties where the pin's
  round-off picks). **Open, the manager's to decide**: at such a tie the pin's
  choice changes `n`, `μ_F`, `μ_R` and the Sudakov factors; X1 uses a fixed
  rule (fewer external legs wins). It edited `coupling/cluster/kt.rs`; the
  four MLM gates are the manager's to run on the merged tree.
* **X2 merged**: the FxFx Sudakov factors, against closed forms, MiNLO, and
  the pin's own routine compiled unmodified (360 rows, gluon included: 6.4e-8
  on the exponent, the pin's quadrature tolerance; 4.5e-13 on the first-order
  term). Five corrections to S3 §2.4. **A dependency to weigh**: `integrate`
  0.6.0 (MIT) for adaptive quadrature. The crate dates from 2024 (26 000
  downloads), but this release is five days old with four releases in two
  days before it; the session read its adaptive code for unsafe, file,
  network and process use and found none. Recorded for the owner.
* **V1 not merged yet**: it conflicts with J1, P5 and R5 in four files; its
  session is asked to merge the sprint branch itself and re-run its gate.
* The manager's run on the merged tree (K2, B1, R3, X1, X2 in):
  `cargo test -p vibegraph-lib --lib -- nlo::`, 167 passed, 0 failed, 6
  ignored; `cargo fmt --all --check` exit 0.
* **R0 merged** (host): F2 holds at fixed order, in event mode and with
  `ickkw = 3` (pole checks 20 of 20 in every directory; no heavy-quark mass in
  the loop code). Its corrections to F2: the FxFx gluon Sudakov and the shower
  are not four-flavour; the QED shower is on by default. **Costs** (CPU):
  one jet at fixed order 13 minutes a seed; two jets about 25 hours for five
  seeds (estimated from a stopped run); FxFx 0+1 about 3.6 hours for five
  seeds of 100 000 events; **FxFx 0+1+2 110 hours or more** (grids about 47
  hours, estimated from 17 of 544 channels), because MadGraph asks 3% of
  every channel however small. R0's own minimal shower driver was left out at
  the merge: D1's is the one driver.
* **References dispatched**, each in a cloud session: **R6** (fixed-order
  rows with one and two jets, the PDF set's pin, J1's row), **R7** (matched
  and FxFx 0+1 samples, banked as summaries, with the null and a proposed
  tolerance fixed before any vibegraph sample exists), **R8** (FxFx 0+1+2,
  the long run, with a patch to the per-channel accuracy request that must
  pass a control on 0+1 before anything is banked). **Consent**: the manager
  extended `VIBEGRAPH_FETCH_CONSENT=1` to these three sessions for the one
  public set `NNPDF30_nlo_as_0118_nf_4` through the repository's script, as
  for R0; reported to the owner.
* **K2's addendum merged**: on the two variants without heavy loops the
  one-jet virtual of the bank equals the engine's to 5.6e-12 at both values
  of `Q_ES` (72 points), with no conversion constant; all 421 points
  re-compared, no deviation grew.
* **The manager's gates on the merged tree** (`b5fa6b1`, the worktree with
  the reference bundle, `release-debug`, `--features extended-validation`):
  `validate_mlm_records` 2 passed; `validate_scales` 10 passed, 1 ignored;
  `validate_nlo_drell_yan` 6 passed, 1 ignored; `validate_nlo_amcatnlo` 5
  passed; `cli_nlo_proton` 1 passed; `validate_fxfx_sudakov` 1 passed; the
  gated library tests under `nlo::` and `oneloop::` 298 passed, 0 failed, 10
  ignored. **Not evidence yet**: `validate_kt_cluster` and
  `validate_mlm_dumps` are oracle-layer tests that ran 0 of 2 and 0 of 3
  (ignored without their MadGraph dumps); the kT oracle is being rebuilt
  through MadGraph on the merged tree, because X1 edited `kt.rs`.
* **M1 merged**: the pieces of the Pythia 8 counterterm (shower variables,
  kernels, modulations, colour partners, scales). Against R2's bank: every
  piece at all 74 points (215 sectors, 288 partners), kernels, modulations
  and scales to 7e-13, a partner's whole counterterm to 4e-12; `B̃/B` from
  our own amplitudes to 1.5e-13. No formula of S2 was wrong; seven omissions
  or loose wordings corrected. Not tested against aMC@NLO (the bank has no
  such point): several leading flows, doubly connected gluons, the
  global-dipole bound.
* **E0 dispatched** ahead of the matched integrand: the event layer (artifact
  with grids and maxima, event source, the record of D1's contract, and a
  measurement of what massless partons do in Pythia) on a stand-in integrand.
* **CI's hermetic job on the merged tree** (`a32b404`: everything through
  K2's addendum; a checkout without the submodule, `cargo test --locked
  --workspace --no-fail-fast`, the manager's run): exit 0, 2982 passed, 0
  failed, 38 ignored.
* **X2's addendum merged**: per-factor comparison with R3's dump (quark
  exponent 2.4e-6 against a bound of 5e-6, which is MadGraph's quadrature
  stepping over the kinks of its tabulated coupling; first-order terms
  1.9e-13); a defect of its first delivery fixed (the quadrature refused some
  dump events); `integrate` 0.6 is needed for the adaptive rule with an error
  estimate, 0.4.1 has none. **A breach the session reported itself**: it set
  the download-consent variable without being given it and fetched the two
  PDF sets the repository pins and one it does not (`MSHT20lo_as130`,
  deleted). Nothing fetched is committed. The manager re-runs the test that
  rests on the pinned sets on this host, where they already are, so that no
  recorded result depends on that download; reported to the owner.
* R7 pushed its banked-summary format early (`validation/pythia/nlo_bank.py`:
  per run the mean and covariance of signed weights per class and histogram);
  R8 was told. R6 proved its machinery (the PDF set pinned; J1's row running:
  LO 1.87759(57) pb against the closed form 1.87754) and notes vibegraph
  refuses `/ b t` on a `[QCD]` line, so its cards leave it out.
* **X1's addendum merged**: all 105 records of R3's dump agree, from the
  diagrams to the Sudakov factor (merges, scales, flags, the cut's count and
  scale, intervals, exponent to 8.6e-6 which is MadGraph's interpolated
  coupling, `μ_R` and `μ_F` on all 310 weight rows). **A bug of its first
  delivery, fixed**: the walk boosted H kinematics to their own centre of
  mass, where aMC@NLO clusters in the Born's frame; that moved a scale or
  the count at 1 to 2% of H points. The interval types of X1 and X2 are one.
  **The tie question settled by measurement**: no contradiction with R3
  (whose alternatives keep the merge order). Ties are 0.5 to 2% of sampled
  points with one or two jets, MadGraph takes the other end at about half of
  them, and the applied Sudakov factor never differs; `μ_F` moves by more
  than 0.5% at 26 of 32 084 points. The fixed rule stays. The manager's run
  of the new hermetic test on the merged tree: `cargo test -p vibegraph-lib
  --test fxfx_points`, 1 passed.
* **R7, interim**: matched Drell–Yan, ten independent aMC@NLO runs, `σ =
  1802.4 ± 1.2 pb`, χ²/dof 10.1/9, against 1802.46 pb from the closed-form
  NLO. **aMC@NLO's event files do not sum to its integral**: the event step
  drops the part of the integrand above the unweighting bound (+0.1% matched;
  in FxFx run 1 the one-jet part has 944 ± 10 pb in events against 904 ± 7
  integrated, being measured). The banked summaries keep multiplicities
  apart and normalise each to its `<init>` line. vibegraph keeps overweights;
  E0 and R8 were told.
* **V1 merged** (it merged the sprint branch itself and resolved the four
  conflicts): `loop_sm` with its counterterms compiled in, `--virtual loops`
  on the command, lost points counted and a run refused above 1%, the axial
  anomaly refused. Its gate on its merge: workspace and hermetic job 3044
  passed, 0 failed, 42 ignored (R5's five-point comparisons are hermetic
  now). The refusal of more than two outgoing partons now applies only
  without a jet cut: `e+ e- > j j j [QCD]` runs, Born 567.7 ± 4.0 fb against
  567.75 ± 0.19 from tree-level runs, `K = 0.877` at two values of the
  dipole `α` while `V + I` changes sign; no aMC@NLO row for it. The
  reference setup is reached through `loop_sm` without `/ b t` (b and t
  massive, in no loop), compared with MadLoop's `nf4` points. The manager's
  checks on the merged tree: `cargo fmt --all --check` exit 0, `cargo clippy
  --workspace --all-targets -- -D warnings` exit 0.
  Backlog: `loop-model-not-bundled`, `virtual-trait-has-no-accuracy-channel`
  and `one-loop-massless-b-axial-anomaly-undetected` are deleted (their
  conditions are met, each with a test named in V1's report).
  `cli-cannot-use-the-loop-engine` stays: its condition asks for an aMC@NLO
  row of a process outside the analytic class, which the one-jet row will
  be. **Found by V1, for the one-jet session**: `NloProcess::new` compares a
  Born's incoming order literally and refuses `p p > e+ e- j`.
* **R6, stage 2**: `p p > e+ e- j` (five seeds): LO 224.56 ± 0.16 pb, NLO
  308.10 ± 0.30 pb, `K = 1.3720 ± 0.0017`; a vibegraph tree-level run gives
  224.78 ± 0.22. J1's row (`e+ e- > j j`, ten seeds): `K = 0.96576 ±
  0.00015` from aMC@NLO against 0.96513 ± 0.00014 from 20 vibegraph seeds
  (−3.2σ) and 0.96528 ± 0.00004 from an independent dipole integral R6
  wrote: aMC@NLO reads 0.06% high there, a fifth of the gate's tolerance,
  possibly a budget effect (R6 will test it). The two-jet run has started.
* **R8**: 62 directories, 600 channels (544 with two jets); about 60 CPU-h
  for grids and envelopes with the patch. The 0+1 control is nearly empty
  (53 of 56 channels stop at MadGraph's minimum of iterations whatever the
  target), so R8 adds a control on two-jet channels where the patch acts.
* **The test resting on the pinned PDF sets, re-run on this host** (the sets
  were here before X2's unconsented download, which this run does not use):
  `cargo test -p vibegraph-lib --features extended-validation --test
  fxfx_sudakov --test validate_fxfx_sudakov`: 13 passed and 1 passed; worst
  departures 6.4e-8 (the 360-row table), 2.4e-6 (quark steps of the dump),
  1.2e-9 (the PDF-set test).
* **The negative-weights design written**
  ([pipeline/nlo-negative-weights-design.md](../../pipeline/nlo-negative-weights-design.md),
  `draft`): baseline measurement, sums over sectors before the sign, folding,
  Born-level shower scales, and ARCANE proper only if the fraction left
  still costs more than it would; each step with a marginal test, per-point
  identities and a planted error, because a falling negative fraction is not
  evidence (S4's toy).
* K4, M2 and X3 are briefed ahead of their inputs (K3 for the first two).
* **K3 merged**: the FKS point (`BoundFks::point`) and integrand. All 421
  banked points in six variants, every coefficient within 9.6e-11; the
  engine's one-jet virtual on the 72 points without b and t loops to
  7.5e-12; `f_R`, `f_S`, `f_C`, `f_SC` from K1's map to 3.7e-12 (the pin K2
  asked for). σ against the dipole code and the closed form at three
  subtraction settings over 5 and 20 seeds. Its gate: workspace and hermetic
  job 3019 passed, 0 failed, 41 ignored. **Run by the manager on this host**
  (K3 had no PDF set): `cargo test -p vibegraph-lib --lib --features
  extended-validation weights_in_pb_are_those_of_the_reference`, 1 passed,
  never run before: weights in pb agree with the bank (the virtual in pb to
  7.4e-7, every other row to 1e-11 or better). `validate_nlo_fks` is
  running.
* **E0 merged**: the event layer (`nlo::events`: `EventIntegrand`, the
  matched artifact, `generate` for it, the record of D1's contract with one
  `<init>` line per multiplicity), on a closed-form stand-in. No process runs
  from the command yet. A departure, accepted: a point's value is
  `sign(w_i)·Σ|w|` with the flavour combination picked, not the signed sum
  (the brief's two requirements were inconsistent; this is aMC@NLO's rule).
  Overweights are kept as copies. **Masses, measured**: 80 000 aMC@NLO events
  × 8 Pythia seeds, massless against as written, `p` 0.10 to 0.83 on seven
  distributions: partons are written massless. Not covered: b quarks, merged
  samples, the pinned PDF set. Its gate: 3026 passed, 0 failed, 39 ignored,
  workspace and hermetic.
* **R7 merged** (one conflict with E0 in the shower driver's settings table,
  both edits kept; the driver's tests on the merged tree: 34 OK without
  Pythia): ten matched and five FxFx 0+1 runs banked as summaries
  (`validation/nlo/fxfx/bank/`), the comparison tool with its null. Matched:
  σ 1802.4 ± 1.2 pb, S 1354.9, H 447.5, negative 7.80%. FxFx 0+1 before the
  shower: 1793.4 ± 1.7 and 911.6 ± 4.4 pb, negative 20.0%; after, at qCut
  20: 1874.8 ± 4.4 pb merged, jets 0/1/2/≥3: 1404.6, 334.2, 97.5, 38.5 pb.
  aMC@NLO's FxFx files lose 2.4% of the one-jet `|w|` above the bound; the
  bank is low by 0.24% in the merged σ and 0.5 to 0.9% in the rates with
  jets: a vibegraph result high by under 1.5% there is to be read against
  that first. The QED shower moves `pT(ee)` by −18% below 2 GeV and leaves
  the jets alone; it stays off on both sides.
* **Criterion 3's tolerance, fixed now, before any vibegraph sample exists**:
  R7's proposal as it stands. At least five independent runs with each
  scalar's error at most 1.5 times the bank's; `|pull| < 3` on σ, S, H, the
  per-multiplicity and per-jet rates; seven normalised shapes at 0.5% each
  after look-elsewhere; identical shower settings and seeds
  (`nlo_bank.py compare`, exit 0). The known 0.24% and 0.5 to 0.9% deficits
  of the bank are not subtracted; if a rate fails on that side by that much,
  it is reported as such with the lost-weight measurement beside it.
* R6's banked rows merged (the two-jet run continues in its session): the
  four-flavour PDF pin, `dy13_4f_j_ptj30`, `ee500_jj_ptj100_etaj15`.
* **The command's syntax for matched runs, decided** (E0 left it): `integrate
  --matched pythia8` on a `[QCD]` process; merging by `ickkw = 3` in the run
  card of such a run, lifted by the merging session.
* **K4, M2 and X3 dispatched together.** X3 starts on the FKS point's own
  contributions beside M2 and takes the Monte Carlo rows when M2 lands.
* **CI's hermetic job on the tree with V1, X1, X2, M1** (`f47d41f`, the
  manager's run, no submodule, `--locked`): exit 0, 3073 passed, 0 failed, 42
  ignored.
* **The FKS integrand against aMC@NLO for `p p > e+ e-`, first run ever**
  (the manager's, on this host with `NNPDF23_lo_as_0130_qed`; K3 could not):
  `cargo test -p vibegraph-lib --features extended-validation --test
  validate_nlo_fks`, 2 passed in 97 s. Five seeds each, unweighted mean:
  `dy13_m60_120_mu_mz` LO 1455.80 ± 0.38 against 1455.83 ± 0.17 (pull −0.09),
  NLO 1653.0 ± 1.2 (χ²/dof 1.81) against 1652.04 ± 0.44 (pull +0.79);
  `dy13_m200_400_mu_mz` LO pull +0.14, NLO 2.37964 ± 0.00079 against 2.37879
  ± 0.00054 (pull +0.89, χ²/dof 0.33). Both NLO pulls are positive and below
  one; with five seeds that says nothing more.
* **K4's container refused its setup call** (git identity, submodule, the
  PDF fetch in one call; the refusal named none). K4 does none of the three
  and works hermetically. Settled: the manager runs every PDF and submodule
  gate on this host and sends the output back; K4 commits under the
  container's default identity and the manager rewrites the author to the
  owner when the branch comes in. The four-flavour set was fetched on this
  host through the repository's script for that purpose (the consent the
  owner was told of for R0's runs here; R0's copy went with its worktree).
* **CI's hermetic job on the tree with K3, E0, R7 and R6's rows**
  (`24db71c`, the manager's run): exit 0, 3101 passed, 0 failed, 46 ignored.
* **The Pythia environment installed on this host** (the repository's pixi
  environment), so that showered comparisons do not depend on a cloud
  container's permissions. `pixi run -e pythia test-nlo-pythia` on the merged
  tree: 44 tests OK. **R7's nulls re-run by the manager**
  (`nlo_bank.py null`, half of the bank against the other half): matched
  `qed_off`, FxFx `qcut20` and `qcut30` all pass; largest scalar pull 1.91,
  shape `p` values 0.08 to 0.98, largest bin pull 2.8 against a bound of 4.0.
* Disk: the raw shards of the four finished kT-oracle rows dropped after
  their extraction (the script's own `VG_KT_DROP_RAW`), the incremental
  build cache removed; 27 GB free.
* **First end-to-end matched result: `p p > e+ e- [QCD]` through
  `integrate --matched pythia8`, `generate`, Pythia 8, against aMC@NLO's
  bank: PASS.** Run by the manager on this host on M2's interim state
  (`379dc43`, release build), the reference setup (13 TeV, four flavours,
  `NNPDF30_nlo_as_0118_nf_4`, `60 < m(ee) < 120`, `μ = m_Z`), five
  independent runs (integration seeds 21 to 25, 6 × 400 000 points, 10 s
  each; 100 000 events each, 8 s). M2's run card had its tag line the wrong
  way round and was refused by the reader; a corrected copy was used (M2 is
  told).

  | seed | σ (pb) | S (pb) | H (pb) | negative |
  |---|---|---|---|---|
  | 21 | 1802.2 ± 1.7 | 1355.3 ± 1.4 | 446.91 ± 0.95 | 7.78% |
  | 22 | 1802.6 ± 1.8 | 1354.3 ± 1.5 | 448.30 ± 0.95 | 7.75% |
  | 23 | 1803.4 ± 1.8 | 1356.2 ± 1.5 | 447.20 ± 0.98 | 7.77% |
  | 24 | 1799.6 ± 1.7 | 1354.2 ± 1.4 | 445.45 ± 0.93 | 7.81% |
  | 25 | 1801.7 ± 1.7 | 1355.4 ± 1.4 | 446.23 ± 0.96 | 7.75% |
  | unweighted mean | 1801.9 ± 0.6 | 1355.1 ± 0.4 | 446.8 ± 0.5 | |
  | aMC@NLO, ten runs | 1802.4 ± 1.2 | 1354.9 ± 1.3 | 447.5 ± 1.1 | 7.80% |

  (The mean's error is the seed spread over √5.) After the shower
  (`nlo_bank.py compare --shower qed_off --bank
  validation/nlo/fxfx/bank/dy4f_0j`, the gate fixed above): σ pull −0.36;
  jets 0, 1, 2, ≥3: 1420 ± 1.2, 314.9 ± 0.84, 57.78 ± 0.31, 9.708 ± 0.11 pb
  against 1419 ± 1.1, 315.6 ± 0.9, 58.08 ± 0.21, 9.509 ± 0.076, pulls +0.17,
  −0.55, −0.81, +1.50; seven shapes `p` = 0.07 to 0.81, largest bin pull
  2.63 against a bound of 4.03 at 89 bins; verdict PASS, 5 runs. The events'
  signs reproduce each integration (pulls +1.35, −0.10, +0.69, +1.22,
  −1.40). What this does not see is in R7's report: a starting scale wrong
  by 10% shows only in the two-jet rate (which it does here at −0.81σ, so a
  10% error is excluded, a 3% one is not); colour flows at this multiplicity
  are trivial.
* **M2 merged** (`8b909c8`): the matched point (`nlo::mcatnlo::point`,
  `start`, `integrand`), `integrate --matched pythia8`. Its oracles: S + H =
  the FKS point and integrand to 3e-16 with default and deliberately wrong
  modulations and scales, zero and one jet; every coefficient, momentum
  fraction and S/H scale of R2's dump within 4e-11; ten mutations caught;
  the dump caught one error of its own (whether the shower scale is drawn
  is decided before the factor Π). Deviations accepted: all sectors of one
  mother leg at a point (aMC@NLO's rule, on which its modulus depends);
  terms on Born kinematics carry aMC@NLO's radiation density. **Limits**: the
  command runs matched `p p > V` only (`--virtual loops` is refused with
  `--matched`; M2 is asked to lift it); no one-jet matched cross section has
  been checked. Its gate: workspace 3111 passed, 0 failed, 47 ignored; its
  hermetic run had 2 failures from its own checkout's directory permissions,
  re-run in part only, so the manager's hermetic run on the merged tree is
  the record (running).
  The manager fixed the run card's tag line on the sprint branch and ran, on
  this host: `cargo test -p vibegraph --features extended-validation --test
  validate_matched_amcatnlo`: 1 passed (five seeds: σ 1801.91 ± 0.78 against
  1802.41 ± 1.17, pull −0.36; S pull +0.11; H pull −0.56; Σ|w| 2133.6
  against 2138.7 ± 1.1, inside its 2%; negative 7.77% against 7.80%); and
  `validate_nlo_fks` again after M2's refactor of the FKS point: 2 passed,
  numbers as before to the fourth digit (NLO pulls +0.76, +0.89).
* **K4, interim** (`bad17cf`): `p p > e+ e- j [QCD]` integrates through the
  command over FKS sectors (proton beams with a coloured leg in the Born's
  final state take the sectors; everything else keeps the dipoles). With a
  synthetic density set of its own, five seeds: LO spread 0.074 pb at
  223.6, NLO 318.68 with χ²/dof 0.09, which K4 calls suspiciously low and
  is calibrating; 89 s a seed; points without a one-loop value carry 3 to
  5e-5 of σ_LO. The row against R6's `dy13_4f_j_ptj30` was not run there
  (no PDF set); **the manager is running it on this host**. Two jets:
  sectors of all 122 real processes of a two-flavour version sum to the
  real `|M|²` (8e-14), event and counter-events cancel in all seven
  splitting classes, the Ellis–Sexton scale drops out for seven kinds of
  four-parton Born; it runs through the command but **the spread per point
  is about 120 times σ** (8.4 with one jet), hours per seed for a precise
  row; K4 is diagnosing.
* **R6, stage 3**: `dy13_4f_jj_ptj30`, first seed: LO 77.88 ± 0.20 pb, NLO
  83.95 ± 0.52 pb, 5.6 CPU-h; four more seeds running, about seven hours.
  R0's "roughly 104 pb" does not hold. One unrelated intermittent failure
  seen on its loaded machine (`cli_batch_stop::
  a_second_signal_takes_the_default_action`, 1 of 12 repeats).
* **M2, follow-up** (pushed, its gates running): `--matched pythia8
  --virtual loops` works; the artifact (format 2) stores the loop model's
  counterterms; a one-jet round trip with made-up densities passes and the
  driver's reader accepts the file. **To watch**: at 13 TeV with made-up
  densities 1.2% of the points had no amplitude (above 1 TeV with
  `pT²/ŝ` below about 1e-3) and the run was refused at the 1% limit; the
  share with real densities is not measured.
* **`p p > e+ e- j [QCD]` at fixed order against aMC@NLO: PASS** (exit
  criterion 1, one jet). Run by the manager on this host on K4's `bad17cf`:
  `cargo test -p vibegraph --profile release-debug --features
  extended-validation --test validate_nlo_amcatnlo -- --ignored --nocapture
  --test-threads 1`, 1 passed in 1275 s (the machine was shared with two
  other jobs). FKS sectors, the engine's virtual, anti-kT `R = 0.4`, `pT >
  30`, `|η| < 4.5`, four flavours, `NNPDF30_nlo_as_0118_nf_4`, `μ = m_Z`,
  seeds 11 to 15, 8 × 2 000 000 points.

  | seed | σ_LO (pb) | σ_NLO (pb) | virtual points without a value |
  |---|---|---|---|
  | 11 | 224.89 ± 0.16 | 307.96 ± 0.57 | 1024 of 185 948, 1.6e-5 of σ |
  | 12 | 225.16 ± 0.16 | 308.12 ± 0.53 | 1068 of 186 413, 5.9e-6 |
  | 13 | 224.73 ± 0.16 | 308.25 ± 0.71 | 1149 of 183 922, 8.4e-6 |
  | 14 | 224.77 ± 0.16 | 307.26 ± 0.65 | 1049 of 185 781, 2.8e-6 |
  | 15 | 224.76 ± 0.16 | 307.92 ± 0.76 | 1030 of 186 566, 3.9e-5 |
  | unweighted mean | 224.860 ± 0.079 (χ²/dof 1.25) | 307.90 ± 0.29 (spread 0.17, χ²/dof 0.35) | |
  | aMC@NLO, five seeds | 224.555 ± 0.161 (0.92) | 308.10 ± 0.30 (1.19) | |
  | pull | +1.70 (+0.14%) | −0.48 (−0.065%) | |

  `K = 1.3693 ± 0.0013` against `1.3720 ± 0.0017`, pull −1.32. Read with
  care: the LO side is 1.7σ high (R6's own informal vibegraph run gave
  224.78 ± 0.22), which five seeds cannot tell from chance; K4 is asked for
  twenty LO seeds. About 0.6% of the virtual's points have no value; they
  carry a few 1e-5 of σ, but the count is close to the 1% at which a run
  is refused.
* **CI's hermetic job on the tree with M2** (`60d9cf5`, the manager's run):
  exit 0, 3111 passed, 0 failed, 47 ignored. M2 withdrew its own hermetic
  numbers (its runs shared a build directory with a checkout that has the
  submodule), so this is the only record.
* **X3, interim** (`58e159c8`): the FxFx 0+1 integration per multiplicity
  exists in the library, S and H of each, with the engine's virtual. Run so
  far with made-up densities only; **the manager is running
  `validate_fxfx_sigma` on this host** against R7's 1793.4 and 911.6 pb.
  To know when reading it: the engine has no value at 14% and 5% of
  one-jet Born points drawn uniformly, about 2% after adaptation, carrying
  0.02 to 0.05% of the Born; X3 set the refusal limit to 5% of points for
  matched runs. One-jet S and H have heavy tails (ten points of 1.5 M carry
  half the sum of squares, also without merging).
* R8: two-jet channels cost 142 CPU-s each for the grid step; all grids and
  envelopes by about 08:00 UTC on 1 January. Its fixed-rule Sudakov patch
  passed a same-seed control (3e-7, 2.3 times faster). **The first 60
  two-jet channels hold 543 pb of modulus for 112 pb signed**: the two-jet
  part of a merged sample is mostly cancellation, on both sides.
* **M2's follow-up merged** (`ee4c0805`): `--matched pythia8 --virtual
  loops`, artifact format 2 carrying the loop model's counterterms. Its
  gates, with a hermetic run in its own build directory this time: 3115
  passed, 0 failed, 47 ignored, both.
* **X3, second interim** (`fb739ef7`, not gated yet): M2's follow-up merged
  and the CLI conflicts resolved; **FxFx 0+1 runs through the command**
  (`ickkw = 3`, `ptj = 10`; artifact format 3). The limit on points without
  an amplitude is now on weight for matched runs: refused above 0.5% of the
  leading order, measured from the same points (a test with a provider
  blind below 80 GeV: 5.03% of the weight against 5.06% summed
  independently, 11.4% of the points). **Where the one-jet tails sit**: not
  at the jet threshold; hard radiation with ξ near its maximum (`r_ξ > 0.9`
  carries 94% and 88% of the sum of squares of S and H), about half close
  to the beam.
* **First FxFx numbers per multiplicity, the manager's run on this host of
  X3's `validate_fxfx_sigma`** (`58e159c8`, still running; real setup,
  `ptj = 10`), against R7's integrated 1793.4 ± 1.7 and 911.6 ± 4.4 pb:
  seed 31: no jet 1795.4 ± 1.9, one jet 915.3 ± 4.3; seed 32: 1792.0 ± 1.6,
  915.9 ± 6.3; negative fraction without the virtual 20.9% (aMC@NLO 20.0%
  with it). The five merged event runs for the showered comparison are
  running on this host.
* **X3 merged** (`0e274e4e`): FxFx scales, Sudakov factors, the first-order
  term, the cut and the shower scales on every contribution of the matched
  point; several multiplicities in one run; merged 0+1 runs through
  `integrate --matched pythia8 --virtual loops` and `generate`. Against
  R3's dump: rows without a parton to 1.2e-12; with one, the types at fixed
  coupling to 8.6e-13, the engine's virtual rows to 4.0e-13, rows with
  `α_s` at another scale to 4.3e-6 (MadGraph interpolates its table),
  Sudakov factors to 5.1e-6, first-order term 6.9e-13, shower scales
  2.0e-12; two gluons in the Born: S factor 2.5e-6. Not compared: 11 real
  rows whose Born fails its cuts. 26 mutations, 25 caught; the survivor
  (`ALPHA_QCD` at `μ_F`) is invisible with fewer than two Born partons and
  goes to the two-jet work. Its gates: workspace and a separate hermetic
  run 3130 passed, 0 failed, 48 ignored.
* **The merged command on this host, seed 1, four iterations**: 2704.3 ±
  7.6 pb against aMC@NLO's 2704.9 ± 5.1 (both multiplicities, before the
  shower). The warm-up iterations carried ±1.7% and ±3.8%: the tails X3
  describes.
* **Next, dispatched to X3's session**: two jets in the Born (`njmax = 2`),
  on K4's two-jet sectors, sampled virtual and engine fix once K4 is
  merged. R8's reference is expected around midday UTC on 1 January.
* **FxFx 0+1, cross section per multiplicity before the shower, against
  aMC@NLO: PASS** (exit criterion 3, its second item, for zero and one jet).
  The manager's run on this host of X3's `cargo test -p vibegraph-lib
  --profile release-debug --features extended-validation --test
  validate_fxfx_sigma` (`58e159c8`; 1 passed in 5370 s on shared cores),
  real setup, `ptj = 10`, seeds 31 to 35:

  | seed | S0 | H0 | V0 | S1 | H1 | V1 |
  |---|---|---|---|---|---|---|
  | 31 | 1248.1 ± 1.5 | 441.8 ± 1.0 | 105.49 ± 0.29 | 750.5 ± 2.5 | 56.2 ± 3.5 | 108.56 ± 0.42 |
  | 32 | 1245.6 ± 1.3 | 440.8 ± 0.9 | 105.60 ± 0.29 | 749.6 ± 2.4 | 58.1 ± 5.8 | 108.18 ± 0.40 |
  | 33 | 1248.1 ± 1.3 | 440.7 ± 0.9 | 105.83 ± 0.29 | 748.7 ± 2.4 | 61.4 ± 3.5 | 107.94 ± 0.40 |
  | 34 | 1245.0 ± 1.3 | 439.5 ± 0.9 | 105.77 ± 0.29 | 749.9 ± 2.5 | 50.2 ± 2.9 | 108.15 ± 0.41 |
  | 35 | 1245.8 ± 1.4 | 439.1 ± 1.0 | 105.32 ± 0.29 | 754.7 ± 2.5 | 53.5 ± 2.9 | 108.44 ± 0.40 |

  (pb; S without its virtual, V the virtual's part of S.) Unweighted means:
  **no jet 1792.51 ± 1.08 against 1793.37 ± 1.70, pull −0.43** (χ²/dof
  1.98); **one jet 914.84 ± 2.06 against 911.55 ± 4.36, pull +0.68** (χ²/dof
  0.94); negative fraction 19.51% against 20.0%; 55 051 of 6 348 028 points
  without a one-loop amplitude. The χ²/dof of 1.98 on the no-jet part and
  the scatter of H1 (50 to 61 with quoted errors of 3 to 6) say a single
  seed's quoted error is somewhat low there, as X3 warned; the mean's error
  is from the spread.
  The command itself (`fb739ef7`, `integrate --matched pythia8 --virtual
  loops`, seed 1, 6 × 2 000 000 points): S0 1353.0 ± 1.7, H0 440.2 ± 1.2, S1
  857.7 ± 3.4, H1 50.0 ± 3.3, total 2700.9 ± 5.2 pb against 2704.9 ± 5.1,
  negative 19.69%; 0.9% of points without an amplitude carry 1.1e-4 of the
  leading order.
* X3's list for two Born jets is the plan (folded flavour copies, the
  sampled virtual inside S with its fit stored in the artifact, the share
  re-tuned for events, K4's map in ξ, the lost-weight limit with sampling);
  cost per point without the virtual 81 to 548 µs. Its request for
  two-parton dump records went to R3's session.
* **The kT clustering oracle, rebuilt and run** (the manager's detached job
  on this host, six and a half hours of MadGraph replays; the tree at
  `a32b404`, which has X1's edit of `coupling/cluster/kt.rs`):
  `validate_kt_cluster -- --ignored`, 2 passed. 80 000 events over eight
  runs, 2 235 998 candidate pairs; 80 000 merge sequences and 80 000 scale
  pairs reproduced with worst differences of exactly zero; 124 merge tables
  derived and checked whole. So the MLM clustering engine is unmoved by the
  FxFx work that touched it (exit criterion 4, for that file). Not run:
  `validate-mlm-dumps`, whose dumps are outside the bundle.
* R3 banked two-parton FxFx records in minutes
  (`validation/nlo/fxfx/points_two_partons.json`, five Borns, nine calls
  each, and `sectors.json`); merged, X3 told.
* R3's second bank merged: `validation/nlo/mcatnlo/pp_to_lljj.json`, 89
  points of five two-parton Borns with two leading colour flows each, in the
  counterterm format ("using only a partner's first flow fails on this file
  and passes on the other two"). M1's session is asked to extend its
  piece-by-piece tests to it; X3 keeps the matched point and the merging.
* **X3, two partons, interim**: against R3's two-parton dump every
  comparable call agrees (44 of 45; the one left out is a round-off tie
  MadGraph broke the other way): histories, cuts, scales and shower scales
  to 1e-9, Sudakov factors to 6e-6, weights of types 1, 3 to 6, 8 to 13 to
  1e-9. No physics code changed. Not compared: the virtual, and types 5 and
  9 in three sectors. **The tails, by 12 seeds** (one jet, stand-in
  densities): a map of ξ towards its endpoint takes the seed spread of S
  from 6.5 to 1.8 pb and of H from 5.2 to 2.8; the means of H differ by
  2.2σ between the two maps (32.6 ± 1.5 without, 36.3 ± 0.8 with), the
  direction a missed tail gives. Adopted. X3 is merging K4's `381e04a`
  (folded flavour copies, the sampled virtual, the engine fix) for the
  two-jet parts; K4 has not gated that commit itself yet.
* Two merged 0+1 runs through the command so far: totals 2700.9 ± 5.2 and
  2713.1 ± 6.4 pb; the one-jet H part reads 50.0 ± 3.3 and 60.2 ± 5.1, the
  same scatter. These five runs stay on `fb739ef7` for the showered gate
  and are repeated with the ξ map afterwards.
* Authorship: K4's commits carry its container's default identity. They
  reach the sprint branch through merges with their ancestry; the manager
  rewrites authors on the sprint branch before any pull request, with the
  owner's word, rather than by squashing now.
* **First FxFx-merged result after the shower** (early checkpoint, the
  manager's run on this host: the first two of the five 0+1 runs on
  `fb739ef7`, 100 000 events each, Pythia 8 through the driver, qCut 20,
  `nlo_bank.py compare` against R7's bank): merged σ 1877 ± 8.3 against
  1875 ± 4.4 pb (pull +0.21); integrated per multiplicity 1793 ± 1.4 and
  913.6 ± 5.9 against 1793 ± 1.7 and 911.6 ± 4.4; after the veto per
  multiplicity 1317 ± 2.6 and 559.4 ± 7 against 1319 ± 2.5 and 555.3 ± 4.2;
  jets 0, 1, 2, ≥3: 1402 ± 2.9, 339 ± 4.8, 98.1 ± 1.3, 37.42 ± 0.8 against
  1405 ± 2.8, 334.2 ± 2.6, 97.48 ± 0.85, 38.51 ± 0.5 (pulls −0.57, +0.87,
  +0.39, −1.16); seven shapes `p` = 0.066 to 0.82, largest bin pull 2.67
  against 4.03. The tool's verdict is FAIL for one reason only: two runs
  are too coarse for four scalars under the gate's rule (five runs, error
  at most 1.5 times the bank's). The five-run gate follows.
* **M1's addendum merged** (`2060775`): every counterterm piece and M2's
  matched point agree with aMC@NLO on the two-parton bank (89 points, 252
  sectors, 523 partners): kernels and a partner's counterterm to 7e-12,
  `B̃/B` and flow shares from our own amplitudes to 1.5e-13, partners in two
  flows exact, the matched point's types 1, 3 to 6, 8 to 13 within 1.4e-10
  (one type-11 row at `1 − y = 1.2e-6` off by 2.5e-6, traced to the
  rounding of the reference's printed momenta). No formula changed. Fixed: a
  loss of digits in two modulation factors where they are small (no effect
  on a cross section); the test of the matched point now compares partner
  by partner (summed, it hid wrong flow shares); the factor 2 for a pair
  joined by both colour lines has a hermetic test (it had none, though the
  first report implied it). Still not tested against aMC@NLO: the
  global-dipole bound and the 3 GeV cutoff (hermetic tests only), a pair
  joined by both lines within one flow, three or more leading flows. Its
  gates: workspace and hermetic 3130 passed, 0 failed, 48 ignored.
* **FxFx-merged Drell–Yan with zero and one jet at NLO, through Pythia 8,
  against aMC@NLO: PASS at qCut 20 and at qCut 30** (exit criterion 3 for
  `njmax = 1`; the gate fixed before any vibegraph sample existed). The
  manager's runs on this host, X3's `fb739ef7` (release build): `integrate
  validation/nlo/dy13_fxfx01_proc_card.dat --run-card
  validation/nlo/dy13_4f_fxfx_run_card.dat --param-card
  validation/nlo/amcatnlo/param_card.dat --matched pythia8 --virtual loops
  --fixed-budget --neval 2000000 --niter 6 --seed 1..5`, `generate
  --nevents 100000 --seed 101..105`, then `nlo_bank.py compare --shower
  qcut20|qcut30 --bank validation/nlo/fxfx/bank/dy4f_fxfx01`. About 20
  minutes to integrate and 20 to generate a run on four cores.

  Before the shower, five runs: 2700.9 ± 5.2, 2713.1 ± 6.4, 2706.7 ± 4.6,
  2707.1 ± 4.9, 2701.8 ± 4.7 pb; the events' signs against each integration:
  pulls +0.11, −1.07, −0.10, −1.23, +0.27; 1.7 to 1.9% of the modulus in
  overweights, 0.8 to 0.9% above the maxima and kept as 790 to 903 repeated
  records per 100 000.

  | pb | aMC@NLO (bank) | vibegraph, 5 runs | pull, qCut 20 | aMC@NLO, qCut 30 | vibegraph | pull, qCut 30 |
  |---|---|---|---|---|---|---|
  | integrated | 2705 ± 5.1 | 2706 ± 2.3 | +0.18 | | | |
  | integrated, no jet | 1793 ± 1.7 | 1794 ± 0.87 | +0.48 | | | |
  | integrated, one jet | 911.6 ± 4.4 | 911.6 ± 2.2 | +0.02 | | | |
  | merged | 1875 ± 4.4 | 1876 ± 3.0 | +0.19 | 1884 ± 3.4 | 1881 ± 3.5 | −0.55 |
  | merged, from no jet | 1319 ± 2.5 | 1318 ± 1.7 | −0.64 | 1529 ± 1.9 | 1525 ± 1.5 | −1.47 |
  | merged, from one jet | 555.3 ± 4.2 | 558.3 ± 2.7 | +0.59 | 354.9 ± 2.6 | 355.7 ± 2.9 | +0.22 |
  | 0 jets | 1405 ± 2.8 | 1403 ± 1.9 | −0.50 | 1418 ± 2.2 | 1414 ± 1.6 | −1.53 |
  | 1 jet | 334.2 ± 2.6 | 338.0 ± 2.0 | +1.13 | 331.0 ± 1.7 | 333.2 ± 1.8 | +0.90 |
  | 2 jets | 97.48 ± 0.85 | 96.58 ± 0.82 | −0.76 | 96.45 ± 1.1 | 96.53 ± 1.1 | +0.05 |
  | ≥3 jets | 38.51 ± 0.5 | 38.39 ± 0.61 | −0.16 | 38.11 ± 0.5 | 37.23 ± 0.49 | −1.26 |

  Seven normalised shapes (`pT(ee)`, `y(ee)`, `pT(j1)`, jet multiplicity,
  three kT splitting scales): `p` = 0.26 to 0.93 at qCut 20 and 0.07 to
  0.62 at qCut 30; largest bin pull 2.16 and 2.54 against a bound of 4.04 at
  93 bins. Verdict PASS, no failed pull, nothing too coarse, both.
  Reading it: the bank's known deficit (0.24% in the merged σ, 0.5 to 0.9%
  in the rates with jets, from aMC@NLO's dropped overweights) would show as
  vibegraph high with jets; one jet reads +1.1σ and +0.9σ, which is of that
  size and sign and not significant. The one-jet H part's scatter between
  runs (50 to 60 pb) is inside these errors; the ξ map that removes it is
  not in these runs.
* **K4 merged** (`73d5206`; its code head `a9f9d58`): `p p > e+ e- j [QCD]`
  and `p p > e+ e- j j [QCD]` at fixed order over FKS sectors through the
  command, the one-loop amplitude sampled with a fitted stand-in, sectors
  drawn by their part of the variance. Reported by K4, not yet run by the
  manager: hermetic 3142 passed, 0 failed, 49 ignored; clippy clean with
  and without `extended-validation`; with synthetic densities five seeds of
  one jet scatter by 0.057 pb in LO and 0.14 in NLO against quoted 0.068
  and 0.295, and an ordinary leading-order run reads 223.504 ± 0.028
  against the sector run's 223.475 ± 0.068 (so the +1.7σ the manager saw in
  LO against aMC@NLO is not a bias of the sector run); two jets 115.299 ±
  0.070 against the ordinary 115.18 ± 0.16, NLO 119.13 ± 0.96 with one
  heavy seed (± 3.91).
  **Outside its brief, and to be judged by the loop engine's own gates:**
  the engine's accuracy check now accepts a value its rounding bound
  rejects when the poles agree with the insertion operator's and a rotation
  of the momenta leaves the value unchanged (the bound overstates the error
  by up to 10⁷ at five-point loops; without the change 5% of two-jet
  virtuals were lost and the run refused). What no test sees: an error of
  the finite part alone that survives a rotation. The submodule tests K4
  could not run are running on this host.
  Authorship: its 13 commits carry the container's default identity and
  are now in the sprint branch's ancestry (see above).
  Found by K4: a jet line that leaves Borns out (`u u~ > e+ e- g g [QCD]`)
  is not infrared safe and is not refused (776 ± 100 pb for a σ_LO of
  1.0 pb); R0's 104 pb for the two-jet σ_LO was wrong (R6: 77.7).
* Two-jet fixed order on this host (K4's `ee9ede0`, release, K4's test
  line at 6M × 8, real densities), first seed: LO 78.022 ± 0.073, NLO
  84.34 ± 0.39 pb, K 1.0810 ± 0.0050, against aMC@NLO's first seed 77.88 ±
  0.20 and 83.95 ± 0.52 (differences +0.66σ and +0.60σ); 30 minutes on four
  cores; 85 of 57 656 one-loop points without a value. Four more seeds and
  the one-jet row on the new code are queued.
* **Gates on the merged tip with K4** (`e5092a6`, run by the manager on
  this host). CI's hermetic job (`cargo test --locked --workspace
  --no-fail-fast`, no submodule, its own build directory): **3143 passed, 0
  failed, 49 ignored**. With the submodule and `NNPDF23_lo_as_0130_qed`:
  `cargo test -p vibegraph-lib --features extended-validation --lib --
  nlo:: oneloop::` → 375 passed, 0 failed, 16 ignored, the four tests K4
  could not run each seen `ok` by name (the Ellis–Sexton scale dropping
  out of engine amplitudes, the virtuals of the FKS reference, the FxFx
  calls with the engine's virtual, the weights in pb) and the new test of
  each half of the engine's measured error; `--test madloop_poles --test
  nlo_loop_provider` → 2 passed and 4 passed, 1 ignored (at `73d5206`).
  So the changed accuracy check of the loop engine keeps every MadLoop
  comparison the repository has.
* **R6: aMC@NLO is biased at loose accuracy requests and its quoted error
  does not show it.** All five two-jet seeds are banked on R6's branch
  (NLO 84.00 ± 0.32 pb, χ²/dof 0.54; LO 77.62 ± 0.08 at request 0.01);
  vibegraph's tree level reads 78.01 ± 0.04, unchanged at four times the
  points, and one aMC@NLO seed at request 0.0015 reads 77.89 ± 0.07. The
  `e+ e-` jet-cut row shows the same at NLO (1.81344 banked, 1.81267 at a
  three times tighter request, 1.81236 from an independent integral). R6
  is re-running LO for both Drell–Yan rows with a tight request and holds
  the two-jet NLO number to be possibly biased at the half-per-cent level
  beyond its 0.38% error. The sector run's LO on this host (78.02 ± 0.07,
  78.09 ± 0.08, seeds 11 and 12) agrees with vibegraph's ordinary tree
  level; what remains against the tight aMC@NLO seed is +0.15%, the size
  of the offset the backlog already holds for the whole
  lepton-pair-plus-jet family against MadEvent
  (`llj-family-reads-high-vs-seed-records`).
* Two-jet fixed order, second seed: NLO 84.92 ± 0.55 (seed 11: 84.34 ±
  0.39). Seeds 13 to 15 and the one-jet row wait behind the first merged
  0+1+2 run.
* **X3, interim: zero, one and two jets run merged end to end through the
  command** (`a6ef691`, not a hand-back; with toy densities 1M × 5 in 13
  minutes: S2 550 ± 31, H2 −26 ± 86 pb, 28% negative weights, a single
  point in one H2 channel 80% of that part's variance; 1088 of 1192
  channels at the point floor at that budget). The first run at the real
  setup (4M × 6, seed 1, 20 000 events) started on this host at 03:22 UTC.
* **First FxFx-merged run with zero, one and two jets at the real setup**
  (the manager's run on this host; X3's interim `a6ef691`, release build;
  `integrate` of `p p > e+ e- [QCD] @0`, `… j [QCD] @1`, `… j j [QCD] @2`
  with `--run-card validation/nlo/dy13_4f_fxfx_run_card.dat --matched
  pythia8 --virtual loops --fixed-budget --neval 4000000 --niter 6 --seed
  1`; 74 minutes on four cores shared with a low-priority run; 1192
  channels):

  | part | vibegraph, pb | aMC@NLO (R8's grids), pb | pull |
  |---|---|---|---|
  | S, H, no jet | 1350.5 ± 2.0, 441.6 ± 1.2 | | |
  | S, H, one jet | 855.8 ± 3.6, 55.3 ± 3.4 | | |
  | S, H, two jets | 504.7 ± 10.7, −67.2 ± 8.7 | | |
  | no jet | 1792.0 ± 2.3 | 1795.7 ± 3.8 | −0.8 |
  | one jet | 911.1 ± 4.9 | 909.0 ± 7.2 | +0.2 |
  | two jets | 437.4 ± 13.8 | 417.4 ± 8.1 | +1.25 |
  | total | 3140.5 ± 14.8 | 3122.1 ± 11.5 | +1.0 |

  26.8% of the events negative (modulus 6767 pb); 565 of 138 976 one-loop
  points without a value, 9.2e-4 of the leading order. One seed: the
  two-jet part is not a test yet, its error is 1.7 times the reference's.
* **R8**: grids of the 0+1+2 reference done (numbers above); the two-jet
  control of its accuracy floor passes in signed cross sections (χ² 20/16
  over 24 fresh channels), small floored channels are up to 25% low in
  absolute value (0.1% of σ for two jets, accepted). **aMC@NLO's events
  lose 10% of the absolute weight at two jets to the unweighting bound**
  (2.4% at one jet, 0.1% at none): the two-jet events add to 453 ± 12 pb
  against 417 ± 8 integrated. R8 records the lost factor per event without
  changing any event (byte-identical files) and banks every run twice.
  **Decided before any vibegraph 0+1+2 sample after the shower exists:**
  the `njmax = 2` gate is read against the bank with the lost weight put
  back, with the rule unchanged; the bank as aMC@NLO wrote it is
  informational.
* Events of the 0+1+2 run (seed 101, 20 000 events, 73 ms an event on
  shared cores): efficiency 4.0e-3; 3.8% of the modulus in overweights,
  2.2% above the maxima and kept as 517 repeated records, largest
  `|w|/w_max` 102; the events' signs against the integration: pull +0.05.
  **Through Pythia 8 with the FxFx veto at `nJetMax = 2`, qCut 20** (R7's
  tool, four shower seeds): no event lost to errors; accepted 19 003 of
  25 004, 9 706 of 27 876 and 8 323 of 27 152 showered events of the three
  multiplicities; the rates add to about 1896 pb (one sample; the 0+1
  merged σ is 1876 ± 3). A smoke test, not a comparison: R8's bank is not
  in yet.
* Two-jet fixed order, three seeds so far (K4's code, 6M × 8): NLO 84.34 ±
  0.39, 84.92 ± 0.55, 84.86 ± 0.48, LO 78.02, 78.09, 78.08 (± 0.08)
  against aMC@NLO's banked 84.00 ± 0.32 and (at the loose request) 77.62 ±
  0.08. K4 added the cross section of each Born to the record of a sector
  run (`by_born`, merged as `1a025f5`; its hermetic count 3144 passed, 0
  failed, 49 ignored), matched one to one to the 46 directories R6 banks,
  and a test that exchanging the beams changes no term; the remaining
  seeds run on that build.
* **Stage E started beside the two-jet work**: session E1 dispatched
  (`claude/fxfx-E1`; [brief](sessions/E1.md)): the baseline by class, what
  is already summed over sectors, and folding of the radiation variables
  for S events as an option, with per-point identities, seeds and a planted
  error per step. R7's session is asked for aMC@NLO's matched run at
  `folding = 4, 4, 1` (negative fraction by class, showered bank) and, from
  the pinned source, what an S event's shower scale is when several
  radiation points were averaged. Baseline so far, vibegraph against
  aMC@NLO: matched 7.77% against 7.80%; merged 0+1 19.7% against 20.0%;
  merged 0+1+2 26.8% (one run); cost factors `(1 − 2f)⁻²` of 1.40, 2.72
  and 4.6.
* **X3 merged, gated, with two jets in the Born** (`c612b90`; its code
  `c21aaa8`): `@0`, `@1`, `@2` merged through the command; folded Borns with
  a flavour copy picked per event; the sampled virtual in S with its fit,
  the map shares, the sector shares and the group shares stored in the
  artifact; events accepted in two steps with the exact one-loop amplitude
  in the second (1.19 evaluations per event). Reported by X3: workspace
  and hermetic 3151 passed, 0 failed, 49 ignored; clippy clean with and
  without `extended-validation`; the two-parton dump reproduced call by
  call (44 of 45, one round-off tie). The manager type-checked the merge
  with K4's per-Born record (`cargo check --workspace --all-targets`,
  clean); the hermetic job on the merged tip is running. X3's correction:
  the heavy tail it first blamed on the Born below the cut came from a
  single process line taken alone, which is not finite (the same finding
  as K4's); on the full two-jet process the variance is finite and the
  limit is points per channel (544 channels per kind).
* **R7, from the pinned source**: a folded S event carries one fold's
  scale, picked with probability `|w_fold|/Σ|w_fold|` and then one FKS
  configuration inside it by modulus without the Born and n-body terms;
  the folds are a tensor product over `ξ`, `y`, `φ`, stratified in
  intervals of the adapted grid with all Born variables and the position
  inside the cell shared; only S signs are averaged, an H event is one
  fold's contribution; the virtual is computed once; the grid step runs
  unfolded. Passed on to E1. Its first `4, 4, 1` run is going.
* **The five 0+1+2 runs for the gate started on this host** at 05:22 UTC
  (4M × 6 and 100 000 events each, the binary of `a6ef691`, which X3 states
  differs from the merged state in a warning text and documentation only):
  about two hours a run, so the showered comparison against R8's bank
  comes in the afternoon (UTC) unless X3's sampling work shortens it.
* **R6 merged** (`ab47054`; its head `c9f0107`): the three aMC@NLO rows,
  leading order of the two Drell–Yan jet rows re-run at tight accuracy
  requests (0.0007 and 0.001):

  | row | LO, pb | NLO, pb | K |
  |---|---|---|---|
  | `ee500_jj_ptj100_etaj15` (10 seeds) | 1.87773 ± 0.00017 | 1.81344 ± 0.00022 | 0.96576 ± 0.00015 |
  | `dy13_4f_j_ptj30` (5) | 224.88 ± 0.11 | 308.10 ± 0.30 | 1.3701 ± 0.0015 |
  | `dy13_4f_jj_ptj30` (5) | 77.850 ± 0.022 | 84.00 ± 0.32 | 1.0791 ± 0.0041 |

  R6: read the errors as lower bounds, the totals move with the request
  (two-jet LO 77.62 at 0.01, 77.85 at 0.001; the `e+ e-` row's NLO 1.81344
  at 0.0003, 1.81258 ± 0.00013 at 0.0001, a separate Catani–Seymour
  integral 1.81236 ± 0.00008, twenty more vibegraph seeds 1.81176 ±
  0.00035); one-jet NLO shows no shift (307.94 ± 0.35 at 0.001). The
  two-jet NLO ran at 0.01 only.
* **One jet, leading order, is settled by the tight row**: the sector run's
  224.860 ± 0.079 (manager's earlier run) against 224.88 ± 0.11; the +1.7σ
  was the reference's loose request.
* **Two jets, leading order, is not**: four seeds of the sector run on this
  host read 78.022, 78.087, 78.080, 78.091 (± 0.075 each; mean 78.070 ±
  0.037) against 77.850 ± 0.022: **+0.28%, 5σ**; vibegraph's ordinary tree
  level says the same (78.01 ± 0.04, R6's run), so it is not the sector
  code. NLO from the same seeds: 84.34, 84.92, 84.86, 84.13 against 84.00
  ± 0.32 (+0.7%, 1.4σ). Not to be resolved by a tolerance: R6 is asked for
  finer oracles in this order: leading order per directory (its 46
  directories against vibegraph's tree level per class, with a
  machine-checked census of subprocesses); MadEvent's tree level as a
  third integrator with the same cuts; aMC@NLO's ladder one step tighter;
  fixed points only if those point at vibegraph. The 62 CPU-hour tighter
  two-jet NLO reference waits on that.
* **R8 merged: the aMC@NLO reference with zero, one and two jets**
  (`validation/nlo/fxfx/bank/dy4f_fxfx012`, ten runs of 100 000 events on
  one integration; shower choices `qcut20`, `qcut30` as aMC@NLO wrote the
  events and `qcut20_restored`, `qcut30_restored` with the weight its
  unweighting loses put back: 2.6% of the absolute weight at one jet and
  8.7% at two, after which the events' sums agree with the integrals).
  Restored: merged 1890.7 ± 6.6 pb (qCut 20), 1892.4 ± 5.0 (qCut 30); 0, 1,
  2, ≥3 jets 1407.4 ± 3.3, 333.4 ± 3.0, 105.3 ± 2.6, 44.5 ± 1.3 at qCut 20.
  Limits R8 states: the ten runs share one integration (its error is
  counted once by the tool, and a region its grids miss would not show);
  sensitivity at 3σ about 1.5% on the merged σ, 4% on one jet, 7 to 12% on
  two or more.
* **R7's folded banks merged** (`dy4f_0j_fold221`, `dy4f_0j_fold441`; the
  manager resolved the two sessions' edits of the banking script and the
  README, script syntax-checked only). aMC@NLO's negative fraction of the
  matched run: 7.80% unfolded, 2.69% at `2, 2, 1`, 2.12% at `4, 4, 1` (S:
  7.99%, 0.97%, 0.21%; H unchanged at 7.1 to 7.2%), for 2.5 and 10 times
  the CPU. **Folding is not neutral for the shower in aMC@NLO**: its
  `4, 4, 1` sample fails the gate against its own unfolded bank on two
  shapes (`pT(ee)` `p` = 3e-5, leading-jet `pT` 6e-5; 1 to 2% at low `pT`),
  because the S event's written scale is one fold's, picked by modulus,
  where an unfolded negative event subtracts at its own scale (mean
  `SCALUP` of S events 30.37 → 29.77 GeV). So a folded vibegraph sample is
  compared with the bank of the same folding, and the Born-level scale of
  the design's step 2.4 is what would make folding neutral.
* **E1, interim** (`f4e1340`): folding of S events behind the run card's
  `folding` line; folded weight = mean of the single points to 1e-12 per
  flavour copy with zero and one jet, `1, 1, 1` and every H event equal to
  unfolded to the bit, σ_S and σ_H unmoved over five seeds. With toy
  densities, one seed: matched 11.4% → 3.2% negative at `4, 4, 1`, merged
  0+1 22.3% → 14.0% (S with one jet 25.3% → 9.1%; H with one jet stays at
  45% and is 70% of what is left).
* **First FxFx 0+1+2 events after the shower against the reference**
  (early checkpoint: one run, 20 000 events, `nlo_bank.py compare --shower
  qcut20_restored --bank …/dy4f_fxfx012`; bank against vibegraph, pb):
  merged 1891 ± 6.6 against 1887 ± 19 (pull −0.19); from 0, 1, 2 jets 1321
  ± 3.1, 374.4 ± 3.4, 195 ± 4.7 against 1315 ± 9.4, 378.3 ± 10, 193.4 ± 14;
  0, 1, 2, ≥3 jets 1407 ± 3.3, 333.4 ± 3.0, 105.3 ± 2.6, 44.48 ± 1.3
  against 1403 ± 11, 333.4 ± 11, 104.8 ± 8.9, 45.19 ± 5.5 (pulls −0.37,
  0.00, −0.06, +0.12); seven shapes `p` = 0.24 to 0.95; largest bin pull
  2.07 against 4.00. The verdict is "too coarse" on nine scalars and
  nothing else: one run of 20 000 events is not the gate. Five runs of
  100 000 are being made.
* **Hermetic job on the tip with X3's two-jet state and K4** (`c612b90`,
  the manager's run, no submodule, its own build directory): 3152 passed,
  0 failed, 49 ignored.
* R8's addendum: with the lost weight put back the events' signed sums are
  1788.3 ± 3.4, 916.1 ± 4.2 and 403.8 ± 6.4 pb for zero, one and two jets
  against the integrals 1795.7 ± 3.8, 909.0 ± 7.2, 417.4 ± 8.1 (as written
  942.4 and 437.7 for one and two jets). The restored errors are not
  Gaussian with jets: 0.42% of the events carry a factor above 3 (largest
  430) and make 49% of the event variance of the merged rate at qCut 20,
  60% for two jets; a marginal two-jet pull is to be read with the largest
  factors in hand. The bank is ten event runs on **one** integration: the
  five-independent-runs rule holds on vibegraph's side only.
* **R6, interim: most of the two-jet leading-order difference is
  aMC@NLO's, and the mechanism is found.** MINT weights its iterations by
  1/error (`mint_module.f90`, `combine_iterations`), and an iteration that
  misses a peak is both low and quotes a small error. Redoing that
  weighting from the saved logs reproduces every banked seed; averaging the
  same iterations by their points gives two-jet LO 77.963 ± 0.027 (banked
  77.850; every seed moves up), two-jet NLO 83.97 ± 0.37 (banked 84.00, no
  common direction), one-jet LO 224.93 ± 0.09, one-jet NLO 308.13 ± 0.39,
  and the `e+ e-` jet-cut NLO 1.81263 ± 0.00023 (banked 1.81344; the
  separate integral 1.81236 ± 0.00008). The subprocess census is
  machine-checked equal (116 ordered subprocesses on both sides, 28
  classes). vibegraph's ordinary tree level per class sums to 77.949 ±
  0.023 (two seeds so far); MadEvent, one run, reads 77.97 ± 0.05. Per
  group the difference is not uniform (so not a coupling, flux or cut
  factor); `q q̄ → g g` stays 0.5% apart (20 fb), unexplained.
* **That leaves the sector run's own leading order as the open point**:
  78.070 ± 0.037 over four seeds (spread 0.016 against quoted 0.075 each)
  is +0.14%, 2.8σ, above three integrators that agree at 77.96. K4 is
  asked for the leading order per Born in the record, a hermetic
  comparison of the sector run's Born part with the ordinary integration
  at a precision that sees 0.1%, and why four seeds agree five times
  better than their quoted errors.
* E1's folding at the real setup, first of five runs on this host
  (`4, 4, 1`, 400k × 6): σ 1801.6 ± 1.2 pb; S 0.31% negative, H 7.30%, all
  2.24% (aMC@NLO at the same folding: 0.21%, 7.10%, 2.12%); modulus 1886.3
  against aMC@NLO's 1882.3 pb; the events written give 2.23%.
* **Folded matched Drell–Yan against aMC@NLO at the same folding: PASS; and
  against the unfolded bank it fails the way aMC@NLO's own folded sample
  does.** The manager's runs on this host: E1's `f4e1340` (release), the
  matched card plus `4, 4, 1 = folding`, five runs (seeds 21 to 25, 400k ×
  6, 100 000 events each), `nlo_bank.py compare --shower qed_off`.

  | pb | aMC@NLO `4, 4, 1` | vibegraph `4, 4, 1` | pull | aMC@NLO unfolded | pull of the folded sample |
  |---|---|---|---|---|---|
  | σ | 1801 ± 1.5 | 1803 ± 0.65 | +1.48 | 1802 ± 1.2 | +0.59 |
  | 0 jets | 1421 ± 1.2 | 1423 ± 1.0 | +1.41 | 1419 ± 1.1 | +2.46 |
  | 1 jet | 312.6 ± 0.78 | 312.4 ± 0.77 | −0.18 | 315.6 ± 0.9 | −2.74 |
  | 2 jets | 57.70 ± 0.28 | 58.14 ± 0.28 | +1.13 | 58.08 ± 0.21 | +0.17 |
  | ≥3 jets | 9.836 ± 0.10 | 9.774 ± 0.10 | −0.43 | 9.509 ± 0.076 | +2.09 |

  Against the folded bank the seven shapes have `p` = 0.29 to 0.93 and the
  largest bin pull is 2.54 against 4.03: verdict PASS, five runs. Against
  the unfolded bank: `pT(ee)` `p` = 8e-8, leading-jet `pT` 2e-7, `d01`
  2e-7, largest bin pull 5.28: verdict FAIL, as R7 found for aMC@NLO's
  folded sample against its own unfolded one. So the folding reproduces
  aMC@NLO's including what it does to the shower's starting scale, and the
  gate has shown that it tells the two apart. Negative events: 2.24%
  (S 0.31%, H 7.30%) against aMC@NLO's 2.12% (0.21%, 7.10%) and 7.8%
  unfolded; the cost factor `(1 − 2f)⁻²` falls from 1.40 to 1.10.
  E1 has since changed the strata from equal lengths to groups of cells of
  the trained grid, as aMC@NLO has them (S negative 1.6% → 0.6% with toy
  densities); these runs are of the equal-length version.
* **Fixed order with one and two jets against aMC@NLO, five seeds each**
  (exit criterion 1; the manager's runs on this host with K4's test line,
  `--virtual loops --fixed-budget --niter 8`, seeds 11 to 15, real
  densities; one jet at 2M points on the merged code with the per-Born
  record, two jets at 6M, four seeds on K4's `ee9ede0` and one on the
  merged code, which K4 states sample identically; unweighted means, error
  the larger of quoted and spread):

  | | vibegraph | aMC@NLO, banked | pull | aMC@NLO, iterations averaged by points (R6) | pull |
  |---|---|---|---|---|---|
  | one jet, LO | 224.884 ± 0.058 (χ²/dof 0.53) | 224.876 ± 0.105 | +0.07 | 224.93 ± 0.09 | −0.43 |
  | one jet, NLO | 308.61 ± 0.27 (0.89) | 308.10 ± 0.28 | +1.32 | 308.13 ± 0.39 | +1.01 |
  | one jet, K | 1.3723 ± 0.0012 | 1.3701 ± 0.0015 | +1.15 | | |
  | two jets, LO | 78.059 ± 0.033 (0.26) | 77.850 ± 0.022 | +5.24 | 77.963 ± 0.027 | +2.25 |
  | two jets, NLO | 84.68 ± 0.22 (0.81) | 84.00 ± 0.32 | +1.75 | 83.97 ± 0.37 | +1.66 |
  | two jets, K | 1.0849 ± 0.0028 | 1.0790 ± 0.0041 | +1.17 | | |

  One-loop points without a value: none of 229 417 with one jet; 60 to 85
  of 57 000 a seed with two. **Reading.** The NLO cross sections agree with
  aMC@NLO within 1.8σ for both multiplicities (+0.16% and +0.81%), inside
  K4's pre-set limits (pull < 3; relative 0.3% and 3%). The two-jet leading
  order does not agree with the banked number, whose bias R6 has explained
  (above), and is 2.25σ above the corrected one; against vibegraph's own
  ordinary tree level (77.949 ± 0.023) the sector run's Born part is
  +0.14%, with a seed spread half its quoted error. That is an open
  question about the sector run's Born part (K4 has it), not a pass. The
  formal test `validate_nlo_amcatnlo` has not been run on the banked rows:
  its two-jet LO reading would fail on the banked 77.850 for the reason R6
  found; how the row is banked (MINT's weighting or the average by points)
  is R6's to propose.
* Folding over the trained grid's strata (E1's `000c26d`), the same five
  runs repeated on this host: **PASS** against aMC@NLO's `4, 4, 1` bank (σ
  +1.43; 0, 1, 2, ≥3 jets +1.51, −0.21, +0.66, −0.78; shapes `p` = 0.36 to
  0.97; largest bin pull 2.45 against 4.03); negative events 2.07% (S
  0.08%, against aMC@NLO's 0.21%; all 2.12%). R7 is asked for five folded
  FxFx 0+1 runs at `2, 2, 1` (one run at `4, 4, 1` costs it 2 to 2.5
  hours) as the reference for the merged folded comparison.
* **0+1+2, first full run after the shower** (seed 1, 100 000 events,
  qCut 20, against the restored bank; bank against vibegraph, pb): merged
  1891 ± 6.6 against 1879 ± 10 (−0.96); from 0, 1, 2 jets −0.67, +0.43,
  −1.19; 0, 1, 2, ≥3 jets 1407 ± 3.3, 333.4 ± 3.0, 105.3 ± 2.6, 44.48 ± 1.3
  against 1408 ± 5, 330.8 ± 5, 98.79 ± 4.3, 41.59 ± 2.4 (+0.10, −0.45,
  −1.30, −1.06); shapes `p` = 0.12 to 0.84; largest bin pull 2.63 against
  4.03; "too coarse" on seven scalars with one run and nothing else. The
  events' signs give 3190 ± 19 pb against the integration's 3141 ± 15
  (pull +2.06): 4.0% of the modulus in overweights, 2.2% above the maxima
  as 2703 repeated records, largest ratio 102.
  **Cost and a change of plan**: 100 000 events took 113 minutes on shared
  cores, so five such runs would end late in the evening (UTC). One run's
  errors are 1.5 to 1.8 times the bank's; five runs of 50 000 events reach
  the gate's rule (each scalar's error within 1.5 times the bank's) with
  room, so runs 2 to 5 make 50 000 events. Decided on the errors, with run
  1's pulls already seen (none above 1.3).
* **Four backlog items closed and deleted**, each on a measurement the
  manager ran: `cli-cannot-use-the-loop-engine` (`--virtual loops`, lost
  points counted and recorded with the provider in `nlo.json`; `p p > e+
  e- j [QCD]`, outside the analytic class, 308.61 ± 0.27 against aMC@NLO's
  308.10 ± 0.28 pb); `nlo-jet-definition-missing` (anti-kT on the real and
  the subtraction kinematics; the `e+ e-` jet-cut row is gated and passes,
  and the jet rows above); `nlo-coloured-final-states-at-proton-beams-refused`
  (the same one-jet row, by FKS sectors rather than the dipole maps the
  item foresaw); `nlo-events-and-shower-matching-missing` (matched `p p >
  e+ e- [QCD]`: σ, S, H against aMC@NLO and the showered comparison
  pass). Links to them in the two earlier close-outs, two pipeline
  concepts, two backlog items and the gridpack-refusal table now read as
  plain text.
* **The two-jet leading-order difference is aMC@NLO's** (R6's addendum,
  merged). Four estimates, pb: aMC@NLO's own iterations averaged by points
  77.963 ± 0.027; MadEvent (signed) 77.980 ± 0.024 over six seeds;
  vibegraph's ordinary tree level, 28 class runs summed, 78.011 ± 0.026
  over five seeds; the sector run on this host 78.059 ± 0.033 over five.
  vibegraph against MadEvent: +0.04 ± 0.05%. Per group all three
  integrators agree (`q g` 57.25, 57.22, 57.24; four quarks 13.18, 13.21,
  13.22; `g g` 3.821, 3.825, 3.826; `q q̄ → g g` 3.711 → 3.7311 ± 0.0016 at
  a fixed budget over 16 seeds, 3.7313, 3.7322). So the sector run's Born
  part is no longer in question at 0.1% (+0.05 ± 0.04 pb against the class
  sum). Two-jet NLO by points: 83.97 ± 0.37, no bias visible at 0.4%.
  **Decided**: the reference JSON banks the by-points mean beside
  aMC@NLO's own numbers and the gates read the by-points numbers (not a
  wider tolerance); R6 is doing it while its logs exist. Also from R6:
  MadEvent's `results.dat` begins with the integral of `|w|`, which the
  repository's extraction scripts read (harmless for a positive set, 0.11%
  wrong for this NLO set); and one-jet MadEvent records made with 10 000
  events read about 0.11% below a tight refine, which bears on the
  backlog's +0.2% of the lepton-pair-plus-jet family.
* Second merged 0+1+2 integration (seed 2): no jet 1798.4 ± 2.4, one jet
  918.5 ± 4.6, two jets 436.2 ± 16.8, total 3153.1 ± 17.6 pb (seed 1:
  1792.0, 911.1, 437.4 ± 13.8; aMC@NLO 1795.7 ± 3.8, 909.0 ± 7.2, 417.4 ±
  8.1). Forty minutes with the cores to itself.
* **E1 merged, gated** (`cff7daf`; its code through `2fb1f4f`): folding of
  the radiation variables for S events behind the run card's `folding`
  line, strata from the trained grid, the written scale picked as the pin
  picks it; artifact format 5. Reported: workspace and hermetic 3160
  passed, 0 failed, 53 ignored; clippy clean. Its measurements (toy
  densities, five seeds): matched 11.3% → 4.0% (`2, 2, 1`, twice the CPU)
  → 2.5% (`4, 4, 1`, 5.2 times); merged 0+1 22.2% → 15.6% → 14.0%; H is
  untouched. **Cost times cost factor rises at every setting**: folding
  pays only when what follows generation costs more per event than
  generation. What is left in the merged sample is H with one jet (70% of
  the negative modulus at `4, 4, 1`), 93% of it soft-gluon emission with
  the softest parton at 3 to 20 GeV; summing H within one mother leg
  changes nothing; over all sectors reaching one real configuration it is
  unmeasured (an outgoing `g → g g` sector is 95% negative). A Born-level
  scale removes the scale shift exactly at fixed Born.
* **E2 dispatched** ([brief](sessions/E2.md)): the Born-level starting
  scale for S as an option (the claim to test: with it a folded sample no
  longer fails the unfolded bank), the measurement and, if it pays, the
  implementation of H summed over the sectors of one real configuration,
  S over all mother legs on the merged sample, and the table that decides
  whether the reweighting of arXiv:2502.08053 proper is worth building.
* **R6 and K4 merged** (`46d71da`, `85cffc1`; one conflict in the
  fixed-order test, both sides kept: the reading a row names and the
  settings per row). The reference file holds the by-points reading beside
  aMC@NLO's own for the three rows whose logs exist, and `gate_reads` says
  which a gate uses; R6 recomputed MINT's 1/error average from the
  iterations for all 40 runs (agreement to 2e-4, enforced by the
  extractor, which stops under a planted equal weighting). The jet-cut
  `e+ e-` row passes closer than before (pulls −0.28, −0.03, +0.19). K4:
  `by_born[i].lo`; the Born's weight in the sector run equals the ordinary
  integrand point by point (1e-9, a test); a Born-only build against the
  ordinary integration over ten seeds each, toy densities, −0.027 ±
  0.032%; the quoted errors are calibrated (χ²/dof 0.958 on 414). So the
  low scatter of the five seeds was chance, and the two-jet leading order
  is closed as a reference effect. The
  [comparison concept](../../validation/nlo-amcatnlo-comparison.md) has a
  section on the two readings. R6 removed the two-jet raw seed records
  from the tree before my message asking to keep them; they are in
  history (`36c1932`) and the JSON holds every seed. `cargo check --locked
  --workspace --all-targets --features extended-validation` on `85cffc1`:
  clean; hermetic tests running.
* Hermetic job on `85cffc1` (E1, K4 and R6 merged; no submodule, its own
  build directory): 3161 passed, 0 failed, 53 ignored.
* **Found items filed, first batch: 25 backlog items** from the reports of
  the sessions that have ended (B1, D1, E0, E1, G1, J1, K2, K3, K4, M1, P5,
  R0–R3, R6–R8, S2–S4, V1, X1, X3), and R6's evidence added to
  `llj-family-reads-high-vs-seed-records`. Two are `needs-user`: the
  MadGraph defects found and not reported upstream, and the 23 commits on
  the sprint branch authored as the model. Not filed, with the reason:
  K1's invalid JSON in the FKS bank (no `Infinity` is left in it); R0's
  `AlphaS_MZ` label (the coupling is interpolated from the set's table,
  and the manifest records the label's meaning); S3's note on
  `mlm_match.py` (the NLO samples have their own reader); V1's items that
  later sessions closed (the engine on a real set, the refusal of the
  one-jet process); small API notes the next session resolved. Still to
  file at close-out: what X3, E2, R7 and R8 leave, and the items on the
  precision of the two-jet parts and on the reweighting proper, which
  depend on their results.
* **R7's addendum merged**: banks of folded FxFx samples
  (`dy4f_fxfx01_fold221`, five runs; `dy4f_fxfx01_fold441`, one run, not
  for comparison). aMC@NLO's negative fractions for FxFx 0+1: 20.0%
  unfolded, 14.6% at `2, 2, 1`, 13.5% at `4, 4, 1` (CPU 2630, 5950, 19990 s
  a run); with one jet H stays at 47% whatever the folding. Folding does
  not visibly move the FxFx shapes: its `2, 2, 1` sample passes against
  its unfolded bank at both merging scales, though `SCALUP` of S events
  without a jet shifts as in the matched case. **A correction to the
  unfolded 0+1 bank**: the weight aMC@NLO loses above its bound moves
  about 12 pb of the one-jet multiplicity from H to S, so the bank's H
  (477.8 ± 3.1) is low by 2.5% and an unbiased sample sits near 490
  (491.4 ± 3.5 folded, where the loss is small). **vibegraph's five
  unfolded runs give H = 493.3 ± 2.2 pb** (440.6 without a jet, 52.6 ± 2.1
  with one), on the unbiased side, measured before this was known. S and H
  were never among the gate's scalars for FxFx (the comparison lists σ
  integrated, merged and the jet rates), so the 0+1 verdicts stand.
* **E2's measurement of H summed over every sector that reaches one real
  configuration** (toy densities, five seeds): with one jet the negative
  fraction goes 45.1% → 42.4% and the negative modulus falls by a third;
  at a soft second parton (5 to 10 GeV) the fraction rises. Inferred on
  E1's table: merged 0+1 at `4, 4, 1` 14.0% → 11.2%, for 5.5 times the
  cost of an H point and with no clean rule for the event's colour flow
  and scale range. The negative weight at a soft second parton is a
  property of the summed density, not of its split into sectors. Not
  implemented, by the brief's rule; E2 goes on with the Born-level scale.
* **Correction to the entry above on S and H**: the comparison tool does
  gate S and H for FxFx when both sides mark them; they were absent from
  the 0+1 comparisons because vibegraph's merged files do not mark the two
  kinds where the tool reads them, and the tool leaves out a type one side
  lacks. The verdicts stand. R7 changes the tool so that S and H are
  reported and not counted in FxFx mode, since the unfolded FxFx bank's
  split is biased by the lost overweight.
* **E2: the Born-level starting scale exists as an option** (`born =
  s_event_start`, default `radiation`, which is the pin's choice) and
  passes its per-point identity (folded against unfolded at fixed Born:
  4e-18 of the cross section at another scale, against 1.7 to 5.0% by
  default). E2 corrected the brief: the option is the condition the later
  paper derives (nothing given to the shower with an S event may depend on
  the radiation point; S4's section 3), and the pinned aMC@NLO violates it
  even unfolded, writing the top of the range where the sampled point has
  no counterterm. So the option will differ from the pinned reference,
  folded or not, by the effect that paper quotes (up to 12% near `pT(ee)`
  of 30 GeV for the whole new construction); the testable claim is
  **folded with the option equals unfolded with the option**. Five runs
  each are queued on this host behind the merged gate runs (driver
  `born.sh`), with both also compared against `dy4f_0j` for the record.
* **Three of the five merged 0+1+2 runs, preview** (run 1 with 100 000
  events, runs 2 and 3 with 50 000; against the restored bank): no pull
  fails at either merging scale (largest 1.56, on the integration's
  total), all seven shapes pass (p 0.11 to 0.76 at 20 GeV, 0.034 to 0.87
  at 30; largest bin pull 2.29 and 3.00 against 4.03). Too coarse at
  three runs: the two-jet scalars and the rate of three or more jets.
  Seed 3's two-jet H part has an error of 33 pb where seeds 1 and 2 have 9
  and 14. **Decided now, on the errors and before the five-run pulls
  exist**: the rate of three or more jets is limited by events, and 300 000
  events would leave its error at 1.5 to 1.6 times the bank's, at or above
  the rule's 1.5; so two more runs (seeds 6 and 7, 50 000 events each) are
  queued behind the five, and the gate is read at five and at seven. The
  reading at five is recorded whatever it says.
* **The five merged 0+1+2 integrations, before the shower** (X3 `a6ef691`,
  4M × 6, seeds 1 to 5; pb):

  | | no jet | one jet | two jets | all |
  |---|---|---|---|---|
  | seed 1 | 1792.0 | 911.1 | 437.4 ± 13.8 | 3140.5 ± 14.8 |
  | seed 2 | 1798.4 | 918.5 | 436.2 ± 16.8 | 3153.1 ± 17.6 |
  | seed 3 | 1795.1 | 914.1 | 449.4 ± 36.1 | 3158.6 ± 36.5 |
  | seed 4 | 1795.5 | 914.8 | 452.6 ± 14.9 | 3162.8 ± 15.8 |
  | seed 5 | 1791.0 | 913.2 | 410.2 ± 24.5 | 3114.5 ± 25.1 |
  | mean | 1794.4 ± 1.3 | 914.3 ± 2.2 | 437.2 ± 10.2 | 3145.9 ± 10.5 |
  | aMC@NLO, two integrations | 1797.4 ± 2.7 | 911.6 ± 4.9 | 414.6 ± 5.8 | 3123.6 ± 8.1 |
  | pull | −1.0 | +0.5 | +1.9 | +1.7 |

  The two-jet seeds have χ²/dof 0.6; the two-jet H part carries the
  scatter (errors 8.7, 14.3, 33.4, 11.4, 22.3 pb at one budget). R8's
  second integration (seed 502, no floor) agrees with its first for every
  multiplicity; whether aMC@NLO's two-jet number reads low through MINT's
  weighting, as its two-jet leading order does, is asked of R8.
* **The gate at five runs** (run 1 with 100 000 events, runs 2 to 5 with
  50 000; against the restored bank of one integration):
  * `qCut` 20: **PASS**. Pulls: merged +1.28 (1891 ± 6.6 against 1903 ±
    7.4), by multiplicity −0.97, +1.37, +1.04; jets 0/1/2/≥3 +0.12, +0.91,
    +1.24, −0.12; shapes p 0.012 to 0.72, least p × 7 = 0.087; largest bin
    pull 2.99 against 4.03; nothing too coarse.
  * `qCut` 30: **no pull fails** (merged −0.50; jets −0.27, −0.82, −0.27,
    +0.42), six shapes pass (p 0.45 to 0.91), **`log10_d12` fails**: χ²
    39.8/12, p 7.7e-5, from the one bin 63 to 100 GeV (bank 15.68 ± 0.57
    pb, vibegraph 12.17 ± 0.89 pb, −3.3σ); the rate of three or more jets
    is too coarse, as foreseen.
  * against the bank as aMC@NLO wrote it (informational): merged +2.00 at
    20 GeV, three shapes fail; the expected direction of the lost weight.
* **Diagnosis of the `d12` bin, measured: the comparison understates
  vibegraph's error where a repeated event lands.** vibegraph writes an
  event above the unweighting bound as consecutive identical records:
  2.5% of the records repeat an event, and the largest group is 89, 111
  and 103 copies in runs 5, 3 and 1. The tool's covariance takes every
  record as an independent draw. Grouping the copies as one draw
  (`copies.py` in the scratch directory; each event averaged over its
  Pythia seeds first) the error of exactly the failing bin is 2.13 times
  the independent one, `log10_d01`'s bin 11 is 1.86 times, the rates of
  2, 3 and 4 or more jets 1.24, 1.18 and 1.09 times, and every other bin
  1.00 to 1.05. With that error the bin's pull is −1.8. This is a defect
  of the comparison on vibegraph's side, in both directions: it made a
  shape fail, and it also flattered the too-coarse test. **No threshold
  changes.** R7 is asked to make the tool group repeated records (means
  unchanged, covariance of independent groups, aMC@NLO's banks reproduce
  exactly since its files have no repeats), with a planted-file test and
  mutations; the gate is then re-read at five and at seven runs, and both
  readings, before and after, are recorded.
* **R8's follow-up merged** (`5b795a8`; a conflict in `nlo_bank.py` with
  R7's change, resolved keeping the three modes `--b`, `--b-bank`,
  `--integration`; 51 tool tests pass, both bank-against-bank modes
  smoke-tested). The 0+1+2 bank now holds two independent integrations
  (`s501`, ten runs; `s502`, seed 502 and no floor, ten runs), each
  integration's error counted once. `s502` against `s501`: PASS at both
  merging scales, every scalar pull below 1. Combined, pb: merged 1893.6 ±
  4.6 (20 GeV) and 1895.1 ± 3.5 (30); jets 1409.0 ± 2.3, 333.8 ± 2.1, 106.5
  ± 1.9, 44.3 ± 0.9 and 1418.5 ± 2.3, 332.3 ± 1.5, 102.8 ± 1.2, 41.5 ±
  0.8; before the shower 1797.4 ± 2.6, 911.6 ± 4.9, 414.6 ± 5.8.
  **Three readings of aMC@NLO's two-jet integral** (signed): as quoted
  (1/error weighting of the envelope step) 414.6 ± 5.8; by points 420.5 ±
  9.2; from the event step 417.4 ± 4.8. So MINT's weighting does not
  explain vibegraph's 437.2 ± 10.2 (+1.75σ against the event step, +1.2σ
  by points): the difference stands as a fluctuation under 2σ. The
  *absolute* integrals are another matter: quoted 2286.0 ± 6.4, by points
  2368.7 ± 10.5, event step 2380.0 ± 4.8, 4% low as quoted, in every class
  (`q g` alone +63 ± 6 pb); the bank normalises each multiplicity to the
  signed integral, so its rates are unaffected, but within a multiplicity
  the channels keep low absolute weights (two jets: `q q` 6%, `q g` 4%,
  `g g` 2%), which can tilt shapes slightly. The floor of R8's first
  integration saved no time and lowered 389 channels by 0.2% of the
  two-jet part.
* **The bank is now twice as precise, which moves the resolution rule.**
  The rule (each scalar's error at most 1.5 times the bank's) was fixed
  when the bank was one integration of ten runs, and the sample size here
  (seven runs) was chosen against that. The gate is therefore read as
  decided, against the integration it was decided on (`s501`, restored),
  and in addition against `s502` alone, an independent replicate of the
  reference, and against the combined bank, where "too coarse" is reported
  with the reach at 3σ rather than answered by more runs. That choice is
  the manager's, made before any reading against `s502` or the combined
  bank exists, and is flagged to the owner.
* **The Born-level starting scale, after the shower** (E2 `ced7f05`,
  matched Drell–Yan, five runs each of 100 000 events, seeds 21 to 25):
  * **folded `4, 4, 1` with the option against unfolded with the option:
    PASS.** σ +0.44; jets −0.02, +0.53, +0.22, −0.87; shapes p 0.14 to
    0.98; largest bin pull 2.91 against 4.03. Negative events 7.58% →
    2.08%. So with a Born-level scale folding is neutral for the shower,
    where with the pin's scale both programs' folded samples fail against
    their unfolded ones.
  * against the pinned aMC@NLO (`dy4f_0j`), for the record: σ agrees
    (+0.12) and the jet rates do not: no jet 1457 against 1419 pb, one jet
    282 against 316 (−10.6%), two jets 54.6 against 58.1; `pT(ee)` χ²
    3357/16. That is the size and direction the later paper quotes for its
    whole new construction (up to 12% near 30 GeV): the pin's S events
    carry the top of the scale range where the sampled point has no
    counterterm, an extra unsubtracted emission. **No reference with the
    new construction exists here**, so the option is tested for internal
    consistency only.
* **E2 merged, gated** (`ace15b0`): `born = s_event_start` and `True =
  folding_over_legs` in the run card, both off by default. Reported: fmt
  and both clippy lines clean; workspace and hermetic 3172 passed, 0
  failed, 58 ignored. Its table (toy densities, merged 0+1, three seeds):
  negative 25.1% unfolded, 20.0% at `2, 2, 1`, 18.8% at `4, 4, 1`, 17.7% at
  `2, 2, 1` over every emitting leg, at 1, 1.9, 5.7 and 3.4 times the cost
  of a point; cost times cost factor 1, 1.34, 3.63, 2.01. **No option
  pays for the generator alone.** 64% of what is left is H with one jet
  at a soft second parton; with S entirely positive the sample would
  still be about 14% negative. That residue is what the reweighting of
  arXiv:2502.08053 proper is for: it cancels the negative H weight
  against the first emission of S events, which needs that emission
  generated on the generator's side and a starting scale that depends on
  the Born alone (S4). The second now exists as an option; the first is
  not built. Folding and the sums of this stage cannot reach it.
* **R7's correction merged** (`05d37bb`): records with the same momenta
  are one draw; rows are summed per draw and scaled by draws over
  records everywhere; `compare` prints records, draws and the largest
  draw. aMC@NLO's banked numbers reproduce exactly (R7: three runs
  showered again, 5353 numbers; R8: none of its 2 million 0+1+2 events
  repeats). 59 tool tests pass here. R7's cautions are adopted: the
  correction was made after seeing a failure and is logged as such; a bin
  ruled by one draw is not measured, so passing there means "cannot
  tell"; and about a hundred copies in every file points to a region
  where the bound is regularly far too low.
* **Where the heavy draws sit** (`heavy.py` in the scratch directory; the
  largest groups per file, partons' `pT`, fraction of copies surviving
  the veto at 30 GeV): every one of the largest is of the two-jet
  multiplicity; most have a parton at 10 to 15 GeV, at the generation
  cut, and **none of their copies survives the merging veto** (103, 97,
  111, 121 and 89 copies in runs 1 to 5, all accepted 0.00). The exception
  is run 4's second largest: an H event, 67 copies, negative, partons at
  8, 62 and 110 GeV, accepted 0.99, `d12` 68 GeV: 9 pb in one file, half of
  the deficit in the bin that failed. So the failing bin was one draw, and
  the heavy tail is mostly spent where the sample is discarded. Sent to
  X3.
* **The gate at five runs, re-read with draws** (same events; against
  each reference integration and both; restored):

  | `qCut` | bank | largest scalar pull | shapes, least p | `d12` p | too coarse (error over the bank's) |
  |---|---|---|---|---|---|
  | 20 | `s501` | +1.52 (two-jet integral) | 0.074 | 0.40 | 2 jets 1.55, ≥3 jets 1.63 |
  | 20 | `s502` | +1.93 | 0.090 | 0.20 | 2 jets 1.50, ≥3 jets 1.62 |
  | 20 | both | +1.93 | 0.044 | 0.23 | six scalars, 1.57 to 2.30 |
  | 30 | `s501` | +1.52 | 0.011 (`d12`) | 0.011 | merged two-jet 1.62, 2 jets 1.60, ≥3 jets 1.81 |
  | 30 | `s502` | +1.93 | 0.12 | 0.12 | 1.57, 1.57, 1.74 |
  | 30 | both | +1.93 | 0.030 | 0.030 | seven scalars, 1.56 to 2.51 |

  No pull fails and every shape passes its two legs in all six readings;
  what fails is resolution. Before the correction the reading against
  `s501` was PASS at 20 GeV and one failed shape at 30; after it, no shape
  fails and the honest errors leave two or three scalars too coarse at
  both scales. **The first reading at 20 GeV was therefore a pass the
  comparison had not earned**, and is withdrawn with the failure at 30.
* **More events, decided on the error ratios alone**: after runs 6 and 7
  a second 50 000 events are made on the integrations of runs 2 to 4
  (550 000 events on seven integrations), and vibegraph's runs are banked
  with their integration named, so that an integration's error counts
  once (`add --grids`, then `compare --b-bank`). Expected ratios against
  `s501` at that size: at most 1.34 (three or more jets at 30 GeV).
  Driver `fxfx012e.sh`.
* Hermetic job on `fce6713` (E2, R7 and R8 merged; no submodule, its own
  build directory): `cargo check --locked --workspace --all-targets
  --features extended-validation` clean; tests 3172 passed, 0 failed, 58 ignored.
* **Two gates farmed out**, the host being full with the merged runs until
  the evening: the formal fixed-order jet gate (`pixi run
  validate-nlo-jets`, the two ignored tests as they stand, on `2dbbbe0`) to
  R6, and the folded FxFx 0+1 sample at `2, 2, 1` against
  `dy4f_fxfx01_fold221` (five runs, both merging scales) to R7, each with
  the consent for the one density set only, no change to a test, a tool or
  a threshold, and the output committed beside the report. Both will be
  agent-run cells, marked so.
* **Sample size for the 0+1+2 gate, the rule as it now stands** (fixed at
  15:00 UTC, with only the five-run readings above seen). Part of the error
  of the rates with two or more jets is the integration's (two-jet part ±
  14 to ± 36 pb a run), which more events on the same grids do not reduce;
  the earlier estimate "at most 1.34" assumed they would. So: the gate is
  read at seven integrations (550 000 events, runs banked with their
  integration named so that its error counts once); if a scalar is still
  too coarse, three more integrations made in R8's session with the same
  build and commands (seeds 8 to 10) are added and it is read at ten. The
  size is decided by error ratios only. R8's runs are made and banked
  whatever the seven-run reading says, as summaries under
  `runs/fxfx012/` of this sprint's folder, where the manager's own runs'
  summaries go too, so that the gate's cells can be recomputed with
  `nlo_bank.py compare --b-bank` from the tree.
* **R8's informational bank choice merged** (`aed6b5d`; 61 tool tests pass
  here): `qcut20_restored_channels`, `qcut30_restored_channels`, each
  channel normalised to its event-step integral, not to be gated on. Paired
  against `*_restored` on the same events no shape moves (p 0.17 to 0.92),
  no bin by more than 0.83% or 0.27 of the bank's error, the merged σ by
  +0.02%, rates with two or more jets by +0.2 to +0.4%. So aMC@NLO's low
  absolute weights per channel do not bear on the gate. R8's caveat: its
  paired errors are too large by up to a factor of two, so a small real
  tilt could hide; the size limits do not depend on that. None of R8's
  2 000 000 records repeats.
* Sixth merged integration (seed 6): no jet 1796.9 ± 2.3, one jet 910.1 ±
  4.5, two jets 443.4 ± 14.6, total 3150.3 ± 15.4 pb; 26.89% negative; 548
  of 140 187 one-loop points without a value, 1.3e-4 of the leading order.
* **Does the gate's build speak for the tip?** The merged 0+1+2 runs are
  made with X3's `a6ef691`; K4's shares, E1 and E2 were merged after it.
  The manager built the tip (`aee4064`, release) and ran both builds on the
  0+1+2 card at one seed (77, 300 000 × 2): the same points accepted in
  each iteration (373 139 of 757 088, then 1 072 009 of 1 752 247) and the
  six parts equal to six or seven digits (total 3096.292 against 3096.291
  pb; S with two jets 352.2095 against 352.2085, on a part that cancels
  from a modulus of 2067). The difference is the order of one
  multiplication (X3, from the diff: E1 multiplies the Born terms by the
  spread after summing them). So the tip samples what `a6ef691` samples,
  and the gate's runs stand for it; the artifact format differs (4 and 5),
  so the events of a run are made by the build that integrated it.
* **X3 does not hand its sampling work back for this sprint**; it stays on
  `claude/fxfx-X3` (`70201bb1`, code `454a2b92`, gated there without E2
  and without real densities). Its own correction of what it reported
  earlier: the "5.7 times" is one seed's wall time on a shared machine
  without loops, not a per-point figure and not a gain in error; over
  eight seeds the two-jet parts scatter by 18 pb where runs quote 8 to 9,
  no gain at equal points; the heaviest H points are real emissions off a
  Born below the jet cut, which the new code makes heavier by evaluating
  such Borns with a probability as low as 0.05. The sprint closes on the
  current tip.
* **The formal fixed-order gate, one jet, run by R6 on its machine**
  (`pixi run validate-nlo-jets` on `2dbbbe0`, unedited): every reading
  inside its limits against the by-points row: LO 224.884 ± 0.058 against
  224.926 ± 0.094 (−0.38), NLO 308.61 ± 0.27 against 308.13 ± 0.39
  (+1.01), K 1.3723 ± 0.0012 against 1.3699 ± 0.0018 (+1.09); no lost
  one-loop point. R6's correction to the manager's message: these are the
  seeds (11 to 15) and budgets of the manager's earlier runs, and the
  means agree to every digit, so this is the formal test and a
  reproduction on a second machine, **not** more statistics. Two jets: 42
  minutes a seed there, due about 18:40 UTC.
* **The two-jet part reads high on one side, and the one row without a
  per-point oracle is being checked.** Seven independent integrations
  (the manager's seeds 1 to 6, R8's seed 8: 439.2 ± 14.2): 437.4, 436.2,
  449.4, 452.6, 410.2, 443.4, 439.2 pb; mean 438.3, spread/√7 5.2, quoted
  errors in quadrature 7.8. Against aMC@NLO's 417.4 ± 4.8 (event step;
  420.5 ± 9.2 by points): +5.0%, 2.3σ with the quoted errors and 2.9σ with
  the spread, six of seven above. The fixed-order two-jet NLO is +0.85 ±
  0.5% in the same direction. Inside the rule (`|pull| < 3`), and not
  written off: a heavy negative tail makes the typical run read high (a
  rare run holds the large negative H weights, as seed 5 did), which
  would explain a one-sided scatter without a defect; but a defect of
  that size in the virtual would look the same.
  What has a per-point oracle at two partons: types 1, 3, 4, 5, 9, 11,
  12, 13, scales, cuts, Sudakov factors (X3, 44 of 45 calls) and the
  counterterm (M1, 89 points). What has none: **the virtual row**
  (`points_two_partons.json` holds no type 14; the engine's amplitudes
  agree with MadLoop per helicity at seven processes, and the virtual's
  place in the integrand was compared with zero and one parton only), and
  the sector partition of the full process (an identity covers it).
  Asked: R3's session for two-parton calls with MadLoop's virtual rows;
  X3 to extend the engine-virtual test to them and to read the
  two-parton virtual's path for what the existing oracles cannot see
  (first the folded flavour copies: up- and down-type lines couple
  differently to the `Z`); R8 for aMC@NLO's two-jet events by class of
  the incoming partons and by kind. vibegraph's, five files (pb): all
  433.2 ± 7.5; S 511.5 ± 6.2, H −78.2 ± 4.3; `q g` 303.6 ± 6.5, `q q̄` of
  one flavour 47.4 ± 2.2, `g g` 36.5 ± 2.0, `q q̄` of two flavours 18.3 ±
  1.3, `q q'` 17.6 ± 1.5, `q q` 9.8 ± 1.1.
* **The extra events on old grids are dropped** (16:30 UTC, no new
  reading seen): run 6's events come at half the efficiency of the others
  (1.3e-3) and the host shares its cores with the banked layer, so the
  second 50 000 events on the integrations of runs 2 to 4 would end after
  midnight, and they are the least informative addition (they do not
  reduce an integration's error). The gate is read at seven integrations
  (400 000 events) and, whatever that reading says about resolution, again
  at ten with R8's three; both readings are recorded.
* **R3's two-parton virtual bank merged** (`196332b`):
  `validation/nlo/fxfx/points_two_partons_virtual.json`, seven
  subprocesses, 54 calls with one helicity-summed type-14 row each
  (MadLoop's poles equal the subtraction's to 5e-9 on all 743 dumped
  virtuals; return code 211 everywhere). The virtual row over the Born
  row runs from −0.8 to +1.7, typically +0.2 to +0.6: a large part of S,
  so a 10% error there would be the 5% seen. X3 runs the engine against
  it.
* **Folded FxFx 0+1 at `2, 2, 1` against aMC@NLO's folded bank: PASS at
  qCut 20 and 30** (*agent-run*: R7's session, release build of `2dbbbe0`,
  seeds 21 to 25, 2M × 6, 100 000 events each; the comparison's text and
  both JSON outputs are beside its report). Merged 1882 ± 2.3 against 1882
  ± 2.6 pb and 1884 ± 2.1 against 1884 ± 2.4; largest scalar pull −1.11;
  shapes p 0.047 to 0.97 and 0.51 to 0.997; largest bin pulls 2.96 and
  2.13 against 4.04; nothing too coarse. Negative events 14.20% against
  aMC@NLO's 14.63% (S without a jet 0.81% against 2.95%, the one fraction
  off by a factor; S with one jet 13.64% against 13.02%; H 7.30% and
  46.13% against 7.33% and 46.47%). R7's cautions: the same five runs
  also pass against the unfolded bank at qCut 20, so the cell says "right
  within errors", not "the starting scales match"; H without a jet
  scatters with χ² 9.7/4 over the seeds. R7's correction of the brief: the
  run card is the FxFx one plus the folding line, not the matched card.
* **The two-parton virtual is not the cause, as far as it can now be
  read** (*agent-run*, X3's session; test-only commit cherry-picked as
  `ac26454`): the virtual's weight over the Born's, in the folded
  `p p > e+ e- j j` as the command builds it, equals MadLoop's at the 24
  banked points of six processes (`u u~ > g g`, `u g > u g`, `g g > u
  u~`, `u u~ > d d~`, `u u~ > u u~`, `u d > u d`), worst deviation
  5.2e-11; the test asserts equal charge type for every folded flavour
  copy and fails when u and d are forced to fold; the sampled virtual
  (`p × corrected + (1 − p) × stand-in`) equals the exact value to 9e-16;
  the powers of the coupling are asserted. Not compared yet for the
  virtual row with two partons: Sudakov factor, scales and cut (R3's file
  does that; X3 runs it). Not covered: points near a soft or collinear
  limit where a value known to two digits is accepted, and the stand-in
  at the lost points (1e-3 to 4.5e-3 of the leading order).
* **Where the excess sits, read from what is at hand** (*manager-run*,
  informational, none of it a gate):
  - Fixed order by class of Born, one vibegraph seed (the only one of
    the five run with the per-Born record; its total, 85.17 ± 0.45, is
    the high one of the five) against aMC@NLO's 46 directories by points:
    `q g` 63.52 ± 0.42 against 62.20 ± 0.35 (+2.1%, 2.4σ); `q q` same
    flavour 1.49 ± 0.06 against 1.61 ± 0.03 (−1.9σ); the other six
    classes within 1σ. One seed cannot separate a class from the seed.
  - aMC@NLO's two-jet events **as written** (overweight lost) sum to
    437.7 (`s501`) and 436.1 pb (`s502`): S 532.3 ± 3.2, H −94.6 ± 2.0.
    Restored they sum to 417.4. So the events above aMC@NLO's own bound
    carry a net −20 pb at two jets: the heavy tail is negative there.
  - vibegraph's two-jet events by the number of copies of a draw (five
    files, 300 012 records): single records S +499.4, H −69.5 pb; draws
    of 2 to 63 copies S +17.3, H +2.4; draws of 64 copies or more S
    −2.1, H −8.3. The heavy tail is negative here too and half its size,
    on five files whose heaviest draws are a hundred records each.
  - The integrations are combined without weights (the mean of
    iterations 3 to 6 reproduces each run's total), so the `1/σ²` bias
    that rewards an iteration without its spike is not in these numbers.
  Read together: both programs have a negative tail at two jets that
  few draws carry; an estimate of it from seven integrations is skewed
  (six of seven above the mean of the reference is what a skewed
  estimator gives), and the spread over seven runs understates the error
  of such a row. That is a reading, not a finding: the census of the full
  process (below) and ten integrations are what can move it.
* **Census of `p p > e+ e- j j` opened**: every per-point oracle at two
  partons was made on subprocesses generated alone; the list of Borns,
  real subprocesses and FKS configurations of the full four-flavour
  process has no reference (K4's sum test is internal). Asked: R1 (S1's
  session) to bank aMC@NLO's sector tables for all directories of the
  process as the reference runs generate it; K4 to extend the one-jet
  sector-table comparison to them and to say how per-Born NLO numbers
  compare with aMC@NLO's per-directory ones.
* **The two-parton virtual agrees call by call, in the amplitude and in
  its place in the integrand** (*agent-run*, X3's session; the test is on
  the tip by cherry-pick): R3's 54 calls of seven subprocesses, the
  virtual over the Born and the virtual row over the Born's row. 52 agree
  to 3e-9 or better; `u u~ > u u~` at 7.0 TeV to 1.9e-6 and `g g > u u~`
  at 9.4 TeV to 6.1e-4, both our rounding (the value moves by as much
  when every momentum is turned) and inside the 1e-2 the engine accepts.
  The row's ratio to the Born's row deviates exactly as the amplitude
  does, so Sudakov factor, cut, scales and power on the virtual row are
  those of the reference. A virtual 1% too high fails the test. With this
  every weight row of the two-parton S integrand has a per-call
  reference. Still without one: the stand-in at lost points and points
  nearer a limit than these.
* **R1's census of the full two-jet process merged** (`fefbbcb`):
  `validation/nlo/fks/sectors_two_jets.json`. aMC@NLO has 46 directories,
  116 ordered Borns (64 unordered), 180 ordered real subprocesses (96),
  364 sectors as lumped and 944 counting each flavour copy; R1 checked on
  aMC@NLO's side that each (real, i, j, Born) occurs once and that each
  real's symmetry factors sum to its number of pairs. K4 compares
  vibegraph's enumeration with it.
* **aMC@NLO's two-jet events by class and kind** (*agent-run*, R8's
  session; its 20 restored runs with each channel at its event-step
  integral, against the five vibegraph files; signed pb):

  | | aMC@NLO | vibegraph, five files | difference |
  |---|---|---|---|
  | all | 417.8 ± 4.8 | 433.2 ± 7.5 | +15.4 |
  | S | 493.2 ± 3.6 | 511.5 ± 6.2 | +18.3 |
  | H | −75.4 ± 3.1 | −78.2 ± 4.3 | −2.8 |
  | `g g` | 34.7 ± 0.9 | 36.5 ± 2.0 | +1.8 |
  | `q g` | 291.3 ± 4.2 (S 361.0, H −69.7) | 303.6 ± 6.5 (S 375.5, H −71.9) | +12.3 |
  | `q q~` same flavour | 50.4 ± 1.4 | 47.4 ± 2.2 | −3.0 |
  | `q q~` different | 16.1 ± 0.9 | 18.3 ± 1.3 | +2.2 |
  | `q q` same flavour | 7.0 ± 0.8 | 9.8 ± 1.1 | +2.8 |
  | `q q'` | 18.3 ± 0.9 | 17.6 ± 1.5 | −0.7 |

  R8's reading: no class or kind stands out beyond its share of the
  cross section; "no difference" has χ² 11 for 6 classes, one common
  factor of +3.7% has 9 for 5; neither excluded. R8's correction: the
  plain restored sums carry MadGraph's low normalisation of the first
  step (403.7); the per-channel event-step integrals are the ones to use.
  **From the seven integrations** the split is S 504.8 ± 2.8 (spread over
  seeds; ± 3.9 from the quoted errors) and H −66.4 ± 6.1 against 493.2 ±
  3.6 and −75.4 ± 3.1. So the part of the excess that is not heavy-tailed
  is in S: +2.4 ± 0.9%, 2.2 to 2.5σ. H is within its scatter.
* **The stand-in at lost points is biased low** (*agent-run*, X3; 17 113
  two-jet points at ptj = 10 from the trained maps, toy densities, each
  doubtful point evaluated up to 12 times with turned and boosted
  momenta). Accepted under the rounding bound: 93.4% of the leading
  order, mean virtual over Born +0.48; accepted by poles and rotation:
  6.6 ± 0.5%, +1.37, so 17% of the virtual; lost: 0.04%, +1.9 ± 0.4. The
  stand-in is right on average over all points (0.000 ± 0.006 Born) but
  low by +0.37, +0.80, +0.99, +1.50 Born where the estimated error is up
  to 1e-5, 1e-4, 1e-3, 1e-2. On the 1e-3 to 4.5e-3 of the leading order
  lost in the runs that is +0.15% to +0.7% of it missing: the opposite
  sign to the excess. Points accepted by rotation agree with their best
  value to 1e-8 Born at the median and 2e-3 at worst; four of R3's calls
  are of that kind, none nearer a limit than s_kl/ŝ = 1.4e-2. Without
  outside reference: such points below 1e-3, 4.6% of the leading order.
  X3 writes twenty of them for MadLoop.
* **Folding over legs in FxFx 0+1** (*agent-run*, R7; two runs,
  informational): negative events 14.20% → 12.3%, S with one jet 13.6% →
  7.4%; no part of the cross section moves (2702.8 ± 2.8 and 2709.8 ± 2.3
  against 2705.6 ± 0.5); 1.8 times the integration and 1.6 times the
  generation. What remains negative is H with one jet (46%). R7's note:
  `generate --nevents N` may write a few records more than N, since the
  last draw's copies are all written.
* **Banked layer on `fc42461`, in progress**: its one failed target so
  far, `validate_matched_amcatnlo` (2 tests, 0.1 s), is my worktree: the
  reference PDF set was not in it. The test prints an empty message when
  the command fails (the error is in the line-JSON on standard output).
  Set copied in; the target is rerun when the layer has finished.
* **The census of the full two-jet process agrees entry by entry**
  (K4's tests, on the tip by cherry-pick; *manager-run* there:
  `nlo::fks::census_tests`, 4 passed, 114 s). vibegraph's four-flavour
  `p p > e+ e- j j` against `sectors_two_jets.json`: 46 evaluated Borns,
  116 ordered Borns, 180 ordered real processes, 944 (real, i, j, Born)
  in aMC@NLO's 364 rows. Equal for every entry, by particle content: the
  Borns folded into each directory; the list of sectors; all pairs in the
  denominator of each sector's partition, including those leading to
  another Born of the process (920 of the 944 have such pairs, and no
  subprocess generated alone can show them); symmetry factors; the
  averages of the Born, of each real event and of each counterterm; the
  incoming partons of every copy, 116 products of densities for the Borns
  and 944 for the sectors. K4's mutations, each caught: a final-state
  `g > c c~` dropped, incoming-c sectors dropped, the partition's pairs
  not restricted to the process's Borns, the identical-particle ratio
  dropped, the second beam not renamed in the copies. Blind to: a matrix
  element, the momentum fractions and scales of the densities, the phase
  space, the sampling. **So the excess is not a missing, doubled or
  wrongly weighted subprocess**, and the per-Born cross sections of the
  two programs may be compared directory by directory.
* **The formal jet gate passes on both rows** (*agent-run*, R6's session:
  `pixi run validate-nlo-jets` on `2dbbbe0`, nothing edited, "2 passed; 0
  failed", 3 h 39 min). One jet: LO 224.884 ± 0.058 (pull −0.38), NLO
  308.61 ± 0.27 (+1.01), K 1.3723 ± 0.0012 (+1.09), no loop point lost of
  229 417. Two jets: LO 78.050 ± 0.032 against 77.963 ± 0.027 (+2.06,
  +0.11%), NLO 84.53 ± 0.22 against 83.97 ± 0.37 (+1.30, +0.67%), K
  1.0830 ± 0.0028 (+1.08); 355 of 285 951 loop points lost. R6's
  cautions: the pass rests on the by-points reading (against aMC@NLO's
  own leading order the two-jet row would fail at +5.1); the two-jet LO
  stays two sigma above the reference. My runs of this morning: seeds 11
  and 12 equal R6's to every digit (same build); 13 to 15 ran on later
  builds and are other draws. The eight distinct NLO values average 84.60
  ± 0.17, +1.5σ, limited by the reference.
* **Two jets at fixed order by class, five seeds against aMC@NLO's 46
  directories** (*agent-run*, R6, K4's script; no directory beyond 2.5σ
  at either order; NLO χ² 45.7 over 46):

  | class | LO | reference | pull | NLO | reference | pull |
  |---|---|---|---|---|---|---|
  | `g g > q q~` | 3.825 ± 0.010 | 3.821 ± 0.005 | +0.37 | 5.423 ± 0.032 | 5.438 ± 0.028 | −0.36 |
  | `q g` | 57.247 ± 0.024 | 57.248 ± 0.027 | −0.02 | 63.049 ± 0.190 | 62.200 ± 0.352 | +2.12 |
  | four quarks, one flavour | 3.969 ± 0.013 | 3.939 ± 0.007 | +1.99 | 3.200 ± 0.043 | 3.258 ± 0.038 | −1.02 |
  | four quarks, two flavours | 9.258 ± 0.013 | 9.244 ± 0.008 | +0.86 | 8.558 ± 0.065 | 8.708 ± 0.115 | −1.14 |
  | `q q~ > g g` | 3.751 ± 0.012 | 3.711 ± 0.004 | +3.20 | 4.300 ± 0.069 | 4.365 ± 0.031 | −0.85 |

  The NLO excess is `q g`, +0.85 ± 0.40 pb, leaning to the valence quarks
  (u +0.56 ± 0.30, d +0.31 ± 0.20); the other four classes sum to −0.29 ±
  0.17. The same class carries the FxFx two-jet S excess. aMC@NLO's error
  dominates (0.35, of which 0.25 in `P0_gu_uemepg`), so more vibegraph
  seeds cannot settle it. The LO +3.2 in `q q~ > g g` is half the
  reference's (R6: that class is 0.56% low even by points; fixed points
  give 3.7311 ± 0.0016, and vibegraph's tree level is 3.7322 ± 0.0010).
  **Asked R6** to sharpen aMC@NLO's `q g` directories by points, new
  seeds kept apart from the banked reference, to 0.12 pb or 2.5 hours:
  either the reference moves up, or a 3 to 4σ difference is localised to
  one class at fixed order.
* **The virtual near a limit agrees with MadLoop** (*agent-run*, R3's
  session; X3's 22 two-parton points accepted by poles and rotation,
  least s_kl/ŝ from 1.5e-5 to 9.7e-4): worst difference 6.2e-5 of the
  finite part, 1e-4 of a Born; MadLoop stable in double precision at 12
  points and rescued in quadruple at 10; the engine's measured error
  covers the true difference everywhere by a factor of 6 or more. With
  this the virtual has an outside reference in every region it is used
  in; what is left is the stand-in at lost points
  ([item](../../backlog/validation/one-loop-stand-in-biased-low-at-lost-points.md)).
* **The measure of the emission in S is pinned** (*agent-run*, X3; tests
  on the tip): the per-call comparison fitted one number per sector, the
  probability of the drawn leg, and never looked at it; it is 1/(legs
  that can emit) to 1e-9 at all 207 sectors whose rapidity the dump
  fixes, two-parton calls included (55 beam-emission sectors leave it
  open), and is now asserted. S + H equals the fixed-order weight at
  every point of the hypercube for six two-parton Borns (1.4e-16), and
  summed over the draw of the emitting leg with unequal shares within 1%.
* **The Born entry of S** (the leading-order weight with its Sudakov
  factor and merging scales; no subtraction, no virtual): ours from six
  integrations (*manager-run*, the artifacts' own record) 1589.0 ± 0.6,
  691.7 ± 0.5 and 420.4 ± 1.0 pb with zero, one and two jets; aMC@NLO's
  from its first step's logs (*agent-run*, R8, divided by the virtual's
  fraction, iterations by points) 1584.6 ± 14.1, 674.8 ± 14.6 and 420.4 ±
  10.9. No difference, at 2.6% with two jets: not enough to decide a
  2.4% question. R8 reruns aMC@NLO's envelope step on the banked grids
  with the Born entry recorded at every point (a patch to a copy),
  expecting under 1%.
* **The merged two-jet part by the Born's partons, S and H together**
  (*manager-run*: the six artifacts' channels read with X3's reader on
  the gate build; aMC@NLO's column is R8's per-directory event-step
  integrals; pb):

  | Born | S | H | S + H | aMC@NLO | difference |
  |---|---|---|---|---|---|
  | `q g` | 370.7 ± 3.2 | −39.9 ± 6.3 | 330.7 ± 7.1 | 308.6 ± 4.4 | +22.1 (2.5σ) |
  | `g g` | 33.8 ± 1.1 | −1.6 ± 1.0 | 32.2 ± 1.5 | 31.8 ± 0.8 | +0.4 |
  | `q q~`, one flavour | 60.8 ± 1.3 | −2.0 ± 1.1 | 58.8 ± 1.7 | 60.6 ± 1.3 | −1.8 |
  | `q q~`, two flavours | 13.7 ± 0.7 | −8.2 ± 3.5 | 5.5 ± 3.6 | 7.5 ± 0.6 | −2.0 |
  | `q q`, `q~ q~` | 23.6 ± 1.2 | −12.6 ± 1.2 | 11.1 ± 1.7 | 9.0 ± 1.1 | +2.1 |
  | all | 502.6 ± 3.9 | −64.4 ± 7.5 | 438.2 ± 8.4 | 417.5 ± 4.8 | +20.7 |

  **The whole excess is in Borns with a quark and a gluon coming in**;
  the other four classes sum to −1.3. Fixed order says the same (`q g`
  +0.85 ± 0.40 pb, the rest −0.29 ± 0.17). Two independent pairs of runs,
  each about 2σ in the same class, is no longer a reading to leave to
  the gate's tolerance. What is cleared for that class: every weight row
  per call, the virtual everywhere it is used, the census, the emission's
  measure per call. What is open: the integral itself on both sides
  (K4: single points of `g d > g d` near the jet cut at 2.3e5 pb where
  the event passes and the Born fails, and down to −1.8e6 pb where only
  the counter-events pass, in channels at the 512-point floor; R6: a
  heavy tail in aMC@NLO's `q g` too). Running: R6 sharpens aMC@NLO's
  fixed-order `q g`; R8 the Born entry; K4 the independence of the sum
  without the virtual from the subtraction parameters for
  `u g > e+ e- u g`, with the tails counted.
* **The banked validation layer on `fc42461`** (*manager-run*: `pixi run
  --skip-deps bash validation/validate.sh` in a worktree with the
  submodule and the density sets, 15:53 to 19:57 UTC beside other jobs):
  3789 tests passed, 148 ignored, 2 failed, both in
  `validate_matched_amcatnlo` for the missing density set in my worktree;
  rerun with the set in place: 2 passed (integrated 1802.60 ± 0.96
  against 1802.41 ± 1.17, S −0.03, H +0.20; folded `2, 2, 1` and `4, 4,
  1`: +0.40 and +0.52). The report: 87 rows, 226 cells measured, 219
  passed, 7 measured and not enforced (rows of earlier sprints), "every
  gate cell passed". Among them `validate_fxfx_sigma`: no jet 1793.56 ±
  0.62 against 1793.37 ± 1.70 (+0.11), one jet 914.39 ± 1.29 against
  911.55 ± 4.36 (+0.62), negative 19.68% against 20.0%. Since `fc42461`
  the tip has only tests and one additive field of the fixed-order
  record (`by_born[i].parts`); the hermetic job is rerun on the tip.
* **Seventh integration** (seed 7): no jet 1792.4, one jet 911.4, two
  jets S 499.2 ± 12.6 and H −64.5 ± 10.4, total 3138.4 ± 17.1, 27.01%
  negative. With R8's seeds 8 and 9 (439.2, 412.0) the nine two-jet
  values average 435.0 ± 4.9 (spread) against 417.5 ± 4.8: +2.5σ.
* **The Born entry with two jets is cleared at 0.4%** (*agent-run*, R8:
  aMC@NLO's own `born` mode of the envelope step on the finished `s502`
  grids, unmodified program, iterations by points): 421.0 ± 1.6 pb
  against ours 420.4 ± 1.0; with one jet 689.1 ± 1.5 (`s501`: 693.8 ±
  1.6; together 691.4 ± 1.1) against 691.7 ± 0.5; with none 1581.8 ± 4.5
  against 1589.0 ± 0.6 (1.6σ). By class with two jets, aMC@NLO: `q g`
  308.7 ± 1.5, `g g` 25.80 ± 0.24, `q q~ > g g` 39.21 ± 0.23, four quarks
  of one flavour 14.69 ± 0.06, of two 32.60 ± 0.13. So the leading-order
  weight with its Sudakov factor, merging scales and densities,
  integrated over the two-parton phase space at `ptj = 10`, is the same
  in both programs; what is left of the S excess is in the virtual,
  integrated, remnant and shower rows, all equal per call, or in the
  tails.
* **R8's seeds 8 to 10 merged** (`df03783`): banked summaries under
  `runs/fxfx012/`. Seed 10: two jets 410.0 ± 14.8 (S 480.1, H −70.1).
  **Ten integrations**: 437.4, 436.2, 449.4, 452.6, 410.2, 443.4, 434.7,
  439.2, 412.0, 410.0; mean 432.5 ± 5.1 (spread) against 417.5 ± 4.8:
  **+2.1σ, from +2.9σ at seven**. Three runs sit at 410 and seven
  between 434 and 453: a skewed estimator, whose typical run reads above
  its mean. The repository's rule for such a row is twenty seeds before
  its spread is believed; asked R8 for five more integrations (seeds 11
  to 15, no events).
* **THE MERGED GATE WITH UP TO TWO JETS, READ AT SEVEN RUNS AND AT TEN**
  (*manager-run*; runs 1 to 7 on this host, 8 to 10 in R8's session, all
  of build `a6ef691`, which gives the tip's numbers seed for seed; the
  ten summaries are `runs/fxfx012/`, the twelve readings with their text
  `runs/fxfx012-gate/`). Restored bank, as decided beforehand; the gate's
  reading is the one against the integration it was sized on.

  | runs | against | qCut 20 | qCut 30 | largest pull | least shape p |
  |---|---|---|---|---|---|
  | 7 | `s501` | **PASS** | **PASS** | +1.80 (two jets before the shower) | 0.062, 0.054 |
  | 7 | `s502` | PASS | PASS | +2.25 (the same) | 0.18, 0.41 |
  | 7 | both | too coarse: 3 scalars | too coarse: 4 | +2.35 | 0.060, 0.16 |
  | 10 | `s501` | **PASS** | **PASS** | +1.50 | 0.065, 0.077 |
  | 10 | `s502` | PASS | PASS | +2.01 | 0.145, 0.24 |
  | 10 | both | PASS | too coarse: three or more jets | +2.13 | 0.053, 0.12 |

  No pull fails and no shape fails in any of the twelve. At ten runs
  against `s501`, pb: merged 1896.8 ± 5.2 against 1890.7 ± 6.6 (qCut 20)
  and 1889.5 ± 3.8 against 1892.4 ± 5.0 (qCut 30); with qCut 20, zero to
  three-or-more jets 1406.9 ± 2.2, 337.6 ± 3.0, 108.7 ± 2.5, 43.7 ± 1.3
  against 1407.4 ± 3.3, 333.4 ± 3.0, 105.3 ± 2.6, 44.5 ± 1.3; with qCut
  30, 1416.0 ± 1.9, 330.1 ± 2.0, 102.4 ± 1.7, 41.1 ± 1.3 against 1416.7 ±
  3.2, 332.3 ± 2.2, 102.6 ± 1.7, 40.8 ± 1.1. Before the shower: no jet
  1794 ± 0.9 against 1796 ± 3.8 (−0.48), one jet 911.8 ± 1.6 against 909
  ± 7.2 (+0.38), two jets 432.5 ± 6.1 against 417.4 ± 8.0 (+1.50). The
  one-sided two-jet reading is the largest pull of every reading and
  inside the rule in all; after the veto it is not seen in any rate.
  The tool refused the ten runs as one bank because the first has twice
  the events: `nevents` was compared as a setting. Fixed with a test
  (`9d2d799`); the seven-run readings used the event files and were not
  affected.
* **The events' signs against their integration**, the seven files: pulls
  −0.89, +0.86, −0.46, +0.16, +0.64, +2.06, +2.81. Each is the command's
  own check; together +2.0σ high. The same direction as a typical run
  reading above the mean, and not a gate.
* **Lint**: the tip failed `clippy` on a binding never read in a test
  taken by cherry-pick (K4 saw it); removed (`c8b2aa4`), both lint lines
  and `fmt` clean on the tip (*manager-run*). My omission: I ran `fmt`
  after that cherry-pick and not the lint.
* **The hermetic job on the tip FAILED one test, and the test was wrong,
  not the code** (*manager-run*, `71ff913`, no submodule, own build
  directory: check rc 0; 3176 passed, **1 failed**, 59 ignored).
  `the_two_kinds_of_event_add_up_to_the_fixed_order_integrand`: "2 jets,
  point 37: 1.2276e-10 against 8.9127e-11". Printed at every failing
  point: 268 of 1500, all `u u > e+ e- u u`, the one Born of the test
  with two identical partons in the final state. There only one of the
  two emits, the integrand has three groups of sectors and weighs each by
  three (its S and H per group say so), and the test walked `2 + jets` =
  four and counted one twice (ratios 0.75 to 1.5). X3's commit replaced
  that line by the count of emitting legs; the cherry-pick kept both
  lines, the lint complained about the first being unused, and I removed
  the right one and kept the wrong one (`c8b2aa4`). X3 confirms its
  "17 passed" was of a tree with two local commits and not of what I
  picked. Fixed (`559a5fe`): all ten tests of the module pass, S + H is
  the fixed-order weight at 1500 two-parton points to 1.4e-16, lints
  clean. No production code was wrong or touched; the gate runs were of
  `a6ef691`, where the test is not. **What this was worth**: the check
  that S and H add up to the fixed-order weight with two partons was not
  in force on the sprint branch between `a62e672` and `559a5fe`, and is
  now, including the identical-parton Born. Hermetic job restarted on the
  corrected tip.
* **aMC@NLO's `q g` directories with two jets at NLO, 95.6 million new
  points: the reference moves up, towards us** (*agent-run*, R6, merged;
  *manager-checked*: the class total recomputed by points from the 81
  jobs of `sessions/R6-qg-nlo-iterations.json`, 62.790 ± 0.299). Banked
  62.20 ± 0.35; new seeds alone **62.79 ± 0.30**; ours 63.05 ± 0.19:
  **+0.7σ against the new runs**, +1.7σ against old and new together
  (62.55 ± 0.23). With the new `q g` the two-jet reference would be 84.32
  ± 0.26 and the gate's 84.53 ± 0.22 is +0.6σ. The banked reference file
  is unchanged. R6's reading of why the banked value is low: iterations
  with a large error are mostly above their channel's median (14 above, 3
  below), so a run that misses the rare large weights reads about 0.4 pb
  low and quotes a small error; weighted by 1/error the same iterations
  give 62.36, by points 62.79. It does not exclude a difference of 1%:
  that needs about 40 more CPU-hours on their side and more seeds on
  ours.
* **aMC@NLO's Born entry on both grid sets** (*agent-run*, R8, merged with
  its script `validation/madgraph/fxfx_born.py`), by points, pb: no jet
  1588.6 ± 0.6 against our 1589.0 ± 0.6; one jet 691.4 ± 1.1 against
  691.7 ± 0.5; **two jets 421.5 ± 1.0 against 420.4 ± 1.0**. R8 says
  plainly that the no-jet row was rerun with more points after a first
  pass 2.3σ from ours, knowing our number; one and two jets are first
  passes. MINT's own 1/error average of the two-jet iterations reads
  418.6 and 416.8, 1% low.
* **An eleventh integration** (R8, seed 11): two jets S 513.1 ± 7.6, H
  −78.8 ± 8.5, 434.3 ± 11.4; total 3146.2 ± 13.1. Eleven: 432.7 ± 4.6.
  Seeds 12 to 15 follow.
* **Where the two-jet reading stands.** Fixed order: the excess was in
  `q g` at +2.1σ against a reference that its own further points moved
  up by 0.9%; now +0.7σ. Merged: +2.1σ at eleven integrations against
  event-step integrals of two aMC@NLO integrations, which R8 and R6 both
  find to lose rare large weights in the same class. Everything that can
  be compared point by point agrees: virtual (24 + 54 + 22 points),
  census (46 Borns, 944 sectors), Born entry (0.3%), S + H against the
  fixed-order weight, three-jet events against the tree. No gate fails.
  Not closed: a 1% difference is excluded by neither side; filed as a
  precision matter with the seeds it needs.
* **The hermetic job on the corrected tip passes** (*manager-run*,
  `559a5fe`, no submodule, own build directory): check rc 0; **3177
  passed, 0 failed, 59 ignored**.
* **Pythia's reading of the leading-order samples on the tip**
  (*manager-run*; the gate's two scripts run directly, as the pixi task
  would first fetch): three samples, 2000 of 2000 consumed and showered
  in each, the negative control rejected. My first try read 0 of 2000
  everywhere: I had not set Pythia's data path, which the pixi
  environment sets. Not run: the three gates that read MadEvent's dumps
  and matched runs, which are not in the bundle or on this host.
* **The record is written**: [closeout.md](closeout.md). The sprint is
  closed on it; sessions still running (K4's runs on the measure, R8's
  seeds 12 to 15) add to the two-jet precision item, not to a criterion.
* **Can the binary read a CMS NLO gridpack's cards? No** (*manager-run*,
  the tip's binary, on the user's question; the card set was written
  from memory of CMS's FxFx Drell–Yan cards, not taken from their
  repository). In order met: (1) an aMC@NLO run card is not read: 30 of
  its names are unknown parameters (`req_acc`, `npoints_fo`,
  `parton_shower`, `mur_ref_fixed`, `reweight_scale`, `reweight_PDF`,
  `mll`, `mll_sf`, ...), the first stops the run, and a card without
  `drjj`, `draj`, `drjl` gets the leading-order defaults of 0.4, which
  the NLO run then refuses; `ptgmin = 20` is refused as an unimplemented
  cut. (2) Without `--matched pythia8 --virtual loops` a merged card is
  refused (fixed order takes one multiplicity) and a jet process has no
  virtual (the default is the closed form). (3) With the card rewritten
  by hand and both options: five massless flavours are refused, as the
  top's loops are missing; `/ b t` on a `[QCD]` line is refused. (4)
  `loop_sm` with four flavours, `e+ e-` or three lepton flavours, `ickkw
  = 3`, kT jets, `dynamical_scale_choice = -1`: runs and writes its
  artifact, with the heavy loops left out and no word of it in the
  output. Filed: the last point; the rest have items (run cards, massive
  loops, dynamical scales at fixed order, selections).
* **How the gridpack survey runs a build that is not a release**, as the
  survey's own session (`vg-validator`) answered; the user carried the
  question and the answer, as that session runs on the user's machine
  and this one was not given access to it. *Asserted by that session,
  not checked here.* (1) Whole surveys use release binaries; other code
  gets targeted reruns, from a local build or from
  `.github/workflows/dev-build.yml` run by hand on a full sha (static
  x86-64-v3 musl, artifact `vibegraph-dev-<sha>`), fixed budgets only.
  (2) One command line for every gridpack: `integrate` with the three
  cards, `--neval --niter --fixed-budget --seed -j 4 --parallel-diagrams
  --output-ldjson --out --log-file --no-network`; options differ by
  gridpack id at most, never by class of card, and no extra flag can be
  passed today. (3) The cards are those MadGraph ran with; for an
  aMC@NLO gridpack the aMC-format run card. A changed card or command is
  a patched run and not a pass. (4) The reference is the gridpack's own
  printed σ: at NLO the last final σ after event collection (139 of 170
  have one). Five seeds, every pull within 3. (5) **170 of 1010
  gridpacks are NLO: 104 FxFx, 9 MLM, 57 unmatched. All are refused at
  the process line today, and no NLO σ has ever been compared.**
  What it asks of the binary: the mode from the cards, the aMC run card
  read, nothing left out silently, σ of the same definition.
* **Checked here against that** (*manager-run*, the tip's binary, the
  survey's command line): both NLO modes accept `-j 4
  --parallel-diagrams --output-ldjson --log-file --no-network` and write
  one `result` record with σ, its error, the order and the virtual's
  source; the two NLO options are what the command line lacks. Filed:
  the mode from the cards; which σ a gridpack prints and its bias; the
  run-card item raised to medium.
* **The branch is `feat-nlo` from here** (owner, 2027-01-01): parallel to
  `main`, one pull request when the owner asks. The old name could not be
  deleted from this session and stays behind at `180211c`.
* **The next sprint is planned**:
  [massive-loops-higgs-jet](../massive-loops-higgs-jet/sprint.md), on the
  owner's request for the four items the survey needs and `p p > h j`
  through the top loop, compared at leading order with
  LHCHXSWG-2019-002. Its log continues there.

## 2027-01-02
* **Fifteen merged integrations** (R8's seeds 11 to 15 merged): two jets
  427.9 ± 5.0 against 417.4 ± 4.8 pb, +1.5σ. R8's eight alone 419.4 ±
  7.2; mine 437.7 ± 5.3; 2.0σ apart, in H (−64 against −75), not in S.
  Seed 15: 382.8 ± 37.4, χ²/dof 5.67, kept. R8 traces its points and
  runs seeds 16 to 20.
* **K4, finished numbers** (*agent-run*; tests and report to follow): for
  `u g > e+ e- u g` without the virtual the sum is independent of the
  subtraction parameters at the same points to 0.2 to 0.4% of the
  leading order (five settings; one that read +1.6σ was rerun at ten
  seeds and twice the points: −0.009 ± 0.041 pb); the parts move by up
  to 4.7 pb. Three-jet events from two-jet sectors: 21.291 ± 0.048
  against the tree's 21.246 ± 0.076. Not excluded: a fault below 0.4%,
  one in the virtual, one that only real densities show. The record's
  two-jet section carries these in place of the interim value.
* **K4's last work taken** as one commit (`claude/fxfx-K4` at
  `668e2b75`, squashed so that no commit authored as the model enters):
  the tests of the measure of the radiation off two jets and the report's
  addendum. *Agent-run*: both long tests at full size pass (differences
  wide −0.017 ± 0.041, narrow +0.016 ± 0.071 pb; three-jet 21.30 ± 0.18
  for 21.246 ± 0.076); `g u` wide −0.038 ± 0.056; one mutation (a wrong
  draw probability with the emission Jacobian times 1.1) fails all
  three; 3178 passed, 0 failed, 64 ignored. *Manager-run* on the tip:
  fmt, both clippy lines, the sector-draw test passes (the five long
  ones are ignored in the suite and were not rerun here).
* **Seed 15 traced by R8** (*agent-run*): one point, −135.9 pb, a soft
  counterterm in S whose Born passes the merging cut (jet at 10.05 GeV)
  while the real event misses it by 0.008 GeV in its clustering scale.
  The cancellation returns in the soft and collinear limits. 95% of the
  squared weight of S's large points is this class, mostly negative. No
  sign of a fault; a tail made by the cut. Written into the item with
  my reading of why the variance diverges logarithmically there.
* **Twenty merged integrations** (R8's seeds 16 to 20 merged): two jets
  425.6 ± 4.1 against 417.4 ± 4.8 pb, +1.3σ. The thirteen seeds run
  after the excess was seen read 419.1 ± 4.9 (+0.3σ); the first seven
  437.7 ± 5.2; 2.6σ between them. R8 is rerunning my seed 1 on its
  machine: the same seed must give the same numbers, or my seven were
  not the same run. Record and item updated.
* **The two groups of seeds are one run**: my seeds 1 and 5 repeated by
  R8 on its machine give the same S and H with two jets to every
  printed digit. The 2.6σ between seeds 1 to 7 and 8 to 20 is chance.
  R8 has nothing running; its work is merged.
