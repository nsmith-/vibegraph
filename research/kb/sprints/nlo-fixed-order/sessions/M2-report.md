---
type: Session Report
title: "M2 report: the comparison with aMC@NLO and MadLoop"
description: "All five aMC@NLO rows agree in LO, NLO and K and are gated; the poles meet MadLoop's to 3e-13; the low leading-order Drell–Yan readings were fluctuations."
status: draft
tags: [nlo, amcatnlo, madloop, validation, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "M2.md", title: "M2 brief"}
  - {id: references, resource: "M1-report.md", title: "M1 report: aMC@NLO and MadLoop references"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/claude/nlo-M2", title: "branch claude/nlo-M2: 27e774b the tests and manifest rows, then this report"}
---
Every comparison agrees, so every row is a gate and none is informational. No
physics code changed. Exit criterion 3 is met: five banked aMC@NLO rows are
compared, recorded and gated. Item 4, the banked layer's no-regression run, is
the manager's and was not done here.

## Leading-order Drell–Yan: the low readings were fluctuations

`m(ll) in [60, 120]` GeV, `μF = M_Z`, pb. Errors are `max(quoted, spread)` of an
unweighted seed mean. The pull is against the closed form, 1455.609.

| number | budget per seed | seeds | σ_LO | χ²/dof | pull |
|---|---|---|---|---|---|
| LO path | 400k × 6 | 3001–3040 | 1455.825(140) | 0.90 | +1.5 |
| LO path | 1.6M × 6 | 5001–5040 | 1455.692(70) | 0.82 | +1.2 |
| LO path | default target | 7001–7100 | 1455.373(150) | 1.01 | −1.6 |
| LO path | default target | 20001–20400 | 1455.551(78) | 1.18 | −0.8 |
| NLO path, `B` | 400k × 6 | 4001–4040 | 1455.697(120) | 1.05 | +0.7 |
| NLO path, `B` | 1.6M × 6 | 6001–6040 | 1455.659(59) | 0.64 | +0.8 |
| NLO path, `B` | default target | 7001–7100 | 1455.773(170) | 0.99 | +1.0 |
| aMC@NLO | its own | 10 | 1455.834(170) | 1.59 | +1.4 |

**The four numbers agree.** At 1.6M × 6, LO path minus NLO `B` is +2.3e-5
(+0.4σ); against aMC@NLO the two are −0.8σ and −1.0σ. The largest difference
between any two of the four at a fixed budget is 1.5σ (LO path against the closed
form, at 400k). No offset survives the larger budget: the two paths then read
+5.7e-5 and +3.4e-5, each about 1σ.

The readings that raised the question (−0.9σ, and P1's −1.8σ, −4.5e-4) used seeds
1–20. A hundred fresh seeds of P1's command read +1.0σ.

The LO path at the *default target* was the one set to stay low, −1.6σ over 100
seeds, so I ran 400 more, which read −0.8σ. All 500 give −6.5e-5, −1.4σ. A
one-sided effect of target mode is therefore below about 1.6e-4 (2σ), a sixth of
the 1e-3 one such run aims at.

**Up and down type**, pull with the seed-spread error:

| | up, ref 735.0695 | pull | down, ref 720.5397 | pull |
|---|---|---|---|---|
| LO path 400k × 6 | 735.228(69) | +2.3 | 720.597(72) | +0.8 |
| LO path 1.6M × 6 | 735.103(35) | +1.0 | 720.589(33) | +1.5 |
| LO path target, 400 seeds | 735.043(45) | −0.6 | 720.507(38) | −0.9 |
| NLO `B` 400k × 6, seeds 10001–10080 | 735.121(63) | +0.8 | 720.574(56) | +0.6 |
| NLO `B` 1.6M × 6, seeds 9101–9120 | 735.076(63) | +0.1 | 720.575(56) | +0.6 |

X2's low down-type piece (−1.1 to −1.5σ on shared seeds) does not come back.

**The closed form.** `dy_closed_form.py --check` reproduces the committed
reference. A second quadrature with different node counts and interpolation order
gives 1455.60923 and 1455.60946 (2e-8 and 2e-7); two lower orders give −2.0e-5 and
−1.4e-5. The reference is good to well below any reading here.

**O1's 3.5e-4** is not an error of the reference. It is the difference between the
numerical `μF` derivative of σ and the QCD plus photon evolution of the set.

* It reproduces: −2.0e-4, −1.7e-4, −3.9e-4 for QCD alone; with photon terms at
  α = 0.0078 it is +3.3e-4, +3.8e-4, +3.8e-4.
* It does not move with the step from 0.02 to 0.4 in `ln μ`, so it is not
  interpolation noise.
* Testing the densities one at a time, valence combinations close to 3e-5, but
  `q + q̄` misses +3.1e-4 (u), +6.7e-5 (d), +9.5e-5 (s) at `x = 0.003`.

So the set's own sea evolution leaves it. The pattern is roughly `e_q²`, which
suggests the photon part of the grid's evolution, but the ratio to the photon
splitting term is not constant (1.7–8.9) and I did not establish the mechanism.
σ at one fixed scale does not involve it.

## Poles and finite parts against MadLoop

`cargo test -p vibegraph-lib --test madloop_poles -- --nocapture`. Seven processes,
four points each (two kinematic points, two `μR`). Relative to the size of the terms;
bound 1e-10. MadLoop's own accuracy estimate is 3e-11 at its worst point.

| process | Born, 1/ε², 1/ε of `−I` | poles and finite part of `V` |
|---|---|---|
| `e+ e- > u u~`, `u u~ > e+ e-`, `d u~ > e- ve~` | 4/4 points | 4/4 points |
| `u u~ > z g`, `u u~ > g g`, `u g > u g`, `g g > g g` | 4/4 points | refused, outside the class |

The largest differences are 9e-15 (Born), 2.6e-13 (poles) and 2.8e-13 (finite).
Nothing is converted: MadLoop's prefactor, scheme and `μR` placement are the
design's.

The two `μR` of a point test the logarithm's coefficient only, not new kinematics.
A **finite error of `I` for a process with an outgoing or incoming gluon** passes.

## Cross sections against aMC@NLO

Through the shipped binary, 400 000 or 1 600 000 points × 6 iterations, `--fixed-budget`.
aMC@NLO's errors are also `max(quoted, spread)`.

| row | budget | seeds | | vibegraph | χ²/dof | aMC@NLO | χ²/dof | rel | pull |
|---|---|---|---|---|---|---|---|---|---|
| `ee91_jj` | 400k | 8001–8020 | LO | 32972.5(21) | 1.54 | 32970.2(19) | 1.21 | +7.0e-05 | +0.83 |
|  |  |  | NLO | 34210.4(22) | 1.45 | 34205.6(28) | 1.60 | +1.4e-04 | +1.37 |
|  |  |  | K | 1.037544(20) | 1.08 | 1.03747(10) |  | +7.2e-05 | +0.70 |
| `ee500_jj` | 400k | 8001–8020 | LO | 2.17252(11) | 0.79 | 2.17230(14) | 0.70 | +1.0e-04 | +1.19 |
|  |  |  | NLO | 2.25406(13) | 1.00 | 2.25420(23) | 0.55 | -5.8e-05 | -0.49 |
|  |  |  | K | 1.037534(28) | 0.87 | 1.03770(13) |  | -1.6e-04 | -1.26 |
| `dy13_m60_120_mu_mz` | 400k | 8101–8120 | LO | 1455.40(17) | 1.08 | 1455.83(17) | 1.59 | -3.0e-04 | -1.82 |
|  |  |  | NLO | 1651.69(27) | 0.86 | 1652.04(44) | 3.67 | -2.1e-04 | -0.68 |
|  |  |  | K | 1.13487(15) | 0.73 | 1.13478(33) |  | +8.6e-05 | +0.27 |
| `dy13_m60_120_mu_mz` | 1.6M | 6001–6040 | LO | 1455.659(59) | 0.64 | 1455.83(17) | 1.59 | -1.2e-04 | -1.00 |
|  |  |  | NLO | 1652.048(96) | 0.94 | 1652.04(44) | 3.67 | +3.0e-06 | +0.01 |
|  |  |  | K | 1.134915(55) | 1.13 | 1.13478(33) |  | +1.2e-04 | +0.42 |
| `dy13_m200_400_mu_mz` | 400k | 8101–8120 | LO | 1.88545(20) | 0.61 | 1.88520(41) | 1.45 | +1.3e-04 | +0.55 |
|  |  |  | NLO | 2.37845(36) | 0.71 | 2.37879(54) | 1.51 | -1.4e-04 | -0.52 |
|  |  |  | K | 1.26148(17) | 1.07 | 1.26182(40) |  | -2.7e-04 | -0.80 |
| `wp13_mlnu50` | 400k | 8201–8220 | LO | 9371.9(11) | 0.78 | 9369.7(27) | 2.36 | +2.4e-04 | +0.76 |
|  |  |  | NLO | 10446.9(21) | 1.22 | 10443.9(30) | 0.24 | +2.9e-04 | +0.81 |
|  |  |  | K | 1.11470(24) | 2.04 | 1.11465(46) |  | +4.8e-05 | +0.10 |
| `wp13_mlnu50` | 1.6M | 8301–8320 | LO | 9371.19(57) | 1.14 | 9369.7(27) | 2.36 | +1.6e-04 | +0.54 |
|  |  |  | NLO | 10446.44(94) | 0.47 | 10443.9(30) | 0.24 | +2.5e-04 | +0.81 |
|  |  |  | K | 1.114741(83) | 0.60 | 1.11465(46) |  | +8.5e-05 | +0.20 |

The `W` row was given 60 more seeds, 11001–11060, because its K scattered by χ²/dof
2.04: LO 9370.46(62), +0.3σ; NLO 10447.9(12), +1.2σ; K 1.11498(11),
+0.7σ, χ²/dof 1.43.

The gate itself uses seeds 11–15 at 400k × 6:

| row | LO pull | NLO pull | K pull | our χ²/dof (LO, NLO, K) |
|---|---|---|---|---|
| `ee91_jj` | +0.22 | +0.80 | +0.74 | 0.89, 0.91, 1.18 |
| `ee500_jj` | −0.09 | −0.55 | −0.68 | 2.43, 2.11, 0.80 |
| `dy13_m60_120_mu_mz` | −2.35 | −1.01 | +0.40 | 0.36, 0.91, 1.65 |
| `dy13_m200_400_mu_mz` | +0.03 | −0.70 | −0.68 | 0.27, 1.42, 1.56 |
| `wp13_mlnu50` | +1.17 | +1.60 | +0.60 | 0.98, 1.59, 3.86 |

* The Z-window LO reading is the one gate pull above 2. The brief asks for more
  seeds there: they are the 20 and 40 in the table above (−1.8, −1.0) and the LO
  section. I chose seeds 11–15 before seeing their values and kept them.
* K for the W row has χ²/dof 3.86 over the gate's five seeds, against a limit of 5.
* **`wp13_mlnu50` has no other committed reference.** aMC@NLO is alone there. M1's
  report quotes 9371.64, 10447.2 and 1.114767 from an uncommitted closed form; this
  side's 1.6M reading is −0.8σ, −0.8σ and −0.3σ from those.

## The initial states, against the closed form

`validate_nlo_drell_yan`'s `budget_study`, Z window.

| | 400k, 9001–9020 | 400k, 10001–10080 | 1.6M, 9101–9120 |
|---|---|---|---|
| `q q̄` | +0.5 | +0.6 | +0.3 |
| `q g` | **+3.0** | −0.3 | +1.2 |
| `q g`, up | **+3.2** | −0.9 | +1.1 |
| NLO | +2.6 | +0.6 | +1.2 |

The first column's `q g` was worth a second look: +4.3e-4 of σ_LO. Eighty fresh
seeds at the same budget read −2e-5 of it, so it was a fluctuation.

## A1's sign pattern

`restricting_the_dipoles_budget_study`, row `u g > e+ e- + jet`, own seeds. The
"relative sum" is (change of `R − ΣD`) + (change of the integrated terms), over the
latter; it should be zero.

| family, splitting, α | A1, seeds 101–120, 200k | 100k points, seeds 1001–1040 | 400k points, seeds 2001–2040 |
|---|---|---|---|
| FI `q → q g`, 0.5 | −0.0073(34), −2.1 | +0.0034(34), +1.0 | +0.0031(17), +1.8 |
| FI `q → q g`, 0.1 | −0.0080(40), −2.0 | −0.0001(41), −0.0 | +0.0009(21), +0.4 |
| IF `g → g`, 0.5 | −0.0061(21), −2.9 | −0.0016(21), −0.8 | +0.0009(11), +0.9 |
| IF `g → g`, 0.1 | −0.0006(28), −0.2 | −0.0000(27), −0.0 | −0.0003(14), −0.2 |

**No bias survives.** FI `q → q g` at α = 0.5 reads positive twice where A1 read it negative,
and IF `g → g` changes sign between the budgets, both with errors at or below A1's; at
400k points the errors are 0.0017 and 0.0011. Of all 14 readings of the row, 6 are
negative at 100k and 4 at 400k, and the largest pull is +2.2. These bound a bias at α = 0.5 to about
0.5% (FI) and 0.3% (IF) of the change of the integrated terms.

## Manifest

| row | tier | mode |
|---|---|---|
| `nlo_ee91_jj`, `nlo_ee500_jj`, `nlo_dy13_m60_120_mu_mz`, `nlo_dy13_m200_400_mu_mz`, `nlo_wp13_mlnu50` (`integrals`) | banked | `gate` |
| `nlo-madloop` (standalone) | hermetic | `gate` |

None is `info`. The process rows went straight to `gate` because the sweeps came
first. Each note has the card correspondence, the bounds and the measured pulls. The
collator takes one σ pair per cell, so a row has an `lo` and an `nlo` measurement. **The
rendered report does not show a run's K**: the test enforces it and writes it into the
`nlo` cell file, but the collator prints the manifest's note instead, which has the K
measured here. `nlo-madloop` writes no row file and is listed without numbers.

## Tests

| test | compared with | cannot see |
|---|---|---|
| `madloop_poles` | MadLoop's `1/ε²`, `1/ε` and finite part | finite errors of `I` outside the quark-line class; `K`, `P`, dipoles; `γ_i` exchanged between legs |
| `validate_nlo_amcatnlo` (banked, 45 s) | aMC@NLO σ_LO, σ_NLO, K | errors below ~1e-3; `μR ≠ μF`; lepton cuts; the split by initial state; anything wrong in the W row on both sides |
| `restricting_the_dipoles_budget_study` (ignored) | the integrated terms | what does not depend on `α` |

Mutations, on a copy of the tree:

| mutation | result |
|---|---|
| `B_ik` of legs 2 and 3 exchanged | `madloop_poles`: 12 failures, single pole of the three four-parton processes only |
| sign of the logarithm in the single pole | 28 failures, all seven processes |
| `n_f + 1` in `γ_g` | 16 failures, the four processes with gluons |
| `p·p` for `2p·p` in the logarithm | 28 failures |
| `−8 + π²` → `−7 + π²` | 12 failures, finite part of the three in-class processes |
| `−8 + π²` → `−8` | `validate_nlo_amcatnlo`: all five rows fail, K off by −22 to −24% |
| `P` dropped | the three proton rows fail, `e+ e-` rows unchanged. K pull +4.4 at the Z, −146 at 200–400 GeV, +29 for the W |
| `K` dropped | the three proton rows fail, K pulls −16 (Z), −168 (200–400 GeV), −11 (W); `e+ e-` rows unchanged |

The `P` line is worth knowing: with `μF = M_Z` the Z window is nearly blind to `P`
(0.2% of σ), because the scale sits on the peak. The high window is what gates it.

## Gate

Workspace profile, except the banked tests, which need `release-debug` as the pixi task does.

| command | result |
|---|---|
| `cargo fmt --all --check` | rc 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | rc 0; also with `--features vibegraph/extended-validation` |
| `cargo test --workspace --no-fail-fast` | rc 0: 89 binaries, 2878 passed, 0 failed, 36 ignored |
| `cargo test -p vibegraph-lib --profile release-debug --features extended-validation --test validate_nlo_drell_yan` | 4 passed, 1 ignored, 77 s |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test validate_nlo_amcatnlo --test cli_nlo --test cli_nlo_proton` | 5, 8 and 1 passed |
| `cargo run -p vibegraph-validation-report` | the five new rows render as ✅ and `nlo-madloop` is listed. It exits 1, because the rest of the banked layer was not run here and those cells are missing |
| `python3 scripts/kb.py lint` | 0 errors, 11 warnings, none from this file |

The first clippy run failed on `type_complexity` in `madloop_poles.rs`; that is fixed in
the commit. The rest of the banked layer was **not** run.

## Commands

```sh
export LHAPDF_DATA_PATH=validation/pdf; N=validation/nlo
# one seed of a sweep; repeat over the seeds in the tables
B="--fixed-budget --niter 6 --neval 400000"   # or 1600000; empty for the default target
vibegraph --no-network --no-tui --output-ldjson integrate $N/dy13_proc_card.dat \
  --run-card $N/dy13_m60_120_mu_mz_run_card.dat --out out/$s --force --no-maxima-scan --seed $s $B
# NLO path: dy13_nlo_proc_card.dat, ee_jj_nlo_proc_card.dat, wp13_enu_nlo_proc_card.dat
# the split by initial state and charge
NLO_DY_ROW=m60_120_mu_mz NLO_DY_NITER=6 NLO_DY_NEVAL=1600000 NLO_DY_SEEDS=20 NLO_DY_FIRST_SEED=9101 \
  cargo test --profile release-debug -p vibegraph-lib --features extended-validation \
  --test validate_nlo_drell_yan -- --ignored budget_study --nocapture
# the dipole cut
NLO_ALPHA_FIRST_SEED=1001 NLO_ALPHA_SEEDS=40 NLO_ALPHA_POINTS=100000 \
  cargo test --profile release-debug -p vibegraph-lib --lib -- --ignored budget_study --nocapture
# the rows
cargo test --profile release-debug -p vibegraph --features extended-validation \
  --test validate_nlo_amcatnlo -- --nocapture --test-threads 1
python3 validation/nlo/dy_closed_form.py --check   # needs LHAPDF's Python module
```

The up/down split of the LO path sums the `configurations` of the ldjson result by the
first letter of their label. The second quadrature and the evolution study were
throwaway scripts and are not committed.

## Deviations

1. **Seeds 11–15 in the gate, not 1–5.** Seeds 1–5 repeat the sampling of
   `validate_nlo_drell_yan`'s Z row, and the two gates would fail together.
2. **`αs` is compared at 1e-5.** See the first item below.
3. **The dipole-cut study is an ignored test** in A1's harness, driven by environment
   variables like X2's `budget_study`, so the numbers can be repeated.
4. I stopped a second target-mode sweep of the NLO path after 75 of 300 planned seeds
   to free the machine. It read σ_LO +0.5σ, σ_NLO +0.4σ, K −0.1σ.

## Errors in the inputs

* **M1's report** expects vibegraph to return 0.118000446 for `αs(M_Z)` on the `e+ e-`
  rows. It returns 0.118, which is right: the Newton residual vanishes at `Q = M_Z`.
  aMC@NLO interpolates linearly in 255 steps of `ln Q` between 4.7 GeV and 100 TeV
  (`ALPHAS_from_grids`, `Template/NLO/Source/alfas_functions.f`). I recomputed that
  interpolation and it gives 0.11800044614252592, the banked value to every digit. The
  3.8e-6 is 1e-7 in K.
* The brief file names `sigma_reference.json`; the file is `amcatnlo_sigma_reference.json`.

## For downstream sessions

* `nlo-generation-missing` has its `closes_when`; the PR that merges this should delete
  the file. I did not touch it.
* The banked layer gains 45 s of integration on four cores, plus a test binary to build.
* `extended-validation`'s change-to-gate map does not mention the NLO tests, mine or
  the earlier ones.

## Found

* No disagreement and no physics defect.
* **The quoted K error of the W row is a little small at 400k × 6.** Seeds 8201–8220 and
  11001–11060 pooled (80) scatter with χ²/dof 1.59, one of them at −4.5σ, where 1.0 ± 0.16 is
  expected. No single part stands out (virtual 1.23, real 1.20, collinear 1.24, Born 0.85).
  It is 0.60 over 20 seeds at 1.6M × 6, and 0.90 for the Z window at 400k. So on this
  row a single 400k run understates its K error by about 25%. Every
  reading here takes the spread when it is larger, and the mean shows no shift. Not chased
  further.
* A `q g` or `q q̄` check at one `μF` on the Z peak does not test `P`; keep the
  200–400 GeV row if rows are ever trimmed.
* The W row could have a second reference: O1's script needs a W Born and the
  `u d~`, `c s~` luminosities, which M1 wrote and did not commit.
