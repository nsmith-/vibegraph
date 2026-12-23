---
type: Backlog Item
title: "σ reads 2.4% high on the QCD_bEnriched HT500to700 MLM cards"
description: "QCD_bEnriched HT500to700 (188/189) reads +2.4% above its gridpack's MadGraph 2.4.2 by 5 seeds, unadapted; not diagnosed. WBQtoLNuBQ (260) moved out as MadEvent default-survey bias."
area: validation
state: open
priority: medium
closes_when: "Each card's excess is attributed (MLM merge sequence or scale per event, b-mass or flavour handling, PDF) against MadGraph's own record, then fixed or registered as a deviation with its predicted size."
blocked_by: []
opened: 2026-11-17
tags: [sigma, madgraph-parity, mlm, b-quarks, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-11-17}
---
Reported by the CERN host from stage 2 of its 1009-gridpack survey (5 seeds,
v0.2.1, no card adaptation):

| Gridpacks | Card | vg/MG − 1 |
|---|---|---|
| 188, 189 | QCD_bEnriched HT500to700, MLM | +2.6%, pull 8.8 |
| 260 | WBQtoLNuBQ | +2.7% |
| 967–969 | TCP ALP, MLM | +1.2–1.9% |

Four of the six involve b quarks in the hard process. A related item is
[`sigma-reads-above-local-madevent-by-a-few-permille`](sigma-reads-above-local-madevent-by-a-few-permille.md).

**Post-release campaign `v022-1009` (v0.2.2, 5 seeds, unadapted, 2026-11-22).**
The excess persists, as it was on v0.2.1:

| Gridpacks | vg/MG | mean pull |
|---|---|---|
| 188, 189 (QCD_bEnriched) | 1.024 | 7.9 |
| 260 (WBQ) | 1.027 | 5.0 |
| 967 / 968 / 969 (TCP) | 1.013 / 1.019 / 1.012 | 5.0 / 5.0 / 3.2 |

**TCP ALP (967–969) moved out (sprint L, 2026-11-22).** MadGraph 3.7.1 on
card 967's own cards gives 1.864e-5 ± 4.6e-8 pb, agreeing with the gridpack's
2.9.18 (ratio 1.001), so its +1.2% is vibegraph's. It now
belongs to
[`half-percent-residual-after-hard-survey-134-967`](half-percent-residual-after-hard-survey-134-967.md),
which owns 967–969 from here.
- Sprint L's L-G1 rules out the chirality fix as the cause: 967 has no
  charged-scalar FFS vertex.
- L-V1 leaves +0.53% ± 0.22% after MadGraph runs at `hard_survey = 2` with
  equal-weight recombination.

This item now covers 188/189 and 260 only.

**First step for 188 and 260.** Their gridpacks are MadGraph 2.4.2 (188) and
2.9.13 (260). A 3.7.1 regeneration on the exact cards is queued on the
validator host before any attribution to vibegraph. 188's reference is the
generation-log value 13220 ± 19.05 pb, as the survey uses it.

**WBQtoLNuBQ (260) moved out (sprint L, 2026-11-23)** as MadEvent
[default-survey bias](../../validation/madevent-default-survey-bias.md):
vg/MG 3.7.1 is 1.0073 ± 0.0057 against `hard_survey = 2` and 1.080 against
the default survey, from three MadGraph seeds per mode, so *consistent*, not
a calibrated pass. The measurement:
[card 260 by MadEvent survey mode](../../sprints/v023-orders-majorana-timeouts/card-260-madgraph-survey-modes.md).
This item now covers 188/189 only.

**Likely cause for 188/189 (2026-12-23).** Both are MLM cards against a
MadGraph 2.4.2 gridpack, and MadGraph 2.4.0–2.6.0 drops MLM's PDF compensation,
so its references read low
([the defect](../../validation/madgraph-24-mlm-pdfwgt-dropped.md)). On card 986
the effect was 1.04 at @1 and grew with multiplicity. Other 2.4.2 MLM cards
read about 1.03, the size of 188/189's +2.4%. Not confirmed: check first that
the cards have `pdfwgt = T` with a dynamical factorization scale, then rerun
MadGraph 2.4.3 with and without the reproducer patch on one card.
