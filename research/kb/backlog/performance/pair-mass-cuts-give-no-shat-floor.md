---
type: Backlog Item
title: "A minimum on a pair's mass does not raise the lower end of the τ draw, except for leptons"
description: "shat_min_hint reads mmll for one lepton pair and no other pair cut. With mmjj = 100 on four jets, √ŝ is at least 245 GeV, and the draw starts at 80: with today's default map under 1% of points pass."
area: performance
state: open
priority: medium
closes_when: "The floor contains the pair bound ŝ = Σ m_ij² − (n − 2) Σ m_i² over every pair cut, a test shows that no passing point lies below it, and u u > u u g g with mmjj = 100 passes more points at equal σ."
blocked_by: []
opened: 2027-01-02
tags: [cuts, tau-map, shat-floor, mmjj, vbs, efficiency]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: cuts, resource: "../../../../vibegraph-lib/src/cuts.rs", title: "cuts.rs: shat_min_hint"}
  - {id: i1, resource: "../../sprints/v06-backlog-sweep/sessions/I1-report.md", title: "I1 report, sprint P"}
---
For final momenta that sum to P, `ŝ = Σ_{i<j} m_ij² − (n − 2) Σ m_i²` holds exactly, so a minimum on each pair's mass bounds ŝ from below. Pairs without a cut contribute their masses, `(m_i + m_j)²`. MadEvent has
this bound for each class of particles: `n(n − 1)/2 · mmjj²` for the jets, and the same for `mmbb`, `mmaa`, `mmll` and the per-PDG pair cuts (`setcuts.f:569,598,630,673,688`, 3.7.1). Here the function's own comment cites those
lines for the transverse sum and the masses only.

**Measured by I1** on `u u > u u g g`, 13.6 TeV, default cuts with `mmjj = 100`, `--neval 20000 --niter 8`: in the first iteration 0.9% of the points pass with inverse-square and 29% with `log`. Inverse-square was refused on 1 of 5 seeds,
and read 14.4(27) to 19.7(32) nb on the others where `log` gives 20.8. The logarithmic map becomes the default from three legs on in v0.6, which takes most of the harm away.

**I1, 2027-01-02:** `p p > j j` with `mmjj` of 1000 or 2000 is refused on 5 of 5 seeds at a small budget on today's default, and at 500 its error is ten times that of `log`. With the bound in a scratch build both maps accept all three cards. Taken into
sprint P for that reason, as a commit of its own before the new rule for the map. On six-leg weak-boson scattering the bound alone does not help.
