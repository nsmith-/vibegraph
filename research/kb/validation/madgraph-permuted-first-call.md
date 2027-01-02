---
type: Caveat
title: Grouped MadEvent sets scales on the unpermuted point
description: "Grouped DSIGPROC clusters and rejects the unpermuted PP while the matrix element reads P1; vibegraph clusters P1. A registered deviation (H1), with its measured size and reproducer."
status: draft
tags: [madgraph, madevent, scales, grouping, mlm, h1]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}]
sources:
  - {id: n07-h1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L539-L727", title: "Note 07 appendix, grouped MadEvent scales and rejects the unpermuted point"}
  - {id: n41-m1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L625-L757", title: "Note 41 M1 dump gates, the finding"}
  - {id: n41-m2, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L877-L1013", title: "Note 41 M2 dump gates, permuted P1"}
  - {id: n41-d2, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1215-L1414", title: "Note 41 D2 diagnosis, decisions and R1"}
  - {id: n41-m4, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1415-L1616", title: "Note 41 M4 (record fields on permuted events)"}
  - {id: n41-z2, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L3403-L3489", title: "Note 41 Z2, dumps against refdata-9"}
  - {id: mg-dsig, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/iolibs/template_files/super_auto_dsig_group_v4.inc#L805-L842", title: "MadGraph super_auto_dsig_group_v4.inc, DSIGPROC"}
---
# Grouped MadEvent sets scales on the unpermuted point

## Mechanism

In grouped output (`group_subprocesses True`, MadGraph's default), `DSIGPROC`
in `super_auto_dsig_group_v4.inc` (pinned tree `b7687064`, 3.7.1)[^mg-dsig]:

1. builds `P1 = SWITCHMOM(PP, PERMS(MAPCONFIG(ICONFIG)))` (`:805`), the channel's
   symmetry permutation of the sampled point;
2. mirrors `P1` when `IMIRROR = 2` (`:815-830`);
3. calls `update_scale_coupling(pp, wgt)` (`:842`), handing the **unpermuted**
   `PP` to the first `setclscales` call:

```fortran
      IF (VECSIZE_MEMMAX.LE.1.and.imode.ne.5) THEN ! no-vector (NB not VECSIZE_USED!)
            call update_scale_coupling(pp, wgt)
      endif
```

The matrix element and `REWGT`'s second `setclscales` call read `P1`. The first
call sets μR, sets `q2fact` (which `DSIG` evaluates the densities at before
`REWGT` runs), sets `q2bck`, and can reject the point (the `xqcut` test on every
clustering vertex with a jet daughter, `reweight.f:1066-1089`, or the 2 GeV
factorisation floor). `REWGT` returns 0 when the second call rejects, so a point
is kept only if both accept. Where the permutation is not the identity, the first
call clusters an event whose momenta do not match the flavour table and diagram
of `P1`[^n07-h1].

Non-grouped output is unaffected: `P1` is `PP` boosted, with no permutation
(`auto_dsig_v4.inc:125-127`).

## Where it occurs

From the generated `symperms.inc` and `config_subproc_map.inc`:
- When an identical-flavour and a mixed-flavour subprocess share a group:
  `u u > z u u` and `u d > z u d` both land in `P1_qq_zqq`, whose configs 2, 5, 6
  and 8 are integrated as the permutation `(1,2,3,5,4)` of configs 1, 3, 4 and 7;
  two of `u d`'s four diagrams sit on configs 2 and 8, where the swap exchanges
  the physical `u` and `d`.
- In `p p > e+ e- j j`, `P1_qq_llqq` (the `P2_qq_llqq` of the mixed card) maps 10
  of its 24 configs, and the mixed-flavour `q q'` subprocesses have half their
  diagrams on them.
- `t ↔ t~` in `p p > t t~ j`: thousands of permuted events, scales almost never
  different.

It is **not limited to flavour swaps**: with matching off, a channel whose only
permuted config swaps `u u`'s identical quarks rises 5.7% (18σ) once fixed,
while another channel of the same kind does not move. Which clustering path makes
the difference is not isolated; the channel-restricted re-cluster of the jet memo
(`reweight.f:662-679`) is the suspect, unconfirmed.

## Size

**MadGraph-only reproducer** (`research/upstream/madgraph-grouped-first-call-unpermuted/`):
`define q = u d; generate u q > z u q` at 13 TeV, grouped against
`group_subprocesses False`, and grouped with the one-line fix
`validation/madgraph/patches/first-call-unpermuted-momenta.patch`
(`update_scale_coupling(p1, wgt)`). Five seeds per variant, each in a freshly
generated directory, error the spread over seeds[^n07-h1]:

| card | grouped (pb) | non-grouped (pb) | grouped + fix (pb) | grouped vs non-grouped | fix vs non-grouped |
|---|---|---|---|---|---|
| `ickkw = 1`, `xqcut = 40` | 54.48 ± 0.14 | 56.14 ± 0.10 | 56.33 ± 0.13 | −3.0%, −9.8σ | +1.2σ |
| default (`ickkw = 0`, `dynamical_scale_choice = -1`) | 104.28 ± 0.34 | 108.60 ± 0.45 | 108.62 ± 0.35 | −4.0%, −7.6σ | 0.0σ |

So it reaches unmatched runs at MadGraph's default dynamical scale. Every grouped
MadEvent run whose output has non-identity symmetry permutations and uses
`dynamical_scale_choice = -1` is exposed, matched or not.

**On `pp_to_ll_0j2j_mlm`.** Almost all of the effect is in points only one side
keeps, which the per-event dumps cannot see:
- on MadEvent's kept events the weight factor `rewgt · αs^n(μR) · f₁f₂(μF)`
  formed on each side's own scales moves `@2` by −0.01% ± 0.10%;
- patching MadEvent itself to hand the first call `P1` raises `P2_qq_llqq` by
  0.33 ± 0.11 pb (+1.8%, 18.063 → 18.394 pb), and `P2_gg_llqq` does not move;
- so H1 is about +0.25% of that row's `@2`, through first-call
  rejections[^n41-d2]. Its place in the `@2` budget is in
  [mlm-at2-excess-decomposition](mlm-at2-excess-decomposition.md).

A weight-factor ratio computed from `RWBEG`'s `q2fact` fields is wrong: those are
the second call's output, which equals the first call's on only part of the
events, while `DSIG` reads the densities at the first call's `q2fact`. Read the
first call's `SCLOUT` record instead (the dump docstring says so).

On the dumps regenerated for `refdata-9`[^n41-z2]:
- `pp_to_ttx_0j1j_mlm`: 3744 permuted events, every one agreeing on every field;
  none with other first-call scales;
- `pp_to_ll_0j2j_mlm`: 160 permuted events, 83 agreeing, 77 with other
  first-call scales, all `@2` (58 `P2_qq_llqq`, 19 `P2_gg_llqq`); the harness's
  informational weight factor, MadEvent's over vibegraph's, spans 0.67–1.60, mean
  0.996 (`validation/manifest.toml`, the row's `integrals` note).

**The event record depends on `ickkw`.** With matching on, `<scales>`, the
resonances and colour come from the second call, which clusters `P1` on both
sides, and every record field agrees on the permuted events too[^n41-m4]. At
`ickkw = 0` there is no second call, so `SCALUP` and `AQCDUP` are the
unpermuted first call's while the record's legs are `P1`'s. Measured on
`uux_to_ccx_emmm_qcd0`: 4877 of 10 000 events are permuted and 323 of them
carry a scale that is not their own legs'. The spectrum's offset from
vibegraph's comes from there and from MadEvent's stale on-shell flags
([cluster-scale channel dependence](../scales-pdf/cluster-scale-channel-dependence.md#the-printed-scales-of-the-2--6-row)).

**A sextet decaying to four legs.** On the public toy, `ut ut > s6 > ut zt ut zt`
at 450 GeV a beam, one run was made twice at one seed, as MadGraph writes it and with the
first call handed `P1`. There are no densities and no α_s, so the two hold the same
10 000 events:
- 4958 events are permuted (the swap exchanges the two `zt`, and with them which `ut` each
  pairs with), and 4859 carry another scale than the corrected run's;
- vibegraph's clustering of the record's legs gives the corrected run's scale on all
  10 000 to 1e-9. Given the legs as the first call read them it gives the stock scale
  on 9818; on the other 182 MadEvent clusters with on-shell flags an earlier point left
  set. Nothing is left over;
- the mean μF/√ŝ is 0.4941 stock and 0.4998 corrected.

Five seeds of 10 000 events a side, unweighted means with the error from the spread:

| card | quantity | MadEvent stock | first call handed `P1` | vibegraph |
|---|---|---|---|---|
| fixed beams | σ (pb) | 15.566(12) | the same runs | 15.579(7) |
| | ⟨μF/√ŝ⟩ | 0.49395(3) | 0.49981(1) | 0.49980(1) |
| `p p`, NNPDF2.3, 6.5 TeV a beam | σ (10⁻⁴ pb) | 4.638(7) | 4.620(6) | 4.621(4) |
| | ⟨μF/√ŝ⟩ | 0.5339(4) | 0.5418(10) | 0.5412(10) |

So with densities the defect lowers the mean scale by 1.5% here and raises σ by 0.40(7)%
(paired by seed). A CMS card of this topology (card 114 of the v0.6 sweep, a heavy sextet)
shows the same sign and a larger size: 17.074(19) zb stock, 16.890(19) zb with the first
call handed `P1`, and 16.784(43) zb from vibegraph, five seeds each, so the defect is 1.1% of
that card's σ. The rest, 0.6%, is about two standard errors and not explained by it.

`sextet_event_scale` (hermetic; `sextet_scale_events_reference.json`, regenerated by
`pixi run generate-sextet-scale-events`) holds 163 of these events in `cargo test`.

## Decision and handling

H1 is documented, not reproduced and not refused (user decision). vibegraph
clusters both calls on the momenta the matrix element reads, which is the fixed
behaviour. Reproducing MadEvent would need its per-channel symmetry permutation
(`SYMCONF`, `PERMS(MAPCONFIG)`), which the integrand does not carry, since its
channels are its own diagrams; refusing would refuse the canonical matched card.
Under [the defect policy](madgraph-defect-policy.md) it is therefore a
registered deviation, listed with the other defects in
[madgraph-defects](madgraph-defects.md):
- the manifest notes of the affected rows name it;
- the per-event gates report permuted events as `info, permuted P1` and do not
  gate on them ([mlm-dump-oracle](mlm-dump-oracle.md));
- note 07 carries the upstream report draft; filing is the user's step
  ([madgraph-defect-reports-unfiled](../backlog/validation/madgraph-defect-reports-unfiled.md)).

A σ comparison against a grouped MadEvent reference with such permutations is
biased by a process-dependent amount (+1.8% on `P2_qq_llqq`, 3–4% in the
reproducer). Both scale paths involved are described in
[scales-pdf/mlm-scales](../scales-pdf/mlm-scales.md) and
[scales-pdf/clustering-configuration-draw](../scales-pdf/clustering-configuration-draw.md).

## Census of the banked rows

Every banked grouped row was checked on 2026-10-15
([sigma-h1-ickkw0-census](../sprints/sigma-h1-ickkw0-census/closeout.md)).

**When the first call can move σ.** It clusters when `ickkw > 0`, or
`xqcut > 0` (even at `ickkw = 0`), or `dynamical_scale_choice = -1` without
all three `fixed_*_scale` flags. Even then it moves σ only through a PDF
scale (`lpp ≠ 0`), an α_s-dependent coupling (μR), or a rejection.

**Which rows are affected.** The census regenerated each row through
`output` at the pin, read `symperms.inc`, and ran a same-seed unpatched
against patched screen:

| verdict | rows |
|---|---|
| identity permutations only | the llj family including the three llj MLM cards, `uux_to_epemg`, `ddx_to_epemg`, `gu_to_epemu`, `gux_to_epemux`, `pp_to_ll*`, `uux_to_uux`, `uux_to_ztg` |
| permuted, screen identical | the 2 → 2 rows (`pp_to_jj`, `pp_to_bb*`, `gg_to_gg`, `gg_to_ttx*`), where equal-mass swapped legs have equal p_T, and `pp_ttx_lep_dyn` |
| permuted, negligible | `uu_full` (−3.0e-5 of σ) and `uu_tt` (+1.5e-5; the permuted channels carry 0.28 % of σ), and `pp_to_ttx_0j1j_mlm` `@1` (+0.03 ± 0.11 pb over 19 paired seeds; the t ↔ t̄ swap leaves the clustering symmetric) |
| affected | `pp_to_ll_0j2j_mlm` (`P2_qq_llqq`, above) |

The R1 grouped reproducer moves +2.1 % under the same screen. Every banked
run took the scalar path (`vector_size = 1`), so the one-line patch covers
all of them. The census script is
`validation/madgraph/census_permuted_first_call.py`.

**The census is about σ, not about the record.** A fixed-beam row with no
α_s in its amplitude cannot move its σ, so it is absent from the table, and its
`SCALUP` can still be wrong: `uux_to_ccx_emmm_qcd0` is the measured case.
`bbx_to_ccx_emmm_qcd0` has the same final state and is unmeasured.

## Open

- **The vectorised path** (`vector_size > 1`): `DSIG_VEC` calls
  `update_scale_coupling_vec(all_p, …)` (`:312`) before `DSIGPROC_VEC` builds and
  mirrors `ALL_P1`, which is local and differently dimensioned, so the fix there
  moves the call after the mirror loop with a copy. Read, not measured, and no
  banked run takes it.
- **`validate_scales` cannot see H1.** Its replay searches the permuted twin
  configuration and never sees a first-call rejection
  ([validate-scales-replay-blind-to-h1](../backlog/validation/validate-scales-replay-blind-to-h1.md)).
- The clustering path behind the identical-quark channels.

Rejected candidates for the reproducer, which show no effect: `u u~ > e+ e- u u~`
alone (patched and unpatched bit-identical at one seed; its two permuted
configs carry 0.17% of σ), `g g > e+ e- u u~` and `t t~ j` (their swaps leave the clustering pairs
symmetric), and the same subprocesses written with `add process`, which land in
separate directories with no permutation.

[^mg-dsig]: `super_auto_dsig_group_v4.inc:805,842` at `b7687064`; note 07 quotes the mirror as `:814-826`; at the pin the `IMIRROR = 2` block is `:815-830`.
[^n07-h1]: Note 07 appendix, "`super_auto_dsig_group_v4.inc` — Direct Bug Found".
[^n41-d2]: Note 41, D2 diagnosis ("H1 is real, and lives in `P2_qq_llqq`") and D2 decisions.
[^n41-z2]: Note 41, Z2 "Dumps".
[^n41-m4]: Note 41 M4, per-event record gates on permuted events.
