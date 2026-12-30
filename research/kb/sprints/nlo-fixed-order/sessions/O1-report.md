---
type: Session Report
title: "O1 report: a closed-form Drell–Yan reference at NLO QCD"
description: "Four mass-window rows of p p > e+ e- at LO and NLO QCD by quadrature, to about 7e-6; the LO anchors on vibegraph within 0.7σ at the 2e-4 level."
status: draft
tags: [nlo, drell-yan, oracle, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-30}
sources:
  - {id: script, resource: "https://github.com/nsmith-/vibegraph/commit/5f43eacd5c508747eb7bc2d22356d49505cc8dcc", title: "test(nlo): closed-form Drell-Yan reference at LO and NLO QCD"}
  - {id: br, resource: "https://arxiv.org/abs/hep-ph/0501178", title: "Blümlein, Ravindran: Mellin moments of the Drell–Yan and Higgs coefficient functions"}
  - {id: admp, resource: "https://arxiv.org/abs/hep-ph/0306192", title: "Anastasiou, Dixon, Melnikov, Petriello: Dilepton rapidity distribution in the Drell–Yan process at NNLO"}
---
Files, all under `validation/nlo/`: `dy_closed_form.py`,
`dy_closed_form_reference.json`, `dy13_proc_card.dat` and one
`dy13_<row>_run_card.dat` per row. Nothing under `vibegraph-lib/src/nlo/` was
read or run.

## Reference numbers

13 TeV, `μR = μF = μ`, lhaid 247000 member 0, pb. The error is the sum over the
three axes (mass, `z`, luminosity) of the change from halving that axis's panels.

| Row | `αs(μ)` | σ_LO | σ_NLO | `q q̄` `O(αs)` | `q g` `O(αs)` | σ_NLO error |
|---|---|---|---|---|---|---|
| `m60_120_mu_mz` | 0.1300027 | 1455.6092 | 1652.0453 | +473.7810 | −277.3450 | 0.009 |
| `m200_400_mu_mz` | 0.1300027 | 1.885218 | 2.378272 | +0.425585 | +0.067469 | 6e-7 |
| `m60_120_mu_2mz` | 0.1172104 | 1621.9039 | 1667.7132 | +582.1713 | −536.3620 | 0.012 |
| `m60_120_mu_halfmz` | 0.1460621 | 1275.4882 | 1648.9267 | +369.6455 | +3.7930 | 0.007 |

```bash
export LHAPDF_DATA_PATH=validation/pdf
PY=/home/user/vibegraph/.pixi/envs/madgraph/bin/python
$PY validation/nlo/dy_closed_form.py --write      # about 1 min
$PY validation/nlo/dy_closed_form.py --check      # "matches the committed reference"
$PY validation/nlo/dy_closed_form.py --self-test  # about 10 s
```

The quadrature is composite Gauss–Legendre with 8 nodes per panel. The committed
values use 4 mass panels (per segment, three segments where the window holds the
Z), 2 × 6 in `z` and 12 in the luminosity. From (2, 2 × 6, 6) panels, doubling any
one axis moved σ_NLO of the first row by at most 3e-6. It is a fixed rule with a
halving test, not an adaptive one.

## Formulae

`σ̂₀` is the massless `γ`/`Z` Born with a fixed width in the propagator; `L =
ln(M²/μF²)`; both functions multiply `αs(μR)/2π`:

```text
ω_qq̄ = C_F { (2π²/3 − 8) δ(1−z) + 4(1+z²)[ln(1−z)/(1−z)]_+ − 2(1+z²)/(1−z) ln z
             + 2 L [(1+z²)/(1−z)]_+ }
ω_qg = T_R { (z²+(1−z)²)[ln((1−z)²/z) + L] + 1/2 + 3z − 7z²/2 }
```

| What | Source | Status |
|---|---|---|
| Convolution `δ(x − z x₁x₂)`, prefactor `4πα²/(3N_c Q² S)` | Blümlein–Ravindran[^br], `eq14`, `eq16` | read from the arXiv LaTeX |
| Mellin moments with `L` terms, in `αs/4π` | same, appendix A.1, `Δ_qq̄^(1)`, `Δ_qg^(1)` | read from the arXiv LaTeX |
| `z`-space forms at `μF = M` | Anastasiou et al.[^admp], `qqNLO`, `qgNLO`, integrated over their `y` | read from the arXiv LaTeX; the integration over `y` was done by hand |
| Altarelli–Ellis–Martinelli, NPB 157 (1979) 461; Hamberg–van Neerven–Matsuura, NPB 359 (1991) 343 | original papers | **not consulted** (no arXiv source); cited through the two above |

