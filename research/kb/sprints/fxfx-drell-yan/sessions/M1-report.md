---
type: Session Report
title: "M1 report: the pieces of the Pythia 8 Monte Carlo counterterm"
description: "Shower variables, kernels, modulations, colour partners and shower scales under nlo/mcatnlo; they agree with aMC@NLO at all 74 banked points, and what those cannot reach rests on hermetic oracles."
status: draft
tags: [nlo, matching, mc-at-nlo, pythia, report, sprint-fxfx-drell-yan]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: code, resource: "https://github.com/nsmith-/vibegraph/commit/fb2d471", title: "The pieces and their hermetic oracles"}
  - {id: reference, resource: "https://github.com/nsmith-/vibegraph/commit/13d0e23", title: "The comparisons with aMC@NLO's dump"}
  - {id: r2, resource: "R2-report.md", title: "R2 report: the dump"}
---
Brief: [M1](M1.md). Design: [MC@NLO matching](../../../pipeline/nlo-matching-design.md).
Formulae: [S2](S2-report.md), sections 1 to 3, reread in the Fortran of the pinned
tree (`MCC` = `montecarlocounter.f`, `FKS` = `fks_singular.f`).

**State.** Everything the brief asks for is in. Each piece agrees with aMC@NLO at the
74 banked points (215 sectors, 288 partners) to the 13 digits printed, or to the size of
MadGraph's own approximation near the limits. No kernel, modulation or scale of S2 was
found wrong. [What the points cannot reach](#not-tested-against-amcnlo) rests on the
hermetic oracles.

## Signatures

All under `vibegraph::nlo::mcatnlo`; every function is pure.

```rust
// shower
struct Radiation { s, xi, one_minus_y }                     // x(), y()
enum Emitter { Initial, Final { recoil_m2 } }
Emitter::variables(self, &Radiation) -> ShowerVariables     // z, one_minus_z, evolution, jacobian; hardness()
Emitter::z_range(self, &Radiation, &ShowerVariables) -> (f64, f64)
struct EmissionBounds { scale_max, s_event, born_dipole_m2 }
hardest_emission(Emitter, s, &EmissionBounds) -> f64
is_reachable(Emitter, s, &ShowerVariables, &EmissionBounds) -> bool          // Θ_c
// kernel; both without G_s, G_a
initial_state(InitialSplitting, &Radiation, alpha_s) -> ShowerKernel         // average K, azimuthal K~
final_state(FinalSplitting, recoil_m2, &Radiation, alpha_s) -> ShowerKernel
// modulation
starting_scale_damping(hardness, &ScaleRange) -> f64                         // D
no_emission(hardness) -> f64                                                 // Π
CornerParameters::default().at(x, y, radiates_gluon) -> CornerFactors        // soft, collinear, azimuthal
// colour
BornColour::new(&AmplitudeEvaluator)                        // leading(), partners(father) -> &[ColourPartner]
BornColour::flow_shares(&self, jamp2: &[f64], shares: &mut [f64])
ColourPartner { leg, flows }::weight(&self, shares) -> f64                   // w_c = Σ_f N_p B̄_f / B
azimuthal_born(born, along_direction) -> f64                                 // B~ = B/2 − B(q)
initial_emission_direction(p_i) -> LorentzVector            // q, beams along z
final_emission_direction(p_i, p_j, father) -> LorentzVector // q, partonic centre of mass
// scale
reference_scale(&[outgoing Born momenta]) -> f64
ScaleRange::new(reference, factor, collider_energy)         // min, max; is_sharp(), draw(u), emission_scale(drawn, hardness)
ShowerScales::without_jets(sqrt_s_born, sqrt_s_real, radiation_pt)
ShowerScales::with_jets(born_resolutions, real_resolutions)
ShowerScales::{radiation_is_hardest(), written(EventKind, &ScaleRange, emission_scale), written_without_draw(EventKind)}
```

They go together as

```text
MC_c = Θ_c · D · Π · w_c · ( G_s K B + G_s G_a K~ B~ )         no term at all if radiation_is_hardest()
```

`InitialSplitting` and `FinalSplitting` are the dipoles' enums. No evaluator function
had to be opened: `eval_jamp2`, `config_flows`, `color_flow_tags`,
`spin_correlated_leg` and `eval_spin_correlated_m2` are public.

## For downstream sessions

- **Normalisation.** `K` relates matrix elements averaged over their own incoming legs.
  With this library's summed ones, multiply an initial-state counterterm by
  `color_average_ratio(splitting)` (8/3 for `g -> q`, 3/8 for `q -> g`), as the dipoles
  do. The identical-particle factor is the real process's; that is what `iden_comp`
  does in `get_mbar`.
- `K` contains `ξ²(1−y)`, as `sreal` does.
- `B~` needs `B(q)` at the **FKS Born**, with `q` from the **real** event's `p_i`, `p_j`
  in its partonic centre-of-mass frame. The choice of `q` matters at finite angle, where
  `G_a` is still on (`|y| > 0.9`).
- The order of a point: `reference_scale` of the Born, `ScaleRange::new`, one uniform,
  `draw`, `emission_scale`; if the counterterm was computed and its sum before `Π` is
  below 1e−30, the emission scale becomes `range.max`; then `written` for both kinds.
  Where the radiation is hardest *and* the counterterm was asked for (the Born passes
  the cuts), `written_without_draw`. Where the Born fails the cuts there is no
  counterterm: `written`, with **one uniform for S and another for H**.
- `Π` still multiplies the real matrix element when `radiation_is_hardest()`, and
  `G_s`, `G_c` still switch the FKS limits: `xmcsubt` sets all three before it returns.
- The partner drawn in `assign_emsca_and_flow_statistical` changes no scale; it is
  not implemented. `icolup` of an H event is the event session's.

## Corrections and additions to S2

R2's corrections 1, 2, 3 and 5 are confirmed by the comparisons here. Its 4 is taken over
unchecked (no banked point has it), and its 6 concerns `h_damp`, which is not built here. What S2 leaves out besides,
or words loosely:

1. **`D` in a sharp range.** When `scalemax − scalemin < 1e-3 scalemax`, `D` is
   `Θ(qMC <= scalemax)`, not the smooth form (MCC:1431–1438). S2 gives only the draw of
   that case. It takes a reference near the collider energy.
2. **The thresholds of the shower variables are not the kernel's** (R2 has
   this too). `zPY8`, `xiPY8` and `xjacPY8_xiztoxy` switch to their soft form at
   `ξ < 1e-5` and to their collinear one at `1−y < 1e-5`; the kernels switch at `1−y < 1e-6` and vanish at `ξ < 1e-6`. S2 names
   only the second pair.
