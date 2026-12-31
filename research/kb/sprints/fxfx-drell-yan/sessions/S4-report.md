---
type: Session Report
title: "S4 report: ARCANE reweighting, and what the event generator must keep open for it"
description: "ARCANE needs a generator-side first emission and Born-level starting scales, which the pinned aMC@NLO lacks. Build the standard matching first, keep a seven-point seam; MC@NLO-ρ is the nearer route."
status: draft
tags: [nlo, matching, mc-at-nlo, fxfx, negative-weights, survey, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: A, resource: "https://arxiv.org/abs/2502.08052v1", title: "Shyamsundar: ARCANE reweighting, the technique"}
  - {id: B, resource: "https://arxiv.org/abs/2502.08053v1", title: "Shyamsundar: ARCANE reweighting demonstrated on e+e- to qqbar at NLO"}
  - {id: Delta, resource: "https://arxiv.org/abs/2002.12716v2", title: "Frederix, Frixione, Prestel, Torrielli: MC@NLO-Delta and folding"}
  - {id: BS, resource: "https://arxiv.org/abs/2310.04160", title: "Frederix, Torrielli: Born spreading"}
  - {id: FT, resource: "https://arxiv.org/abs/2611.06769", title: "Frederix, Torrielli: Born spreading with consistent shower starting scales in MC@NLO and FxFx merging"}
  - {id: rho, resource: "https://arxiv.org/abs/2612.46139v1", title: "Frixione, Hirschi: MC@NLO-rho"}
  - {id: ML, resource: "https://arxiv.org/abs/2611.15541", title: "Beccatini, Fossa, Frixione, Valassi, Zaro: negative weights in MC@NLO with machine learning"}
  - {id: CR1, resource: "https://arxiv.org/abs/2109.07851", title: "Andersen, Maier: cell resampling"}
  - {id: CR2, resource: "https://arxiv.org/abs/2303.15246", title: "Andersen, Maier, Maitre: cell resampling, improved"}
  - {id: CR3, resource: "https://arxiv.org/abs/2411.11651", title: "Cell resampling of multi-jet merged samples"}
  - {id: FxFx, resource: "https://arxiv.org/abs/1209.6215", title: "Frederix, Frixione: Merging meets matching in MC@NLO"}
  - {id: tree, resource: "https://github.com/mg5amcnlo/mg5amcnlo/tree/b7687064b9a013317ca164aa1395bc9c0e39ae1e", title: "the pinned MadGraph5_aMC@NLO 3.7.1"}
---
A reading session for [the S4 brief](S4.md): no Rust, no gate runs, one file.
Papers are cited by the ids above. Equation and section numbers of A, B, Δ and
ρ are the papers' own; for FT they are counted from the LaTeX source, so the
label is given too. Paths are relative to `Template/NLO/` of the pinned tree.
**[paper]** marks what a source says, **[inference]** what I conclude from it.

## Verdict for the manager

1. **Build the standard matching first.** Nothing found argues for building
   ARCANE first. It is a reweighting of a working MC@NLO generator: it needs
   that generator's S weight, H weight, counterterm and shower density as
   inputs, and its main test is that the marginal distribution does not move.
2. **What it needs that the standard construction lacks** is the first shower
   emission made inside the generator, before unweighting, with every other way
   of reaching the same event evaluable at that event (§2). The event then goes
   to Pythia with one more parton (§3). No paper has done this for ARCANE with
   Pythia 8, FKS sectors, hadron beams or merging.
3. **Two papers newer than the ones in the brief change the picture.**
   *MC@NLO-ρ* (ρ, posted 2026-12-29) does the generator-side first emission
   for Pythia 8, FKS sectors, hadron beams and FxFx, and quotes 0.066% negative
   weights for FxFx `W+{0,1,2}j` against 13.35% for MC@NLO. It is **a
   different matching beyond NLO**, not a reweighting of MC@NLO; it is a v1
   preprint two days old, unreviewed. *FT* (November 2026, by two of the
   MC@NLO-Δ authors) covers Drell–Yan and FxFx `W`+jets directly.
4. **The pinned tree breaks the condition all of these techniques rest on.**
   In 3.7.1 the S event's starting scale depends on the radiation variables. FT
   §3 says this costs formal NLO accuracy at intermediate hardness. I
   confirmed the code paths in the pinned source (§3). This touches
   [F1](../decisions/F1-mirror-amcatnlo-in-fks-sectors.md) and needs a manager
   decision before stage C.
