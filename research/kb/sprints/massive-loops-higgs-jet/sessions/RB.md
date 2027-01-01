---
type: Session Brief
title: "RB: MadGraph cross sections for the loop-induced rows and the five-flavour jet row"
description: "Reference cross sections with seeds: p p > h j through the top loop in the document's setup, p p > a a through quark boxes, and five-flavour Drell-Yan with one jet at NLO."
status: draft
agent: validation-dev (Opus)
depends_on: []
closes: []
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
---
Binding: [the sprint](../sprint.md), decision [G1](../decisions/G1-scope-and-targets.md),
[the dispatch notes](dispatch.md), `AGENTS.md`. The file and line references below are
from a scan of the tip, not from a build: check each before you rely on it, and say in
your report where the brief was wrong.

You banked the fixed-order rows of the last sprint and know aMC@NLO's totals must be
read by points, with seeds. First `git fetch origin feat-nlo && git merge --no-edit
FETCH_HEAD` into your branch; your report for this sprint is
`research/kb/sprints/massive-loops-higgs-jet/sessions/RB-report.md`.

**Consent.** You may set `VIBEGRAPH_FETCH_CONSENT=1` for **one** thing: the public
set `PDF4LHC15_nnlo_mc`, through `validation/pdf/fetch.sh PDF4LHC15_nnlo_mc`
([G1](../decisions/G1-scope-and-targets.md), point 5). If the script does not know
the set, add it to the script with its checksum pinned as the other sets are, and
say so. Nothing else is fetched.

**Bank, in this order, each row with its cards, seeds, per-seed values and the
command in `validation/nlo/` beside the existing rows** (a reference file of the
same shape as `amcatnlo_sigma_reference.json`, a new one for the loop-induced
rows):

1. **`p p > h j [noborn=QCD]`, the document's setup**
   ([arXiv:2005.07762](https://arxiv.org/abs/2005.07762), section 2): 13 TeV,
   `m_H = 125`, `m_t = 173.2`, the top alone in the loop (`loop_sm-no_b_mass`;
   check that b does not couple), `PDF4LHC15_nnlo_mc` with its own α_s,
   `μ_R = μ_F = sqrt(m_H² + p_T(H)²)` (not one of MadGraph's presets: it needs the
   user scale in `setscales.f`; keep the change as a patch file), an on-shell
   Higgs, five flavours in the proton, **no jet cut**, and a generation cut on the
   Higgs `p_T` (`pt_min_pdg = {25: 400}`, or the equivalent). The cumulative
   cross section above 400, 450, ..., 1250 GeV, five seeds, unweighted mean with
   the spread. The document's table 1 gives, in fb: 11.9, 6.5, 3.7, 2.1, 1.28,
   0.79, 0.49, 0.32, 0.20, 0.135, 0.090, 0.061, 0.041, 0.029, 0.0199, 0.0139,
   0.0098, 0.0070. Say how yours compare and, if they differ beyond the table's
   rounding, which setting you suspect, before anyone else reads them. Separate
   runs in slices of `p_T` are fine if one run cannot reach 1250 GeV. Also the
   split by initial state (`g g`, `q g`, `q q~`) at 400 GeV.
2. **The same at tree level in the heavy-top limit**, with the effective vertex
   (the submodule has `models/hgg_plugin`; MadGraph's `heft` model if the pinned
   checkout can load it): the table's column is 32, 21, 14.2, 9.8, 6.8, 4.9, 3.5,
   2.6, 1.90, ... fb. This checks the setup without any loop. State the value of
   the effective coupling used and how it is fixed.
3. **`p p > a a [noborn=QCD]`** at 13 TeV, five massless flavours in the loop
   (`/ t`), both photons with `p_T > 40` GeV and `|η| < 2.5`, fixed scale
   `m_Z`, `NNPDF30_nlo_as_0118_nf_4` (already consented and on your machine): five
   seeds. A small row, for the session that builds loop-induced leading order.
4. **Five flavours at NLO**: `p p > e+ e- j [QCD]` with `loop_sm-no_b_mass`,
   b in the proton and the jets, the top in the loops, otherwise the setup of the
   banked `nlo_dy13_4f_j_ptj30` row, at fixed order, read by points, five seeds.
   It needs a five-flavour PDF set: `PDF4LHC15_nnlo_mc` is one, use it. Also the
   same card with `/ t` refused or accepted by aMC@NLO, as it turns out, on
   record.

Give the cost of each row in core-hours before starting the long ones, and hand
back after row 1 and again at the end: other sessions wait on row 1.
