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
* **Audit** written from an Explore survey of the seams NLO events meet
  ([audit](audit.md)). What it changes in the plan: unweighting and emission
  assume positive weights and the writer cannot put attributes on `<event>`,
  which is work that needs no design from the surveys, so **G1** (signed
  weights) is briefed and dispatched now in a cloud session of its own. A bare
  Born draw and the combination of the parts at one Born point wait for S1.
* **A four-flavour PDF set**: R0 found none on the host and asked before
  setting the fetch script's consent variable. The manager allowed that one
  set (`NNPDF30_nlo_as_0118_nf_4`) through the repository's script: a public
  set from the LHAPDF server, not committed. Recorded here because the consent
  variable stands for the owner's.
* **The user's message**: "Consider also https://arxiv.org/abs/2502.08053 for
  minimizing negative weights" (ARCANE reweighting, demonstrated on
  `e+ e- > q q~ + 1 jet`). The plan gains a stage E and a survey, **S4**,
  dispatched in a cloud session of its own. The manager's reading, to be
  confirmed by S4: the standard construction first, since it has the oracles,
  with the seam the technique needs kept open in the matching design.