5. **The seam** is seven items (§7). The one that must be right from the start,
   whatever is added later, is: *everything handed to the shower with an S
   event is drawn from the Born configuration alone*.

## 1. The technique

**The identity [paper].** Split everything the generator produced into *visible*
`V` (all that later stages use) and *latent* `L`. Replace the weight by

    W_arcane(V, L) = W(V, L) + G(V, L) / P(V, L),    ∫ dL G(V, L) = 0 for every V

(B Eqs. (1)–(2); A Eqs. (16)–(17), §2.2). The conditions are that `G` vanishes
wherever `P` does and that its latent integral is zero (A Eqs. (21)–(22)). Then
`F(V) = ∫ dL P W` is unchanged (B Eqs. (5)–(6)), so every distribution after the
shower is unchanged, in expectation, event by event in `V`.

**What is chosen.** The variance-optimal `G` makes the weight a function of `V`
alone, `W = E[W | V] = F(V)/P(V)` (A Eq. (23)). A weaker target only asks for the
sign (A Eq. (25), §2.3). **A negative weight survives exactly where `F(V) < 0`.**

**The demonstration [paper].** `e+e- → q q̄` at NLO, 91.2 GeV, a
Catani–Seymour dipole shower at large `N_c` from a public tutorial code. The
abstract's "+ 1 jet" is the real emission, not a Born-level jet.

- *Where it acts*: right after the resolved real configuration for H, right
  after **one** shower emission for S (B §2.2). Before the shower the two
  pathways never meet. After the full shower the histories are intractable.
- *Visible* (B Eq. (38)): real kinematics, flavour, and the **starting scale of
  the next emission**.
- *Hidden* (B Eqs. (37), (41)–(42)): the type S or H, which emitter generated an
  H point, and the list of *rejected* trial emissions in the S veto algorithm.
- *Redistribution*: of six event classes (B §3.1) only two overlap: resolved H,
  and S with an emission; about 95% of events. First the H channels are merged
  (B Eq. (53), Jacobian (46)). Then an amount `Λ` moves between H and S at fixed `V`,
  spread over the rejected trials (B Eqs. (62)–(63), (70)).
- *The one hard piece* is the shower's no-emission probability `Δ_f`. It is
  replaced by `Δ_h` for a rate `h` whose integral is known (B Eqs. (74)–(77)):

      P̂_S(V) = P_S(V_lo, φ) Δ_h(ℓ_start, ℓ) f_c(ℓ, z)
      H:  W = [W_H P_H + W_S P̂_S] / [P(H) P_H + P(S) P̂_S]                    B (80)
      S:  W = W_S/P(S) + P_H [W_H − (P(H)/P(S)) W_S] / [P(H) P_H + P(S) P̂_S]
                          × Π_rejected (g − h)/(g − f)                      B (83)

  The product makes the result exact for **any** `h`; a poor `h` only leaves more
  variance. `h` was two degree-11 polynomial fits with relative error ≤ 0.005
  (B Eqs. (103)–(108)).

**What "almost completely eliminates" measures [paper].** The expected share of
negative events *after unweighting*, estimated from the weighted sample (B Eqs.
(112), (114d)), over classes 1 and 4 of 10⁵ events (B Table 2):

| | standard | H channels merged | ARCANE, poor `h` | ARCANE |
|---|---|---|---|---|
| negative fraction | 0.0278 | 0.0225 | 0.00473 | 5.77e-6 |
| squared coefficient of variation of weights | 0.550 | 0.507 | 0.371 | 0.221 |

Read it with three limits in mind. The starting point was already 2.8%, not the
15–25% of merged samples. Unresolved H events below the cutoff are outside the
two classes and stay negative. All 22 surviving negative events have `F(V) < 0`.

**A check I ran [mine].** A one-dimensional veto-algorithm toy of B (80) and (83)
against the exact density, 4×10⁵ events, ten bins (script in the appendix):

| | χ²/10 | Σ\|w<0\| / Σ\|w\| |
|---|---|---|
| no mixing | 0.65 | 0.155 |
| `h = f` | 0.44 | 0 |
| `h = 0.3 f` | 1.10 | 0.013 |
| `h` constant | 0.44 | 0 |
| `h` in the weight ≠ `h` in the product (a planted bug) | **763** | **0** |

