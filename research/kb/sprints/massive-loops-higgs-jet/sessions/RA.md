---
type: Session Brief
title: "RA: MadLoop points for massive loops and for loop-induced amplitudes"
description: "Banked MadLoop values per phase-space point: virtuals with b and t in the loops, and squared one-loop amplitudes of processes without a Born."
status: draft
agent: validation-dev (Opus)
depends_on: []
closes: []
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
---
Binding: [the sprint](../sprint.md), decision [G1](../decisions/G1-scope-and-targets.md),
[the dispatch notes](dispatch.md), `AGENTS.md`. The file and line references below are
from a scan of the tip, not from a build: check each before you rely on it, and say in
your report where the brief was wrong.

You built the MadLoop drivers of the last sprint (`validation/madgraph/madloop_driver.f`,
`gen_madloop_near_limit.py`, the sum-only mode) and know how MadLoop is run from the
pinned checkout. First `git fetch origin feat-nlo && git merge --no-edit FETCH_HEAD`
into your branch; report and bundle files for this sprint go under
`research/kb/sprints/massive-loops-higgs-jet/sessions/` (`RA-report.md`).

**Bank, each as a JSON under `validation/oneloop/` with its generator committed**
(momenta, μ_R, α_s, the parameters, and per point the Born, the finite part and the
poles in the repository's convention, as `madloop_reference.json` has them; say in
the file what MadLoop's stability flag and accuracy estimate were):

1. **Virtuals with b and t in the loops**, model `loop_sm` (massive b) and
   `loop_sm-no_b_mass` (five massless flavours, massive top), no `/ b t`:
   `u u~ > z g`, `g u > z u`, `u u~ > e+ e- g`, `g u > e+ e- u`,
   `u u~ > e+ e- g g`, `g g > e+ e- u u~`, `d d~ > z g`; 20 points each, a few of
   them at high energy (2 to 5 TeV partonic) where the top loop matters, and the
   same points with `/ b t` beside them so that the size of the heavy loops is on
   record. Per helicity where the driver allows it.
2. **Loop-induced, massless loops**: `g g > a a [noborn=QCD]` with
   `loop_sm-no_b_mass` and `/ t` (five massless flavours), and without `/ t`.
   The squared amplitude summed over colour and helicity, and per helicity
   configuration if MadLoop's standalone gives it (its helicity filter can be set
   to one configuration: say how).
3. **Loop-induced, the top loop**: `g g > h`, `g g > h g`, `g u > h u`,
   `u u~ > h g`, `g g > h h`, `g g > h g g` (for a later pentagon check), with
   `m_t = 173.2`, `m_H = 125`, `loop_sm-no_b_mass` (the top alone in the loop:
   check with `/ b` that nothing else couples), 30 points each: partonic energies
   from threshold to 5 TeV, Higgs transverse momenta from 50 GeV to 1.5 TeV, and a
   few points below and above the `2 m_t` thresholds in each channel.
4. For `g g > h`: the closed form of the triangle form factor beside MadLoop's
   number, so that the reference itself is checked once.

Nothing here needs a PDF set or a download. Say for each process how long a point
takes and how many points MadLoop flagged unstable.

**Hand-back early**: push after item 2 and after item 3, with a one-line message to
the manager each time; other sessions are waiting on those files. If the pinned
checkout needs a change to produce any of this, keep it as a patch under
`validation/madgraph/` as before, never an edit of the submodule.
