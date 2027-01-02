---
type: Backlog Item
title: "A loop-induced amplitude has no value at small transverse momentum"
description: "Below pT²/ŝ of about 1e-3 the box reduction loses its digits to four Gram divisions and the point is reported inaccurate; MadLoop switches to quadruple precision there."
area: feature
state: open
priority: medium
closes_when: "A loop-induced squared amplitude is returned with a stated accuracy down to pT²/ŝ = 1e-6 (an expansion in the small Gram determinant, or higher precision on demand), pinned against the quadruple-precision bank."
blocked_by: []
opened: 2027-01-02
tags: [one-loop, loop-induced, numerical-stability, gram]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Measured on `g g > a a` against MadLoop in quadruple precision
(`validation/oneloop/madloop_gg_aa.json`): the error goes as `x^-3.95` with
`x = pT²/ŝ`, at most `0.73 ε x^-4`. One banked point of thirty (5 TeV, `pT` 100)
is reported `Inaccurate` and has no value. A run with a `pT` cut and a rapidity cut
does not reach the region; one without a rapidity cut, or at large invariant mass,
does, and such points are then dropped and counted.
