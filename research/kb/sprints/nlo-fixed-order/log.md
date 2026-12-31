# nlo-fixed-order log

## 2026-12-30
* **Creation**: Sprint folder created.
* **Plan**: the manager (claude-code/claude-fable-5-2) wrote the design, the
  audit, decisions D1–D3 and the session briefs on the user's instruction to
  choose the strategy from the bundle. No person has approved the design or the
  decisions; they stay at `draft`.
* **Toolchain**: `pixi install -e madgraph --locked` works in the cloud
  container, and the pinned MadGraph generates `e+ e- > j j [QCD]`; see the
  audit for the two launch defects found.
* **O1, K1 landed.** O1 ran in wave 1 (it depends on nothing). The manager
  re-ran `dy_closed_form.py --check` (matches the committed reference) before
  merging.
* **Design amendment** (from K1's report): the conventions table gains the
  initial-state colour-average factor `n_c(a)/n_c(ãi)` for dipoles and `K`/`P`
  terms that change the incoming parton's representation; the initial–initial
  map returns the recoil transformation instead of taking the whole event.
* **C1 landed.** Design amendment (from C1's report): the correlation
  matrices are built on request, as the brief said, not at compile time.
* **C2 landed** and was merged; S1 dispatched on K1 + C1 + C2 while I1 runs.
* **I1 landed** and was merged. Brief correction (from I1's report): the
  `1/ε` coefficient of `⟨I⟩` has the logarithm term with a minus sign.
* **V1 landed** and was merged; the manager re-ran the `nlo::` unit tests on
  the merged branch (47 pass). Two things it settled that the brief left open:
  a quark line with one leg incoming and one outgoing is supported (the
  deep-inelastic constant), and a Born with no coloured leg is admitted with a
  zero virtual rather than refused. Brief corrections (from V1's report): the
  two-jet expressions are the paper's `m21loop`, `I2ee` and `ee2`; `g g > h`
  has no tree diagram in the SM, so it is not an admission example.
* **M1 dispatched** ahead of X1 (it depends on no code session), capped at two
  cores while S1 builds beside it.
* **S1 landed** and was merged; the manager re-ran the `nlo::` unit tests on
  the merged branch (58 pass, 1 ignored). `R − ΣD` cancels in every soft and
  collinear limit of sixteen real subprocesses, with the limits generated
  independently of the dipole list. Design amendment (from S1's report):
  oracle row 5 now states the Born-level observable each dipole must be
  weighted by, and adds `u d > e+ e- u d`, the only real that exercises the
  3/8 colour-average ratio. A1's brief now takes the Born-level `pT`
  requirement from the start instead of as a fallback.
* **X1 dispatched** on S1 + I1 + V1.

## 2026-12-31
* **Next scope, from the user** (while X1 and M1 run): once this sprint's scope
  is done, start a general one-loop engine, "building a tensor integral
  reduction library or using an existing one". It replaces D2's "follow-up"
  status for the general provider; it is a new sprint, planned at this one's
  close-out, and does not change this sprint's scope or exit criteria.
* **X1 landed** and was merged: `e+ e- > j j` at NLO. Over 100 seeds,
  `(σ_NLO/σ_LO − 1)/(αs/π)` is 0.9997(3), 0.9996(4), 0.9994(6) at √s = 35,
  91.188, 500 GeV, seed χ²/dof 0.92–0.96, and the Born-plus-virtual part and
  the real-minus-dipole part each match their own closed form. Flat RAMBO has
  infinite variance on the real part; the session built the dipole-inverse
  channel. Brief correction (from X1's report): no process with colourless
  beams can test cuts on mapped against real momenta (final–final maps never
  move a colourless leg); X1 tests that on single points of `u u~ > e+ e- g`.
  For P1: the default run card is refused for its active parton cuts.
* **X2 dispatched** to a cloud session of its own (`claude/nlo-X2`), on the
  user's instruction of 2026-12-31 to farm work out so the long runs on the
  manager's host do not hold up the rest.
* **M1 landed** and was merged: five aMC@NLO rows with per-seed values
  (`validation/nlo/amcatnlo_sigma_reference.json`) and MadLoop pole
  coefficients at four points each of seven processes
  (`validation/nlo/madloop_poles.json`). Every row's K agrees with a closed
  form within 1.4σ (`ee91_jj` 1.03747(10) and `ee500_jj` 1.03770(13) against
  1.037561; the Z-window Drell–Yan row 1.13477(33) against O1's 1.134951; the
  200–400 GeV row 1.26182(40) against 1.261537; `wp13_mlnu50` 1.11465(46)
  against 1.114767). The manager recomputed each row's seed mean from the
  banked per-seed values. aMC@NLO's quoted NLO error is about half the seed
  scatter on the Z-window row (χ²/dof 3.67 over ten seeds): comparisons use
  the seed spread. MadLoop's coefficients are already in the design's
  convention. For the CLI session: fixed-energy beams refuse a multiparticle
  final state (`e+ e- > j j`) even at LO, and exit criterion 1 needs that line;
  the W row carries `m(e⁺ν) > 50 GeV` through `mmnl` and `dsqrt_shat`. The
  closed forms M1 used for the `e+ e-` and W rows came from scripts it did not
  commit; O1's committed reference covers Drell–Yan only.
* **X2 landed** (cloud session, `claude/nlo-X2` at `8720b57`) and was merged:
  `p p > e+ e-` at NLO. Against O1's closed-form reference, five seeds,
  unweighted mean, the `q q̄` and `q g` pieces separately: Z window at
  `μ = M_Z` `q q̄` 473.80(30) against 473.78, `q g` −276.99(36) against
  −277.34, NLO 1652.12(54) against 1652.05 (at four times the budget
  1651.85(30)); the 200–400 GeV window and the two varied scales agree
  likewise, every pull below 1.7. The manager ran the banked test on the merged
  branch (`validate_nlo_drell_yan`: 4 passed, 1 ignored). In that run the
  down-type LO piece reads −1.1 to −1.5σ in three rows; the rows share seeds,
  so it is one fluctuation until other seeds say otherwise: M2 looks at it
  with seeds of its own. X2's findings for the CLI session: O1's cards are
  refused at NLO as committed (the default parton cuts are on); a pair-mass
  cut is required, `ptl` alone is refused; only colour-singlet final states
  work at proton beams. Three mutations pass the Drell–Yan reference and are
  caught only by hermetic tests (PDFs at `μR`, dipole cuts read on real
  momenta, the two beams' `μF` exchanged): the reference has `μR = μF` and no
  lepton cuts.
* **A1 and P1 dispatched** to cloud sessions (`claude/nlo-A1`,
  `claude/nlo-P1`).
* **A1 landed** (cloud session, `claude/nlo-A1` at `5ef922a`, gated on the
  sprint tip with X2 in) and was merged: the dipole cut `α`.
  `integrand.set_dipole_cut(DipoleCut::uniform(α)?)` on `FixedBeamNlo`,
  `ProtonNlo` or `BoundProcess`. For α = 0.5 and 0.1, twenty seeds, the change
  of the real-minus-dipole part cancels the change of the integrated terms in
  every family and splitting (FF, FI, IF, II; 36 readings, relative to the
  integrated change mostly within 0.3%, largest pull −2.9 on IF `g → g` at
  α = 0.5, which reads −0.7 on forty other seeds). `e+ e- > j j` keeps
  `K − 1 = αs/π` at α = 1, 0.5, 0.1. The terms are placed differently from
  Nagy's (only final–final dipoles change `I`; everything with an incoming
  parton sits in `K` at `x < 1`); the sum equals his printed `I(α) + K(x, α)`
  to 1e-9. Code calling `k_operator` or `BoundBorn::collinear` directly at
  α < 1 must add the restriction terms. Blind spots: α-independent constants
  of the FI and IF integrated terms; `p p > e+ e-` with real PDFs was not run
  at α < 1. For M2 to read: 19 of the 28 mixed-process readings are negative,
  and four of the α = 0.5 readings sit near −2σ; the readings of one process
  share samples, and the forty-seed repeat of the `u g` row is clean, so this
  is recorded, not acted on. The manager re-ran `nlo::` (87 passed) and the
  banked Drell–Yan test (4 passed) on the merged branch.
* **P1 landed** (cloud session, `claude/nlo-P1` at `9bb18a9`, gated on the
  sprint tip with A1 in) and was merged: `[QCD]` process cards through
  `vibegraph integrate`. **Exit criterion 1 is met**: the manager ran
  `vibegraph integrate validation/nlo/ee_jj_nlo_proc_card.dat --run-card
  validation/nlo/ee500_jj_run_card.dat` on the merged branch and read
  `σ_LO = 2.1724 ± 0.0015 pb`, `σ_NLO = 2.2536 ± 0.0018 pb`,
  `K = 1.03739 ± 0.00047` (`1 + αs/π = 1.03756`), the integration itself in
  0.75 s; the session's transcript of `p p > e+ e- [QCD]` on the Z-window card
  reads `K = 1.1340 ± 0.0014` (closed form 1.13495), and over seeds 1–20
  `σ_LO = 1454.96(37)` against 1455.61 and `σ_NLO = 1651.37(52)` against
  1652.05. Decisions the session took: a result-only `nlo.json` record, which
  `generate` and `inspect` refuse; the NLO path accepts a multiparticle final
  state at fixed-energy beams, the LO refusal stays; no user option for the
  dipole cut. The committed Drell–Yan cards now carry the lines that switch
  the parton cuts off; `wp13_mlnu50_run_card.dat` has `dsqrt_shat = 0` since an
  NLO run refuses 50. The report lists the bundle concepts to update at
  close-out.
* **The leading-order Drell–Yan number reads low three times**: X2's five
  seeds −0.9σ, the manager's re-run the same seeds, P1's twenty seeds through
  the CLI −1.8σ (−4.5e-4 of σ_LO), while aMC@NLO's ten seeds read +1.3σ against
  the same closed form. O1 recorded an unexplained 3.5e-4 in its own `μF`
  self-test. None is significant alone; together they are M2's first
  question, to be settled on the established LO path (`integrate` without
  `[QCD]`) with seeds and budget of its own before any NLO pull is read.
* **M2 dispatched** to a cloud session (`claude/nlo-M2`): the references are
  banked, so it needs no MadGraph. The banked layer's no-regression run is the
  manager's, on this host.
* **M2 landed** (cloud session, `claude/nlo-M2` at `46a5366`) and was merged:
  **exit criterion 3 is met.** Every comparison agrees and no physics code
  changed.
  - *The leading-order question is closed*: against the closed form 1455.609
    the LO path reads +1.5σ (40 seeds, 400k × 6) and +1.2σ (1.6M × 6), the NLO
    path's Born +0.7σ and +0.8σ, aMC@NLO +1.4σ; LO path minus NLO Born at the
    larger budget is +2.3e-5 (+0.4σ). The earlier low readings were
    fluctuations of seeds 1–20 (−1.6σ over 100 seeds at the default target,
    −0.8σ over 400 fresh ones); the low down-type piece does not return. The
    closed form is confirmed by a second quadrature to 2e-7; O1's 3.5e-4
    residual belongs to the PDF set's own sea evolution (mechanism not proven)
    and does not touch σ at a fixed scale.
  - *σ against aMC@NLO*, pulls LO/NLO/K, 20 seeds at 400k unless said:
    `ee91_jj` +0.83/+1.37/+0.70; `ee500_jj` +1.19/−0.49/−1.26; Z window
    −1.82/−0.68/+0.27, and −1.00/+0.01/+0.42 with 40 seeds at 1.6M; 200–400 GeV
    +0.55/−0.52/−0.80; W +0.76/+0.81/+0.10, and +0.54/+0.81/+0.20 at 1.6M. The
    W row has no other committed reference.
  - *Poles against MadLoop*, 7 processes × 4 points: Born 9e-15, poles 2.6e-13,
    the provider's finite part 2.8e-13 on the three processes in its class.
    Blind to a finite error of `I` outside the class.
  - *A1's sign pattern* does not survive 40 seeds of M2's own at two budgets
    (FI `q → q g` +1.0σ/+1.8σ, IF `g → g` −0.8σ/+0.9σ at α = 0.5).
  - Manifest: five banked `gate` rows (`nlo_ee91_jj`, `nlo_ee500_jj`,
    `nlo_dy13_m60_120_mu_mz`, `nlo_dy13_m200_400_mu_mz`, `nlo_wp13_mlnu50`)
    and the hermetic `nlo-madloop`. The gate's seeds 11–15 read −2.35 on the
    Z-window LO; the larger sweeps above are its context.
  - Found: the quoted K error on the W row is about 25% small at 400k × 6
    (χ²/dof 1.59 over 80 seeds), not at 1.6M; the Z peak at one `μF` does not
    test `P` (the 200–400 GeV row does); `αs(M_Z) = 0.118` exactly here,
    aMC@NLO's 0.118000446 is its grid interpolation.
* The banked layer's no-regression run (M2's item 4) is the manager's: started
  on the merged tip `40777b7` in `/home/user/wt/validate`.
* **H1 dispatched** to a cloud session (`claude/nlo-H1`).
* **H1 landed** (cloud session, `claude/nlo-H1` at `15c1580`) and was merged.
  No physics fault found. Fixed: the colour-average ratio and emitter Casimir,
  `(2π)^(4−3n)`, the parton mass/colour lookup and the gluon code each said
  once; the final-state channel's phase-space weight is now the function the
  kinematics test checks; a `usize::MAX` sentinel removed; kernels,
  kinematics, distributions and bound evaluators narrowed to `pub(crate)`;
  two tests' cost cut (11.6 s → 0.09 s; 35 s → 9.8 s, the latter by a quarter
  of the points per seed, its worst error rising from 2.1% to 4.3% of a term
  under an unchanged 5% bound, the five α mutants still caught). **Exit
  criterion 2 is met**: every oracle row 1–10 has a test that passed and that
  a mutation breaks; the table is in H1's report and goes into the close-out.
  The manager re-ran on the merged branch: clippy with warnings denied, `fmt`,
  `nlo::` (91 passed), `oneloop::` (115 passed), the CLI's NLO tests.
* **Close-out drafted** (a local Opus agent in its own worktree, reviewed by
  the manager, merged): the sprint record, three measurement concepts, the
  design and five other concepts brought in line with what was built,
  `nlo-generation-missing` deleted, twenty items filed, notes on three
  existing ones. Two statements of this log are corrected by it:
  - the X2 entry's "every pull below 1.7" is wrong: X2's own table has the
    leading-order reading of the 200–400 GeV window at −2.28 on one of its two
    budgets (+0.03 on the other); the record states −2.3;
  - the A1 entry's "19 of 28 mixed-process readings negative, four of the
    α = 0.5 readings near −2σ" does not match A1's table as recounted (15 of
    26 mixed readings negative, 20 of all 36; three α = 0.5 pulls at or beyond
    −1.9). Neither count is used in the record; M2's re-run is what settles it.
  Left for the owner: `decisions/release-scope-lo-mlm.md` (stable, reviewed
  by a person) still puts NLO outside the release goal; the edited concepts
  describe `[QCD]` as a capability outside that goal and do not change it.
* **The banked layer on `40777b7`**: `pixi run --skip-deps validate` exit 0
  after 81 minutes, 122 test binaries and 3476 tests, none failing; 84 rows,
  225 cells measured (218 passing, 7 informational, as before the sprint's
  later merges), every gate cell passed. **Exit criterion 4 is met at that
  commit**; the run is repeated on the branch's last commit at the sibling
  sprint's close. **The sprint is closed.**
* **The banked layer on `e5757c0`**, the branch's last commit that changes
  code or tests, after the hygiene review's refactor and the sibling sprint's
  later merges: exit 0, 3492 tests, none failing, the same 225 measured cells
  (218 passing, 7 informational), every gate cell passed;
  `validate_nlo_amcatnlo` 5 passed, `validate_nlo_drell_yan` 6 passed. The
  full account is in the
  [one-loop-engine record](../one-loop-engine/closeout.md).
