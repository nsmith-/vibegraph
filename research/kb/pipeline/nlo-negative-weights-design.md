---
type: Design
title: "Fewer negative weights in matched NLO samples: the order of work, and where ARCANE reweighting comes in"
description: "What reduces the negative fraction of S and H events, in the order vibegraph adds it: sums over sectors before the sign, folding, Born-level shower scales, then ARCANE reweighting with a generator-side first emission; what each needs, and the tests that tell a correct reduction from a wrong one."
status: draft
tags: [nlo, matching, negative-weights, arcane, design, pipeline]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-31}
sources:
  - {id: s4, resource: "../sprints/fxfx-drell-yan/sessions/S4-report.md", title: "S4: ARCANE reweighting against negative weights"}
  - {id: matching, resource: "nlo-matching-design.md", title: "MC@NLO matching to Pythia 8"}
  - {id: arcanea, resource: "https://arxiv.org/abs/2502.08052", title: "Shyamsundar: ARCANE reweighting, the method"}
  - {id: arcaneb, resource: "https://arxiv.org/abs/2502.08053", title: "Shyamsundar: ARCANE reweighting applied to MC@NLO"}
---
The layer after [the matching](nlo-matching-design.md) and
[the merging](nlo-fxfx-design.md). Written by the manager of the
[fxfx-drell-yan](../sprints/fxfx-drell-yan/sprint.md) sprint at the owner's
request to consider ARCANE reweighting; no person has reviewed it (`status:
draft`). Nothing below exists yet. The reading is
[S4's report](../sprints/fxfx-drell-yan/sessions/S4-report.md); equations
and limits are there and not repeated.

## What the technique is, in one paragraph

A weight may be changed by any term whose integral over what later stages
never see is zero; the distribution of what they do see is then unchanged
event by event. The best such term makes the weight a function of the visible
event alone, so a negative weight survives only where the summed density of
all ways to reach that event is itself negative. In MC@NLO the two ways meet
only after **one** emission: an H event at a real configuration, and an S
event whose first shower emission lands on the same configuration. So the
technique needs that first emission made by the generator, before
unweighting, with every other way of reaching the result evaluable there.
It has been shown for `e+ e- → q q̄` with a dipole shower. Nobody has shown it
with Pythia 8's shower, FKS sectors, hadron beams or merging (S4, verdict 2).

## Decisions

1. **The standard construction first, and gated.** ARCANE reweights a working
   MC@NLO generator and its main test is that nothing after the shower moves
   against that generator. The matching and merging keep the seam S4 §7 lists
   (Born-only shower information for S events; kernels as functions; maps
   with inverses per sector; `B`, `V`, counterterms, `M`, `R` apart until the
   weight is formed; pure evaluation; unweighting last on a record that still
   knows its origin).
2. **Reductions are added in the order of what they cost and what oracle they
   have**, each measured before the next is decided:
   1. *A baseline that is a recorded measurement*: the negative fraction by
      class (S, H, Born multiplicity) for the matched and for the merged
      sample, next to aMC@NLO's own for the same setup (the banked reference
      runs print it), and the cost factor `(1 − 2f)⁻²` it implies.
   2. *Sum over FKS sectors at a fixed Born point before the sign is taken*
      for S events, and over the sectors reaching one real configuration for
      H events. Exact; no visible quantity changes; the sector is a latent in
      the technique's own sense. Oracle: the cross section per class and
      every banked shape unchanged within the null, per-point equality of the
      summed weight with the sum of the single-sector weights.
   3. *Folding*: several radiation points per Born point, averaged before the
      sign. aMC@NLO has it (`nfold` per radiation variable), so the fraction
      has a reference at equal folding, and the literature quotes it. It acts
      on the radiation point of an S event, a latent ARCANE does not remove
      (S4 §2: the two add up).
   4. *Born-level shower scales for S events.* The pinned aMC@NLO lets the S
      event's starting scale depend on the radiation variables; S4 found
      that this costs formal accuracy and makes every S-side reduction
      biased, since averaging over the radiation point then changes what the
      shower is told. The scale sits behind one function for this reason
      ([matching design](nlo-matching-design.md), decision 2). The switch has
      no oracle in the pin: it is gated by the fixed-order expansion (σ and
      the hardest-emission spectrum to `O(α_s)`), and the folded sample is
      only called unbiased with it on.
   5. *ARCANE proper*, if the fraction left after 2 to 4 still costs more
      than the technique would: the first emission off an S event generated
      here from Pythia's own kernels and veto algorithm with the trial
      history kept; the stand-in emission rate with a known integral; the
      redistribution between H events and S events with an emission; the
      event handed to Pythia with one more parton and a starting scale that
      is the same function for both origins.
3. **Step 5 is decided on numbers, not in advance.** What it must beat is
   known only after steps 1 to 4, and its cost is not small: a first emission
   that reproduces Pythia 8's (kernels, recoil, ordering variable, the
   treatment of the two beams, the cutoff) is a shower's first step and needs
   its own gate against Pythia with emissions limited to one. The newer
   routes S4 found (a generator-side emission that changes the matching
   beyond NLO, quoted at 0.07% negative weights for merged `W` + jets, two
   days old when read) are alternatives at that point, not prerequisites.
4. **Under FxFx** the event record already separates the number of partons,
   the origin and the role in the merging (S4 §7, item 7). What the matching
   rule on the Pythia side must be for an S event that arrives with its
   emission is an open derivation (S4, open questions) and belongs to step 5.

## How a correct reduction is told from a wrong one

A falling negative fraction is never evidence: S4's toy with a planted
mismatch gives no negative weights at all and a χ² of 763 per ten bins. So
each step has:

- **The marginal test**: every banked shape and rate after the shower, new
  against standard, by the same comparison and null as the reference gate,
  with the standard sample's statistics; and before the shower, per-class
  cross sections.
- **Per-point identities** where the step is exact (the sector sum, the fold
  average at fixed Born, the zero latent integral of the added term checked
  by quadrature at fixed visible events).
- **A planted error per step** that the marginal test must catch (a wrong
  Jacobian between two sectors' maps; a fold that skips one radiation
  variable's measure; in step 5 a stand-in rate used inconsistently).
- **The reference's own number** where one exists (aMC@NLO at equal folding).

## What this asks of earlier layers

Nothing new beyond the seam: the FKS point already returns typed
contributions per sector and draws one sector per point, with the others
evaluable; the matched point keeps S and H apart and takes its shower scale
through one function; the event layer unweights last and keeps overweights.
Sector sums and folding are options of the integrand, off by default, so
that the gated construction stays the default.
