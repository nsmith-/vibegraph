---
type: Caveat
title: "MadGraph 2.4.0–2.6.0 drops MLM's PDF compensation, so references from those versions read low"
description: "In 2.4.0–2.6.0, rewgt's second setclscales call overwrites q2bck with the lowered scale, so MLM's PDF ratio back to the hard scale is lost. Fixed in 2.6.1; vibegraph follows the fix."
status: draft
tags: [madgraph, defects, mlm, pdf, scales, reference, cms-gridpacks]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-23}
sources:
  - {id: sprint, resource: "../sprints/v041-campaign-blockers/sprint.md", title: "Sprint O record, card 986"}
  - {id: register, resource: "madgraph-defects.md", title: "MadGraph defects found by this project"}
  - {id: policy, resource: "madgraph-defect-policy.md", title: "Policy for MadGraph defects"}
---
# MadGraph 2.4.0–2.6.0 drops MLM's PDF compensation

Found by `vg-sprint-O-physics` on 2026-12-23, tracing card 986's excess
(DYJets_HT-70to100, a 2.4.2 gridpack, 1.35× MadGraph). By the user's decision
of 2026-12-23, it is a registered reference deviation: vibegraph keeps the
fixed behaviour and does not emulate the bug.

## Mechanism

Line numbers are MadGraph 2.4.3's (`Template/LO/SubProcesses/`) unless marked
3.7.1.

1. **First call.** MadEvent's cut routine calls `setclscales(p)` per event
   (`cuts.f:1012`).
   - It sets the central factorization scale when `q2fact` is zero
     (`reweight.f:942`) and saves it in `q2bck` (`reweight.f:955`).
   - Under MLM with `pdfwgt = T`, it then lowers `q2fact` to the first
     clustering scale, `min(pt2ijcl(jfirst), q2fact)` (`reweight.f:1009`), so
     `DSIG` evaluates the PDFs at the jet's kT.
2. **The PDF ratio.** `rewgt` multiplies in a PDF ratio along each parton line,
   with the upper scale `min(pt2ijcl(n), q2bck(j))` (`reweight.f:1418`) and
   `q2bck(j)` at `jlast`. That ratio carries the PDFs back to the central scale.
3. **Second call.** Before the ratio, `rewgt` calls `setclscales(p)` again
   (`reweight.f:1216`). `q2fact` is no longer zero, so the central-scale branch
   is skipped, and `q2bck = q2fact` overwrites the saved central scale with the
   lowered one.
4. **The effect.** Both scales of the ratio now sit at the low scale, so the
   ratio is about 1. The PDFs stay at the clustering scale, uncompensated.

**The fix in 3.7.1:** `setclscales(p, keepq2bck, ivec)` (3.7.1 `reweight.f:555`)
resets `q2bck` only when `keepq2bck` is false (3.7.1 `reweight.f:1141`). `rewgt`
calls it with `.true.`, commented "preserve q2bck" (3.7.1 `reweight.f:1465`);
the first call passes `.false.` (3.7.1 `reweight.f:1907`). The UpdateNotes for
2.6.1 (12/12/17) read: "Fix a bug in matching/merging forbiding the pdf
reweighting for some processes (since 2.4.0)".

**Reproducer:** save and restore `q2bck` around `rewgt`'s call, in 2.4.3's
`reweight.f` (or the copy in any generated process). The anchor line is unique:
`      if(.not.setclscales(p)) then ! assign the correct id information.`

```
@@ -1139,6 +1139,7 @@
       real*8 PI
       parameter( PI = 3.14159265358979323846d0 )
 
+      double precision q2sav(2)
       logical setclscales
       integer mapconfig(0:lmaxconfigs), this_config
       integer iforest(2,-max_branch:-1,lmaxconfigs)
@@ -1213,6 +1214,8 @@
       endif
 
 
+      q2sav(1)=q2bck(1)
+      q2sav(2)=q2bck(2)
       if(.not.setclscales(p)) then ! assign the correct id information.
          write(*,*) "Fail to cluster the events from the rewgt function"
          stop 1
@@ -1222,6 +1225,8 @@
 
 
 c     Store pdf information for systematics studies (initial)
+      q2bck(1)=q2sav(1)
+      q2bck(2)=q2sav(2)
 c     need to be done after      setclscales since that one clean the syscalc value
       if(use_syst)then
          do j=1,2
```

