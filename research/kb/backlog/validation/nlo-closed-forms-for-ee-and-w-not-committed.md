---
type: Backlog Item
title: "The W and e+ e- closed forms behind the NLO rows are not committed"
description: "wp13_mlnu50 has aMC@NLO as its only committed reference; the W closed form (K 1.114767) and the e+ e- one were throwaway scripts of the session that banked the rows."
area: validation
state: open
priority: medium
closes_when: "A committed script writes closed-form σ_LO and σ_NLO for wp13_mlnu50, ee91_jj and ee500_jj with a --check mode, and the W row is gated against it."
blocked_by: []
opened: 2026-12-31
tags: [nlo, drell-yan, reference, reproducibility]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: m1, resource: "../../sprints/nlo-fixed-order/sessions/M1-report.md", title: "nlo-fixed-order M1 report, Rows"}
  - {id: m2, resource: "../../sprints/nlo-fixed-order/sessions/M2-report.md", title: "nlo-fixed-order M2 report, Found 4"}
---
[M1](../../sprints/nlo-fixed-order/sessions/M1-report.md) quotes LO 9371.64 pb, NLO 10447.2 pb and K 1.114767 for the W row from
`dy_closed_form.py`'s coefficient functions with a W Born and the `u d~`, `c s~`
luminosities. The script was not committed, so nobody can re-derive the numbers. An
error common to aMC@NLO and vibegraph in this row would pass.

`dy_closed_form.py` needs the W Born and those luminosities. The `e+ e-` rows need
the tree formula times `1 + αs/π`; the hermetic two-jet test has it in Rust, at the
same energies but not on the committed cards.
