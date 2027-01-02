---
type: Caveat
title: MadGraph defects found by this project
description: "Register of MadGraph defects met while validating: where each sits, whether it changes a weight on a card we support, how vibegraph handles it, and its upstream status."
status: draft
tags: [madgraph, defects, reference, upstream-report]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-10}, {by: claude-code/claude-opus-5-5, at: 2026-10-16}]
sources:
  - {id: n07-tables, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L43-L227", title: "Note 07, weaknesses and bug tables (rows marked found here)"}
  - {id: n07-aqcdup, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L367-L415", title: "Note 07, AQCDUP truncated pi and rambo.py"}
  - {id: n07-p1d, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L439-L538", title: "Note 07, ALOHA P1D flipped-fermion veto, with upstream draft"}
  - {id: n22-close, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/22-dynamical-scales-plan.md#L339-L357", title: "Note 22 close-out headline"}
  - {id: n27-b1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/27-v3-backlog-plan.md#L44-L211", title: "Note 27 B1, the h to tau tau pole bin and get_channel_cut"}
  - {id: n29-d, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/29-v01-validation-sprint-plan.md#L3324-L3770", title: "Note 29 chain D measurements"}
  - {id: n35-e1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/35-ufo-lorentz-sprint-plan.md#L334-L431", title: "Note 35 E1 (GC_303 literal rounding)"}
  - {id: n36-b5, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/36-banked-open-ends-plan.md#L413-L457", title: "Note 36 B5, the coupling oracle"}
  - {id: n36-b3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/36-banked-open-ends-plan.md#L567-L650", title: "Note 36 B3 (genps.f uninitialised t)"}
  - {id: n36-b8, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/36-banked-open-ends-plan.md#L709-L749", title: "Note 36 7.1 B8 (injected aS)"}
  - {id: n38-s3, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L802-L881", title: "Note 38 S3, $ as the pointwise integrand"}
  - {id: n38-z1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L1332-L1429", title: "Note 38 8.1 Z1 (patched $ t t~ reference)"}
  - {id: n41-15, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L191-L205", title: "Note 41 1.5, MadGraph defects met on the way"}
  - {id: n41-mlm, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1014-L1414", title: "Note 41 M3, D2 and R1"}
  - {id: n41-z, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L2916-L3489", title: "Note 41 Z close-out"}
  - {id: rw-results, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/reweight-vs-madgraph-results.md#L32-L49", title: "Reweighting against MadGraph, what is measured"}
  - {id: mg-unwgt, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/unwgt.f#L752-L761", title: "MadGraph unwgt.f, SCALUP and the truncated pi"}
  - {id: mg-aloha, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/aloha/create_aloha.py#L527-L530", title: "MadGraph create_aloha.py, the 1D numerator (flip at L262-L263)"}
  - {id: mg-export, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/iolibs/export_v4.py#L7076", title: "MadGraph export_v4.py, aS injection"}
  - {id: mg-genps, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/genps.f#L1878-L1960", title: "MadGraph genps.f, get_channel_cut"}
  - {id: mg-286feb8, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/286feb8e606a4e55951f6ea10ea0e3d145213b13", title: "mg5amcnlo commit 286feb8e, change sde_strategy2 to avoid negative weights"}
  - {id: l1, resource: "../sprints/v06-backlog-sweep/sessions/L1-report.md", title: "L1 report, sprint P: the channel weight exchanged in 2.9.18 and 3.7.1"}
  - {id: mg-rambo, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/various/rambo.py#L218", title: "MadGraph rambo.py overflow check"}
  - {id: mg-dsample-cuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/Source/dsample.f#L181-L222", title: "MadGraph dsample.f, passcuts once per point before select_grouping"}
  - {id: mg-dsig-mirror, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/iolibs/template_files/super_auto_dsig_group_v4.inc#L815-L835", title: "MadGraph super_auto_dsig_group_v4.inc, the mirror's CM_RAP flip and the commented-out PASSCUTS"}
  - {id: mg381-cuts-orient, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/cuts.f#L24-L98", title: "3.8.1 cuts.f, PASSCUTS with CUTS_ORIENT per beam orientation"}
---
# MadGraph defects found by this project

Defects in MadGraph5_aMC@NLO that this project met first-hand while validating.
MadGraph's own release-note bug history is in
[the code-quality review](../references/codebases/madgraph5-code-quality-review.md).
Treatment follows [the defect policy](madgraph-defect-policy.md): a defect that
changes a weight on a card we support is reproduced bug-for-bug with a comment
naming it, or refused, or (by user decision, measured and named in the
affected rows' manifest notes) kept as a registered deviation; it is never
silently "fixed". Lines are at the pinned tree
`b7687064` (3.7.1) unless stated.

**Upstream status.** On 2026-10-19 six reports were filed as
mg5amcnlo/mg5amcnlo
[#453](https://github.com/mg5amcnlo/mg5amcnlo/issues/453) to
[#458](https://github.com/mg5amcnlo/mg5amcnlo/issues/458):
- H1;
- `reweight.f:1138`;
- `cuts.f` `NMASSLESS`;
- `rewgt`;
- Rivet `setWeightName`;
- `setxqcuts`.

The index, [madgraph-upstream-report-drafts](madgraph-upstream-report-drafts.md),
maps each report to its issue and records upstream's response. By 2026-10-25
five were fixed on the 3.5.18 and 3.8.2 development branches. #456 (`rewgt`)
was closed as an unsupported setup: a massless quark outside the jet
definition is now refused, as
[mlm-massless-non-jet-quark-accepted](../backlog/feature/mlm-massless-non-jet-quark-accepted.md)
proposes here. No fix is released yet, and the pinned 3.7.1 reference carries
every one of them. The unreachable `addmothers` report was not
filed. The ALOHA `P1D` defect is fixed upstream (PR #428). The `AQCDUP` and
`rambo.py` reports are drafted in the same form. The user has not filed them,
since their priority is too low for now. The remaining unfiled candidate is
the default-survey bias
([madgraph-defect-reports-unfiled](../backlog/validation/madgraph-defect-reports-unfiled.md)).

Every entry is a **failure** (MadGraph's code does not do what it intends)
except those marked as an **approximation** (a deliberate choice this project
improves on at no significant cost); the
[defect policy](madgraph-defect-policy.md#two-kinds-of-defect) says how each
kind is treated.

| defect | where | changes a compared weight? | handling |
|---|---|---|---|
| `AQCDUP`/`AQEDUP` with π truncated to 8 digits | `unwgt.f:760-761` | the record field, +1.7e-8 | truncation reproduced before comparing |
| `$` never vetoes a flipped-slot fermion propagator | `create_aloha.py:262-263, 527-530`; fixed in 3.8.1 | σ of `$ t t~` 37% high | reference from patched ALOHA |
| grouped first `setclscales` on the unpermuted point (H1) | `super_auto_dsig_group_v4.inc:842`, `update_scale_coupling(pp, wgt)` | process-dependent; at `ickkw = 0` the event record too, as there is no second call (`SCALUP` of 323 of 10 000 `uux_to_ccx_emmm_qcd0` events) | registered deviation, [own concept](madgraph-permuted-first-call.md) |
| `checkbw` clears the on-shell flag `isbw` only for the current configuration's own propagators, and `isbw` is a common block, so a pair flagged under one configuration is clustered as a resonance in later events of others | `cluster.f:414-431`, the clear at `:421` | can, through `αs(μR)` or a PDF's `μF`; of the dumped rows only the two 2 → 6 ones carry stale flags, and neither's σ reads the scale. `SCALUP` of 86 of 10 000 `uux_to_ccx_emmm_qcd0` events | proposed registered deviation, for the owner to confirm ([policy table](madgraph-defect-policy.md#the-cases-on-record)); measured in [cluster-scale channel dependence](../scales-pdf/cluster-scale-channel-dependence.md#stale-isbw-across-events); drafted, not reported upstream |
| `addmothers` writes a diquark between two `ε` vertices (`b > u~ d3~, d3~ > u d`) with a colour line of its own while the event's legs run a line from the quark beside it straight to one of its daughters | `addmothers.f`, `fix_s_color_indices` and `fix_tchannel_color` | record only; Pythia 8.312 reads 0 of 300 such events at hadron level, and 0 of 300 with both sides of a pair decaying so (300 of 300 without the inner lines). In the latter, where the beams share a line (1 of 2000 events), an external leg also gets a label that closes on nothing, unlike in `leshouche.inc` | registered deviation (sprint decision P21): that status-2 line is left out, on each side, the others kept and the event counted in a warning ([resonance records](../events/resonance-records.md#where-the-record-departs-from-madevents)); not reported upstream |
| `addmothers` gives two diquarks made by gluons (`g g > d3 d3~`, each decaying at an `ε` vertex) the gluons' own line labels, so that a label has more than two ends | `addmothers.f`, `fix_tchannel_color` | record only; Pythia 8.312 fails on 116 of 150 events where the gluon line is open and 65 of 150 where it is closed | registered deviation: the pair shares one new line ([same section](../events/resonance-records.md#where-the-record-departs-from-madevents)); not reported upstream |
| `aS` injected into a model with none, inconsistent with `G` | `export_v4.py:7076` | `AQCDUP` on six toy rows | measured, not enforced |
| **approximation**: UFO literal printed at seven digits in Fortran | Fortran model writer | `GC_303` by 1.2e-8, `GC_299` by 2.8e-8 | registered deviation: Python `model_reader` is the arbiter, and the graphs carrying them are exempted by name |
| `t` read unassigned in `get_channel_cut` at `sde_strat = 1`, `tmin_for_channel ≠ -1` | `genps.f:1878-1960`, read at `:1937-1938` | unreachable here | such a card refused (run-card parser, `hadronic::configurations_weighted_by_amp2`) |
| `get_channel_cut` dimensionally wrong at `sde_strategy = 2` (fixed in 3.5.17 and 3.6.2) | `genps.f` of 2.9.10–2.9.27, 3.4.1–3.5.16, 3.6.0 and 3.6.1 | yes, at narrow poles, and where `√M` of a massive s-channel line is inside the cuts: 2–5 % low on average on two low-mass Drell–Yan cards, up to 11 % on one seed | references come from 3.7.1; a σ from an exposed gridpack is not a reference |
| 3.5.7 applied a PDF set's `αs(M_Z)` at `lpp = 0` | 3.5.7 parameter card | partonic σ by `0.920ⁿ` | cuts across it not comparable |
| six MLM-path defects | note 41 §1.5 | at most one, refused | table below |
| reweight module keeps one hypothesis per card | `reweight_interface.py` | the reweight oracle | one hypothesis per work area |
| `rambo.py` overflow warning never fires | `rambo.py:218` | no | none needed |
| VEGAS iterations combined with weight mean²/variance | `dsample.f:1995-1997` | σ low by 0.1–0.2 % on a fixed-beam 2 → 4, shrinking with budget | measured, [own concept](madevent-iteration-weighting-bias.md); references are read with it in mind, never reproduced |
| **approximation**: identical particles across decays, one pairing kept and the interference between pairings dropped | `helas_objects.py:4581` `identical_decay_chain_factor` | σ by about −0.2 % (+0.26 % ± 0.08 % here on `e+ e- > z z, z > e+ e-`) | registered deviation, [own concept](../process/identical-particles-across-decays.md); MadGraph's pairing is selectable with the run card's `identical_decay_pairing = single` |
| **approximation (vibegraph's cut)**: `cut_decays = F` with an identical particle both in a decay and in the core. `cut_decays = F` is the default in both programs (`banner.py:4306`, `runcard.rs:1126`; 10 of the 11 CMS decay-chain cards use it). MadGraph keeps one pairing and exempts configuration 1's decay products on its single-pairing \|M\|². vibegraph keeps every pairing coherently and applies the pairing-weighted cut Σ_p w_p Θ_p \|M\|², w_p = \|M_p\|²/Σ_q \|M_q\|², with Θ_p exempting pairing p's decay products: per event, MadGraph's exemption on each pairing's own \|M_p\|² with the interference shared out | vibegraph `Cuts::compile_with`, `pairing.rs`; MadGraph `check_decay`, `setcuts.f:961–1004`, called at `setcuts.f:192–193` | yes: σ +0.60 % on `g g > z u u~, z > u u~` (vibegraph 7.249 ± 0.009 pb, MadGraph 7.206 ± 0.013 pb, five seeds a side), the sum of −0.46 % from the interference between pairings and +0.84 % from vibegraph's window union against MadGraph's own pairing's window; the exemption contributes zero by construction; +0.10 % at `cut_decays = T` (5.293 against 5.288). MadGraph's rule read per event on vibegraph's events predicts its σ to +0.20 % (`F`) and −0.03 % (`T`). On the whole `g g > z j j, z > j j` card: +0.05 % (150.16 ± 0.17 against 150.09 ± 0.23 pb), −0.14 % interference and +0.19 % window, predicted per event to −0.01 %. | **registered deviation, an attributed difference (sprint J, J-W1; the user's option A, 2026-11-11)**: the weighted cut is the default behaviour; MadGraph's single pairing, with its configuration-1 exemption, is selected by the run card's `identical_decay_pairing = single` ([own concept](../process/identical-particles-across-decays.md#madgraphs-single-pairing-on-request)). Until v0.2.1 every leg that was not a decay product in every pairing was cut (−26 % on the card above; sprint H D5, sprint I D2). No exemption on the full every-pairing \|M\|² is IR-safe (H-C2, I-C1); the weighted one is, by \|M\|² ≤ N Σ_q \|M_q\|², and the limit guards run per exemption, so a pairing whose own decay is collinear-singular among exempt legs is refused. [own concept](../process/identical-particles-across-decays.md#what-each-side-computes) |
| **approximation**: small-width treatment, a width below `M·1e-6` floored at `fk_W` in the matrix element with the Breit–Wigner Jacobian scaled by `fk_W/Γ` | `transpole.f:44-47`; `export_v4.py:4816-4820` | none on a decay chain's σ, both sides measuring the window in the width they propagate (`ttx_wb_narrow`), +3.2e-4 ± 1.3e-4 on `p p > h z` (bound 1.2e-3); the lineshape is the floored width's | registered deviation (user, 2026-11-04), [own concept](../process/madevent-small-width-treatment.md) |
| written fixed-beam frame decided by one ulp: the lab boost is computed, then `numerical_accuracy` (`pb(0,i).gt.ebeam(i)`) falls back to an identity boost when a boosted beam energy rounds one ulp over (250.00000000000006 > 250 on the banked `p3r3` toy rows) | `unwgt.f:633-717` | no: vibegraph writes the CM frame, as MadGraph does at every pair measured | candidate. MadGraph 3.7.1 runs at masses 50/80 and 30/90 (ebeam 250/250, 1000 events each, 2026-10-22) also wrote the CM frame with Σpz = 0 on every event, as did the banked 60/70 rows. That makes a lab record at another pair unlikely, but the fallback reading is unconfirmed. `tests/fixed_beam_frame.rs` pins vibegraph to the measured records. Not reported upstream |
| mirrored beam ordering cut on the configuration MadEvent sampled, not the one it writes: grouped MadEvent runs `passcuts` once per point at the sampled `cm_rap`, before `select_grouping` picks `IMIRROR`, and the mirror flips `CM_RAP` only afterwards; at `ebeam1 ≠ ebeam2` the mirrored ordering's lab-rapidity window sits `ln(E₁/E₂)` off | `dsample.f:181`, `:222`; `super_auto_dsig_group_v4.inc:815-829`, its `PASSCUTS` at `:835` commented out; 3.5.17 cuts the mirrored momenta at `−CM_RAP` (`:467`, `:472`), the same window; 3.8.1 cuts each orientation in its own frame (`cuts.f` `CUTS_ORIENT`) | yes, at unequal beams with a rapidity-type cut: σ of `pp_to_ll_beams_6500_4000` +5.26 % here against MadGraph (754.96 ± 0.35 against 717.25 ± 0.145 pb); none at equal beams | **registered deviation (user, 2026-10-22)**: this crate cuts each ordering on its own lab frame; the σ gate emulates MadEvent test-side and reports this crate's own σ, and the samples cell reports the columns it can move; see below |
| `pt_min_pdg` light-code refusal never fires: the keys are strings, the guard compares them with integers, so `{21: 50}` or `{22: 50}` is accepted and MadEvent replaces those legs' class cuts | `banner.py:4722` | yes, on a card listing a light code | refused (`CutError::PdgCutRefused`), the guard's intent; found by sprint H session H-C1 (report `sprints/cms-gridpack-coverage/sessions/H-C1-report.md`); not reported upstream |
| `smin` term of the per-PDG cuts reads `idup(i, …)` with the `pdg_cut` list index `i` where the leg index is meant, and `pdg_cut`'s order is a Python set's, so it depends on the hash seed | `setcuts.f:681–683`, the scale of the τ map at `myamp.f:569–582` | not the cross section MadEvent integrates, since that scale removes no phase space, but the estimate of a run of ordinary length: the interval between the cuts' bound and `smin` is drawn with a probability of about `smin/s`. At three or more listed codes, σ −0.67 % ± 0.18 % on `u u~ > a g g g` at 13 TeV with `{22: 100, 24: 0, 25: 0}` in one order and no event of 40 000 below `smin`; md5-identical events in the other. Single-code cards (the CMS `{1023: 100}`) are unaffected | **registered deviation** ([P23](../sprints/v06-backlog-sweep/decisions/P23-two-smin-rows-compare-with-madevent-capped.md)): the cards run. On `p p > h b b~` at 500 GeV (`hbb_pdg_three`) MadEvent's five seeds scatter by more than their errors and average 1.2 % below this crate; with `smin` held below the cuts' bound the same seeds agree with it, and the row compares with those. A MadEvent reference at LHC energies has to be read with this in mind. The H-C1 report has the measurement and a 3-line patch; not reported upstream |
| `isoEM = T`: the partial sum out to each charged lepton or other photon is compared with the isolation limit of the entry before it, and the first entry is the photon itself, at distance 0 where the limit is 0; so any charged lepton or second photon inside `R0gamma` rejects the event, however soft. The sum over jet-class partons is right | `cuts.f:1203-1207` | yes, on a process with a photon and a charged lepton, or with two photons, at `xn ≠ 0`: σ of `u u~ > a e+ e-` at 500 GeV is 1.1 % low (`ptgmin = 20`, the other isolation entries at their defaults); none with one photon and no charged lepton | **reproduced** ([P3](../sprints/v06-backlog-sweep/decisions/P3-reproduce-isoem-nearest-neighbour-rule.md)) in one function, `cuts::isolation::Isolation::electromagnetic_ok`; every decision of the `iso` family in `cut_decisions_reference.json` agrees. Present in 3.8.2 and 3.5.18 (ran); [drafted](../../upstream/madgraph-isoem-nearest-neighbour/README.md), not filed |
| MadEvent under-samples large √ŝ on light-quark QCD 2 → 3 even at `hard_survey = 2`: `u d > d g u` reads −0.37 % at 1×, 4× and 10× events, flat with budget (−0.21 % after equal-weight recombination); −0.44 % against a τ-fold oracle on the boost-invariant `etaj = -1` card, the deficit all above √ŝ ≈ 1.5 TeV (−10 % ± 3 % in 3–13 TeV) while its fixed-energy σ̂ is right | MadEvent's (x₁, x₂) sampling; not localised per channel | yes, σ references on light-quark multi-jet cards, by −0.2 % to −0.45 % | measured, not reproduced: found by sprint H session H-Q1 (`sprints/cms-gridpack-coverage/sessions/H-Q1-report.md`), where vibegraph agrees with the fold to −0.088 % ± 0.037 % and its PDF, \|M\|², flux and cuts agree with MadEvent's own routines per point; references on such cards are read with it in mind; not reported upstream |
| MadGraph cannot read back its own `proc_card_mg5.dat` when a process line was wrapped: the history writer breaks long lines with a trailing `\` mid-token, and the reader drops the leading space of the continuation, so `(t~\` + ` > b~ w-` reads as `t~>` and the line fails with `No particle t~> in model`; every later line is then not executed | the `proc_card_mg5.dat` history writer and its line-continuation reader | no: the record only; the gridpack's own `InputCards/*_proc_card.dat` reads | observed on 3.7.1 at `b7687064` with the as-run card of CMS TTToHcToWA_AToMuMu_MHc160_MA125 (sprint H, H-D3; checked by the manager); vibegraph's parser refuses the same file the same way. No outcome needed (no weight); a survey reading as-run cards should prefer `InputCards`; not reported upstream |
| `event_norm = unity` aborts `MultiEventFile.unweight`: `'unity'` is allowed on the card but the branch compares `'unit'`, leaving `new_wgt` unbound | `lhe_parser.py:1232-1238` | no: MadEvent writes no event file under it | observed (`UnboundLocalError` on `new_wgt` at `lhe_parser.py:1238`, run on 3.7.1 at `b7687064`, `e+ e- > mu+ mu-` on the `ee500` card, seed 20261021); `EventNorm::Unity` follows the intended `'unit'` branch and has no MadGraph sample to compare to; not reported upstream |
| a card with no lower bound on ŝ (every final leg massless and uncut, e.g. `p p > b b~` under `sm-no_b_mass` at `ptb = 0`, `etab = -1`) is integrated, not refused | `myamp.f:527-551` ("No cutoff for shat integral found"; the 1/s map's floor at 4/stot from the `dynscale_cut` branch); `reweight.f:1210` ("Too low fact scales") | σ = 4.227e9 ± 2.4e7 pb, set by an implicit √ŝ ≳ 2 GeV regulator rather than the cuts (events: √ŝ ≥ 2.002 GeV, median 6.4) | **refused** (`ProtonError::ZeroTauFloor`, sprint I #111; such cards are also caught earlier by the uncut-limit guards, #113); no σ compared. Not every such card: where the diagrams show σ finite without a floor (`p p > vl vl~`), both generators integrate it and agree |
| MadEvent's σ on an uncut collinear pole is its phase-space resolution: with `draj = 0`, `ptgmin = 0` and no isolation, `p p > a j j` grows about 0.02 pb per unit of ln(1/ΔR²) down to `draj = 3e-4`, then steps +0.159 pb between 3e-4 and 1e-4 where the slope predicts +0.048; runs at `draj` 1e-4, 1e-7 and 0 are bit-identical | MadEvent's sampling of the q → qγ pole (not localised) | yes: the σ "reference" of an IR-divergent card (the four GJ-2Jets-EWK/VBFtoG gridpacks) is where MadEvent's sampler stops | observed by H-B1 on the VBFtoG-200 cuts; vibegraph refuses such cards (`CutError::UncutPhotonSplitting`, #109); a bit-identical regulator scan identifies the next divergent card; nothing to fix; not reported upstream |

**The mirrored ordering's cut at unequal beams.** Grouped MadEvent evaluates
`passcuts(p)` once per phase-space point (`dsample.f:181`), on the sampled
momenta at the sampled `cm_rap = ½ ln(x₁E₁/(x₂E₂))`, before `select_grouping`
chooses the beam ordering (`dsample.f:222`)[^mg-dsample-cuts]. For
`IMIRROR = 2` the mirror rotates the momenta by π about x, swaps `XBK` and sets
`CM_RAP = −CM_RAP` (`super_auto_dsig_group_v4.inc:815-829`) only afterwards,
and the `PASSCUTS` call there (`:835`) is commented out[^mg-dsig-mirror]. The
written mirrored event sits at its own boost `½ ln(x₂E₁/(x₁E₂))`, so its
leptons are admitted when their lab rapidities lie within `etal` of
`ln(E₁/E₂)` rather than of zero: `[−2.014, 2.986]` at 6500 × 4000 with
`etal = 2.5`. The direct ordering is cut correctly, and at equal beams the two
frames coincide, which is why no equal-beam row sees it.

- **Size.** On `pp_to_ll_beams_6500_4000` (the `dy13` Drell-Yan card with
  `ebeam2 = 4000`) this crate's σ is 754.96 ± 0.35 pb against MadGraph's seed
  record 717.25 ± 0.145, +5.26 %. Emulating the defect in this crate gives
  717.575 ± 0.309 (pull +0.95)[^ub-v3]. The predicted MadGraph σ with the beams
  exchanged, 4000 × 6500, is about 792 pb, where this crate's is unchanged at
  755.2: a beam-exchange invariance MadGraph breaks.
- **Handling.** A registered deviation, decided by the user on 2026-10-22
  under [the policy](madgraph-defect-policy.md)'s third outcome. This crate
  keeps the correct cut. `validate_hadronic`'s `sigma_unequal_beams_vs_mg` gates
  σ with the defect emulated (`ProtonIntegrand::emulate_madevent_mirrored_cut`,
  compiled only under tests and `extended-validation`) and reports this crate's
  own σ beside it. `validate_samples_proton`'s unequal-beam row reports the
  columns the defect can move, gates the ones it cannot, and gates the
  direct-ordering sub-sample on every column. The row's manifest notes state
  the deviation.
- **Upstream.** 3.5.17 (LTS) cuts the rotated momenta at `−CM_RAP` inside
  `DSIGPROC` (`:467`, `:472`), the same window. 3.8.1 evaluates `PASSCUTS` once
  per orientation, the mirrored one at `CM_RAP = ln(E₁/E₂) − CM_RAP` on the
  rotated momenta with `XBK` swapped, and keeps each orientation's result in
  `CUTS_ORIENT`[^mg381-cuts-orient]. Both readings are of source, not runs.
  Should the pin move to 3.8.x, the reference no longer carries the defect and
  the deviation is re-decided ([oracle pinning](madgraph-oracle-pinning.md)).
  The report draft asks for the fix on the LTS line
  ([madgraph-upstream-report-drafts](madgraph-upstream-report-drafts.md)).

**`AQCDUP` with a truncated π.** `unwgt.f` writes
`aaqcd = g*g/4d0/3.1415926d0` (and `aaqed` alike) while `g = √(4π·αs)` used full
π, so the field is `αs·(1 + 1.7e-8)`[^mg-unwgt]. The bias is applied before
printing, one-directional, and about a sixth of the last printed digit: it moves
the rounding of roughly one event in twenty. It was found by replaying banked
events; modelling it took exact digit agreement from about 95% to 100% of
events on constant-scale runs. It is invisible at any tolerance looser than about
1e-8. The `AQCDUP` replay gates on reproducing the printed digits, which is what
exposed it; never read the field as `αs` itself[^n07-aqcdup]. Note 07 quotes
`:694-695`, the 3.5.x numbering.

**The lab boost cancels to the proton mass (`get_betaz`).** `write_leshouche`
boosts each hadron-collider event to the lab with `get_betaz`, giving the
centre-of-mass and lab beams the proton mass, so the denominator
`pin(0)*pout(0) - pin(3)*pout(3)` (`unwgt.f:151`) cancels two products of about
1e7 GeV² down to about `m_p²`[^mg-betaz]. The written boost's rapidity is off
by up to 6e-6 for `x` between 1e-3 and 0.9, and moves by as much for a one-ulp
change in its input. At `x` near 1e-6 a few ulps move it by up to 2e-3. So the
same run on two hosts writes longitudinal momenta that disagree from the ninth
digit to the sixth, and further at small `x`. It changes no event weight.
MadGraph's systematics weights recompute dynamic scales from the printed
momenta, so they can follow it: `pp_to_bb_qcd2` moves them by up to 6e-6
between hosts, only partly explained this way. vibegraph does not reproduce the
cancellation. The kT dump oracle's replay check allows each event a z-boost of
up to 1e-4 in rapidity for it, and excludes `pp_to_bb_qcd2`, whose boosts
reach 1.7e-3, off the bank host
([kt-cluster-dump-oracle](kt-cluster-dump-oracle.md)). The upstream record is
[`madgraph-get-betaz-cancellation`](../../upstream/madgraph-get-betaz-cancellation/README.md).

**`$` and the flipped fermion slot (`FFV2P1D_1`).** The `$` veto multiplies each
marked propagator by a step function vanishing on its Breit–Wigner window,
written once for every spin as
`theta_functionr( (P(-1,id)**2 -(Mass(id)-BWCUTOFF*Width(id))**2 ) *( P(-1,id)**2 - … ),1,0)`.
For a fermion built from a vertex's second spinor slot, the momentum flip
`re.sub(r'\b(P|PSlash)\(', r'-\1(', expr)` turns `P(-1,id)**2` into `-(p²)`, the
argument is never negative, and the line is never zeroed[^mg-aloha]. Writing the
square as a product fixes it; only `FFV2P1D_1` changes. By reading, untested: a
UFO custom propagator written with `**2` for a fermion would flip the same way.
On `u u~ > w+ b w- b~ $ t t~` at 500 GeV MadEvent zeroes the `t~` window and not
the `t` one and reads 0.06811 pb against vibegraph's 0.04982 (37% high); rows
vetoing a vector boson agree within seed errors[^n38-s3]. The reference is made
with `validation/madgraph/patches/aloha-p1d-flipped-fermion.patch`, applied by
`gen_onshell_veto.sh` to a copy of the pinned tree (row `uu_tt`; the unpatched
reading stays as `uu_tt_mg371`)[^n07-p1d]. With the patch, MadGraph's standalone
`SMATRIX` equals vibegraph's zeroed amplitude to 1e-12, yet MadEvent still sits
about 2% low[^n38-z1]; that residual is not this defect. It is MadEvent
under-integrating the top-free continuum in its channels G7–G9 (−2.0 % over six
fresh seeds on `u u~ > w+ b w- b~ / t t~`, against vibegraph and a non-adaptive
estimator; [sigma-uux-wbwb-veto](../sprints/sigma-uux-wbwb-veto/closeout.md)).

**`aS` injected into a model that declares none.** The Fortran exporter logs
`CRITICAL: aS not define as external parameter adding it!` and appends
`aS = 0.138` and `G = 4.1643`; `G = 2√(π·aS)` gives 1.317 for 0.138, and 4.1643 is
`aS = 1.380`[^mg-export]. `setrun.f` runs `αs(M_Z)` from `G`, so such a model's
events carry an `AQCDUP` from a strong coupling of 1.38 (about 0.43 at
250–500 GeV) in a model with no strong interaction. On the six toy rows
(`ll_to_qqx_toy_*`, `qqx_to_o8o8_toy_dcolor`, `p3r3_to_p3r3_toy_*`) the field is
measured and reported, with the cause asserted (`alpha_s_source()` absent exactly
on `UNDECLARED_ALPHA_S_RUNS`); `validate_alphas` replays MadGraph's events from
`G`'s 1.3799843265950287, never ours, and `SCALUP` gates[^n36-b8].

**Seven-digit UFO literals.** `gHza`'s `0.4583333333333333` (11/24) is written
`4.583333D-01`, so `MATRIX1` runs on a `GC_303 = 2i·gHza/vevhat` 1.2e-8 off the
model's own Python value; MadGraph's Python `model_reader` agrees with this crate
to 1e-14 on every coupling of every row[^n35-e1]. Of the coupling tables, only
`ee_to_zh_smeft`'s and `wpwm_to_wpwmz_cw`'s Fortran carry it. `coupling_oracle.rs`
takes Python as the arbiter and lists the Fortran deviation by name; an unlisted
Fortran/Python disagreement fails ([coupling-oracle](coupling-oracle.md))[^n36-b5].
`gHaa` is written the same way, putting `GC_299 = 4i·gHaa/vevhat` 2.8e-8 off. No
coupling table's Fortran carries `GC_299`, so `coupling_oracle` does not list it.

The amplitude gates exempt the rounding graph by graph.
`tests/common/mg_graphs.rs` (`ROUNDED_COUPLING_GRAPHS`) names, per row, the graphs
whose MadGraph value carries either coupling, with the measured deviation:

- `GC_303` on `wpwm_to_wpwmz_cw` and on the standalone rows `wpwm_to_az_cw`,
  `az_to_wpwm_cw`, `wpwm_to_wpwma_cw` and `ee_to_wpwmwpwm_cw`;
- `GC_299` on `aa_to_wpwm_cw`, `wpwm_to_wpwma_cw` and `ee_to_wpwmwpwm_cw`.

Only those graphs' modulus is compared at the deviation. `ee_to_zh_smeft`'s table
banks `AMP()`, which that correction does not yet cover, so its amplitude cell
stays `info` rather than matching a rounded reference
([ee-to-zh-smeft-rounded-coupling-gate](../backlog/validation/ee-to-zh-smeft-rounded-coupling-gate.md)).
The user classified both roundings as an approximation this crate improves on at
negligible cost, kept as a registered deviation ([policy](madgraph-defect-policy.md)).

**`get_channel_cut` reads an unassigned `t`** under `sde_strat = 1` with
`tmin_for_channel ≠ -1` (`genps.f:1878-1960`). The early returns cover
`sde_strat = 1` only with `tmin_for_channel = -1` (`:1878`) or fewer than two
t-channel lines (`:1910`). Past them, every t-channel propagator reaches
`t = t/stot` and the `tmin_for_channel` test (`:1937-1938`), but both
assignments of `t` (`:1932`, `:1946`) sit inside `if(sde_strat.eq.2)`, so the
weight reads whatever `t` holds[^mg-genps]. Every banked run has
`tmin_for_channel = -1`. vibegraph refuses any other value, since a row using it
would have no defined reference behaviour: the run-card parser
(`IgnoredPhysics`) and `hadronic::configurations_weighted_by_amp2`, which also
covers a deserialised card that has not been through the parser[^n36-b3].

**The `sde_strategy = 2` channel weight before 3.5.17 and 3.6.2.** 3.5.7's `sde_strategy = 2`
weight computes `tmp = (t-Mass)*(t+Mass)` with `t` already `p²`, so it never
peaks on a pole: it handed 99.8% of a Higgs pole to continuum channels, and the
unwindowed σ came out 2.3% low with a quoted 0.2% error that three fresh seeds
confirmed. 3.7.1 has `tmp = (t-Mass**2)` with a plain Breit–Wigner
weight[^n27-b1]. The fix, upstream `286feb8e`[^mg-286feb8], shipped in 3.6.2. It
reached the 3.5.x LTS line only in 3.5.17 (2026-10-09), as `186052bbb`
(2026-10-06): 3.5.16 and every earlier 3.5.x still carry the defect, and 3.5.17's
`get_channel_cut` weight is the same as 3.7.1's. The bank predates 3.5.17, which
is why references come from 3.7.1
([madgraph-oracle-pinning](madgraph-oracle-pinning.md); MadEvent's channel weight
is [phase-space/madevent-single-diagram-enhancement](../phase-space/madevent-single-diagram-enhancement.md)).

- **Releases.** Of the upstream tags from 2.9.10 to 3.8.2, the old lines are in
  2.9.10–2.9.27, 3.4.1–3.5.16, 3.6.0 and 3.6.1. The 2.9 line was never fixed.
  Tags before 2.9.10 were not read; the lines date from 2020.
- **Exposure.** A run is exposed if its release is one of these, it has
  `sde_strategy = 2`, and `√M` (M in GeV) of a massive s-channel line is inside the
  cuts: m = 9.55 GeV for a Z, 8.97 for a W, 11.2 for an H.
- **The second failure, away from the pole.** `(t-Mass)*(t+Mass)` is `p⁴ − M²`,
  zero at `p² = M` in GeV². The massive line's channel is given that region and
  maps the real pole, so few of its points pass. `dsample.f` drops a channel
  with at most 5 nonzero points in 5 000 000 tries, and one that survives can be
  badly trained. Where no channel is lost the weight is a valid partition:
  fixed-beam `g u > e+ e- u` gives the right σ.
- **Proven by exchange.** On CMS cards 408 and 410 (`p p > l+ l- j`,
  `1 < m_ll < 10 GeV`), exchanging only those three lines moves the
  value both ways. σ in pb, 5 seeds, the cards' own survey settings[^l1]:

  | release, weight | 408 | χ²/dof | 410 | χ²/dof |
  |---|---|---|---|---|
  | 2.9.18, old | 0.3672(58) | 37 | 0.01609(31) | 99 |
  | 2.9.18, 3.7.1's | 0.37548(62) | 0.47 | 0.016914(35) | 0.74 |
  | 3.7.1, its own | 0.3763(11) | 1.6 | 0.016910(19) | 0.25 |
  | 3.7.1, old | 0.3687(35) | 16 | 0.01599(33) | 58 |

- **A refine does not repair it.** 3.5.7 at 10 000 events reads 0.3656(45) and
  0.01600(29), χ²/dof 79 and 219. The quoted error of one run is far below the
  seed spread of 3.5–4.3 %.
- **2.9.18 and 3.5.7 are one measurement.** They share the random sequence and
  give the same digits on all ten seeds, so their agreement confirms nothing.

**3.5.7's `αs(M_Z)` at fixed-energy beams.** 3.5.7 wrote the `nn23lo1` set's
`αs(M_Z) = 0.130` into the parameter card of `lpp = 0` runs, which carry no PDF;
3.7.1 keeps the model's 0.118. Partonic QCD references moved by `0.920ⁿ` while
our σ tracked exactly, since every gate reads `αs` from the run's own card
([refdata-sigma-comparability](refdata-sigma-comparability.md)).

**The MLM path** (read off the source while porting `ickkw = 1`; every one is
still present in 3.8.1, and each has a report draft; upstream's fixes are in the
index)[^n41-15]:

| where | defect | effect here |
|---|---|---|
| `reweight.f:1138` | `.not.fixed_fac_scale1.or.fixed_fac_scale2` precedence | changes a weight with exactly one fixed μF and a clustering scale, matched or not (σ +10 % with the fix on `p p > z`, `scalefact = 2`); refused, under matching at card compile and otherwise per event |
| `setcuts.f:939-942` | duplicate `iforest(2)` test | grids only |
| `cuts.f:565` (and `:667`, ptlund) | `ktdurham` `.and.`/`.or.` precedence | CKKW-L, out of scope |
| `addmothers.f:115` | compares `igraphs(1)` to a stale loop index | unreachable on the banked MLM rows: `vec_igraph` is never 0 on their written events (M0 census) |
| `banner.py:1706` | `setWeightName` raises when `ickkw ≠ 0` (`"…".str(…)`) | Rivet on a matched sample only |
| `rewgt` | reads the final-state `ipdgcl` left by the previous event | empty on the banked MLM rows: none has an `IPROC` mixing jet and non-jet final-state flavours (`mlm_census.json`); reached by a five-flavour `p p > z j` at `maxjetflavor = 4`, a setup upstream now refuses as unphysical (#456) |

**The reweight module.** `launch` blocks after the first in one card each
rewrite `events_out.lhe` from the unmodified input, so a multi-launch card keeps
only the last hypothesis and writes a mislabelled weight; and a compiled
`rwgt_dir` cannot be reused (`setup_f2py_interface` reads an undefined `opts`).
`gen_reweight_oracle.py` runs each hypothesis in a fresh work area, and the cost
comparison estimates H hypotheses as setup + H × loop[^rw-results].

**`rambo.py`.** `if(wt > 174 and iwarn[4] > 5)` should read `< 5`, as the
massless case does, so the massive overflow warning never fires[^mg-rambo]. Nothing
here uses it.

**CMS gridpacks' MadGraph 2.9.18 σ under a leading-jet pT window.** The six
CMS `DY1jToLL_M-1to10` gridpacks bin `p p > l+ l- j` (5-flavour `j`,
`sm-ckm_no_b_mass`) by `ptj1min`/`ptj1max`. Their banked MadGraph 2.9.18 σ
reads 3–8% below MadGraph 3.7.1 in the 100–600 GeV bins, and 1.4% above it in
the bin above 600 GeV. vibegraph agrees with 3.7.1, so it is registered here as
a deviation from 2.9.18, not as a vibegraph defect. On cards 408 and 410 the
cause is the `sde_strategy = 2` channel weight (the entry above), proven by
exchanging its lines in both releases[^l1]. Cards 409 and 411 were not rerun.

| card | ptj1 window (GeV) | MG 3.7.1 (pb) | vibegraph v0.2.2, 5 seeds (pb) | vg/3.7.1 | pull | gridpack MG 2.9.18 (pb) |
|---|---|---|---|---|---|---|
| 409 | 100–200 | 5.291 ± 0.0053 | 5.2932 ± 0.0079 | 1.0004 | 0.23 | 5.151 ± 0.027 |
| 408 | 200–400 | 0.37578 ± 0.00037 | 0.37640 ± 0.00046 | 1.0016 | 1.04 | 0.3452 ± 0.0019 |
| 410 | 400–600 | 0.016913 ± 0.000019 | 0.016929 ± 0.000027 | 1.0010 | 0.50 | 0.01577 ± 0.000065 |
| 411 | 600– | 0.002649 ± 0.0000026 | 0.0026489 ± 0.0000023 | 1.0000 | −0.03 | 0.002686 ± 0.000014 |

How the comparison was made:
- **Same inputs on both sides.** Both sides read the gridpacks' own run, param
  and proc cards: `lhaid` 325300 (NNPDF31_nnlo_as_0118_mc_hessian_pdfas),
  `dynamical_scale_choice` −1, `ptj` 0.01, `mmll` 1, `maxjetflavor` 5,
  `ickkw` 0, `xqcut` 0.
- **The cards differ only in the window.** Comparing the six cards as key/value
  sets (151 run-card keys), the only keys that differ are `ptj1min` and
  `ptj1max`. The proc cards differ only in their `output` line, and the param
  cards are byte-identical.
- **The 3.7.1 regeneration.** It ran 50 000 events per card. The run card's
  `nevents`, `iseed`, `gridpack` and `use_syst` were changed and nothing else;
  banner checks confirm the window, `lhaid` and the cuts. MadGraph 3.x does not
  ship the CMS restriction `restrict_ckm_no_b_mass.dat`, so it was copied from
  the gridpack. Its SHA-256 (`ad6e3eaf…1b05`) is the same in the gridpacks and
  in vibegraph's embedded copy.
- **The vibegraph side.** The 5 seeds come from the post-release campaign
  `v022-1009` on the released binary.
- **Earlier local agreement.** Before release, sprint K's K-C2 found vibegraph
  within 0.2–0.3% of MadGraph 3.5.7 in two of these bins, on rebuilt cards that
  used an LO PDF.

The measurements and their provenance are in the
[sprint K log](../sprints/v022-smeft-and-refusals/log.md)
(2026-11-22).

**CMS VBS gridpacks' MadGraph 2.9.18 σ with stable W/Z.** Five CMS gridpacks
generate `p p > V V j j QED=4 QCD=0` with polarised or unpolarised stable
bosons (`import model sm`, 4-flavour `p`, a `j` that adds `b b~`), the decays
left to MadSpin. Their banked MadGraph 2.9.18 production σ reads 3.4%
(unpolarised) and 6.6% (polarised) below MadGraph 3.7.1 on the same cards. It
is registered here as a deviation from 2.9.18, not as a vibegraph defect.

| card | process | MG 3.7.1, 5 seeds (pb) | gridpack MG 2.9.18 (pb) | 2.9.18/3.7.1 | vibegraph v0.2.2, 5 seeds (pb) | vg/3.7.1 |
|---|---|---|---|---|---|---|
| 134 `VBSWmTZLTo4Jets_5f_LO` | `w-{T} z{0} j j` | 0.054374 ± 0.000099 | 0.05078 ± 0.000191 | 0.934 | 0.055385 ± 0.000074 | 1.0186 |
| 700 `VBSWpZTo4Jets_5f_LO` | `w+ z j j` | 0.45728 ± 0.00043 | 0.4418 ± 0.00098 | 0.966 | 0.46382 ± 0.00059 | 1.0143 |

The MadGraph 3.7.1 column is the unweighted mean of seeds 1–5 with the error
of the mean from their spread (sd 0.41% on 134, 0.21% on 700), not MadGraph's
quoted error: on card 134 the five seeds scatter with χ²/dof 2.45 against
their quoted errors, so MadGraph under-quotes its σ error there by about 1.6×
(card 700: χ²/dof 0.60). Cards 135, 698 and 702 (`z{0} w-{0}`, `w-{T} w-{0}`,
`z{T} w-{T}`) read 12.7%, 10.4% and 3.4% below vibegraph under 2.9.18 and were
not regenerated with 3.7.1. The further 1.4–1.9% by which vibegraph reads above
those 3.7.1 runs is MadEvent's default survey, which they also ran: on one
partonic channel it closes at `hard_survey = 2`
([madevent-default-survey-bias](madevent-default-survey-bias.md)).

What the 2.9.18 deficit is, and what it is not:
- **The matrix element agrees.** Per flow and per helicity, MadGraph 3.7.1
  standalone and vibegraph agree to at most 2.4e-11 of the largest amplitude
  on one partonic channel of each of the five cards (`u u > w+ z u d`,
  `d d > w-{T} z{0} d u`, `d d > z{0} w-{0} d u`, `d d > w-{T} w-{0} u u`,
  `d d > z{T} w-{T} d u`; 3 points at √ŝ = 1.5 TeV, every width zero on both
  sides). The polarised helicity tables have the same rows on both sides.
- **It is in 2.9.18's sampling, not its integrand.** MadGraph 3.5.7, whose
  `sde_strategy = 2` channel weight is 2.9.18's (`get_channel_cut` divides by
  `((t-M)(t+M))²` with `t` already `p²`; the channel-weight entry above), sides with
  2.9.18: on card 700 at 2000 events it gives 0.4277 ± 0.0021 pb, and a local
  2.9.18 at the same budget gives 0.4288 ± 0.0023 pb (one seed each, quoted
  errors, which the 3.7.1 seeds above show can be too small), 2.9% below the
  gridpack's own 2.9.18 at its larger budget. On card 134, 3.5.7 at 2000
  events gives 0.04784 ± 0.00028 pb, 5.8% below the gridpack's 2.9.18. A σ
  that moves with the budget by more than its quoted error comes from a
  sampler that misses part of the integrand; re-combining each channel's
  iterations with equal weights lifts these runs by 1.7–2.8%. The channel
  weight is the candidate cause, not a proven one: it is proven on cards 408 and
  410 only (the entry above). Running cards 134 and 700 on 2.9.18 with the three
  `get_channel_cut` lines exchanged for 3.7.1's would settle it. The
  `p p > w+ z b b~` part of card 700 shows it most: 3.5.7 gives 0.01284 pb
  inside the full card and 0.01670 ± 0.000095 pb run alone at 5000 events,
  against vibegraph's 0.01828 pb (3 seeds).
- **The configuration draw does not cause it.** At `sde_strategy = 2` the same
  weight also picks the clustering configuration, and with it the per-event
  `μF`. vibegraph run on card 700 with 2.9.18's weight in place of 3.7.1's
  gives 0.4624 ± 0.0017 pb, against 0.4629 ± 0.0013 pb on the same seed.

How the comparison was made: vg-validator's MadGraph 3.7.1 regeneration
(2026-11-22) ran the gridpacks' own madevent cards with `nevents` 10 000,
`iseed` 1 to 5, `gridpack` F and `use_syst` F, and MadSpin off, so its σ is the
production σ. The local MadGraph 3.5.7 (the packaged `madgraph` environment)
and 2.9.18 (the upstream `2.9.18` branch) points ran rebuilt cards with the
same essentials (`ebeam` 6800, `lhaid` 325500, `dynamical_scale_choice` −1,
`sde_strategy` 2, `ptj` 10, `etaj` 6.5, `mmjj` 10, `drjj` 0.4, `maxjetflavor`
4, `etab` 6.5, `drbj` 0.4, `bwcutoff` 15) and the SM default parameter card the
gridpacks carry. The measurements are in the
[L-V1 report](../sprints/v023-orders-majorana-timeouts/sessions/L-V1-report.md).

## In older reference versions

- **MadGraph 2.4.0–2.6.0 drops MLM's PDF compensation** (fixed upstream in
  2.6.1). References from those versions read low on MLM cards with
  `pdfwgt = T`, by 1.04–1.40 per multiplicity on card 986. This is a registered
  deviation: vibegraph follows the fix. See
  [madgraph-24-mlm-pdfwgt-dropped](madgraph-24-mlm-pdfwgt-dropped.md).
- **MadGraph 2.6.5's survey reads low on operators that grow with energy.** On a dimension-8 card the record, a survey without a refine, is 0.72 of
  this crate's σ, and 0.60–0.62 on the two subprocesses tried. The integrand is equal at 3e-11, and 3.7.1 with a fixed number of points agrees
  with this crate within 0.3%. See [the measurement](../sprints/v06-backlog-sweep/sessions/L2-report.md). Compare such a record with a 3.7.1 run before calling it
  a defect.

## Also bounding how MadGraph numbers are read

- **Measured inconsistencies inside MadEvent**, not located in code: quoted errors
  that are not spreads, windowed runs that understate their spread, an unweighted
  sample contradicting its own run's windowed σ, and multi-group unweighting that
  does not reproduce. They are listed in
  [madgraph-reference-runs](madgraph-reference-runs.md); the `ee_to_mumua` part is
  not the 3.7.1 `get_channel_cut` change, since that run is `sde_strategy = 1` with
  `tmin_for_channel = -1`, where `get_channel_cut` returns 1 in both
  versions[^n29-d].
- **`SCALUP` is not a defect.** MadGraph writes `sqrt(max(q2fact(1),
  q2fact(2)))` (`unwgt.f:752`), the factorisation scale by definition, and under
  matching with `pdfwgt` that is `q2bck`; μR reaches the record only through
  `AQCDUP`. Reading `SCALUP` as μR is a misreading hazard, pinned in this crate by
  `scalup_is_the_factorisation_scale_not_the_renormalisation_one`
  (`lhef/build.rs`) ([scales-pdf/record-scales](../scales-pdf/record-scales.md))[^n22-close].

[^mg-unwgt]: `unwgt.f:752-761` at `b7687064`.
[^mg-betaz]: `unwgt.f:145-170` (`get_betaz`), `:656` and `:684` (its calls) and `genps.f:662` (`m1 = 0.938d0`) at `b7687064`.
[^n07-aqcdup]: Note 07, "`SubProcesses/unwgt.f` — Direct Bug Found".
[^mg-aloha]: `create_aloha.py:262-263` (flip) and `:527-530` (numerator) at `b7687064`.
[^n38-s3]: Note 38 §4 S3, the σ rows of `$`.
[^n07-p1d]: Note 07 appendix, the `FFV2P1D_1` finding, scope measurement and upstream draft.
[^n38-z1]: Note 38 §8.1: the patched reference reads 0.04888 ± 0.00020 pb (five seeds, χ²/dof 5.9) against 0.04982 ± 0.00004.
[^mg-export]: `export_v4.py:7076` at `b7687064`.
[^n36-b8]: Note 36 §7.1, B8; note 07's model-loading table.
[^n35-e1]: Note 35 §3 E1, the `ee_to_zh_smeft` attribution.
[^n36-b5]: Note 36 B5.
[^mg-genps]: `genps.f:1817` (`get_channel_cut`) at `b7687064`.
[^n36-b3]: Note 36 B3.
[^n27-b1]: Note 27 B1 outcome and its upstream provenance.
[^l1]: The L1 report of sprint P, [the decisive pair](../sprints/v06-backlog-sweep/sessions/L1-report.md#the-decisive-pair).
[^mg-286feb8]: Upstream commit `286feb8e`, 2025-01-27.
[^n41-15]: Note 41 §1.5 with the M0 census and M1 records that measured each effect.
[^rw-results]: `validation/madgraph/gen_reweight_oracle.py` docstring and the reweight-cost results note.
[^mg-rambo]: `rambo.py:218` at `b7687064`.
[^mg-dsample-cuts]: `dsample.f:181` and `:222` at `b7687064`.
[^mg-dsig-mirror]: `super_auto_dsig_group_v4.inc:815-835` at `b7687064`; `export_v4.py:5103` sets `passcuts_begin = ""`.
[^mg381-cuts-orient]: `cuts.f:24-98` at `a5b17913` (3.8.1); the `Found while checking` list of [the drafts index](madgraph-upstream-report-drafts.md) calls the change `e9576dbce`, the mirror-cuts fix.
[^ub-v3]: [The unequal-beams V3 report](../sprints/unequal-beams/sessions/V3-report.md), measured on `validate_hadronic`'s five seeds; [V4](../sprints/unequal-beams/sessions/V4-report.md) reproduces 717.575 ± 0.309 through the committed emulation.
[^n29-d]: Note 29 chain D; its Run 0 records `get_channel_cut = 1` for this run in both versions.
[^n22-close]: Note 22 close-out listed `SCALUP` as a defect; note 35 §10.1 item 9 and `lhef/build.rs` record what it is.