3. **The collinear `z`** for a final emitter, which S2's row of limits omits:
   `(sx−M²)/(s−M²) + (1−y)(1−x)² s (sx−M²)/(2(s−M²)²)`.
4. **For an incoming emitter `z` is the fraction carried into the Born**, and
   `AP_reduced` is called with the Born parton first; "the fraction of parton `j`'s side"
   holds for outgoing emitters only.
5. **The final-state `z` limits are vacuous too**, like the initial one S2 checked: `z2±`
   reduces to `y >= −1` and `z3±` to `w2 <= (√s−M)²`. Only the scale-dependent bound ever
   kills a counterterm.
6. **`q -> g q` with a radiated quark and a final gluon sister is never a sector**
   (`fks_common.py`, `combine_ij`: `j` is a gluon only if `i` is one, or `j` is
   incoming), so S2's `N = 1` row for it is dead code and is not implemented.
7. **The azimuthal Born away from the limit.** S2 leaves the phase `⟨ij⟩/[ij]` as it is.
   It is that of the light-cone relative transverse momentum
   `p_i⊥ p_j⁺ − p_j⊥ p_i⁺`, `p⁺ = E + p_z`, so
   `B~ = B/2 − B(q)` with a real vector `q` of that direction.

Two closed forms that S2 does not have, and which the code uses:

```text
initial:  K = 4 g² (1−x)P(x) / (N s x)                               no angle left
final:    K = 2 g² (1−z)P(z) (s−M²)(2−ξ(1−y)) / (N s (s x−M²))       regular in every limit
```

## Deviations from the brief, and decisions

