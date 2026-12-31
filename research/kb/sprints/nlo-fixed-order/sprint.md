---
type: Sprint
title: "nlo-fixed-order: a fixed-order NLO QCD cross section by dipole subtraction"
description: "A [QCD] process line gives an NLO σ: Catani–Seymour dipoles for massless partons, correlated Borns, insertion operators, an analytic virtual for the single-quark-line class, gated hermetically first and against aMC@NLO last."
status: draft
active: false
tags: [nlo, subtraction, dipoles, feature, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-fable-5-2, at: 2026-12-30}
sources:
  - {id: design, resource: "../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: audit, resource: "audit.md", title: "nlo-fixed-order audit"}
---
## Goal and exit criteria

The user's instruction of 2026-12-30: plan and implement NLO support with Opus
dev agents, unit tests first, MadGraph validation towards the end, strategy
chosen from the bundle.

Exit criteria:

1. `vibegraph integrate` on `e+ e- > j j [QCD]` and on `p p > e+ e- [QCD]`
   prints an NLO cross section.
2. Every oracle row 1–10 of [the design](../../pipeline/nlo-subtraction-design.md#oracles-in-the-order-they-are-built)
   is a test in the hermetic layer (row 9 in the banked layer) and passes.
3. At least one banked aMC@NLO fixed-order row is compared, with the
   measurement recorded, and gated if it agrees. That is
   `nlo-generation-missing`'s `closes_when`.
4. No enforced cell of the existing validation layers moves.

## Scope

Decisions in force, all at `draft` (the manager's, unreviewed by a person):
[D1](decisions/D1-catani-seymour-massless-dipoles.md) dipoles, massless, fixed
order; [D2](decisions/D2-virtuals-behind-a-provider.md) virtuals behind a
provider, one analytic provider; [D3](decisions/D3-fixed-scales-and-colourless-cuts.md)
fixed scales, colourless cuts, the existing run card.

Backlog items claimed:

- `nlo-generation-missing` (closed and deleted; [close-out](closeout.md))

No draft PR carries the claim: the user's session instructions forbid opening a
pull request unasked. The work is on branch `claude/keen-lovelace-k3ytoj`.

`loop-level-ufo-models-unsupported` stays open: no loop UFO file is read.

Out of scope, to be filed at close-out: a general one-loop provider, massive
dipoles, a jet algorithm, aMC@NLO run cards, dynamical scales at NLO, NLO+PS
matching, EW corrections.

## Sessions

One deliverable each. The oracle a session is judged by is named in its brief;
where the oracle is more than a closed form, another session writes it (O1 for
X2, M1 for M2). Sessions on one line of the wave column run in parallel in
separate worktrees and are merged by the manager.

| Session | Agent type | Wave | Depends on | Deliverable | Design oracle rows |
|---|---|---|---|---|---|
| [K1](sessions/K1.md) | feature-dev (Opus) | 1 | — | dipole momentum maps and splitting kernels | 1, 2 |
| [C1](sessions/C1.md) | feature-dev (Opus) | 1 | — | colour-correlated Born `B_ik` | 3 |
| [C2](sessions/C2.md) | feature-dev (Opus) | 2 | C1 | `q`-contracted (spin-correlated) Born | 4 |
| [I1](sessions/I1.md) | feature-dev (Opus) | 2 | C1 | insertion operators `I`, `K`, `P` | 6 |
| [S1](sessions/S1.md) | feature-dev (Opus) | 3 | K1, C1, C2 | dipole enumeration and `ΣD`; the limit tests | 5 |
| [V1](sessions/V1.md) | feature-dev (Opus) | 3 | I1 | `VirtualProvider` and the analytic provider | 7 |
| [X1](sessions/X1.md) | feature-dev (Opus) | 4 | S1, I1, V1 | the NLO integrand at fixed beams | 8 |
| [O1](sessions/O1.md) | validation-dev (Opus) | 4 | — | the Drell–Yan closed-form oracle | (builds 9's reference) |
| [X2](sessions/X2.md) | feature-dev (Opus) | 5 | X1, O1 | the NLO integrand at proton beams | 9 |
| [M1](sessions/M1.md) | validation-dev (Opus) | 5 | — | aMC@NLO and MadLoop references, banked | (builds 11's reference) |
| [A1](sessions/A1.md) | feature-dev (Opus) | 6 | X2 | the dipole cut parameter `α` | 10 |
| [P1](sessions/P1.md) | feature-dev (Opus) | 6 | X2 | `[QCD]` in the proc card and the CLI | — |
| [M2](sessions/M2.md) | validation-dev (Opus) | 7 | P1, M1 | the MadGraph comparison, informational then gated | 11 |
| [H1](sessions/H1.md) | hygiene-dev (Opus) | 8 | all | hygiene review of the sprint's diff | — |

The manager closes out: the sprint record, the backlog, the Found entries.

## Rules for every session

- The design and the three decisions bind. A deviation stops the session.
- Formulae come from the paper's LaTeX source, cited by label in a comment-free
  way: the rustdoc of a kernel or operator names the paper equation it
  implements (that is a physics reference, not a plan reference).
- New code is additive. A session that finds it must change an existing
  evaluation, sampling or cut path stops and reports; nothing the existing gates
  measure may move.
- Each test states, in its doc comment, what error it would catch, and each
  session reports one mutation per new oracle (the change made, the test that
  failed) to show the test is not vacuous.