The bug gives a perfect negative fraction and a small variance with wrong
physics, so a falling negative fraction is never evidence of correctness (§6).

**Slips in the papers.** A Eq. (86) should divide by `1 − ζ`, given (85). The text
before B (70) should read `ℓ < ℓ_start`. The right side of B (89) repeats `g − h`
where `g − f` is meant.

## 2. What it needs from the generator

At a real configuration `V`, *whichever pathway produced it*:

| # | quantity | form needed | in the standard construction |
|---|---|---|---|
| 1 | first emission off an S event, made by the generator | samplable, with the trial history kept | absent: S goes to Pythia unshowered |
| 2 | every `(sector, emitter, partner, colour flow)` reaching `V`, with its Born point and radiation variables | inverse map, closed form | only the sampled sector's map |
| 3 | S weight at each of those Born points | pointwise, or an unbiased estimate (below) | only at the sampled Born |
| 4 | H weight `R − M` at `V`, all sectors | pointwise | sampled sector |
| 5 | sampling density of each pathway at `V`, in one measure | closed form, with Jacobians | density of the sampled path only |
| 6 | emission rate `f(ℓ, z)` of the shower, all competing channels | pointwise | `M/B` has it, times damping |
| 7 | overestimate `g` and accept/reject record | known | internal to Pythia |
| 8 | a stand-in `h` with known `∫h` | closed form or table | absent |
| 9 | next-emission starting scales and colour flow at `V` | identical functions for every pathway | set separately for S and H |

