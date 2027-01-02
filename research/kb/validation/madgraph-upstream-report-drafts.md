---
type: Audit
title: MadGraph upstream report drafts
description: "Index of the MadGraph defects this project found, each checked against the latest release (3.8.1), with a folder per defect under research/upstream/ holding its MadGraph-only reproducer and, if still present, a report draft; filing is the user's step, and upstream's response is recorded per report."
status: draft
tags: [madgraph, defects, upstream-report, mlm, h1]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-16}
sources:
  - {id: n41-15, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L191-L205", title: "Note 41 §1.5, MadGraph defects met on the way"}
  - {id: n41-m0, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L489-L522", title: "Note 41 M0, the ipdgcl and vec_igraph censuses"}
  - {id: n41-r1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1375-L1414", title: "Note 41 R1, the MadGraph-only reproducer for H1"}
  - {id: n07-h1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L539-L727", title: "Note 07 appendix, the H1 finding and its first draft"}
  - {id: n07-older, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L367-L538", title: "Note 07 appendix, the AQCDUP, rambo.py and ALOHA P1D drafts"}
  - {id: mg381, resource: "https://github.com/mg5amcnlo/mg5amcnlo/tree/a5b17913ef0b6e1c872016f94d0fb610207dab47", title: "MadGraph5_aMC@NLO v3.8.1 (tag commit a5b17913, 2026-10-09)"}
  - {id: mg381-dsig, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/madgraph/iolibs/template_files/super_auto_dsig_group_v4.inc#L819-L857", title: "3.8.1 DSIGPROC: P1, the mirror and the first update_scale_coupling call"}
  - {id: mg381-rw1138, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/reweight.f#L1138-L1147", title: "3.8.1 reweight.f, the scalefact block"}
  - {id: mg381-setcuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/setcuts.f#L944-L958", title: "3.8.1 setcuts.f, setxqcuts"}
  - {id: mg381-cuts, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/cuts.f#L639-L650", title: "3.8.1 cuts.f, the Durham-kT NMASSLESS count"}
  - {id: mg381-addm, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/madgraph/iolibs/template_files/addmothers.f#L100-L116", title: "3.8.1 addmothers.f, lconfig"}
  - {id: mg381-banner, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/madgraph/various/banner.py#L1821-L1831", title: "3.8.1 banner.py, RivetCard.setWeightName"}
  - {id: mg381-rewgt, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/reweight.f#L1534-L1538", title: "3.8.1 reweight.f, rewgt's jet labels"}
  - {id: mg-pr428, resource: "https://github.com/mg5amcnlo/mg5amcnlo/pull/428", title: "mg5amcnlo PR #428, fix the dead $ veto on outgoing-fermion propagators"}
  - {id: mg381-cuts-orient, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/a5b17913ef0b6e1c872016f94d0fb610207dab47/Template/LO/SubProcesses/cuts.f#L24-L98", title: "3.8.1 cuts.f, PASSCUTS per beam orientation (CUTS_ORIENT)"}
  - {id: mg-pr462, resource: "https://github.com/mg5amcnlo/mg5amcnlo/pull/462", title: "mg5amcnlo PR #462, fix #453 (3.8.2)"}
  - {id: mg-pr463, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/010a59f1c39376d4ebff123e503f888e04efdbc0", title: "mg5amcnlo PR #463 merge, the #456 refusals (3.5.18)"}
  - {id: mg-pr465, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/61e680834eb9f265405389f2b6b36425c30b66ed", title: "mg5amcnlo PR #465 merge, fix #457 (3.5.18)"}
  - {id: mg-ebbdc97, resource: "https://github.com/mg5amcnlo/mg5amcnlo/commit/ebbdc974c7f697071cf3a90f0981a3047c4597b4", title: "mg5amcnlo commit ebbdc974, move back to refine_grid=False"}
---
# MadGraph upstream report drafts

The MadGraph5_aMC@NLO defects this project found, each checked against the
latest release. Each defect has a folder under `research/upstream/` that needs
nothing from vibegraph. It holds:
- the MadGraph-only reproducer;
- a `README.md`: what it shows, the versions tested with exact commands and
  expected against actual output, file and line, root cause marked verified or
  inferred, and status;
- a `report-draft.md`, if the defect is still present upstream.

**Six reports were filed on 2026-10-19, as
[#453](https://github.com/mg5amcnlo/mg5amcnlo/issues/453) to
[#458](https://github.com/mg5amcnlo/mg5amcnlo/issues/458)**; the index row gives each
link. The user chose not to file the unreachable `addmothers` one, nor, for now,
the low-priority `AQCDUP` and `rambo.py` ones, whose drafts stay ready in their
folders. **Upstream answered all six by 2026-10-25**: five are fixed on
the development branches and #456 was closed as an unsupported setup, now
refused ([Upstream response](#upstream-response)). Filing is the
user's step
([madgraph-defect-reports-unfiled](../backlog/validation/madgraph-defect-reports-unfiled.md)).
A filed report's link goes in its row below. What each defect means for this
crate is in the register, [madgraph-defects](madgraph-defects.md).

## Index

Lines are 3.8.1's. Upstream asked whether the latest LTS (3.5.17) and the
latest release (3.8.1) are affected, so both columns are given.
- "ran": the reproducer was run on 3.7.1, 3.5.17 and 3.8.1, with output in the
  folder's README.
- "read": source only.

Severity is set in each draft's front matter, with a one-line reason. It runs
from 1 (most severe) to 9. Each draft's front matter is not part of the posted
issue.

| defect | folder | severity | 3.5.17 (LTS) | 3.8.1 | file:line (3.8.1) | draft | filed |
|---|---|---|---|---|---|---|---|
| H1: grouped first `setclscales` on the unpermuted point | [`madgraph-grouped-first-call-unpermuted`](../../upstream/madgraph-grouped-first-call-unpermuted/README.md) | 1 high | not affected (ran; the call came in 3.6.0) | affected (ran) | `super_auto_dsig_group_v4.inc:856` | yes | [#453](https://github.com/mg5amcnlo/mg5amcnlo/issues/453), fixed for 3.8.2 |
| `scalefact` skipped with only `fixed_fac_scale1` set | [`madgraph-fixed-fac-scale-precedence`](../../upstream/madgraph-fixed-fac-scale-precedence/README.md) | 2 medium | affected (ran) | affected (ran) | `reweight.f:1138` | yes | [#454](https://github.com/mg5amcnlo/mg5amcnlo/issues/454), fixed for 3.5.18 and 3.8.2 |
| `setxqcuts` tests `iforest(2)` twice | [`madgraph-setxqcuts-duplicate-test`](../../upstream/madgraph-setxqcuts-duplicate-test/README.md) | 6 low | affected (ran) | affected (ran) | `setcuts.f:948-951` | yes | [#458](https://github.com/mg5amcnlo/mg5amcnlo/issues/458), fixed for 3.5.18 |
| `NMASSLESS` `.and.`/`.or.` precedence (`ktdurham`, `ptlund`) | [`madgraph-nmassless-precedence`](../../upstream/madgraph-nmassless-precedence/README.md) | 3 medium | affected (ran) | affected (ran) | `cuts.f:643-644`, `:745-746` | yes | [#455](https://github.com/mg5amcnlo/mg5amcnlo/issues/455), fixed for 3.5.18 |
| `addmothers` compares `igraphs(1)` to a stale loop index | [`madgraph-addmothers-stale-index`](../../upstream/madgraph-addmothers-stale-index/README.md) | 9 trivial | not affected (read; no such code) | present, unreachable at runtime (read) | `addmothers.f:115` | yes (code quality) | not filed (user's decision, 2026-10-19) |
| `RivetCard.setWeightName` `.str(…)` | [`madgraph-rivet-setweightname`](../../upstream/madgraph-rivet-setweightname/README.md) | 5 low | affected (ran, code level) | affected (ran, code level) | `banner.py:1831` | yes | [#457](https://github.com/mg5amcnlo/mg5amcnlo/issues/457), fixed for 3.5.18 |
| `rewgt` keeps a non-jet leg's stale `ipdgcl` | [`madgraph-rewgt-stale-ipdgcl`](../../upstream/madgraph-rewgt-stale-ipdgcl/README.md) | 4 medium | affected (ran) | affected (ran) | `reweight.f:1537-1538` | yes | [#456](https://github.com/mg5amcnlo/mg5amcnlo/issues/456), closed as unsupported; setup refused for 3.5.18 |
| `checkbw` keeps on-shell flags set under another configuration | [`madgraph-checkbw-stale-on-shell-flags`](../../upstream/madgraph-checkbw-stale-on-shell-flags/README.md) | medium, unranked | not checked | not checked; 3.7.1 affected (ran) | `cluster.f:421` at 3.7.1 | yes (run the LTS or the latest release before filing) | not filed |
| `isoEM = T` compares the electromagnetic sum with the limit of the entry before | [`madgraph-isoem-nearest-neighbour`](../../upstream/madgraph-isoem-nearest-neighbour/README.md) | medium, unranked | affected (ran, 3.5.18) | affected (ran, 3.8.2) | `cuts.f:1271` at 3.8.2 | yes | not filed |
| ALOHA `P1D`: `$` never vetoes `FFV2P1D_1` | [`madgraph-aloha-p1d-flipped-fermion`](../../upstream/madgraph-aloha-p1d-flipped-fermion/README.md) | — (fixed) | not affected (ran; no `P1D` for `$`, fix backported) | **fixed** (ran), PR #428 | `create_aloha.py:263-280` | no | n/a |
| `AQCDUP`/`AQEDUP` divide by `3.1415926` | [`madgraph-aqcdup-truncated-pi`](../../upstream/madgraph-aqcdup-truncated-pi/README.md) | 7 low | affected (ran) | affected (ran) | `unwgt.f:768-769` | yes | not filed (user's decision, 2026-10-19: priority too low for now) |
| mirrored beam ordering cut in the sampled frame at `ebeam1 ≠ ebeam2` | [`madgraph-mirrored-cut-unequal-beams`](../../upstream/madgraph-mirrored-cut-unequal-beams/README.md) | medium, unranked | affected (read) | **fixed** (read; `CUTS_ORIENT`) | `cuts.f:24-98` (the fix); 3.5.17 `super_auto_dsig_group_v4.inc:467`, `:472` | yes (asks for the LTS backport; reproducer not yet run) | not filed |
| `get_betaz`: the centre-of-mass-to-lab boost cancels to the proton mass | [`madgraph-get-betaz-cancellation`](../../upstream/madgraph-get-betaz-cancellation/README.md) | low, unranked | affected (ran, code level) | affected (ran, code level) | `unwgt.f:151-155` | yes | not filed |
| `rambo.py` massive overflow warning tests `iwarn[4] > 5` | [`madgraph-rambo-massive-overflow-warning`](../../upstream/madgraph-rambo-massive-overflow-warning/README.md) | 8 trivial | affected (ran, code level) | affected (ran, code level) | `rambo.py:218` | yes | not filed (user's decision, 2026-10-19: priority too low for now) |

## Upstream response

Olivier Mattelaer answered every filed report between 2026-10-20 and
2026-10-25. The fixes were read in the upstream repository on 2026-10-26.
Nothing is released yet: 3.5.18 (LTS) and 3.8.2 are development branches.

| issue | outcome | against the draft | 3.5.18 branch | 3.8.2 branch |
|---|---|---|---|---|
| #453 H1 | fixed, [PR #462](https://github.com/mg5amcnlo/mg5amcnlo/pull/462) | the draft's scalar fix, plus the vectorised path the draft left untested | not needed (LTS unaffected) | yes |
| #454 `scalefact` | fixed | identical | yes | yes |
| #455 `NMASSLESS` | fixed, PR #461 | identical, both places | yes | not yet |
| #456 `rewgt` | closed as an unsupported setup; refused | no code fix: refusal at launch and at the first `setclscales` | yes | not yet |
| #457 Rivet | fixed, PR #465, with unit tests | broader; the draft's fix would have named the weight `30.0`, not `30.000` | yes | not yet |
| #458 `setxqcuts` | fixed, PR #464 | identical | yes | not yet |

"Not yet" is the 3.8.2 branch at `e76e9458` on 2026-10-26. The #458 issue page
says it closes once the fix reaches `3.x`, so the LTS fixes are expected to be
merged forward before 3.8.2 is released.

- **#456.** The maintainer called the report a false positive. A massless `b`
  outside the jet definition has no collinear regulator under MLM, so the
  setup is unphysical and should be refused. The user accepted this. By
  reading, the new launch check also refuses a massless `b` that appears only
  as a decay product, which is finite and not merged. vibegraph's refusal is
  [mlm-massless-non-jet-quark-accepted](../backlog/feature/mlm-massless-non-jet-quark-accepted.md).
- **#457.** The maintainer says `Weight_MERGING=%.3f` is the HepMC name that
  `MG5aMC_PY8_interface` writes. That interface is outside the MadGraph
  repository and was not checked here.
- **#453.** PR #462 also keeps `q2bck` per event in the vectorised path and
  fixes a `coupl.inc` sizing crash at `vector_size > 1`. It reports grouped σ
  about 3 % low before the fix, against 3.7–3.9 % here.

Each folder's README gives the commits.

## Versions

| | tag | commit | date |
|---|---|---|---|
| pinned | `v3.7.1` | `b7687064` | 2026-04-29 |
| latest LTS | `v3.5.17` | `4492b3e3` | 2026-10-09 |
| latest | `v3.8.1` | `a5b17913` | 2026-10-09 |

- **Latest release.** `v3.8.1` is the highest tag on the GitHub repository and
  its default-branch head. Launchpad's newest tarball is
  `MG5_aMC_v3.8.1.tar.gz`. Both were checked on 2026-10-16.[^mg381]
- **How the trees were installed.** Both are shallow clones of their tags,
  run with the `madgraph` pixi environment's Python 3.11 and gfortran. The
  pinned submodule was not touched.

## MadGraph's policy on AI-assisted reports

MadGraph publishes no written policy on AI-assisted reports (checked on
2026-10-16). The places checked:
- the repository's README, which sends bugs to Launchpad or GitHub issues;
- the absence of any CONTRIBUTING or agent-rules file;
- the Launchpad project, bugs and answers pages;
- a web search.

The user then asked upstream directly, in
[mg5amcnlo/mg5amcnlo#452](https://github.com/mg5amcnlo/mg5amcnlo/issues/452)
(2026-10-17). Olivier Mattelaer replied that AI-found bugs are welcome, with
two requests:
- **One problem per issue.**
- **Test against the latest LTS (3.5.x, now 3.5.17) or the latest release
  (now 3.8.1).** Say whether one, both or neither is affected.

Each `report-draft.md` is therefore written as one GitHub issue for the user to
review and post. Each opens with an "Affected versions" line for 3.5.17 and
3.8.1, and ends in an `Assisted-by: claude-code:claude-opus-5-5` line that the
user can keep or reword.

## Found while checking

These are new findings from this check. Neither has a report draft.

- **3.8.1's refine change moves grouped σ.** `ebbdc974` (`keep_grid_for_refine`
  `True → False` in `gen_ximprove_v4`, merged through 3.5.16 into 3.8.0)
  raises 3.8.1's grouped σ on `u q > z u q` by about 2 % in every channel,
  including the unpermuted `G3`. Non-grouped σ is unchanged: bit-identical per
  seed to 3.7.1 at the default card.
  - The step was located by bisecting the first-parent merges between the two
    tags at fixed seed 11: 109.63 → 110.78 pb at merge `31c57a65e`.
  - Reverting `e9576dbce` (the mirror-cuts fix) leaves 3.8.1 bit-identical.
  - Restoring `keep_grid_for_refine = True` on 3.8.1 brings the fixed grouped
    output back onto non-grouped: 108.65 ± 0.32 against 108.60 ± 0.45 pb over
    five seeds.
  - 3.5.17 (LTS) carries the same `keep_grid_for_refine = False`. There it
    puts grouped σ 1.5 % above non-grouped at the default card and 2.1 % above
    with MLM. Restoring it brings the two within 0.6 % (−1.2σ).
  - Which of the two settings integrates correctly is not established. With
    `keep_grid_for_refine = True` the two outputs agree. This bears on the
    default-survey under-integration candidate already filed under
    [madgraph-defect-reports-unfiled](../backlog/validation/madgraph-defect-reports-unfiled.md).
- **`fixed_fac_scale1/2` and `dsqrt_q2fact1/2` index process legs, not beams,
  in a mirrored subprocess.** In 3.8.1's generated `auto_dsig1.f`, beam 2's
  parton in the mirror (`IB(1) = 2`) is evaluated at `DSQRT(Q2FACT(1))`. The
  run card's comment says "fixed fac scale for beam 1". With one scale fixed
  this is not beam-symmetric: σ(`T,F`) ≠ σ(`F,T`) for `p p > z`, even with the
  `reweight.f:1138` fix.

[^mg381]: MadGraph5_aMC@NLO v3.8.1, tag commit `a5b17913`.