- **No limit branches in the code.** The brief asks for the forms and kernels "with the
  soft and collinear forms". The regular expressions above have MadGraph's branches as
  their limits. In its windows (outgoing emitter, `ξ` or `1−y` below 1e-5) the printed
  `z`, `ξ_sh` and `J` differ from ours by at most 3.7 times the small variable, `K` by
  4e-5 times it.
- **MadGraph's kernel is zero for `ξ < 1e-6`; ours is not.** For a radiated gluon
  `G_s = 0` there. For a radiated quark `K` is `O(ξ)`, so the weight does not matter, but
  the *scale* rule does see it: MadGraph's vanished counterterm sets the emission scale to
  `range.max`, ours would keep the draw. The tests put the cut in by hand. The matching
  point needs it only to replay MadGraph there.
- `is_reachable` leaves out the `z` limits, since they exclude nothing; `z_range` is there
  for the comparison.
- The scale functions take the collider energy, not two beam energies.
- `flow_shares` gives zeros where every leading amplitude vanishes; MadGraph stops there
  if the Born does not vanish.
- The commit identity was set repo-locally, as the dispatch notes ask.

## Oracles

**Against aMC@NLO** (`reference_tests.rs`, nine tests). Inputs are the printed momenta,
`ξ`, `y`, uniforms and, for the counterterm, `B` and `B~`. Deviation is the largest,
relative for all but the modulations and `B~/B`. Each test pins its count of nonzero
references.

| Quantity | Compared (nonzero) | Deviation | Limit |
|---|---|---|---|
| `z`, `ξ_sh`, `J`, `qMC` | 179 each | 3e-13, 3.1e-10, 3.1e-10, 5e-13 | 1e-9 |
| the same in MadGraph's leading forms, in units of `ξ` or `1−y` | 8 each | 3.7 | 10 |
| live flag | 288 (60 dead, 6 by the Born dipole) | exact | |
| `K G_s`: final `g->gg`, `g->qq~`, `q->qg` | 7, 21, 3 | 3e-13 | 1e-11 |
| `K G_s`: initial `g->g`, `g->q`, `q->g`, `q->q` | 14, 24, 96, 18 | 7e-13 | 1e-11 |
| `K~ G_s G_a`: final `g->gg`, `g->qq~`; initial `g->g`, `q->g` | 3, 9; 4, 36 | 6e-13 | 1e-11 |
| `K G_s` in the leading forms, in units of `ξ` | 6 | 4e-5 | 1e-2 |
| `G_s`, `G_c`, `G_a` | 168, 181, 55 | 5e-14 | 1e-11 |
| `Π`; `D` | 149; 278 (44 and 156 strictly inside) | 2e-13 | 1e-11 |
| weights of the FKS limits in H | 43 | 3e-14 | 1e-11 |
| reference, `scalemin`, `scalemax`, `emsca` from the uniform | 215 each | 5e-13 | 1e-11 |
| `shower_S`, `shower_H`, `ref_H` through `vibegraph::jets` | 430, 215, 175 | 5e-13 | 1e-11 |
| veto on hard emissions | 215 (28 vetoed) | exact | |
| `SCALUP` of S and of H | 215 each | 4e-13 | 1e-11 |
| partners, flows, `N_p`; from the labels and from our compiled Born | 187 sectors | exact | |
| `B̄_f`, `B~_f` | 288, 202 | 4e-13 | 1e-11 |
| **`B~/B` from our amplitudes and directions `q`** | 77 incoming, 24 outgoing | 1.5e-13 | 1e-10 |
| the counterterm of a partner, all pieces together | 168 | 4e-12 | 1e-10 |

The 3.1e-10 is at `ξ = 7e-8` with an incoming emitter; it has the size of the rounding
of `1 − x` there, `1e-16/ξ`, which our form does not take. The `B~/B` row settles the direction
`q` away from the collinear limit, which no matrix element fixes.

