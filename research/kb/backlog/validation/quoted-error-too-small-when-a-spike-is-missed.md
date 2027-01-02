---
type: Backlog Item
title: "On one cut four-lepton card, 18 of 48 fixed-budget runs lie 3 to 7 quoted errors low"
description: "e+ e- > mu+ mu- e+ e- with cuts: runs that miss the spike read low and quote a small error, and no form of chi2/dof shows it. A cheap reproduction at fixed budget, apart from the early stop."
area: validation
state: open
priority: high
closes_when: "The region or channel that carries the spike is named, and either a map or an allocation covers it, so that over 24 seeds no run is 4 quoted errors off the converged value, or a run that may have missed it says so, with the hit rate and the false-positive rate measured on this card and on the banked sigma rows."
blocked_by: []
opened: 2027-01-02
tags: [vegas, heavy-tail, quoted-error, statistics, multichannel]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: m3, resource: "../../sprints/v06-backlog-sweep/sessions/M3-report.md", title: "M3 report, 'The spiking card, every run' and Found 2"}
---
√s = 500 GeV, `mmll` 86–96, `ptl` 40, 34 channels, `--fixed-budget --niter 8`, `--neval` 20000 or 1000.
Converged: 94.364 ± 0.071 ab, from three seeds at `--neval` 800 000. The pulls of the 18 runs are from −3.0 to
−7.2, and their χ²/dof between 0.3 and 1.8.

Related, and not the same:
[the early stop's bias](convergence-stop-biased-low-on-heavy-tails.md) has this mechanism, but these budgets
are fixed; [χ² against each sample's own σ](chi2-per-own-sigma-misreads-heavy-tails.md) asks for a companion
statistic; [the unwidened error](fixed-budget-sigma-err-is-unwidened.md) is a 15% effect.

First step: whether the widened error covers the 18 runs, and which channel's weight the spike is in.

**The share of the variance in one iteration does not show it** (sprint P's I1, 2027-01-02). On seeds 1 to 20 of this card, the rule that one iteration
carries at least half of the variance flags 0 of the 7 low runs at `--neval` 2000, 0 of 8 at 20000, and 11 of the 25 good ones. It
sees runs that hit the spike.
