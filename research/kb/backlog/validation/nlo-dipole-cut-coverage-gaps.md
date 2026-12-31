---
type: Backlog Item
title: "The α-independence tests leave out real densities and α-independent constants"
description: "p p > e+ e- with the fetched PDFs was never run at α < 1, and an α-independent constant in a final–initial or initial–final integrated term passes every α test."
area: validation
state: open
priority: low
closes_when: "validate_nlo_drell_yan has a row at α = 0.1 that agrees with the closed form, and a physical rate whose Born has a coloured leg in each state (e.g. deep-inelastic e- u > e- u) is integrated and compared."
blocked_by: []
opened: 2026-12-31
tags: [nlo, dipoles, blind-spot]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: a1, resource: "../../sprints/nlo-fixed-order/sessions/A1-report.md", title: "nlo-fixed-order A1 report, Deviations 3 and Tests"}
  - {id: h1, resource: "../../sprints/nlo-fixed-order/sessions/H1-report.md", title: "nlo-fixed-order H1 report, Oracle coverage"}
---
- **Real densities.** The dipole cut at proton beams is tested on `p p > z` with toy
  densities at α = 0.1 ([A1](../../sprints/nlo-fixed-order/sessions/A1-report.md)).
- **Constants.** A difference between two values of α cannot see a term without α.
  For quark Borns `deep_inelastic_coefficient_functions_close` pins the constants of
  the operators as functions ([I1](../../sprints/nlo-fixed-order/sessions/I1-report.md)), but no integrated cross section uses a
  final–initial or initial–final dipole. For gluon Borns see
  [nlo-gluon-born-constants-not-closed](nlo-gluon-born-constants-not-closed.md).

The default run of `restricting_the_dipoles_moves_nothing` passes an error of a term
below about 7% (median); the finer sweep is an ignored test ([H1](../../sprints/nlo-fixed-order/sessions/H1-report.md)).