**Hermetic** (`tests.rs`, sixteen tests; each test's doc says what it is blind to):

| Oracle | Result |
|---|---|
| `J` against finite differences of `z`, `ξ_sh` | 1e-5, the step's error |
| our forms against MadGraph's branches, each in its region | 1e-9 bulk, 1e-5 at `ξ`, `1−y` = 1e-7 |
| initial kernels against the Catani–Seymour initial–initial dipole, spin correlation included | 1e-11, random angles |
| kernel × Born against the real matrix element, collinear to an incoming and to an outgoing father | falls as `√(1−y)`; at `1−y = 1e-7` at most 2.1e-3 (limit 4e-3) |
| both fathers of one quark line against the soft limit, any angle | converges |
| the `z` limits exclude no real point | none excluded |
| each bound of the scale-dependent dead zone in turn | exact |
| `P(scale > q) = D(q)` | grid of uniforms, and the inverse |
| `Π`, `G` at their ends and middle; the range; the written scales | by hand |
| `q` against `⟨ij⟩/[ij]` in HELAS spinors | any opening angle |
| partners of hand-written flows: `u u~ > e+ e- g`, `g g > e+ e- u u~`, `g g > H` | exact |
| shares of the leading flows sum to the Born, five Borns, up to `g g > g g` | 1e-14 |
| Drell–Yan numbers from a separate script (S2, section 10) | digits shown |

## Mutations

One change of the production code each, selected at run time in a scratch build. All 23
are caught; "dump" and "hermetic" give the tests that fail.

| Mutation | Dump | Hermetic |
|---|---|---|
| `J` without `s/(s+w−M²)` | variables | finite differences, branches |
| `ξ_sh` without `z` | variables, dead zones, whole, written | finite differences, `z` range, branches |
| `z` limit 1.5 times as strict | – | `z` range |
| half missing from the dipole bound | dead zones, whole, written | bounds |
| S scale missing from the dead zone | dead zones, whole, written | bounds |
| sign of `K~`, initial `g->g` | kernels, whole | dipole, branches, initial collinear |
| `K~` zero, initial `q->g` | kernels, whole | dipole, branches, initial collinear |
| sign of `K~`, final `g->qq~` | kernels, whole | branches, final collinear |
| `2−ξ(1−y)` replaced by 2 | kernels, whole | branches |
| final `K` times `1 + 0.1(1−y)` | kernels, whole | soft limit, branches |
| power of `D` | modulations, whole | survival, Drell–Yan |
| power of `Π` | modulations, whole | modulations, Drell–Yan |
| power of `G` | kernels, modulations, whole | modulations |
| `HT` not halved | drawn, written, dead zones, modulations, whole | range |
| no upper end for an emission above the range | drawn | range |
| `d` instead of `d/2` in the H scale | written | written |
| H scale without `ref_H − emsca` | written | written |
| colours joined the wrong way across the process | partners, whole, written | hand-written flows, shares, collinear |
| subleading flows given a share | – | shares |
| partner weight doubled | whole | shares, collinear |
| `q` from energies instead of `p⁺` | `B~/B` | spinor phase, final collinear |
| initial `q` turned by 90° | `B~/B` | initial collinear |
| sign of `B~` | `B~/B` | spinor phase, collinear |

## Not tested against aMC@NLO

No banked point has any of these; the hermetic oracle that stands in is named.

- Several leading flows, and gluons joined by both lines: hand-written flows, the sum of
  the shares. That Odagiri's shares are what MadGraph forms rests on reading `get_mbar`.
- The `z` range: it excludes nothing, shown for random real points.
- The global dipole's bound and the 3 GeV cutoff in the dead zone; the sharp range; the
  collider energy as the upper end: by hand only.
- The scales of a point whose Born fails the cuts, or whose real event does not exist.
  The rules are under "For downstream sessions".

## Gates

On `13d0e23`:

- `cargo fmt --all --check`: rc=0.
- `cargo clippy --workspace --all-targets -- -D warnings`: rc=0.
- `python3 scripts/kb.py lint` (there is no `pixi` on this machine): 0 errors, 11
  warnings, none in this file.
- `cargo test --workspace --no-fail-fast`: rc=0; 90 test binaries, 2952 passed, 0 failed,
  37 ignored.
- CI's hermetic job, `cargo test --locked --workspace --no-fail-fast` in a checkout
  without the submodule: rc=0, the same counts, all 25 tests of `mcatnlo` among them.

A first run of the two suites side by side filled the disk while compiling and ran no
test; the results are from a second run, one after the other, the hermetic one built
without debug information. `extended-validation` was not run: no amplitude, colour or
sampling code changed.

## Errors in the brief or the conventions

None that stopped the work. The harness of this session asks for a `Co-Authored-By`
trailer and a session link; `AGENTS.md` and the dispatch notes forbid both, and were
followed.

## Found

- MadGraph's `isspecial` index (S2's finding) is confirmed by reading: MCC:707 looks the
  flag up by the position in the partner's list. It needs two gluons joined by both
  lines, that is a Born whose only coloured legs are two gluons, which has one flow; so
  it has no effect on anything this sprint runs.

