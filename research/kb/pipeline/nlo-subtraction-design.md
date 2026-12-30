---
type: Design
title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"
description: "Binding design of the nlo-fixed-order sprint: conventions, module seams, the pieces of σ_NLO and the hermetic oracle each one is tested against before any MadGraph number is read."
status: draft
tags: [nlo, subtraction, dipoles, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: cs, resource: "https://arxiv.org/abs/hep-ph/9605323", title: "Catani, Seymour: A general algorithm for calculating jet cross sections in NLO QCD"}
  - {id: survey-amp, resource: "../sprints/nlo-fixed-order/audit.md", title: "nlo-fixed-order audit: amplitude and integration seams"}
  - {id: d1, resource: "../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md", title: "D1"}
  - {id: d2, resource: "../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md", title: "D2"}
  - {id: d3, resource: "../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md", title: "D3"}
---
This is the design the [nlo-fixed-order sprint](../sprints/nlo-fixed-order/sprint.md)
implements. It is at `draft`: no person has reviewed it, and each session is
invited to correct it (a correction stops the session and goes to the manager,
who edits this file). What NLO adds to an LO pipeline in general is in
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

Scope of the sprint ([D1](../sprints/nlo-fixed-order/decisions/D1-catani-seymour-massless-dipoles.md),
[D3](../sprints/nlo-fixed-order/decisions/D3-fixed-scales-and-colourless-cuts.md)):
QCD corrections only; every coloured external leg massless; one Born coupling
order tuple; fixed scales; cuts on colourless particles only; a fixed-order
cross section, no events.

## Conventions

| Quantity | Convention |
|---|---|
| Legs | Incoming first, in the subprocess's own order; a dipole names legs by that index. |
| `B`, `R` | Colour- and helicity-**summed** `\|M\|²`, as `BoundAmplitude::eval_m2` returns it. Averaging, flux and identical-particle factors are applied by the integrand, once, as at LO. |
| Initial-state colour average | The paper's matrix elements carry `1/n_c` per incoming parton; `B` and `R` here are colour-summed and the integrand averages once, over the **real** subprocess's incoming legs. An initial-state dipole (or a flavour-off-diagonal `K`, `P` term) whose Born has an incoming parton of another representation therefore carries `n_c(a)/n_c(ãi)`: `8/3` when a gluon beam feeds a quark Born, `3/8` for the reverse. The spin count is 2 for both and cancels. |
| Colour-correlated Born | `B_ik = ⟨M\|T_i·T_k\|M⟩`, summed the same way. `T_i` is the paper's colour charge (`colam`, `cocon`): colour conservation reads `Σ_k T_k\|M⟩ = 0`, so `Σ_{k≠i} B_ik = −C_i B` with `C_q = C_F`, `C_g = C_A`. |
| Spin correlation | For a gluon emitter the kernel is `−g^{μν}A + (q^μ q^ν/…)B` with a real vector `q`. The contraction needed is `⟨M_μ\|T_i·T_k\|M_ν⟩ q^μ q^ν`, computed from per-helicity, per-flow amplitudes as `\|Σ_λ (q·ε_λ) M_λ\|²` in colour space. The polarisation vectors are the evaluator's own (`VectorWf::vxxxxx`) at the mapped momentum. |
| Dimensional regularisation | CDR, `d = 4 − 2ε`. Poles are coefficients of `1/ε²`, `1/ε` after factoring `(αs/2π)·(4π)^ε/Γ(1−ε)`, with `μR` inside the logarithms. The virtual provider and the `I` operator both use exactly this, so their poles cancel coefficient by coefficient. |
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
| `nlo/dipole/kernels.rs` | The splitting kernels `V` at `ε = 0` (`Vqigjk`, `vqbqk`, `vggk`; `Vqigja`, `Vqibqja`; `Vqagik`, `Vgagik`; `Vqagib`, `Vgagib` and their siblings), each as a diagonal part plus, for a gluon emitter, the coefficient and vector of the `q^μ q^ν` part. | nothing |
| `helas/color` + `helas/eval` | Exact matrices `⟨f\|T_i·T_k\|f'⟩` over the flow basis, built on request (never inside an LO compile) by the code that builds the colour-factor matrix; `BoundAmplitude` entry points for `B_ik` and the `q`-contracted `B_ik`. | existing colour algebra |
| `nlo/subtraction.rs` | Dipole enumeration for a real subprocess (flavour rules, the reduced Born subprocess and its leg permutation) and `Σ D` at a real point, each dipole with its mapped momenta. | kinematics, kernels, correlated Born |
| `nlo/insertion.rs` | `I(ε)` (`insop`/`iee`, pole coefficients and finite part) and the `x`-dependent `K`, `P` operators (`kdef`, `pdef`, `kdefhad`, `pdefpp`, `kbarqg`…`kbargg`, `wkdef`). | correlated Born |
| `nlo/virtuals.rs` | `VirtualProvider` and the analytic single-quark-line provider ([D2](../sprints/nlo-fixed-order/decisions/D2-virtuals-behind-a-provider.md)). | — |
| `nlo/integrand.rs` | The `ChannelIntegrand` whose channels are the m-body and (m+1)-body parts, driven by the existing `budget::integrate_channels`. | all of the above |