## Which references are affected

- **Versions:** MadGraph 2.4.0 through 2.6.0.
- **Condition:** `ickkw = 1` with `pdfwgt = T` (the MLM default) and a dynamical
  factorization scale.
  - `fixed_fac_scale = T` should be unaffected: the code restores `q2fact` from
    `q2bck` there. That is read from the code, not measured.
  - `ickkw = 2` goes through the same code; it is not measured.
- **Multiplicities:** every one with at least one QCD clustering. A 0-jet
  multiplicity has no reweighting vertex.
- **Direction:** the reference σ is low.
- **CMS survey:** the 2.4.2 gridpack family is affected; 2.6.5 and 2.9.x are not.

## Size

The bias is the event average of the dropped Π f(x, μ_F)/f(x, kT) over the
reweighted parton lines. It grows:
- **with jet multiplicity;**
- **as the clustering scales fall against the hard scale** (low xqcut, low HT);
- **with how fast the PDFs evolve at the card's x:** small x, gluon and sea give
  a large effect; valence or high x give a small one, possibly of the other
  sign.

There is no closed form. To predict it for a card, rerun the reference's
MadGraph version with and without the patch. On card 986 the
unpatched/patched ratio is 1.04, 1.25 and 1.40 at @1–@3 (the campaign read
vibegraph/MG = 1.046, 1.262 and 1.445). Other 2.4.2 MLM cards read about 1.03.

## Evidence

All runs are local to `vg-sprint-O-physics`, on card 986 reduced to e+e-, with
NNPDF23_lo_as_0130_qed on every side. σ in pb; MG values are sums of
`P*/G*/results.dat` after survey and refine.

**Provenance:**
- MG 2.4.3 is the launchpad `lts/2.4.x` tarball; 2.4.2 is no longer
  downloadable, and 2.4.3's notes list no change to cuts, matching or scales.
- MG 3.7.1 is the pinned submodule.
- vibegraph is main 59df3434.
- Inputs: valdb `steering/card-986-inputs` ff2b7a3, with the CMS
  `restrict_ckm_no_b_mass.dat`.

The card as written, HT 70–100:

| | MG 2.4.3 | MG 2.4.3 patched | MG 3.7.1 | vibegraph |
|---|---|---|---|---|
| @1 | 33.05 ± 0.30 | 34.40 ± 0.43 | 34.89 ± 0.30 | 34.75 ± 0.23 |
| @2 | 113.60 ± 0.61 | 142.36 ± 0.71 | 141.40 ± 0.63 | 140.75 ± 1.77 |
| @3 | 129.20 ± 0.78 | 181.41 ± 0.97 | not run | 180.0 ± 3.3 |

The vibegraph @3 value is a pilot-stage estimate from a stopped run. A second
run's running estimate, before it died, was the same (about 180.2 pb).

Bisection with the HT cut removed (2.4.3 / 3.7.1):

| variant | @1 | @2 |
|---|---|---|
| card as written | 991.1 / 1322.6 | 725.2 / 1000.5 |
| `ickkw 0`, `xqcut 0`, `ptj 10`, `mmjj 10`, fixed scales | 888.4 / 890.6 | 555.1 / 551.6 |
| `ickkw 0`, dynamical scale −1 | 877.5 / 880.4 | 481.5 / 482.4 |
| `ickkw 1`, `pdfwgt F` | 1146.4 / 1166.8 | 803.4 / 801.8 |

Only `pdfwgt T` separates the versions. The matrix elements, the PDF, the cuts,
the HT window, the clustering scale and the xqcut veto agree.

**Not measured:** card 986 itself against a corrected reference. Its gridpack
ships no Fortran, so a corrected reference means regenerating a 0–4-jet survey
that took CMS 49 h on a cluster. vibegraph's batch run of the card took
15.85 GB and 13.8 h per seed. The user closed the card on this evidence
without that gate.