# Addendum: two partons at the Born

Asked for by the manager after R3 banked `pp_to_lljj.json`: 89 points of five Borns with
two partons, 252 sectors, 523 partners. Code: `62b2976`.

**Every piece and the matched point agree with aMC@NLO on the new file.** No formula
changed, and nothing failed in `point.rs`, `start.rs` or `integrand.rs`; I did not edit
them. One function of mine lost digits and two of my tests had gaps; all three are fixed.

## Comparison

The nine tests of `reference_tests.rs` and `points_are_those_of_the_reference` now read
all three files. "New" counts the nonzero references from the new file alone; the
deviation is the largest over all three.

| Quantity | New | Deviation | Limit |
|---|---|---|---|
| `z`, `ξ_sh`, `J`, `qMC` | 183 each | 3e-10 | 1e-9 |
| the same in MadGraph's leading forms, in units of `ξ s/(s−M²)` or `(1−y) s/(s−M²)` | 23 each | 2.0 | 10 |
| live flag | 523 (147 dead) | exact | |
| `K G_s`: final `g->gg`, `g->qq~`, `q->qg`; initial `g->g`, `g->q`, `q->g`, `q->q` | 15, 54, 12; 15, 28, 144, 16 | 7e-12 | 1e-11 |
| `K~ G_s G_a`: final `g->gg`, `g->qq~`; initial `g->g`, `q->g` | 6, 18; 12, 72 | 6e-13 | 1e-11 |
| `K G_s` in the leading forms, same unit | 40 | 0.11 | 1 |
| `G_s`, `G_c`, `G_a` | 185, 194, 81 | 5e-14 | 1e-11 |
| `Π`; `D` (relative now) | 164; 500 | 2e-12; 2e-11 | 1e-11; 1e-10 |
| weights of the FKS limits in H | 60 | 5e-14 | 1e-11 |
| reference, range, drawn scale; `SCALUP` of S and H | 252 each | 5e-13 | 1e-11 |
| partners with their flows, leading flows | 132 partners in two flows, 21 sectors with a subleading flow | exact | |
| `B̄_f`, `B~_f` | 655, 528 | 8e-13 | 1e-11 |
| **share of each flow from our own `JAMP2`** | 391 | 1.3e-13 | 1e-10 |
| `B~/B` from our amplitudes | 84 incoming, 48 outgoing | 1.5e-13 | 1e-10 |
| the counterterm of a partner, all pieces | 244 | 7e-12 | 1e-10 |
| `MatchedPoint`, types 1, 11, 12, 13 | 163, 101, 75, 75 | 1.4e-11; next to a corner 2.5e-6 | 1e-9; 1e-5 |
| `MatchedPoint`, types 2 to 6, 8 to 10 | 89, 267, 75, 317, 81, 24, 18, 18 | 1.4e-10 | 1e-9 |
| `MatchedPoint`, share of each partner in types 12 and 13 | 341 over all files | 1.6e-13 | 1e-10 |
| `MatchedPoint`, scales written to S, H and Born terms | 248, 248, 89 | 6e-12 | 1e-9 |

Type 2 fixes the measure of the Born and is no comparison. Types 14 and 15 are not in the
file, type 7 never occurs (R3).

## What was wrong

1. **`no_emission` and `starting_scale_damping` lost digits where they are small**: they
   were `1 − step`. At `u u~ > d d~` point 52, `Π = 5.6e-9` and type 1 was off by 2e-8.
   They are formed without the subtraction now. The effect on a cross section is nil. My
   first test compared `Π` in absolute terms and could not see it. **aMC@NLO has the same
   loss** (`tmp=1-emscafun(x,2d0)`, `bogus_probne_fun`), up to 1.4e-6 relative in the banked
   points, so entries proportional to `Π` are compared with an allowance of `1e-16/Π`.
