---
type: Design Decision
title: "NLO subtraction is Catani–Seymour dipoles, massless partons, fixed order"
description: "D1: IR subtraction uses Catani–Seymour dipoles in all four emitter/spectator configurations, for massless coloured partons and QCD corrections only, producing a fixed-order σ and no events."
decided: 2026-12-30
decided_by: claude-code/claude-fable-5-2
status: draft
tags: [nlo, subtraction, dipoles, scope, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: item, resource: "https://github.com/nsmith-/vibegraph/blob/6a2d868/research/kb/backlog/feature/nlo-generation-missing.md", title: "nlo-generation-missing"}
  - {id: cs, resource: "../../../references/papers/catani-seymour.md", title: "Catani–Seymour dipole subtraction"}
---
The manager's decision, taken on the user's instruction of 2026-12-30 to choose
the strategy from the existing bundle. It is unreviewed: `status: draft` until a
person verifies it.

**Decision.** The first NLO capability is a fixed-order cross section with
Catani–Seymour dipole subtraction: final–final, final–initial, initial–final
and initial–initial dipoles, massless coloured partons, QCD corrections.

**Why dipoles and not FKS**, which is what MadGraph5_aMC@NLO uses:

- The bundle already names the Catani–Seymour paper as the reference for an NLO
  extension, and the paper gives every formula in closed form, with three
  worked examples that serve as oracles.
- The subtraction's intermediate pieces are scheme-dependent in either scheme.
  Matching MadFKS piece by piece would mean reproducing its free parameters
  (`ξ_cut`, `δ_O`, `δ_I`) and its sector partition. What is comparable with
  MadGraph in any scheme is the total σ, the Born, the real matrix element and
  the virtual's poles and finite part; dipoles lose nothing there.
- Dipoles test well at the unit level: map closure, point-wise limits, colour
  conservation, pole cancellation, and independence of the cut parameter `α`.

**What this leaves out**, each a follow-up item filed at close-out:

- massive coloured partons (the Catani–Dittmaier–Seymour–Trócsányi dipoles), so
  no top or massive-bottom external legs;
- QED/EW corrections and the `!a!` photon tag;
- matching to a shower (MC@NLO or POWHEG) and therefore any NLO event file;
- loop modes other than the bare `[QCD]` (`real`, `virt`, `LOonly`, …).
