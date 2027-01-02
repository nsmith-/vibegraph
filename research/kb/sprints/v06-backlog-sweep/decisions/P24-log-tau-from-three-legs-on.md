---
type: Design Decision
title: "P24: the automatic τ map is logarithmic from three final-state legs on"
description: "1/τ² misses cross sections at high ŝ: weak-boson scattering reads 17% low, an operator's interference is refused. Two legs without a resonance keep it, where it is the better map. A bound on ŝ from the pair masses goes in first."
decided: 2027-01-02
decided_by: claude-code/claude-opus-5-6 (vg-sprint-P, orchestrator)
status: draft
tags: [sprint-p, tau-map, auto, phase-space, eft, vbs]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: i1, resource: "../sessions/I1-report.md", title: "I1 report: the τ map"}
  - {id: maps, resource: "../../../phase-space/map-choices.md", title: "Phase-space map choices"}
---
A proton-beam run draws τ = ŝ/s by one of two maps. Up to now `auto` followed MadEvent: `1/τ²`, and the logarithm where a resonance spans the whole final state. `1/τ²` seldom reaches high ŝ. Cards
709 and 764, an operator's interference with the Standard Model in weak-boson scattering, were refused for it.

**Two commits**, each to be reverted alone.

1. *ŝ is bounded from below by every pair-mass minimum*, where only `mmll` of one pair was read. Without it, dijets with `mmjj` of 1000 GeV or more are refused on the map that two legs keep.
2. *The rule.*

**What the bound does**, `p p > j j`, `--neval 20000 --niter 8`, five seeds (refused of five, or the error):

| `mmjj` (GeV) | `1/τ²` before | `1/τ²` with the bound | `log` before | `log` with the bound |
|---|---|---|---|---|
| 500 | 3 to 7% | 0.20% | 0.3% | 0.23% |
| 1000 | refused 5 | 0.22% | 0.3% | 0.25% |
| 2000 | refused 5 | 0.28% | 0.4% | 0.31% |

**What is left for the rule**, with the bound in, the same budget (S/N is effective points per point kept):

| subprocess | S/N, `log` | S/N, `1/τ²` | σ, `log` | σ, `1/τ²` |
|---|---|---|---|---|
| `g g > t t~ g` | 0.29 | 0.28 | 1346.2(1.6) pb | 1343.1(1.7) pb |
| `g g > t t~ g g` | 0.026 | 0.024 | 710.1(1.6) pb | 709.5(1.4) pb |
| `u d > u d z`, electroweak | 0.41 | 0.31 | 3.139(2) pb | 3.124(5) pb |
| `u u > z z u u`, electroweak | 0.12 | 0.053 | 0.6011(9) fb | 0.6050(29) fb |
| the same, a quartic operator dominating | 0.12 | 0.003 | 3.133(4) pb | 3.075(30) pb |
| `u u > d d e+ mu+ ve vm`, electroweak | 0.005 | 0.0001 | 3.01(2) fb | **2.49(11) fb** |
| the same, a quartic operator's interference | 0.003 | refused on 4 of 5 | −0.188(5) fb | one seed |

**Options.**

- (a) `log` from three legs on, `1/τ²` on two. No measured row reads wrong.
- (b) `log` everywhere. It loses on `p p > b b~`, where `1/τ²` needs 0.65 of the evaluations, and on `p p > j j`, 0.77.
- (c) A line at four legs. An operator costs `1/τ²` a factor of 1.8 on `u u~ > t t~ g` and 3.8 on a triple-Z process, which have three.
- (d) Draw from both maps, half each, for every process. Measured before the bound in a scratch build, S/N for `log`, `1/τ²` and the mixture: electroweak `z z u u` 0.109, 0.029, 0.091; with the operator 0.118, 0.003, 0.096;
  `t t~ g g` 0.0235, 0.0192, 0.0249; `j j` 0.58, 0.52, 0.54; `b b~` 0.53, 0.56, 0.48; the operator's interference 0.0042, refused, 0.0013. It is never far off, but worst where the accuracy is hardest to get.
- (e) Read the operator's dimension from the model. The Standard Model's own weak-boson scattering needs `log` too, so the rule would miss it.

**Choice: (a).** A particle that a decay chain decays is one leg. A card of several multiplicities goes by its highest. The rules for a resonance, an upper `HT` bound and an open ŝ come first, as before. `--map-tau` still takes either map.

**The price.** Neutral processes whose |M|² is slow: `g g > t t~ g g` takes about 1.5 times as long to one error, since more points pass the cuts and each is evaluated.

**What users notice.** The points and the quoted errors change on every proton card with three final-state particles or more that no resonance spans. The cross section changes only where `1/τ²` read it low. The log line reads `τ map: log (three or more final-state legs)`.
Weak-boson scattering and operator cards that were refused run. A grid keeps the map it was trained with. MadEvent keeps `1/τ²` there. **To be confirmed by the user.**

**For the release notes: some grids have to be made again.** The bound raises the lowest ŝ of a card that has a pair-mass minimum beside other legs with a pT cut or a mass, such as `l+ l- j` with `mmll = 50` and `ptj = 20`, or dijets with `mmjj`.
`generate` refuses a grid made before it for such a card and says to integrate again. Drell–Yan with `mmll` alone is not affected.

**To undo.** `--map-tau inverse-square` on one run. For all, revert the rule's commit; the bound can stay, since it helps both maps.