The existing integration driver already accepts signed integrands and channels
of different dimension. `FixedBeamIntegrand` and `ProtonIntegrand` are **not**
extended: they evaluate one `Σ|M|²` on one phase-space point and have no place
for a second point with its own cuts.

Reduced Born subprocesses (and the real ones) are obtained by formatting a
process line with explicit PDG legs and exact orders (`==`) and running the
ordinary enumeration, so a dipole's Born has the leg order the dipole asks for
and no leg-permutation bookkeeping leaks into the kernels.

## Oracles, in the order they are built

Each row is hermetic (plain `cargo test`) unless marked. The last column is the
error class the oracle **cannot** see, which a later row must cover.

| # | Piece | Oracle | Blind to |
|---|---|---|---|
| 1 | Momentum maps | On-shell, momentum-conserving mapped points for random real points; `map ∘ inverse = identity`; the stated soft and collinear limits of each map. | Kernel normalisation. |
| 2 | Kernels | Collinear limit → the Altarelli–Parisi functions (`hpqqep`…`hpggep` at `ε = 0`, and their averages `avhpqq`…`avhpgg`); soft limit → the eikonal factor (`eikonal`). | The colour factor that multiplies them. |
| 3 | `B_ik` | Colour conservation per leg on processes with 2, 3 and 4 coloured legs, including ones that mix `T`-chain and `f`-type flows (`u u~ > g g`, `g g > g g`, `u g > u g`, `e+ e- > u u~ g`); the closed two- and three-parton forms (`colour1`, `colour2` in Appendix A); symmetry in `(i,k)`. | A sign that flips every `B_ik` of a process together is caught by conservation; an error confined to processes with baryonic or sextet colour is not exercised. |
| 4 | `q`-contracted Born | At the linear level, per flow and complex: `Σ_λ (q·ε_λ) M_λ` against the amplitude evaluated with the gluon's polarisation vector replaced by `q` (the hook the test-only Ward check already uses). Then the trace identity over two orthonormal transverse `q`. | Nothing about the dipole it feeds. |
| 5 | `R − ΣD` | Point-by-point cancellation: along sequences approaching every soft and every collinear limit of a real subprocess, `\|R − ΣD\|/R` falls as the stated power of the approach parameter. Each dipole is weighted by a Born-level observable on its own mapped momenta (the paper's `fjLO` condition): where the Born has a radiated parton of its own, a dipole merging another pair stays singular when that parton is unresolved, so the test drops a dipole whose mapped Born has two partons closer than a resolution cut. Run on `e+ e- > u u~ g`, `u u~ > e+ e- g`, `g u > e+ e- u` and, for gluon emitters and azimuthal terms, on reals whose Born has a gluon (`e+ e- > u u~ g g`, `e+ e- > u u~ d d~`, `u u~ > e+ e- g g`, `g g > e+ e- u u~`, `u g > e+ e- u g`), and on `u d > e+ e- u d`, the one real with a quark beam feeding a gluon Born (the 3/8 colour-average ratio). | Any error in a term that is finite in every limit; the integrated counterparts. |
| 6 | `I`, `K`, `P` | Pole coefficients of `I⊗B` against the general one-loop singular form (`1lsing`); the DGLAP sum rules of `P` (quark number, momentum); `μF` dependence of the `P` term against the derivative of a toy PDF convolution. | Finite constants common to `I` and `K`. |
| 7 | Virtual provider | Poles cancel `I⊗B` to rounding at random points; the finite part against Appendix D's `e+e- → 2 jets` expression. | A finite error shared with row 6. |
| 8 | Whole chain, no hadrons | `σ_NLO/σ_LO = 1 + αs/π` for `e+ e- > j j`, at several `√s` and with `Z` exchange on, as a seed sweep. | Initial-state terms. |
| 9 | Whole chain, hadrons | Drell–Yan `dσ/dM` integrated over a mass window against the closed-form `O(αs)` coefficient functions convolved with the same PDF by independent quadrature (banked: needs the fetched PDF set). The quadrature is written by a different session from the integrand. | Final–initial and initial–final integrated terms. |
| 10 | FI/IF integrated terms | Independence of the dipole cut parameter `α` (the restricted-phase-space form of the subtraction): `σ(α₁) − σ(α₂)` needs no virtual, so it runs on processes outside the provider's class. | Anything `α`-independent. |
| 11 | MadGraph (oracle layer) | aMC@NLO fixed-order σ on banked rows; MadLoop standalone pole coefficients against `−I⊗B` poles on processes outside the provider's class. | Recorded in the gate's own note. |

Statistical rows follow `AGENTS.md`: at least five seeds, unweighted mean, the
spread and χ²/dof read alongside the pull.

## What is refused

Refusals are explicit and name the missing piece:

- a Born process outside the virtual provider's class;
- a perturbed order other than `QCD`, or a loop mode other than the bare `[QCD]`;
- a massive coloured external leg, in the Born or in any real subprocess;
- a Born with more than one coupling-order tuple;
- dynamical scales;
- an active cut on a QCD parton (there is no jet algorithm yet);
- `generate` on an NLO result.
