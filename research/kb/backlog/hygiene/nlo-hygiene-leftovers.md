---
type: Backlog Item
title: "Small hygiene points left in the NLO code and tests"
description: "Two long functions, a printed but unasserted seed χ², two one-seed tests, and public items that only tests use, left with reasons by the hygiene review of the NLO sprint."
area: hygiene
state: open
priority: low
closes_when: "Each point below is fixed or marked in the code as deliberate, and this list is empty."
blocked_by: []
opened: 2026-12-31
tags: [nlo, testing, visibility]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: h1, resource: "../../sprints/nlo-fixed-order/sessions/H1-report.md", title: "nlo-fixed-order H1 report, Findings and Public interface"}
---
From [H1](../../sprints/nlo-fixed-order/sessions/H1-report.md); none is a fault.

- **Long functions.** `run` in `vibegraph-cli/src/integrate/nlo.rs` and
  `ProtonNlo::with_observables`. Each is one linear sequence; splitting would pass
  its locals around.
- **Statistical tests.** `restricting_the_dipoles_moves_nothing` prints its seed χ²
  and does not assert it. `a_colourless_process_has_its_leading_order_rate` and
  `emission_channels_sample_the_whole_phase_space` use one seed.
- **Public, used by tests only.** `born_kinematics` and
  `ColorCorrelations::n_flows` could go. `set_technical_cut`, `with_observables` with
  `Observable`, and `set_dipole_cut` with its types are knobs for a library user.
- **`mass_of` in `nlo/integrand/proton.rs`** takes an unknown particle as massless,
  after the expansion has refused such a particle.
- **Boost copies.** `tests/polarization_frame.rs` and the unit tests of
  `src/pairing.rs` keep older copies of `LorentzVector::boost`.
