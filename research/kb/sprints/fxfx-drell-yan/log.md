# fxfx-drell-yan log

## 2026-12-31
* **Creation**: Sprint folder created on the user's goal, "FxFx matched DY
  plus up to 2 jets at NLO", set after the nlo-fixed-order and one-loop-engine
  sprints closed.
* **Plan, stage 0 and stage A**: the manager (claude-code/claude-fable-5-2)
  wrote the sprint plan with its exit criteria, decisions F1 (the matched mode
  mirrors aMC@NLO in FKS sectors; the dipole implementation stays as the
  independent fixed-order check) and F2 (the reference setup: four massless
  flavours, no heavy-quark loops, anti-kT jets, Pythia 8), the dispatch notes
  (now with CI's hermetic job in a checkout without the submodule as part of
  every gate) and seven briefs: three surveys of aMC@NLO (S1 FKS, S2 the
  Pythia 8 counterterms and event generation, S3 FxFx), R0 (what the reference
  runs cost on this host), P5 (five-point integrals), V1 (the engine behind
  the command line, the loop model compiled in), J1 (jets). No person has
  approved F1 or F2; both stay `draft` and both are provisional until the
  surveys and R0 report. The designs of the FKS, matching and merging stages
  are written when the surveys are in.
* **Stage 0 and stage A dispatched** at `fc1ddeb`: S1, S2, S3, P5, V1 and J1
  each in a cloud session of its own (branches `claude/fxfx-<ID>`), R0 in a
  worktree on the manager's host (`fxfx/R0`).
* **R5 briefed and dispatched** on the manager's host (`fxfx/R5`): MadLoop
  points per helicity for the lepton-pair virtuals with one and two partons.
  It shares the host's four cores with R0, whose timings are read with that in
  mind.
