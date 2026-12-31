---
type: Design
title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"
description: "How a [QCD] cross section is computed: conventions, module seams, the pieces of σ_NLO, their sampling, the dipole cut α, what is refused, and the oracle each piece is tested against."
status: draft
tags: [nlo, subtraction, dipoles, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: cs, resource: "https://arxiv.org/abs/hep-ph/9605323", title: "Catani, Seymour: A general algorithm for calculating jet cross sections in NLO QCD"}
  - {id: survey-amp, resource: "../sprints/nlo-fixed-order/audit.md", title: "nlo-fixed-order audit: amplitude and integration seams"}
  - {id: d1, resource: "../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "D1"}
  - {id: d2, resource: "../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md", title: "D2"}
  - {id: d3, resource: "../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "D3"}
  - {id: nagy, resource: "https://arxiv.org/abs/hep-ph/0307268", title: "Nagy: NLO three-jet production in hadron collisions (dipole cut, incoming partons)"}
  - {id: nt, resource: "https://arxiv.org/abs/hep-ph/9806317", title: "Nagy, Trócsányi: NLO four-jet observables in e+e- annihilation (dipole cut, outgoing partons)"}
  - {id: closeout, resource: "../sprints/nlo-fixed-order/closeout.md", title: "nlo-fixed-order close-out"}
---
This is the design of `vibegraph-lib/src/nlo/`, built by the
[nlo-fixed-order sprint](../sprints/nlo-fixed-order/closeout.md). No person has
reviewed it. What NLO adds to an LO pipeline in general is in
[beyond leading order](beyond-leading-order.md); the scheme's reference is
[Catani–Seymour](../references/papers/catani-seymour.md).

**Read formulae from the paper's LaTeX, never from memory.**
`research/refs/papers/src_hep-ph_9605323/nlo.tex` (gitignored; fetch with
`curl -sSL https://arxiv.org/e-print/hep-ph/9605323 | tar xz`). This note cites
the paper by its `\label{…}` names, which are greppable in that file. Appendix
C (`Appendix C:~~Collection of Main Formulae`) collects the kernels and
insertion operators; Appendix D works `e+e- → 2 jets`, `e+e- → 3 jets` and DIS
through and is itself an oracle.

## What is computed

For a Born process with `m` final-state particles, at fixed scales `μR`, `μF`:

```text
σ_NLO = ∫_m     [ B + V + I⊗B ]                 m-body, Born kinematics
      + ∫_m ∫dx [ (K + P)(x) ⊗ B ]              m-body, one beam's momentum rescaled by x (hadron beams only)
      + ∫_{m+1} [ R·J_{m+1} − Σ_dipoles D·J_m ] (m+1)-body, each dipole on its own mapped Born point
```

`J` is the observable function (here: the cut indicator), evaluated on the
real momenta for `R` and on **each dipole's mapped momenta** for that dipole.
The three lines are the paper's `finpp`, `LOppfin`, `sNLOppfin`, `NLOppmp`,
`NLOppm`, `NLOppx` (two initial-state hadrons) and `finfo`, `LOeefin`,
`meefin` (none).

Scope ([D1](../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md),
[D3](../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md)):
QCD corrections only; every coloured external leg massless; one Born coupling
order tuple; fixed scales; cuts on colourless particles only; a fixed-order
cross section, no events. The virtuals of the `[QCD]` command come from one analytic
provider, a massless quark line joined once to a colourless vector boson
([D2](../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md)). The library
has a second one, the [one-loop engine](one-loop-engine-design.md).

## Conventions

| Quantity | Convention |
|---|---|
| Legs | Incoming first, in the subprocess's own order; a dipole names legs by that index. |
| `B`, `R` | Colour- and helicity-**summed** `\|M\|²`, as `BoundAmplitude::eval_m2` returns it. Averaging, flux and identical-particle factors are applied by the integrand, once, as at LO. |
| Initial-state colour average | The paper's matrix elements carry `1/n_c` per incoming parton; `B` and `R` here are colour-summed and the integrand averages once, over the **real** subprocess's incoming legs. An initial-state dipole (or a flavour-off-diagonal `K`, `P` term) whose Born has an incoming parton of another representation therefore carries `n_c(a)/n_c(ãi)`: `8/3` when a gluon beam feeds a quark Born, `3/8` for the reverse. The spin count is 2 for both and cancels. The factor is already inside the dipoles and inside what `k_operator` and `p_operator` return. |
| Colour-correlated Born | `B_ik = ⟨M\|T_i·T_k\|M⟩`, summed the same way. `T_i` is the paper's colour charge (`colam`, `cocon`): colour conservation reads `Σ_k T_k\|M⟩ = 0`, so `Σ_{k≠i} B_ik = −C_i B` with `C_q = C_F`, `C_g = C_A`. |
| Spin correlation | For a gluon emitter the kernel is `diagonal·(−g^{μν}) + coefficient·q^μ q^ν` with a real `q`, `q² = −1`, orthogonal to the mapped emitter. The dipole needs `diagonal·B_ik + coefficient·B_ik(q)`, no further sign, with `B_ik(q) = ⟨M_μ\|T_i·T_k\|M_ν⟩ q^μ q^ν` formed per flow from `A = −Σ_λ (q·V(λ)*) M(λ)`, `V(λ)` the leg's polarisation vector as it enters the amplitude (`VectorWf::vxxxxx` at the mapped momentum). `q` has a component along the emitter that grows like `1/k_T`; it drops out by gauge invariance and must not be cut off. |
| `I` operator | With `L_ik = ln(μR²/2p_i·p_k)` and ordered pairs: `1/ε²: −Σ B_ik`; `1/ε: −Σ B_ik [L_ik + γ_i/T_i²]`; finite: `−Σ B_ik [½L_ik² + (γ_i/T_i²) L_ik + (γ_i + K_i)/T_i² − π²/3]`. |
| Dimensional regularisation | CDR, `d = 4 − 2ε`. Poles are coefficients of `1/ε²`, `1/ε` after factoring `(αs/2π)·(4π)^ε/Γ(1−ε)`, with `μR` inside the logarithms. The virtual provider and the `I` operator both use exactly this, so their poles cancel coefficient by coefficient. MadLoop prints its virtuals in the same convention. |
| `αs` | MS-bar, read once at `μR` from the run's `AlphaSSource`. |
| `n_f` | The number of massless quark flavours of the model, counted from the bound parameter card. It enters `γ_g`, `K_g`, `β_0`. It is not the running's internal flavour number. |
| PDFs | MS-bar factorisation; the collinear counterterm is the paper's `P` operator at `μF`. |
| Units | Natural units, metric (+,−,−,−), momenta `[E, px, py, pz]`. |

## Module layout

New code lives under `vibegraph-lib/src/nlo/`, except the two correlated-Born
entry points, which belong to the amplitude layer they read.

| Module | Contents | Depends on |
|---|---|---|
| `nlo/dipole/kinematics.rs` | The four momentum maps (final–final `dipff`/`pk`/`yijk`, final–initial `dipfi`, initial–final `dipif`, initial–initial `dipiif`/`ktilde`/`klor`, which returns the Lorentz transformation every other outgoing leg, colourless ones included, must undergo) and, for tests and samplers, their inverses (build an `(m+1)` point from a Born point and three emission variables). | nothing |
| `nlo/dipole/cut.rs` | The dipole cut `α`, one value for each emitter–spectator configuration. | nothing |
| `nlo/dipole/kernels.rs` | The splitting kernels `V` at `ε = 0` (`Vqigjk`, `vqbqk`, `vggk`; `Vqigja`, `Vqibqja`; `Vqagik`, `Vgagik`; `Vqagib`, `Vgagib` and their siblings), each as a diagonal part plus, for a gluon emitter, the coefficient and vector of the `q^μ q^ν` part. | nothing |
| `helas/color` + `helas/eval` | Exact matrices `⟨f\|T_i·T_k\|f'⟩` over the flow basis, built on request (never inside an LO compile) by the code that builds the colour-factor matrix; `BoundAmplitude` entry points for `B_ik` and the `q`-contracted `B_ik`. | existing colour algebra |
| `nlo/subtraction.rs` | Dipole enumeration for a real subprocess (flavour rules, the reduced Born subprocess and its leg permutation) and `Σ D` at a real point, each dipole with its mapped momenta. | kinematics, kernels, correlated Born |
| `nlo/insertion/` | `I(ε)` (`insop`/`iee`, pole coefficients and finite part) and the `x`-dependent `K`, `P` operators (`kdef`, `pdef`, `kdefhad`, `pdefpp`, `kbarqg`…`kbargg`, `wkdef`), with `K` and `P` as distributions in `x`; the finite terms a dipole cut adds (`restriction.rs`). | correlated Born |
| `nlo/virtuals/` | `VirtualProvider`, asked once per Born subprocess for a `VirtualAmplitude` or a refusal, and the analytic single-quark-line provider ([D2](../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md)). A `VirtualAmplitude` also states a rounding bound, zero for a closed form, which the debug check of the pole cancellation allows for. | — |
| `nlo/integrand/` | The process (`process.rs`: Born, real and collinear terms with their averages), what an observable may read (`observable.rs`), the run-card reading (`run_card.rs`), and the two integrands: `FixedBeamNlo` for colourless beams, `ProtonNlo` for proton beams. Both are `ChannelIntegrand`s driven by `budget::integrate_channels`. | all of the above |

The existing integration driver already accepts signed integrands and channels
of different dimension. `FixedBeamIntegrand` and `ProtonIntegrand` are **not**
extended: they evaluate one `Σ|M|²` on one phase-space point and have no place
for a second point with its own cuts.

Reduced Born subprocesses (and the real ones) are obtained by formatting a
process line with explicit PDG legs and exact orders (`==`) and running the
ordinary enumeration, so a dipole's Born has the leg order the dipole asks for
and no leg-permutation bookkeeping leaks into the kernels.

## Parts and sampling

A run integrates four parts as separate channels, `B`, `V + I`, `R − ΣD` and, at
proton beams, `K + P`. So σ_LO is an ordinary channel of the same run, and the
error of `K` comes from the correction alone. Only the parts' sum is physical.

- **Averages.** `R` and all its dipoles take the average, flux and
  identical-particle factor of the **real** subprocess; `B`, `V + I`, `K + P` take
  the Born's, except that a `K + P` term is averaged over the parton drawn from the
  beam. A term is labelled by those real incoming partons, so `q q̄` and `q g`
  corrections separate.
- **Sampling `R − ΣD`.** After subtraction an inverse square root in the splitting
  variable is left, so flat phase space has infinite variance. The channels draw a
  Born point from the Born's own diagram maps and emit from it through a dipole's
  inverse map, with a square mapping of the splitting variable. Such maps exist for
  final–final dipoles (fixed beams) and initial–initial ones (proton beams) only.
- **`K + P`** keeps the Born point fixed under the `x` integral and moves the density
  to `ξ/x`. One matrix element and one cut verdict serve the distribution, its
  subtraction and the boundary term of the lower limit.
- **Technical cut.** `2 p_i·p_k > 1e-9 ŝ` for every pair of partons; below it the
  rounding of `R` spoils the cancellation.
- **Mass floor.** At proton beams the final state's mass must be bounded from below
  (`mmll`, `mmnl`, or a massive final state). The leading-order bound
  `√ŝ ≥ 2 p_T` does not hold for a pair recoiling against a jet, so `ptl` is no floor.

## The dipole cut α

Each dipole can be kept only where its variable is at most `α`: `y` (final–final),
`1−x` (final–initial), `u` (initial–final), `ṽ` (initial–initial). The removed region
has no singularity, so the integrated side changes by finite four-dimensional terms.
They are placed by configuration and not as the paper prints them: `I` changes only
by the final–final dipoles, and every dipole with an incoming parton adds a function
of `x < 1` beside `K`. With one `α` for all four the sum equals the printed
`I(α) + K(x, α)` by colour conservation; this placement also allows one `α` for each
configuration. `set_dipole_cut` on an integrand reaches both sides. Code that calls
`k_operator` or `BoundBorn::collinear` directly at `α < 1` must add the restriction
terms itself. The default is `α = 1`, and no card field or CLI option sets it.

## Oracles, in the order they are built

Each row is hermetic (plain `cargo test`) unless marked. The last column is the
error class the oracle **cannot** see, which a later row must cover.

| # | Piece | Oracle | Blind to |
|---|---|---|---|
| 1 | Momentum maps | On-shell, momentum-conserving mapped points for random real points; `map ∘ inverse = identity`; the stated soft and collinear limits of each map. | Kernel normalisation. |
| 2 | Kernels | Collinear limit → the Altarelli–Parisi functions (`hpqqep`…`hpggep` at `ε = 0`, and their averages `avhpqq`…`avhpgg`); soft limit → the eikonal factor (`eikonal`). | The colour factor that multiplies them. |
| 3 | `B_ik` | Colour conservation per leg on processes with 2, 3 and 4 coloured legs, including ones that mix `T`-chain and `f`-type flows (`u u~ > g g`, `g g > g g`, `u g > u g`, `e+ e- > u u~ g`); the closed two- and three-parton forms (`colour1`, `colour2` in Appendix A); symmetry in `(i,k)`; every matrix against explicit SU(3) generators; kinematic closed forms (`q q̄ g g`, `g g > g g`). | An error common to `B` and `B_ik`. Conservation alone misses matrices and amplitudes indexed by different flow orders, which the kinematic forms see. Baryonic and sextet colour is refused, not tested. |
| 4 | `q`-contracted Born | At the linear level, per flow and complex: `Σ_λ (q·ε_λ) M_λ` against the amplitude evaluated with the gluon's polarisation vector replaced by `q` (the hook the test-only Ward check already uses). Then the trace identity over two orthonormal transverse `q`, covariance, and the soft-gluon limit. | An error common to `B` and `B(q)`. |
| 5 | `R − ΣD` | Point-by-point cancellation: along sequences approaching every soft and every collinear limit of a real subprocess, `\|R − ΣD\|/R` falls as the stated power of the approach parameter. Each dipole is weighted by a Born-level observable on its own mapped momenta (the paper's `fjLO` condition): where the Born has a radiated parton of its own, a dipole merging another pair stays singular when that parton is unresolved, so the test drops a dipole whose mapped Born has two partons closer than a resolution cut. Run on `e+ e- > u u~ g`, `u u~ > e+ e- g`, `g u > e+ e- u` and, for gluon emitters and azimuthal terms, on reals whose Born has a gluon (`e+ e- > u u~ g g`, `e+ e- > u u~ d d~`, `u u~ > e+ e- g g`, `g g > e+ e- u u~`, `u g > e+ e- u g`), and on `u d > e+ e- u d`, the one real with a quark beam feeding a gluon Born (the 3/8 colour-average ratio). | Any error in a term that is finite in every limit; the integrated counterparts. |
| 6 | `I`, `K`, `P` | Pole coefficients of `I⊗B` against the general one-loop singular form (`1lsing`); the DGLAP sum rules of `P` (quark number, momentum); `μF` dependence of the `P` term against the derivative of a toy PDF convolution. The deep-inelastic and Drell–Yan coefficient functions close. | Finite constants of a gluon Born against a physical rate. |
| 7 | Virtual provider | Poles cancel `I⊗B` to rounding at random points; the finite part against Appendix D's `e+e- → 2 jets` expression and against MadLoop's banked points. | Processes outside the provider's class. |
| 8 | Whole chain, no hadrons | `σ_NLO/σ_LO = 1 + αs/π` for `e+ e- > j j`, at several `√s` and with `Z` exchange on, as a seed sweep; `B`, `V + I` and `R − ΣD` each against its own closed form. | Initial-state terms. |
| 9 | Whole chain, hadrons | Drell–Yan in a mass window, `q q̄` and `q g` separately, against the closed-form `O(αs)` coefficient functions convolved with the same PDF by independent quadrature (banked: needs the fetched PDF set). The quadrature is written by a different session from the integrand. | `μR` and `μF` exchanged (equal in every row), lepton cuts, dipoles between incoming and outgoing partons. |
| 10 | FI/IF integrated terms | Independence of the dipole cut parameter `α` (the restricted-phase-space form of the subtraction): `σ(α₁) − σ(α₂)` needs no virtual, so it runs on processes outside the provider's class. | Anything `α`-independent, constants of the final–initial and initial–final integrated terms included. |
| 11 | MadGraph (oracle layer) | aMC@NLO fixed-order σ on banked rows; MadLoop standalone pole coefficients against `−I⊗B` poles on processes outside the provider's class. | Errors below about 1e-3 of σ; `μR ≠ μF`; lepton cuts. A pole does not see a finite error of `I`. |

Statistical rows follow `AGENTS.md`: at least five seeds, unweighted mean, the
spread and χ²/dof read alongside the pull.

## What is refused

Refusals are explicit and name the missing piece:

- on the process card: a perturbed order other than `QCD`; a mode other than the bare
  `[QCD]` (or `[all=QCD]`); `[QCD]` on a decay; `[QCD]` with `> z >`, `/`, `$` or
  `$$`; `[QCD]` lines beside leading-order ones;
- a massive coloured external leg, reported before the virtual provider is asked;
- a Born process outside the virtual provider's class;
- a Born with more than one coupling-order tuple, or one that is a selected part of an
  amplitude (excluded particles, decay chains, polarised legs);
- different incoming particles on one card at fixed-energy beams;
- at proton beams, a coloured final state, and a final state without a mass floor;
- on the run card: dynamical scales, matching, and an active cut on a QCD parton (there
  is no jet algorithm), `dsqrt_shat` included, since the partonic energy counts a
  radiated parton. The default run card is refused for its scales and its five parton
  cuts, in one message that lists every field with the value to set; nothing is
  switched off on the card's behalf;
- options that steer the leading-order sampler;
- `generate` and `inspect` on an NLO result.

A process with no coloured leg is not refused: its correction is zero, and the run
says so. A multiparticle final state (`e+ e- > j j`) is accepted at fixed-energy beams
and its subprocesses summed, which the leading-order path does not do
([backlog](../backlog/feature/fixed-energy-path-refuses-multi-flavour-card.md)).

## The result

`integrate` prints σ_LO, σ_NLO, the parts and `K`, and writes `nlo.json`: a record
name and version, the numbers, and the text of the process, run and parameter cards.
It holds no grids and is not the [integrate artifact](integrate-artifact.md), because
the weights of `R − ΣD` have either sign on several kinematics at once and nothing
unweights them. Measured agreement is in
[two jets](../validation/nlo-two-jet-rate.md),
[Drell–Yan](../validation/nlo-drell-yan-closed-form.md) and
[aMC@NLO](../validation/nlo-amcatnlo-comparison.md).