- **Must be closed form**: 2, 5, 8 (its integral, not `f`'s), and 9 as a
  function. `Δ_f` need not be known [paper: B Eqs. (74), (83)].
- **Item 3 hides a second latent [inference].** In FKS an S event is a Born point
  *plus a radiation point* `Φ_r` that the shower never sees, and the weight
  `B + V + M(Φ_r) − C(Φ_r)` oscillates over it. The demonstration's S weight has
  little of this. The mixing formula needs the S weight at another Born point,
  where no `Φ_r` was sampled, so either the `Φ_r` average is tabulated, or an
  independent `Φ_r` is drawn per evaluation. A listed latent treatment is
  possible in ARCANE (A §5.1, Eq. (78)), and B App. A names folding and Born
  spreading for it. **Folding, Born spreading and ARCANE therefore act on
  different latents and add up.**
- Bookkeeping [paper: B §3.4, A §2.4.1]: histories tracked, `P` and `W` of every
  other pathway evaluated, all Jacobians to one parametrisation.
- ARCANE must run **before** unweighting: A §3.3–3.4, Eqs. (35)–(36).
- A parameter reweighting multiplies only the original `W`, not `G/P` (A §6).

## 3. On Pythia 8 counterterms

**Must the generator make the first emission? Yes [inference].** S and H share a
visible state only once S has its extra parton, and weights can be mixed only
before unweighting. ρ, the only hadron-collider implementation of the same idea,
does exactly that and hands over the event with one more parton (ρ §7.3).

**With Pythia's own density? [inference]** Two statements must be kept apart:

- *Unbiasedness* holds for whatever density the generator uses.
- *Equality with the standard sample* holds only if that density **is** Pythia's:
  the same evolution variable, `z` limits, dead zones, recoil, `α_s`, PDF ratios
  and competition between channels. Otherwise the first emission differs, and
  so does the physics, at orders the matching does not control.

ρ does not use Pythia's density. It generates with the rate `Γ = a λ M / B` built
from the damped counterterm (ρ Eq. (187)) and a no-emission probability of its
own (ρ Eqs. (192), (210)). `α_s` and PDF ratios are queried from a separate
Pythia instance (Eqs. (190)–(191)). The authors say the logarithmic accuracy of
this "requires a separate study". FT §8 proposes the same step
as future work: the first emission off S made in aMC@NLO "with the same
splitting kernels, kinematic maps, dead zones and starting scales as those that
define the MC counterterms".

**What Pythia must be told.**

- *Continue below the generated emission.* ρ starts S events without an emission
  from its cutoff `q0 = max(1 GeV, √2 m)` and the others from the emission's
  hardness (ρ Eq. (203)).
- *Per colour line, not one number* [inference]. Each dipole has its own kinematic
  limit, `Q_ab = min(Q, Q_kin,ab)` (FT Eq. (13) `eq:Qab`). The event-file form is
  `<scales … scalup_a_b=…>` with `Beams:setProductionScalesFromLHEF = on` (Δ §4,
  Eqs. (65)–(71); `MCatNLO/Scripts/MCatNLO_MadFKS_PYTHIA8.Script:433`).
- *That the first emission is done.* The aMC@NLO settings give S events global
  recoil for their first final-state emission only and treat H differently
  (`TimeShower:globalRecoilMode = 2`, `nMaxGlobalBranch = 1`,
  `nPartonsInBorn = -1`, same script, lines 552–557). A pre-emitted S event must
  not get a second globally recoiling emission. **Open**: how Pythia tells S from
  H when `nPartonsInBorn = -1`; the tree does not say. The Pythia source settles it.
- *No veto* is needed when the ordering variable is Pythia's own. Otherwise a
  vetoed shower is, and a truncated one if it is not ordered in transverse
  momentum (FT §8). B App. A expects truncated showers to need a later stopping
  point.

**What goes wrong.**

| | consequence | source |
|---|---|---|
| dead zones | no S pathway; `V` is reached by H alone and `R` stays as H. Harmless: `P̂_S = 0`, nothing mixes, and `R > 0` there | ρ §7.3 [paper], ARCANE [inference] |
| damping `D(q)` | part of the shower density, via the random starting scale. `M` equals the density only after averaging over that scale | FT Eqs. (10)–(11) [paper] |
| soft damping `𝒢` | there `M` is blended into the FKS soft counterterm and is **no longer** `B × f`. `f` must come from the shower kernel, not from `M/B`. FT §4.3 finds the blend could extend beyond the shower's reach | `montecarlocounter.f:1131,1426,614`; [inference] on `f` |
| colour partners | S has a leading flow drawn with `π_c`. If the two pathways carry different flows at `V`, they are different visible states and cannot cancel. ρ: the shared fraction is `v = 0` when colour connections differ (Eq. (178)) | [paper] |
| several emitters | the numerator is a **sum** over histories at `V`; the Sudakov is over all competing branchings, initial and final together | ρ §7.2 [paper] |
| different next-emission scales | different `V`. B App. A.1 suggests evolving the higher one down | [paper] |

**Starting scales: the pinned tree violates the condition.** FT §2 derives that
the counterterm reproduces the first emission only if

    P(Q, c | Φ_B, Φ_r) = π_c(Φ_B) P_D(Q | Φ_B)         FT Eq. (11), eq:solution

that is, nothing passed to the shower with an S event may depend on the radiation
point. Born spreading, folding, a fitted correction and ARCANE on `Φ_r` are
unbiased under **the same** condition. FT §3 lists where releases "up to version
3.8" break it; I found each path in the pinned 3.7.1:

- counterterm zero at the sampled point (dead zone, or hardness above the damping
  range) replaces the drawn scale by its maximum:
  `SubProcesses/montecarlocounter.f:4563` and `:2711`;
- a real point harder than the softest Born jet switches the counterterm off
  and drops the random scale: `montecarlocounter.f:1140`, and the
  `MCcntcalled.eq.19` branch of `set_shower_scale`, `fks_singular.f:4292`;
- the S scale is then picked among sectors with weights computed at the
  sampled radiation points: `fks_singular.f:3469`. By itself this is harmless when
  all candidates have the same distribution (FT §2.2); given the first two they do not.

FT Eq. (15) (`eq:Pold`): the shower gets an extra, unsubtracted
`B w (1 − D) k` between `μ1` and `μ2`, where `w` is the share of the Born
contribution sampled where `M = 0`. FT: "strictly speaking, double counting
occurs at O(α_s)" there, and **`w` depends on how the radiation phase space is
parametrised**. FT quotes the effect of the whole new construction, not of this
alone: up to 12% for Drell–Yan near `pT(e+e−) ≈ 30 GeV`, mainly from an old 30 GeV
floor (§6.2), and up to 12–14% around the merging scale for `W`+jets (§7.3).

## 4. Under FxFx

**How type is read.** The brief supposes the shower side reads S or H from the
event. In the pinned tree it does not read a label:

- `npNLO` is a per-sample constant, the same for S and H
  (`SubProcesses/driver_mintMC.f:1153`);
- the `#aMCatNLO` line does carry 1 for S and 2 for H (`add_write_info.f:150`,
  `write_event.f:212`), but `MCatNLO/Scripts/JetMatching.h` never reads it;
- the matching infers the type from the **number of light partons whose scale tag
  equals `SCALUP`** (`JetMatching.h:1478`). Others, tagged 1 MeV lower
  (`add_write_info.f:644`), are excluded;
- in addition, the weights themselves differ: S and H take different `D` factors
  and different Sudakov factors (FxFx Eqs. `HiSfin`, `HiHfin`, `SudiS`, `SudiH`).

**Consequences of an S event carrying its first emission [inference].**

- It has `n+1` partons and is matched as an H event. Any of the `n+1` partons may
  now match a jet, so a jet from the first emission can be accepted where the
  standard S event would have been vetoed.
- The matching radius moves too: it is raised to the softest listed parton's
  `pT` when `clFact ≥ 0` (`JetMatching.h:1766`).
- The existing exclusion tag cannot say "present, but not a matching parton":
  it also lowers the requested jet count (`nRequested`, "Step-FxFx-3").
- So for an *exact* reweighting, "matched as S" or "matched as H" is part of `V`,
  and S and H cannot mix. **Mixing needs one matching rule that is the same for
  both pathways.** Any such rule changes the FxFx prescription for one of them.
- The veto must also act on the generated emission, not only on Pythia's.

**What ρ does [paper].** All `n+1`-body events are passed as H (Eq. (171)), and
FxFx is run that way. ρ §7 covers unmerged samples only, and does not
explain the treatment of S-origin emissions under the veto. Its FxFx rate for
`tt̄+{0,1}j` is 5.2% below MC@NLO (pull −6.2), and in `W`+jets MC@NLO lies 13%
and 20% below it in `√d12` and `√d23` between 20 and 40 GeV. The authors attribute the
latter to merging prescriptions they "have not attempted to fully align".

**What FT does [paper].** Under FxFx the S starting scale is not random at all:
`Q = d_min(K_S)`, the lowest scale of the FxFx Sudakov factors (FT Eq. (21)
`eq:QFxFx`). That is Born-level, so Born spreading is valid with FxFx.
MC@NLO-Δ is not available with FxFx in that code (FT §7.1).

## 5. Initial-state radiation and PDFs

**What the ARCANE papers say [paper].** The process was chosen to avoid PDFs and
initial-state radiation (B §1). B §6 and App. A.1–A.3 list what hadron beams
add: more kernels; competition between initial, final and multiparton
emissions; initial flavours; a two-dimensional fit of `h`; PDFs in the emission
density; kernels of indefinite sign needing a weighted veto; the MC@NLO
radiation point as an extra latent. A §1(b) claims no change is needed to
matching or merging prescriptions. Nothing hadronic is demonstrated.

**What ρ adds [paper].** At fixed real `x`, an S history contributes
`f(x_B) · f(x_B/z)/f(x_B)` (Eq. (179)), the Born-level PDF cancelling. The
initial-state rate needs Pythia's regulator `ω = q²/(q² + pT0²)`, `pT0 = 2 GeV`
(Eq. (189)), and PDF ratios at Pythia's scales with Pythia's PDF set.

**Map [paper].** In FKS as pinned, an initial-state emission rescales both
incoming momentum fractions; Pythia rescales only the emitter's. They agree only
in the limits. FT §4.4 (Eq. (18) `eq:ISRmap`) moves aMC@NLO to Pythia's map. With
the pinned map the generator's first emission would land on a different `V` from
Pythia's for the same shower variables [inference].

**Open:** a fit of `h` in `(ℓ, x)` per flavour with threshold behaviour near heavy
quarks (F2's four massless flavours avoid most of it); how often `F(V) < 0` for
Drell–Yan, which bounds any ARCANE gain and can be measured once stage C runs;
and whether Pythia's `pT0` regulator belongs in the counterterm.

## 6. Oracles

Proposals; none is implemented. The mutation column is what each must catch.

| check | against | cannot see | mutation |
|---|---|---|---|
| **latent sum**: at fixed `V`, enumerate pathways and integrate `P·W` before and after | itself, to rounding plus quadrature | a pathway missing from both sides; a wrong `W_S` | drop one emitter's Jacobian |
| **marginal by pathway**: histogram `V` for S-with-emission and H, before and after | the same events with original weights (same seed, correlated errors) | anything outside `V` | use a different `h` in the weight and in the product (appendix) |
| **independence of `h`**: good `h`, deliberately poor `h` | each other (B §4 does this) | an error common to both | same |
| **showered distributions**: `pT(ll)`, jet rates `d01, d12, d23`, jet `pT`, ≥5 seeds | the standard sample | differences below statistics; which stage is wrong | hand Pythia `SCALUP = Q` instead of the emission scale |
| **first emission**: generator's emission off a fixed Born | Pythia started from the same Born, first emission only, per dipole | the weights; it is the direct test of §3 | freeze the PDF ratio at 1 |
| **total rate** | fixed order | all shapes | lose the S events with no emission |
| **normalisation identity per draw** | ρ Eq. (207) does this at every point | shape of `H` | scale the Sudakov exponent by 1.01 |
| **reduction**: `G = 0`, emission generated but not mixed (for Δ and ρ: `Δ → 1`) | the standard sample | errors in the mixing itself | restart Pythia from `Q` after the generated emission |
| **negative fraction** before and after, at fixed `V` and after unweighting | — | **correctness: it improves under bugs** | none can apply: record it, never gate on it alone |

- The strongest is the latent sum: per point, linear, no statistics.
- Compare with the *same generator* unmixed, not only with aMC@NLO.
- B's own validation is five histograms with one ~3σ bin called a fluctuation.
- For merged samples, quote the negative fraction *after* the veto. FT Table 3:
  25.0% in the event file, 15.8% after merging at 30 GeV.

## 7. The seam

The smallest set that keeps ARCANE **and** ρ, Δ and the S-only methods open:

1. **Born-level shower information.** Colour flow and starting scales of an S
   event are functions of the Born point and random numbers drawn before the
   radiation point. Required by all methods, and by NLO accuracy per FT.
2. **Shower kernel as a function**: `(Born point, emitter, partner, q, z, φ) →
   density, dead-zone flag, dipole limit`, separate from the damping, from `𝒢` and
   from `B`. The counterterm is assembled from it, never the reverse.
3. **Map and inverse per history**, with Jacobians to one real-emission measure, for
   every sector, not only the sampled one.
4. **`B`, `V`, `C`, `M`, `R` kept as separate terms** up to the point of forming the
   weight. Δ, ρ and ARCANE each need them in another combination; `R − M` alone
   is not enough.
5. **Pure evaluation**: the S weight at any `(Φ_B, Φ_r)` and the H weight at any real
   point, callable without sampling state, each with its sampling density.
6. **Unweighting last**, on a record that still knows sector, fold, emitter, flow
   and densities. Sums over sectors at a fixed Born must be possible before the sign
   is taken.
7. **An event record that separates three things**: number of partons, origin (S,
   H, S-with-emission) and matching role under FxFx; plus a starting scale per colour
   line. The file format and our own Pythia driver must carry them.

**Not needed now**: an emission generator, `h` fits, a Sudakov, trial histories.

**Does anything argue for building it first?** No.

- Items 1–7 are cheap at design time. Item 1 is the only one expensive to retrofit.
- Standard MC@NLO's counterterm and FxFx scales have point-by-point oracles in
  aMC@NLO. A mixed sample has none below showered distributions.
- The reason *for* would be needing positive weights to finish the gate. FT gets the
  FxFx `W`+jets sample from 15.8% to 9.5% negative with S-only and summation
  options, so the gate needs roughly `(1 − 2f)⁻²` = 1.5–2.1 times the events of a
  positive sample. That is affordable.

**Suggested order for stage E**: sum over sectors before unweighting → Born
spreading or folding (S only, exact given item 1) → then choose between
ARCANE (exact, undemonstrated here) and ρ (demonstrated, changes the matching).

## 8. Alternatives

Negative fractions in %, 13 TeV unless noted. Numbers from different papers use
different setups and are not comparable across rows.

| method | acts on | changes the prediction? | gain | cost |
|---|---|---|---|---|
| **MC@NLO-Δ** (Δ Eqs. (23)–(31)) | H: `Δ(R−M)`, complement to S | **yes, beyond NLO** | e+e− 6.9→5.7; W+j 21.7→14.2; tt̄ 23.0→13.6 (Δ Table 1) | time ×2–3, Pythia in the integration, tabulated Sudakovs; FT: at most +20% with transcribed routines |
| **folding** (Δ Eqs. (22), (72)) | S | no, if item 1 holds | e+e− 6.9→3.5 (2×2×1), 3.2 (4×4×1) | real matrix elements × number of folds (Δ §6: about 75% of that) |
| **Born spreading** (BS Eqs. (1)–(4), FT §5.2) | S | no, **only** if item 1 holds | DY 6.2→3.3, H 7.0→3.9, tt̄ 22.6→19.7 (FT Table 2); FxFx W at 30 GeV 15.8→12.5 | one 40×40 table per sector, a fixed set-up cost |
| **sum over sectors / histories** (FT §5.1) | S / H | no / yes, beyond NLO under FxFx for `d23`, `d34` | 1.5–2.5 points under FxFx | time ×1.2–2.3 (single processes) |
| **fitted S correction** (ML) | S | no, if its integral is exact | like strong folding | training; no public code |
| **ρ** | S+H combined | **yes, beyond NLO** | 23-sample average 18.7→0.14; without folding 5.8; DY 7.3→0.0015 (Table 5) | time ~10× MC@NLO per effective event for inclusive W; 4×4×2 folds |
| **ARCANE** | S+H, any latent | no | 2.8→0.0006, e+e− only | §2 |
| **cell resampling** (CR1–3) | finished sample, any generator | small smearing within a cell; events become correlated (A App. A) | FxFx γγ+jets 29.6→19.5 with 100 GeV cells (CR3 Table 2) | neighbour search; needs large samples |

- *Cell resampling on merged samples* works poorly with the published metric:
  at 10 GeV cells 29.6→29.4. CR3 blames negative events far from positive ones.
  An altered metric (`τ = 9`) helped on a Sherpa sample, 17.6→10.7, within 1%.
- *S-only methods have a ceiling under FxFx.* FT §7.2: H events are 16–17% of merged
  events but carry about half the negative weights, and 67–76% of what remains
  after Born spreading. Only Δ, ρ and ARCANE touch those.
- *ARCANE against ρ* (ρ §7.5, by ρ's authors): ARCANE keeps the MC@NLO
  spectrum; applied to MC@NLO-Δ it can at best match ρ's cancellation in the toy;
  neither ARCANE nor MAcNLOPS was tested with competing initial and final emissions
  or merged samples.
- *ρ's formal version is exactly MC@NLO-Δ rearranged* (Eqs. (50), (178)). Its code
  gives that up: it showers from the FKS pair's scale rather than the history's, and
  uses its own Sudakov.

**In the pinned tree.** `montecarlocounter_alt.f` is **not compiled**: neither
`makefile_fks_dir:53` nor `madgraph/iolibs/export_fks.py:728` lists it. It has no
Δ code and holds the older form with the partner loop inside `xmcsubt`. It is no
source of negative-weight ideas. The
run card's `folding` takes 1, 2, 4 or 8 in `ξ_i, y_ij, φ_i`
(`Cards/run_card.dat:215`), summed in `mint_module.f90` before the absolute value.
`mcatnlo_delta` is at `:97`. `born_spreading`, `MCExplicitKLSum` and
`FKSExplicitSum` do not exist in the pin.

## For downstream sessions

- **Manager, a decision before stage C**: which starting scales. (a) Mirror 3.7.1:
  point-by-point oracle, but the showered result carries `w`, which depends on
  the phase-space parametrisation. Two correct programs with different radiation
  variables would then *disagree* after the shower [inference from FT Eq. (15)],
  and no S-side reduction is unbiased. (b) FT's scales: sound, and needed for
  stage E, but the pin has no oracle for them. *Recommendation*: put the scale choice
  behind one function; gate the counterterm point by point against the pin in its
  own scales, then switch to Born-level scales for events. Ask whether a second,
  newer aMC@NLO pin is acceptable as reference; FT says its code is public.
- **S2, S3, R0**: check FT against what you report. For Drell–Yan with no Born jet
  the 30 GeV floor in `μ2` matters most, and R0's settings decide if it shows.
- **Stage C**: ordinary MC@NLO in the pin is *not* textbook `H = R − M`. A
  `bogus_probne_fun(q)` that falls from 1 at 10 GeV to 0 at 0.5 GeV multiplies `M`
  and moves `(1 − P) R` from H to S (`montecarlocounter.f:1108,770`,
  `driver_mintMC.f:914,930`, `fks_singular.f:652`). It has the form of Δ with an
  invented no-emission probability. A point comparison that ignores it will
  disagree below 10 GeV.
- **Stage D**: the driver should apply FxFx vetoes from our own event record (§7
  item 7), not from the scale-tag trick.
- No public signatures: this session wrote no code.

## Open questions

| question | what would settle it |
|---|---|
| how Pythia tells S from H with `nPartonsInBorn = -1` | `TimeShower` in the Pythia source |
| what one FxFx matching rule should be for S-origin and H events | deriving the merged cross section with the emission inside; ρ's code shows one choice |
| how often `F(V) < 0` for Drell–Yan + 0, 1 jets | evaluate `B·f·Δ + R − M` on stage C points |
| whether per-line scales and FxFx's `pt_clust` tags can share the `<scales>` block | Pythia's reader; Δ and FxFx use the same switch in the pin |
| logarithmic accuracy of a generator-side first emission | ρ's authors leave it open |
| the time overhead of ARCANE for hadron beams | not measured by anyone; B gives none for hadron beams |

I did not read the ρ or FT source code, only the papers.

## Deviations and errors

- *Scope*: I read ρ, FT, ML and three resampling papers beyond the brief's list,
  since ρ and FT answer questions 3 to 5 better than the named papers do.
- *Brief*: "the shower-side matching reads the type from the event" is not so in
  the pin (§4).
- *F1*: "the shower scale … taken from MadGraph5_aMC@NLO as the pinned tree
  implements them" collides with §3. I changed nothing; it is the manager's call.
- *sprint.md*, stage E: "gated on leaving every distribution unchanged" is the right
  gate for ARCANE, folding and Born spreading. It is the **wrong** gate for Δ and ρ,
  which change distributions beyond NLO.
- *Gate*: no Rust, so none of the cargo gates was run. `pixi` is not installed here;
  `python3 scripts/kb.py lint`, the command behind `pixi run kb-lint`, was run
  instead: 0 errors.

## Found

- The pinned aMC@NLO predates the starting-scale correction of FT (above).
- FT reports the FxFx clustering took 83% of the old code's time and is now much
  faster: relevant to R0's cost estimate if a newer reference is allowed.

## Appendix: the toy

Needs only NumPy; `python3 toy.py` takes a few seconds and prints the table in §1.

```python
import numpy as np
rng = np.random.default_rng(1)
f, F = lambda l: .9 + .6*l, lambda l: .9*l + .3*l*l   # emission rate, its integral; l in (0,1)
g, WS, pH, pS, N = 3., 1., .4, .6, 400_000            # overestimate, S weight, pathway probabilities
PH = lambda l: 3*(1 - l)**2                           # H sampling density
H = lambda l: .8*l - .55                              # wanted H density (R - M), changes sign
def run(h, Ih, mix):
    x, w, isH = np.full(N, 2.), np.full(N, WS/pS), rng.random(N) < pH
    PS = lambda l: f(l)*np.exp(-Ih(l))                # density at V with Delta_f -> Delta_h
    x[isH] = l = 1 - (1 - rng.random(isH.sum()))**(1/3)
    w[isH] = (H(l) + WS*PS(l))/(pH*PH(l) + pS*PS(l)) if mix else H(l)/PH(l)/pH
    for i in np.flatnonzero(~isH):
        l, prod = 0., 1.
        while (l := l + rng.exponential(1/g)) < 1:
            if rng.random() < f(l)/g:
                x[i] = l
                if mix: w[i] += pH*(H(l)/pH - PH(l)*WS/pS)/(pH*PH(l) + pS*PS(l))*prod
                break
            prod *= (g - h(l))/(g - f(l))
    return x, w
e = np.linspace(0, 1, 11); z = np.linspace(0, 1, 10_001)
c = np.r_[0, np.cumsum(H(z) + WS*f(z)*np.exp(-F(z)))[:-1]*1e-4]
exact = np.diff(c[::1000])
for tag, h, Ih, mix in [("no mixing", f, F, 0), ("h = f", f, F, 1), ("h = 0.3 f", lambda l: .3*f(l), lambda l: .3*F(l), 1),
                        ("h = 2.2", lambda l: 2.2, lambda l: 2.2*l, 1), ("BUG: no product", f, lambda l: .3*F(l), 1)]:
    x, w = run(h, Ih, mix)
    m, v = (np.histogram(x, e, weights=q)[0]/N for q in (w, w*w))
    print(f"{tag:16s} chi2/10 {np.mean((m - exact)**2/(v/N)):6.2f}  sum|w<0|/sum|w| {-w[w < 0].sum()/abs(w).sum():.4f}  var(w) {w.var():.2f}")
```
