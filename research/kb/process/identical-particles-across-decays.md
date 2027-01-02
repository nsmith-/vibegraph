---
type: Design Decision
title: Keep every pairing of identical particles across decays
description: "Unlike MadGraph's single pairing with identical_decay_chain_factor, all pairings and their interference are kept. At cut_decays = F, where an identical particle sits in a decay in one pairing and in the core in another, each pairing exempts its own decay products through the pairing-weighted cut Σ_p w_p Θ_p |M|²; on g g > z u u~, z > u u~ σ reads +0.60% above MadGraph (−0.46% interference, +0.84% window union, zero from the exemption), a registered, attributed deviation."
status: stable
tags: [decay-chains, identical-particles, madgraph-deviation, sigma]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}, {by: "human:nsmith-", at: 2026-10-09}]
decided: 2026-09-26
decided_by: human:nsmith-
sources:
  - {id: n38-decisions, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L1144-L1201", title: "Note 38 §5, decision of 2026-09-26 and the MadGraph-only study"}
  - {id: n38-d2, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L599-L688", title: "Note 38 §4 D2, MadGraph census of identical decays"}
  - {id: n38-d3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L689-L801", title: "Note 38 §4 D3, σ against MadEvent and the window union"}
  - {id: pr18-review, resource: "https://github.com/nsmith-/vibegraph/pull/18#discussion_r4233116250", title: "User review on PR #18: MadGraph's single pairing is an approximation"}
  - {id: mg-identical-factor, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/core/helas_objects.py#L4581", title: "MadGraph helas_objects.py identical_decay_chain_factor"}
  - {id: hk1, resource: "../sprints/cms-gridpack-coverage/sessions/H-K1-report.md", title: "Sprint H H-K1 report, §5b: σ at cut_decays = F on g g > z j j, z > j j"}
  - {id: ic1, resource: "../sprints/v02-last-refusals/sessions/I-C1-report.md", title: "Sprint I I-C1 report: the window rule diverges through an exempt quark's beam-collinear limit"}
  - {id: hc2, resource: "../sprints/cms-gridpack-coverage/sessions/H-C2-report.md", title: "Sprint H H-C2 report: MadEvent's cut_decays exemption is IR-unsafe on an every-pairing |M|²"}
  - {id: jw1, resource: "../sprints/v021-fixes/sessions/J-W1-report.md", title: "Sprint J J-W1 report: the pairing-weighted cut, its probe and its σ attribution"}
  - {id: mg-rwgt-perm, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/interface/reweight_interface.py#L1585-L1591", title: "MadGraph reweight_interface.py calculate_matrix_element: every assignment of identical particles with different mothers, per-helicity reweighting switched off"}
  - {id: mg-rwgt-avg, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/interface/reweight_interface.py#L95", title: "MadGraph reweight_interface.py: identical_particle_in_prod_and_decay defaults to average"}
measured:
  - {pr: 12, landed_in: 1539abc, command: "cli_decay_chain.rs, ten seeds at --target-rel 2e-3, against MadEvent 3.7.1 (decay_chain_sigma_reference.json)"}
---

**Decision (user, 2026-09-26).** When a decay-chain card produces identical final-state
particles from different decays (`e+ e- > z z, z > e+ e-`), vibegraph keeps **every
pairing** of those particles with the resonances, with the interference between pairings
and the final state's own identical-particle factor. MadGraph does not. MadGraph's
single pairing is an **approximation** that changes a weight: the narrow-width treatment
of decay chains with the interference between pairings dropped. Under the
[defect policy](../validation/madgraph-defect-policy.md) it is a **registered deviation**
(outcome 3, listed in the [defect register](../validation/madgraph-defects.md)): this
crate keeps the more complete calculation, so the σ of such a card is not expected to
equal MadGraph's. [^n38-decisions] [^pr18-review] The parity goal it departs from is in
[release scope](../pipeline/release-scope.md).

## What each side computes

- **MadGraph** keeps each decay's products on the legs it put them on, one pairing, and
  divides by `identical_decay_chain_factor` (`helas_objects.py:4581`), which is 2 for
  `z z, z > e+ e-` [^mg-identical-factor]. The interference between pairings is dropped.
- **Here**, the stitched diagrams are closed under every permutation of identical
  final-state particles between blocks ([decay chains](decay-chains.md)), exactly as the
  diagrams of the undecayed final state are. For `z z, z > e+ e-` that is four diagrams
  where MadGraph has two, and the usual 2!·2! = 4 for the identical final state
  ([identical-particle factor](../phase-space/identical-particle-factor.md)). A stitched
  set is then exactly the full final state's diagrams in which each chain resonance is an
  s-channel line with its stated products.

**`cut_decays = F`.** It is the default in both programs (`banner.py:4306`,
`runcard.rs:1126`), and 10 of the 11 CMS decay-chain cards use it. MadEvent exempts
from the cuts every descendant of the lines configuration 1 forces (`check_decay`,
`setcuts.f:961–1004`): its single pairing's decay legs, which is what the card asks for
on its single-pairing \|M\|². Where every identical particle is a decay product in
every pairing (`e+ e- > z z, z > e+ e-`), or there is no identical particle across
decays, the legs exempt here are those that are decay products in every diagram
(`ForcedResonances::decay_products`), the set MadEvent exempts.

Where an identical particle sits in a decay in some pairing and in the core in another,
as in `g g > z u u~, z > u u~`, every pairing is kept coherently and each exempts its
own decay products through a **pairing-weighted cut** (sprint I, D3; built in sprint J,
the only behaviour, option A):

```text
Σ_p w_p Θ_p |M|²,   w_p = |M_p|² / Σ_q |M_q|²
```

`Θ_p` is pairing `p`'s filter, which exempts `p`'s decay products and cuts its core
legs, and `|M_p|²` is the squared amplitude over the diagrams that force `p`'s lines
(`cuts.rs` `Cuts::compile_with`, `pairing.rs`). The diagrams partition exactly into
pairings. The weights sum to one, so a point every filter accepts carries \|M\|² and
one none accepts carries zero; only a point some filters accept and others reject
evaluates the pairing amplitudes. On `g g > z u u~, z > u u~` that is a quarter of the
events, and the four pairing amplitudes together cost about half an \|M\|²
(18 µs against 33 µs per point).

Event by event the weighted integrand is `Σ_p Θ_p |M_p|² · |M|²/Σ_q |M_q|²`: MadGraph's
exemption, applied to each pairing on its own \|M_p\|², with the interference between
pairings shared out in proportion. So against MadGraph the exemption contributes
nothing; the difference is the interference and the window (below). It is a registered
deviation, recorded as an attributed difference, not a match.

**IR safety.** By Cauchy–Schwarz, \|M\|² ≤ N Σ_q \|M_q\|² for N pairings, so
w_p Θ_p \|M\|² ≤ N Θ_p \|M_p\|²: σ is finite wherever each pairing's own \|M_p\|²
is integrable over its own filter. That holds for two-body decays of a massive
resonance. Measured on the matrix element (`pairing.rs`,
`the_weighted_integrand_has_no_beam_collinear_pole`): with pair (0, 1) on the Z pole
and quark 0 at pT = ε along a beam, \|M\|²ε² is constant to 1e-4 between ε = 1e-3 and
1e-4 (the other pairings' `g → u ū` splitting, the divergence that ruled out every
exemption on the full \|M\|² [^ic1] [^hc2]), while the weighted integrand × ε² falls
as ε², in three configurations. The limit guards (`refuse_unregulated_limits`,
`refuse_ir_unsafe_exemption`) run per exemption, over the diagrams of the pairings that
exempt it. A multi-body decay with massless products, where a pairing's own decay is
collinear-singular among exempt legs (`e+ e- > z u u~, z > u u~ u u~`), is refused,
naming `cut_decays = T` as the regulator.

Exempting configuration 1's legs on this side's \|M\|² is not a fix: each is a
massless core quark of another kept pairing, whose collinear region then goes uncut,
and σ diverges logarithmically (the integrand grows as 1/pT² over three decades).
[^hc2] Neither is the kinematic window rule. [^ic1] MadGraph's single pairing with its
own exemption is site (d) of
[madgraph-compat-sites-unconditional](../backlog/feature/madgraph-compat-sites-unconditional.md),
not built.

The forced Breit–Wigner windows follow: a point passes when every forced line of *some*
pairing is inside its window. The union is symmetric under the permutation and independent
of the sampler, which a per-configuration reading like MadEvent's would not be.
[^n38-d3] Event records pick the pairing by restricting the configuration draw to those
whose forced lines are inside their windows ([resonance records](../events/resonance-records.md)).

## Expected size of the difference

A MadGraph-only study (`p p > z z, z > e+ e-` at 13 TeV, fixed μ = M_Z, `bwcutoff` 15)
showed that MadGraph's normalisation of its single pairing is right (the factor 2 is
exact) and that the whole difference is the dropped interference and the off-window
tail [^n38-decisions]:

- the identical chain is exactly half the e-μ chain: A/C = 0.499990 ± 0.000010;
- against the Z-only four-electron process restricted to "either pairing on its window",
  MadGraph's chain is 0.22% low; per event, +0.23% of that is the dropped pairing
  interference (⟨2 Re M_a M_b*⟩/|M|² = −0.00227 ± 0.00012) and −0.45% the other
  assignment's off-window tail;
- the double ratio (A/B)/(C/D) = 0.9975 ± 0.0015 matches the per-event prediction
  0.9978 ± 0.0001;
- the interference is O(1) only where both pairings sit within about Γ of the pole (about
  1e-3 of events), and about 0.08·Γ/M overall.

So the permuted treatment should read about **+0.2%** above MadGraph on such cards. The
measurement on `e+ e- > z z, z > e+ e-` (500 GeV) is **+2.5e-3 ± 0.8e-3**: MadEvent
4.7196e-4 ± 3.3e-7 pb, here 4.7313e-4 ± 1.9e-7 pb (ten seeds here; +2.6e-3 before the
relative sign of the two pairings was corrected in v0.2.1, which left it unchanged).
[^n38-d3] Per event, on 20000 events of this side (sprint J close-out), the interference
there is negligible (⟨Σ_q \|M_q\|²/\|M\|²⟩ = 0.99996) and the window union accounts for
+0.11%: MadGraph's rule read on these events predicts +0.11%, leaving **+0.14% ± 0.08%**
unattributed. Unlike the `p p` study's +0.2%, it is not the interference.

## How it is gated

- σ is **gated** only on cards without identical particles across decays. Cards with that
  overlap are compared with MadGraph **informationally**, the expected difference being the
  pairing interference and the window union.
- At `cut_decays = F`, cards on which identical particles sit both in a decay and in the
  core (`g g > z j j, z > j j`) are an attributed difference, not a match. On
  `g g > z u u~, z > u u~` (13 TeV, `ptj 20`, `etaj 5`, `drjj 0.4`, fixed scales
  91.188, lhaid 247000; five seeds a side, unweighted means; sprint J, J-W1):
  vibegraph 7.249 ± 0.009 pb against MadGraph 7.206 ± 0.013 pb at `cut_decays = F`,
  **+0.60 % ± 0.22 %**, and 5.293 ± 0.007 against 5.288 ± 0.009 at `cut_decays = T`,
  **+0.10 %**. Per event, on 20000 vibegraph events, the `F` difference is the
  interference between pairings (⟨Σ_q \|M_q\|²/\|M\|²⟩ = 1.0046, **−0.46 %**: the
  pairings interfere destructively, as Fermi statistics requires) and the window union
  against MadGraph's own pairing's window (**+0.84 %**); the exemption contributes zero
  by construction. MadGraph's rule read on vibegraph's events (`Σ_p Θ_p W_p |M_p|²` over
  the integrand) predicts its σ to +0.20 % (0.9 combined standard errors) at `F` and
  −0.03 % at `T` (−0.51 % interference, +0.64 % window). On the whole
  `g g > z j j, z > j j` card (same settings): vibegraph 150.16 ± 0.17 pb against
  MadGraph 150.09 ± 0.23 pb, **+0.05 %**, all of it in the four same-flavour
  subprocesses (a quarter of the events): −0.14 % interference and +0.19 % window per
  event, and the per-event reading predicts MadGraph to −0.01 %. These are the numbers
  after v0.2.1's relative-sign fix; with the sign it replaced, the interference read
  +0.78 % and σ +1.72 % (sprint J, J-W1).
  Where every identical particle is a decay product (`e+ e- > z z, z > e+ e-`) both
  sides exempt the same legs. No banked σ row has the core-and-decay overlap. [^hk1]
- The structural census matches MadGraph's per-matrix-element diagram counts by counting
  only the stitched diagrams whose forced lines lead to MadGraph's blocks
  ([decay chains](decay-chains.md), oracle 3). [^n38-d2]
- On MadEvent's side, `NSYM = 1` and one pairing appear in its event records for identical
  decays (the two Z over legs (3,4) and (5,6)). Naming a parent Z per electron is
  bookkeeping that nothing physical could observe, not a different sample.
- The run card's `identical_decay_pairing = single` selects MadGraph's single pairing,
  its factor, its window and its configuration-1 exemption together
  ([below](#madgraphs-single-pairing-on-request)); the default stays every pairing.

## MadGraph's single pairing on request

The run card's `identical_decay_pairing` (vibegraph's own key: MadGraph has none, its
single pairing being fixed) takes `all`, the default above, or `single`
(`diagrams/decay_pairing.rs`). The user decided on 2026-12-11 that the option lives in
the run card, that every pairing stays the default as the more complete physics, and
that the grid artifact records the mode and never mixes them.

- **The pairing.** MadGraph puts each decay's products on the legs that replaced its
  particle in the final state (`Process.get_legs_with_decays`, `base_objects.py:3667`)
  and glues every core diagram to every combination of decay diagrams there, never
  moving a particle between blocks (`HelasMatrixElement.insert_decay_chains`). Stitching
  here builds exactly that layout before it closes the set under permutations
  ([decay chains](decay-chains.md), steps 2–3 and 5). Every stitched decay records the
  legs MadGraph puts its products on (`DecayOrigin::layout`, enumeration version 5), and
  `single` keeps the diagrams whose forced lines carry those legs, up to an exchange of
  whole decays of the same particle: one graph reached from the t- and u-channel cores
  of `e+ e- > z z` trades the two Z between blocks and is still MadGraph's. A Z and a
  Higgs trading blocks (`e+ e- > z h, z > b b~, h > b b~`) is not.
- **The factor.** The full final state's `1/Π_s n_s!` is replaced by
  `1 / identical_decay_chain_factor` (`helas_objects.py:4581–4664`): at a node with
  decays, the factorial of each particle's count among its own legs, by particle and
  not polarization; times the factorial of each group of equal decays
  (`check_equal_decay_processes`, `helas_objects.py:5137`); times each decay's own
  factor. It is 2 for `e+ e- > z z, z > e+ e-` and 1 for `g g > z u u~, z > u u~`,
  where the full final state's is 4 for both. It is counted per flavour-group member,
  on the member's own decays. MadGraph's branch dividing identical decays by their
  parents' polarizations (L4635–4648) is never reached: a polarized decaying particle
  is refused at the card check (`Unsupported::DecayedPolarization`).
- **The window and the exemption** follow from the one pairing with no code of their
  own: its forced lines are MadEvent's configuration-1 lines, so `cut_decays = F`
  exempts their products (`check_decay`, `setcuts.f:961`) through the ordinary filter,
  not the pairing-weighted one, and the window union over pairings is that pairing's
  window. The limit guards run on the one pairing's diagrams; on
  `g g > z u u~, z > u u~` the core quarks are cut and the exemption is IR-safe, as it
  is on MadGraph's own single-pairing \|M\|².
- **Interactions.** With one pairing no set is pairing-weighted, so a `$` veto acts on
  the one amplitude, as in MadGraph; in `all` each pairing's weight is formed from its
  [vetoed amplitude](s-channel-restrictions.md). A reweight's pairing share is 1 on every event, so its ratio is the plain
  \|M\|² ratio; and the per-event-helicity audit accepts an event listing identical
  particles under different mothers in a single-pairing subprocess, since its
  amplitude is built on the one assignment the record gives: the ratio read in it is
  MadGraph 2.9's. `all` keeps that refusal.
- **The artifact.** The resolved run card the integration artifact records holds the
  key, and the sets it records are the selected ones. Reading an artifact re-derives
  the factor from its card and refuses a `single` card whose sets hold other pairings.
  A diagram artifact always holds every pairing; `integrate` selects after reading it.
  `generate` replays the integration artifact's own card, so no path mixes the modes.

**Measured.**
- Per point, against MadGraph 3.7.1's standalone `SMATRIX` (\|M\|² over `IDEN`) on
  `e+ e- > z z, z > e+ e-` (IDEN 8), `g g > z u u~, z > u u~` (IDEN 256) and the
  no-overlap control `e+ e- > z z, z > e+ e-, z > mu+ mu-`, on and off the poles and on
  pairings MadGraph does not generate: worst relative difference 4.2e-14
  (`decay_chain_amplitudes.rs`). Every-pairing mode misses by up to 2.6e4 at the
  points where a pairing MadGraph lacks resonates, and matches the control.
- Structurally, on the 33-card census: all 845 subprocesses keep exactly MadGraph's
  diagram count, all on its blocks, and carry its `identical_particle_factor`
  (`decay_chain_census.rs`).
- σ against MadEvent, ten seeds a side here at `--target-rel 2e-3`, unweighted means
  (`cli_decay_chain.rs`, release-debug build of the change; MadEvent's banked seeds):

  | row | MadEvent | `single` | `single`/MG − 1 | `all` | `all`/MG − 1 |
  |---|---|---|---|---|---|
  | `g g > z u u~, z > u u~`, `cut_decays = F` | 7.2060 ± 0.0134 pb | 7.2066 ± 0.0049 | +0.01 % ± 0.20 % | 7.2420 ± 0.0047 | +0.50 % |
  | the same, `cut_decays = T` | 5.2876 ± 0.0093 pb | 5.2771 ± 0.0040 | −0.20 % ± 0.19 % | 5.2883 ± 0.0033 | +0.01 % |
  | `e+ e- > z z, z > e+ e-` | 4.7196e-4 ± 3.3e-7 pb | 4.7244e-4 ± 2.0e-7 | +0.10 % ± 0.08 % | 4.7301e-4 ± 2.0e-7 | +0.22 % |

  The single-mode χ²/dof across seeds is 0.94, 1.16 and 0.33, the worst seed pull 2.74.
  On `e+ e- > z z, z > e+ e-` single mode reads exactly half the no-overlap
  `e+ e- > z z, z > e+ e-, z > mu+ mu-` on the same seeds (4.724378e-4 × 2 =
  9.448756e-4 against 9.448755e-4), as MadGraph's own two rows do (4.71958e-4 × 2 =
  9.43916e-4 against 9.43918e-4): its +0.10 % is the no-overlap row's own +0.10 %
  ± 0.08 %, not a pairing effect. The `g g > z u u~` rows' MadEvent seeds are banked
  from sprint J's J-W1 (iseed 1–5, `hard_survey 2`). On every row without identical
  particles across its decays single mode leaves the diagram sets' digest unchanged.
- The two modes' σ difference, `single`/`all` − 1, from these independent seeds:
  −0.49 % ± 0.09 % on `g g > z u u~, z > u u~` at `F`, −0.21 % ± 0.10 % at `T`, and
  −0.12 % ± 0.06 % on `e+ e- > z z, z > e+ e-`.
- On a CMS card, TT01j2lBSMRef (MadGraph 2.9.18 gridpack, `p p > t t~` with both
  tops decayed to leptons, plus `@1` one jet, SMEFTsim; vg-validator on ad74a3c0,
  2026-12-24): only the `@1` subprocesses with a b jet beside the decay's b change,
  2 of the 14 flavour groups (`g b > … b b`, `g b~ > … b~ b~`, 134 → 67 diagrams
  each). On a card restricted to those subprocesses (`{g,b} {g,b} > t t~ b` and its
  conjugate with the card's decays, `@1`; five seeds a mode at `--target-rel 0.005`),
  `single`/`all` − 1 = −0.12 % ± 0.44 % (0.58693 ± 0.00178 against 0.58763 ± 0.00190
  pb). The piece is 0.36 % of the full card's σ, so the full card moves by
  −4e-6 ± 1.6e-5: zero, bounded at about 3e-5. The estimate beforehand, about 1e-4,
  carried over `g g > z u u~`'s per-cent difference, where the core quark pair sits
  close in phase space to the decay pair. The likely reason it is smaller here, argued
  and not measured: a pairing other than MadGraph's needs the core b to rebuild a top
  within its narrow window (Γ_t ≈ 1.5 GeV) with the decay's lepton and neutrino, which
  little of the phase space does, so neither the interference nor the window union
  reaches this precision.

## Reweighting

At `cut_decays = F` with the pairing-weighted cut, an event's weight is
`|M|² · F` with `F = Σ_p Θ_p |M_p|² / Σ_q |M_q|²`, and `F` moves with the
parameters a reweight card changes. Each hypothesis's ratio is that of the whole
weight, `[|M(θ′)|² / |M(θ)|²] · [F(θ′) / F(θ)]` (`ReweightPlan::with_cut_filters`).
The masks `Θ_p` are the event's own, so only an event whose pairings' filters
disagree evaluates the pairing amplitudes. A subprocess with one pairing has
`F = 1` on every event it writes and is reweighted as any other. With several,
an exact hypothesis reads the pairing amplitudes at its own point, and a
polynomial group reads each pairing's node Gram over the group's nodes. A
pairing's diagrams are a subset of the subprocess's, so its amplitude is a
polynomial in the same monomials.
A hypothesis that gives a pairing an amplitude the card's parameters leave at
zero is refused: the card's events carry none of that pairing's share.

- **Per event**, on `g g > z u u~, z > u u~` events whose filters disagree,
  `r · W(θ) = W(θ′)` holds to 1e-10 with both weights evaluated afresh, for
  hypotheses moving the shares by several per cent
  (`the_ratio_is_the_ratio_of_the_whole_weight`). The same holds on the polynomial
  path, with SMEFTsim's `cHj1` and `cHu` moving the production coupling and the
  decay held at `NP=0` (`the_polynomial_path_takes_the_ratio_of_the_whole_weight`).
  Under the per-event-helicity
  ratio the helicity-summed share keeps the weight unbiased:
  `Σ_λ |M_λ(θ)|² r_λ F(θ) = |M(θ′)|² F(θ′)` at every point
  (`the_per_event_helicity_ratio_averages_to_the_whole_weight`). A run never
  writes that ratio here, though. Every such event lists identical particles
  under different mothers, which refuses it, as for any such card.
- **σ** (fixed-energy gluon beams at 500 GeV, `ptj 20`, `etaj 5`, `drjj 0.4`,
  fixed scale 91.188; 20 seeds a side, 20000 events per seed, unweighted means):
  - Reweighting `WZ` from 2.441 to 10 GeV gives 11.280 ± 0.018 fb, against
    11.280 ± 0.004 fb integrated directly at `WZ = 10`. That is 1.0000 ± 0.0016
    of direct, and the per-seed χ²/dof is 0.52.
  - The quoted errors are conservative: seed scatter over quoted error is 0.90
    reweighted and 0.73 direct.
  - The `|M|²` ratio alone, on the same events, reads +1.52 % (pull +8.9).
  - The direct run holds the card's absolute window. Its `bwcutoff` is
    15 × 2.441/10, since a reweight cannot move the window the events were drawn
    in. At `bwcutoff = 15`, `WZ = 4` reads 0.72 % low (pull −7.2), all of it the
    window's growth.
- **MadGraph** reweights the same card differently, and its versions differ from
  each other. Both regenerate their single-pairing matrix element.
  - **MadGraph 3** (3.7.1, read from its source) handles identical particles with
    different mothers in the event record by evaluating every assignment of
    their momenta to the legs and switching per-helicity reweighting off.
    [^mg-rwgt-perm] Under the default `identical_particle_in_prod_and_decay =
    average` [^mg-rwgt-avg] it averages the assignments, at both the card's point
    and the hypothesis. Its ratio is therefore `Σ_p |M_p(θ′)|² / Σ_p |M_p(θ)|²`,
    with neither the interference between pairings nor any cut. Per event, ours
    differs from it by the interference factor `R(θ′)/R(θ)`
    (`R = |M|² / Σ_q |M_q|²`) and, on events whose filters disagree, by the cut.
  - **MadGraph 2.9** (2.9.18, which CMS's TT01j2lBSMRef gridpack ran) has none of
    that. Its `reweight_interface.py` and `lhe_parser.py` have no
    `get_all_momenta`, no flip-off and no `identical_particle_in_prod_and_decay`.
    It evaluates the single pairing in the assignment the record gives, per
    helicity unless `change helicity False`.
  - On CMS's card such events are rare. Of 2000 vibegraph events of
    TT01j2lBSMRef, 4 (0.2%) list a b both from the core and from a top decay
    (`b g > t t~ b`); vg-validator's check, sprint O P4. MadGraph 2.9.18's reweight
    of those events logged no ordering warning.
  - **A single-pairing sample** (`identical_decay_pairing = single`) is reweighted as
    MadGraph 2.9 reweights its own: the single pairing in the assignment the record
    gives, per helicity where asked, and the audit accepts such events
    ([above](#madgraphs-single-pairing-on-request)).

The study's side findings bear on any comparison at this precision: MadEvent's quoted σ
errors are unreliable at 0.1% (χ²/dof across seeds of 3–14, even for full-process runs),
and a few `dummy_cuts` window violations appeared in MadEvent events (27 in 500k,
unexplained; see the
[backlog item](../backlog/validation/madevent-dummy-cuts-window-leakage.md)).

[^n38-decisions]: Note 38 §5, 2026-09-26 (user): the decision and the MadGraph-only study (scripts kept outside the repository).
[^n38-d2]: Note 38 §4, decay-chain enumeration by stitching: MadGraph does not permute between decays; the census comparison.
[^n38-d3]: Note 38 §4, decay-chain phase space and σ: the window union over pairings and the informational σ row.
[^pr18-review]: User review on PR #18, 2026-10-09: the single pairing is at least an approximation, handled as a registered deviation.
[^mg-identical-factor]: `madgraph/core/helas_objects.py` `identical_decay_chain_factor`, L4581.
[^hk1]: Sprint H session H-K1 report, §5b: `sprints/cms-gridpack-coverage/sessions/H-K1-report.md`.
[^hc2]: Sprint H session H-C2 report, §2–§3: `sprints/cms-gridpack-coverage/sessions/H-C2-report.md`.
[^ic1]: Sprint I, I-C1 report §2 (the matrix-element probe).
[^mg-rwgt-perm]: `madgraph/interface/reweight_interface.py` `calculate_matrix_element`, L1585-L1591, and `lhe_parser.py` `get_all_momenta`.
[^mg-rwgt-avg]: `madgraph/interface/reweight_interface.py`, L95.