No term depends on `μR` beyond `αs(μR)`, because the Born has no `αs`.
Identical- and different-flavour `q q` channels and `g g` start at `O(αs²)`.

## Inputs, and how each was checked

- **Flavours: u, d, s, c**, no `b` and no photon. `vibegraph enumerate` on the
  card lists exactly `u u~`, `c c~`, `d d~`, `s s~` (each mirrored), and
  MadGraph's `p` is `g u c d s u~ c~ d~ s~`.
- **Electroweak scheme**: inputs `1/α = 132.507`, `G_F = 1.16639e-5`, `M_Z =
  91.188`, `Γ_Z = 2.441404` from `restrict_default.dat`; `MW = 80.41900` and
  `sw2 = 0.2222465` from the UFO formulae. The Born's `Σ|M|²` for both quark
  classes agrees with MadGraph's standalone values at every point of the banked
  `validation/madgraph/dy_integrand_oracle.json` to 2.2e-15 relative. No
  parameter card is needed: the model defaults are these.
- **`αs`** is `alphasQ(μ)` of the set. At `M_Z` it is 0.13000271085472234, the
  value MadGraph's run log prints.

## LO anchor

Five seeds (101–105, set through `iseed`), unweighted mean, error the quoted
errors in quadrature over 5:

| Row | this quadrature | vibegraph | seed-spread error | χ²/dof | relative | pull |
|---|---|---|---|---|---|---|
| `m60_120_mu_mz` | 1455.609 | 1455.450 ± 0.255 | 0.215 | 0.68 | −1.1e-4 | −0.63 |
| `m200_400_mu_mz` | 1.88522 | 1.88513 ± 0.00035 | 0.00019 | 0.36 | −4.5e-5 | −0.24 |
| `m60_120_mu_2mz` | 1621.904 | 1621.742 ± 0.277 | 0.263 | 0.88 | −1.0e-4 | −0.59 |
| `m60_120_mu_halfmz` | 1275.488 | 1275.428 ± 0.215 | 0.158 | 0.54 | −4.7e-5 | −0.28 |

The three Z-window rows share seeds, so their pulls are correlated and are not
three independent confirmations.

```bash
CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo build -p vibegraph
# per seed and row, with `iseed` replaced in a copy of the card
target/debug/vibegraph integrate validation/nlo/dy13_proc_card.dat --run-card <card> \
  --out <dir> --force --no-maxima-scan --no-network --no-tui --target-rel 0.0004
```

## Self-checks

Output of `--self-test`:

| Test | Worst | Bound |
|---|---|---|
| Born `Σ\|M\|²` against MadGraph standalone (relative) | 2.2e-15 | 1e-12 |
| Moments `N = 2, 3, 4, 8` at `L = 0, 1.3` against appendix A.1 (absolute) | 2.3e-9 | 1e-8 |
| Both functions at `z < 1`, and the `δ(1−z)` coefficient, against the `d = 4 − 2ε` matrix elements with the poles removed in MS-bar (relative) | 4.9e-9 | 1e-6 |
| Hadronic moments with power-law toy densities, through the script's own convolution (relative) | 6.6e-9 | 1e-5 |
| Explicit `μF` logarithms against the set's own evolution, `d ln σ/d ln μF²` | 3.9e-4 | 1e-3 |
| `μF = M_Z/2, 2M_Z` at fixed `μR`: largest NLO move against the LO move there | 2.7 % | 12.4 % |

The `N = 2` moment is the momentum-fraction integral the brief asks for:
`ω_qq̄ → 18.508926`, `ω_qg → −0.305556` at `L = 0`.

The evolution test is strong because the set is evolved at leading order
(`OrderQCD: 0`): the density derivative at `M = μF = M_Z` is +0.085492 and the
logarithms give +0.047924 (`q q̄`) and −0.133619 (`q g`), leaving −0.000203. The
set also has QED evolution, which I estimate at −5.3e-4, −5.5e-4 and −7.7e-4 at
the three points tested. The residuals are −2.0e-4, −1.7e-4 and −3.9e-4, so a
remainder of about +3.5e-4 is unexplained. It does not enter the reference.