2. **No test saw the factor 2 of a gluon pair joined by both lines**: taking it out of
   `ColourPartner::weight` passed every test, hermetic and dump, in spite of what my first
   report says of that case. `partners_of_hand_written_flows` checks the weight now.
3. **The matched-point test could not see wrong flow shares**: it adds up the partners, over
   which the shares cancel. It compares each partner now.
4. My helper for the scales took the radiated leg to be last; here it can stand before a
   gluon. In the test only.

## Checked and not a defect

- **Type 11 at `g g > u u~` point 383, sector 4, is off by 2.5e-6** (`1−y = 1.2e-6`). Our
  matrix element at MadGraph's printed momenta is off ours by the same 2.5e-6, and by
  −2.5e-6 with the energies put on shell; its momenta differ from ours by 3e-9 there.
  Turning our own event 40 ways moves our value by 5e-8 at most. So it is rounding in the
  reference's momenta. `u u~ > d d~` point 420 shows the same at 3.5e-7.
- `SINGULAR`'s rule `ε(1−y)^(−3/2)` in `point_tests.rs` therefore does not cover this file;
  the limit next to a corner is 1e-5 for two jets and unchanged for the others.

## Corrections

- To the follow-up's text and R3's: **`u u~ > e+ e- d d~` has one leading flow, not two**.
  The dump flags the other as subleading in all its 26 sectors, as `BornColour` does. So the
  file also tests that a subleading flow is left out.
- To the rustdoc of `points_are_those_of_the_reference`: it said that no banked point has a
  counterterm whose momentum fraction exceeds one. The three files have 71, and dropping
  the condition fails the test. Reworded.

## Mutations

| Mutation | Dump | Hermetic |
|---|---|---|
| only a partner's first flow | whole, matched point | shares |
| subleading flows taken for leading | partners, matched point | shares |
| equal shares for the leading flows | partners, matched point (with the new comparison) | **–** |
| shares normalised to all flows | partners, matched point | shares |
| half missing from the Born dipole's bound | dead zones, whole, written, matched point | bounds |
| power of `D` and `G` up by 10% | kernels, modulations, whole, matched point | survival, modulations, Drell–Yan |
| fraction above one not left out | matched point | – |
| both lines of a pair counted as one | **–** | hand-written flows (new) |
| no global-dipole bound | **–** | bounds |
| no 3 GeV cutoff | **–** | bounds |

## What remains untested against aMC@NLO, by quantity

| Quantity | Left |
|---|---|
| shower variables | nothing known; the sharp `1e-5` switches are not copied |
| kernels | final `q->gq`, which is never a sector; `ξ < 1e-6`, where MadGraph has zero |
| `Π`, `G` | nothing known for the default parameters; other parameters |
| `D`, range | the sharp range, the collider energy as the upper end, `shower_scale_factor` other than 1 |
| dead zone | the global dipole's bound, the cutoff, the `z` range: none decides at any point of the three files |
| partners | a pair joined by both lines in one flow, including MadGraph's odd index for it |
| shares | three or more leading flows |
| `B~` | nothing known for one or two flows; the shares of `B~` are those of `B` by construction on both sides |
| scales | Born failing the cuts, event that does not exist |
| matched point | the same two cases; virtuals with one or more jets; flavour copies and the partons of the densities |

The global-dipole bound, which the follow-up names, is **not** reached: 7 dead partners are
decided by the Born dipole alone, 155 by the S scale alone, none by the global one. A bank for
it needs a heavy recoiling system close to `√s`, that is a pair of partons with a small total
energy, off an outgoing emitter whose Born dipole is large.

## Gates

On `62b2976`; only this report changed after it. Built without debug information.

- `cargo fmt --all --check`: rc=0.
- `cargo clippy --workspace --all-targets -- -D warnings`: rc=0.
- `cargo test --workspace --no-fail-fast`: rc=0; 95 test binaries, 3130 passed, 0 failed,
  48 ignored.
- CI's hermetic job, `cargo test --locked --workspace --no-fail-fast` in a checkout without
  the submodule: rc=0, the same counts.
- `python3 scripts/kb.py lint`: 0 errors, 11 warnings, none in this file.
- `extended-validation` was not run: no amplitude, colour or sampling code changed.