`K = 1.135` at `μ = M_Z` on the Z window lies in the expected range, with a
leading-order set at `αs(M_Z) = 0.130`.

Mutations, each applied in memory, and the tests that failed:

| Mutation | Failed | Passed |
|---|---|---|
| `3z → 2.95z` in `ω_qg` | moments, matrix elements, toy | Born, evolution |
| `δ(1−z)` coefficient `+0.01` | moments, matrix elements, toy | Born, evolution |
| one beam ordering dropped from the `q g` luminosity | toy, evolution | Born, moments, matrix elements |
| `1/z` dropped from the `q g` convolution | toy, evolution | Born, moments, matrix elements |
| `sw2` up 0.1 % | Born | the rest |

## Blind spots

- **Inclusive in the leptons and in the pair's rapidity.** An engine error that
  integrates to zero over the lepton angles or the boost is invisible here. A
  lepton cut would need a rapidity- and angle-dependent calculation.
- **`μR = μF` in every row.** A mix-up of the two scales is seen only through
  `αs`; the Born carries no `αs`, so there is no `β₀` logarithm to test.
- **Shared with vibegraph**: the PDF grid files, the `GEV2_TO_PB` value and the
  UFO formulae. The interpolation code and all integrals are independent.
- **`q g` cancels at `μ = M_Z/2`.** It is +3.8 pb there against −277 pb at `M_Z`,
  so a relative tolerance on that piece is meaningless on that row; σ_NLO there
  is almost pure `q q̄`.
- The virtual constant and the `q q̄` endpoint reach σ through one number, the
  `δ(1−z)` coefficient. This reference cannot say which of `V`, `I` or `K` is
  wrong.
- The matrix-element test uses the known one-loop quark form factor (`−8 + π²`)
  as input; the appendix A.1 moments check that constant independently.

## For downstream sessions

- **X2** reads `rows[]` by `name`; `run_card` names the vibegraph card beside the
  JSON, and `dy13_proc_card.dat` is the process card (LO: the `[QCD]` line is
  X2's or P1's to add). Compare `delta_qqbar` and `delta_qg` separately, each
  selected by the *hadronic* initial state (the real process's incoming
  partons), before the sum: on the Z window the `q g` piece cancels 59 % of the
  `q q̄` one at `μ = M_Z` and 92 % at `2M_Z`, so σ_NLO hides an error of either. `q g` includes `q̄ g` and both beam orderings.
- `by_quark_class` splits everything into up (u, c) and down (d, s).
  `qq_log` and `qg_log` are the coefficients of `ln(M²/μF²)`, so
  `−(qq_log + qg_log)` is the explicit part of `dσ_NLO/d ln μF²`: it isolates the
  `P` operator from `K` and `I`.
- `dsigma_dm` gives the same totals at fixed pair masses in pb/GeV, a finer
  oracle than the windows if X2 can fix the mass.
- The mass window must act on the lepton pair, in the real term and on each
  dipole's mapped leptons alike; every other cut is off in the cards.
- **M2** can write its aMC@NLO card to the same settings; the window rows are
  inclusive in the jet.
- The committed error is about 7e-6 relative, negligible beside any Monte Carlo.

## Corrections to the brief

- The package is `vibegraph` (the directory is `vibegraph-cli`).
- "Adaptive" quadrature: a fixed composite rule reaches 7e-6, so I did not make
  it adaptive.
- The design's row 9 calls the oracle `dσ/dM` over a window; the rows are the
  integrated window, and `dsigma_dm` adds the differential points.

## Gate

- `dy_closed_form.py --check` on the committed script and JSON: "matches the
  committed reference" (1e-9 relative).
- `cargo test --workspace --no-fail-fast` (with the three `CARGO_*` settings
  above): exit code 0, 79 `test result: ok` lines, none failed. No Rust file
  changed. The banked layer was not run: no amplitude or coverage list changed.
- `pixi run kb-lint`: 0 errors, 11 warnings, none of them in this report.

## Found

- No reference exists with lepton cuts or a pair-rapidity window at NLO. The
  rapidity-differential forms are in hep-ph/0306192 (`qqNLO`, `qgNLO`); closing
  it means a row in a pair-rapidity window from the same script.

[^br]: Blümlein and Ravindran, hep-ph/0501178.
[^admp]: Anastasiou, Dixon, Melnikov and Petriello, hep-ph/0306192.
