---
type: Session Report
title: "D2 report: resonance lines and event scale with diquarks, and the merged parameter"
description: "Events with an on-shell diquark list MadEvent's status-2 lines and colours, replayed on 180 of its events; two colour records Pythia rejects are departed from on purpose. The sextet's scale differs because grouped MadEvent's first clustering reads unpermuted momenta: every one of 10 000 events is explained, and with densities the effect is 1.5% on the mean scale and 0.40% on sigma. A card that leaves out a merged parameter binds as in MadGraph."
status: draft
tags: [lhe, resonance, colour, diquark, sextet, scales, param-card, madevent, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Branch `sprint-p/D2` off e110dc4. MadGraph 3.7.1 and the public toy
`vibegraph_toy_diquark_UFO` throughout; Pythia 8.312.

## What changed

- **Resonance lines** (7d8b9b9, 4597fc4, 522dd6e, 25a5ccb). New `lhef/resonance_color.rs`
  gives a resonance its colour lines from the legs below it, with the `ε` vertex and the
  sextet. A line that cannot be written no longer removes the others.
- **Event scale** (727dd03, 11e838b). No production code changed. New
  hermetic test `sextet_event_scale` against MadEvent's own events.
- **Merged parameter** (5c6c642), in `ufo/bind.rs`: a later member of a merged group that
  the card leaves out follows the first.
- **25a5ccb alone** is the decision to leave the nested `d3~` out (P21); reverting it
  restores MadEvent's record.

Files outside the brief's list, approved: `lhef/build.rs`, `lhef/mod.rs`,
`generate/source.rs`, `generate.rs`, `generate/resonance_replay.rs`, the two generators
under `validation/madgraph/`, `pixi.toml`, and `docs/src/cli/overview.md` (one sentence on
the merged parameter).

## Resonance lines

**The defect on the starting commit.** 2000 events of each toy chain at seed 1. Every
event of the single-sextet, single-triplet, sextet-pair and triplet-pair rows (1991, 1991,
1992 and 1993 accepted points) is written without a resonance line, and 267 of 1986 where a
sextet decays to a pair. All of them carry their lines now.

**Replay.** `diquark_events_carry_the_resonance_lines_madevent_writes` (hermetic) puts
180 MadEvent events, 90 patterns from nine processes, through the writer: PDG code,
mothers and both colour slots agree for every line but the nested `d3~`. The test holds
that one by row and PDG code: any other missing line, a single triplet or a sextet
included, fails it, and the event must be counted under the warning that names Pythia.

**Joint distribution of the mother records.** Five seeds of 10 000 events a side, a homogeneity
χ² between the two sides over the patterns:

| row | χ²/dof | p |
|---|---|---|
| nested | 3.2/3 | 0.36 |
| single sextet | 0.1/1 | 0.73 |
| sextet pair | 0.8/3 | 0.86 |
| single triplet | 2.7/1 | 0.10 |
| triplet pair | 0.8/3 | 0.85 |
| sextet to a pair | 3.5/2 | 0.18 |

Seed-to-seed p within a side is 0.06 to 0.97, and the resonance masses agree (KS p 0.07 to
1.0). Patterns are compared up to an exchange of identical legs: in "sextet to a pair"
MadEvent always puts the same one of two identical `ut` with each `zt`, and vibegraph uses
both, as it did on the starting commit. This comparison is from scratch runs made before
522dd6e and 25a5ccb, which change no line of these rows but the nested `d3~`; it is not a
committed gate.

**Where the record departs from MadEvent's**, under the rule "MadEvent's record, except
where Pythia rejects it". Both are in `events/resonance-records.md` and
`validation/madgraph-defects.md`.

1. *A diquark between two `ε` vertices*, `bt > ut~ d3~, d3~ > ut dt`: the `d3~` line is
   left out. The case is wider than the one the decision was taken on. It fails whenever a
   quark that comes out beside the diquark ends the line of one of its daughters, and that
   includes a `bt` that is off shell and not listed, where Pythia hangs. The same criterion
   covers both; a gluon beside the diquark is no problem, nor is a single diquark.
2. *A pair made by gluons*, `g g > d3 d3~`: MadEvent gives the two diquarks the gluons' own
   labels. They now share one new line. The toy has no gluon, so this was measured on a
   scratch copy with a QCD vertex for `d3` and is pinned by unit tests only.

Pythia 8.312 at hadron level, every event in a process of its own:

| events | MadEvent's file | vibegraph's file |
|---|---|---|
| nested, `bt` listed | 300 of 300 rejected | 300 of 300 read |
| nested below an unlisted `bt`, `dt dt~ > ut~ d3~ dt~` and `ut~ dt > ut~ ut~ d3~` | not made; with the line written here, 30 of 30 hang | 300 of 300 read, each |
| single triplet, triplet pair by exchange, single sextet, sextet pair, sextet to a pair | 300 of 300 read, each | 300 of 300 read, each |
| `g g > d3 d3~` (scratch model) | gluon line open: 66 rejected, 50 crash, 34 read, of 150; closed: 65 rejected, 85 read, of 150 | 300 of 300 read, 108 of them closed |
| `g ut > d3~ dt~` (scratch model) | 8 of 300 hang, where the `dt~` shares a line with a daughter | 100 of 100 read, the `d3~` left out of 7 |

Vibegraph's files were written by the final code.

To repeat the counts: Pythia 8.312 from the repository's `pythia` environment,
`Beams:frameType = 4`, `Check:epTolErr = 0.01`, `Random:seed = 5`, `PartonLevel:MPI = off`,
all the rest default, hadron level on; the toy's `ut`, `dt`, `bt`, `xt` replaced by `c`,
`b`, `t` and `b'` and the diquarks declared as coloured resonances with `mayDecay = off`. An
event in a process of its own is stopped after 4 s and then counted as hung.

The pair made by *exchange*, `u u~ > d3 d3~`, is left as MadEvent writes it: 500 of 500
events are read, with 297 retries and 797 colour repairs, and the same for MadEvent's file.

**Unchanged events.** With a fixed seed and one grid, the events of the starting commit and
of 727dd03 are identical (header stripped) on a `t t~` decay chain, `g g > z u u~` in a chain
and Drell-Yan: digests b3a0fa6bce9c, 3237ad076d6b, 10c4b6f239e1.

## The event scale

**Which clusterings differ, and why.** `ut ut > s6 > ut zt ut zt`, 450 GeV a beam, 10 000
events. Grouped MadEvent clusters an event twice; the first call (`setclscales`, which
sets μF and the written `SCALUP` at `ickkw = 0`) reads the momenta before the channel's
symmetry permutation is applied. That is the registered deviation H1
(`validation/madgraph-permuted-first-call.md`), here at its largest because the swap
exchanges the two `zt`:

- 4958 events are permuted, 4859 have another scale than the run with the first call
  patched, same seed and same events;
- vibegraph's clustering of the recorded legs equals the patched run on 10 000 of 10 000
  to 1e-9;
- given the unpermuted legs it equals the stock run on 9818, and the other 182 follow once
  the on-shell flags an earlier event left set (`checkbw`, already registered) are put in.
  None is unexplained.

`coupling/` is unchanged. **Size**, five seeds of 10 000 events a side:

| card | quantity | stock | patched | vibegraph |
|---|---|---|---|---|
| fixed beams | σ (pb) | 15.566(12) | the same runs | 15.579(7) |
| | ⟨μF/√ŝ⟩ | 0.49395(3) | 0.49981(1) | 0.49980(1) |
| `p p`, NNPDF2.3, 6.5 TeV a beam | σ (10⁻⁴ pb) | 4.638(7) | 4.620(6) | 4.621(4) |
| | ⟨μF/√ŝ⟩ | 0.5339(4) | 0.5418(10) | 0.5412(10) |

The patch raises the mean scale by 1.47(17)% on the proton copy and lowers σ by 0.40(7)%,
paired by seed. Card 114 (the orchestrator's runs): 17.074(19) zb stock, 16.890(19)
patched, 16.784(43) here, so 1.1% of the 1.7% is this defect; the rest is about two
standard errors. **D1's pair 0.550 / 0.523 was not reproduced** on either card, and was not chased.

## The merged parameter

One MadGraph run on the Standard Model with a restriction that sets `ymb = ymtau = 3`,
`b b~ > h > ta+ ta-` at 200 GeV; MadGraph's own `param_card.dat` then lists entry 5 alone.

| `YUKAWA` 5, 15 | MadGraph 3.7.1 | starting commit | now |
|---|---|---|---|
| 6, 6 | 61.20 ab | 61.319(39) ab, seven seeds 61.221(18) | the same |
| 6, absent | 61.20 ab | refused, "the card sets ymtau = 3" | 61.319(39) ab, as with both |
| 6, 4 | `InvalidParamCard` | refused | refused |
| absent, 6 | `KeyError` | refused | refused |
| 3, 3 | 3.825 ab | 3.8325(24) ab | the same |

One exception in MadGraph: in block `MASS`, for a particle whose width is free,
`generate_events` aborts when the merged mass is absent (`KeyError`, from
`write_inc_file`; `MSSM_SLHA2` with entry 2000013 left out), although it is MadGraph that
left it out of the card. vibegraph lets it follow the first there too.

## Tests: what each guards

Each mutation was run alone over the 348 unit tests of the modules touched (56 for the
first block); without one all pass.

| mutation | fails |
|---|---|
| sextet's second line not negated; its two lines in the other order | the replay (48 of 180 events each), a sextet unit test |
| no `ε` vertex recognised | the replay (52 of 180), 4 unit tests |
| a new line always joined to an open one, across the `ε` vertex | the replay (16 of 180) |
| a new line never joined | 3 unit tests |
| the step of a record read without the listed resonance above it | 1 unit test |
| legs' colours in the record's order, not the compiled one | `leg_colors_are_in_the_compiled_leg_order` |
| one unwritable line removes all | `a_member_without_a_widthful_line_…`, `a_resonance_that_does_not_fit_…` |
| two lines on the same legs both written | `two_resonances_on_the_same_legs_…` |
| the nested `d3~` written | the replay, `a_diquark_sharing_a_line_with_a_quark_beside_it_is_left_out` |
| the departure spread to a pair's diquarks | the replay, 2 unit tests |
| the departure spread to a diquark beside a gluon | `a_line_is_open_within_the_step_the_record_shows` |
| the left-out event not counted | the replay |
| a gluon pair on two lines | `two_diquarks_of_one_piece_share_a_line` |
| the clustering finds no pair on shell (`checkbw`'s tags dropped) | `sextet_event_scale`, 158 events |
| a merged member not filled in; filled without its factor; filled over the card's value | `a_merged_member_the_card_leaves_out_follows_the_first`, each |

**What they cannot see.** The replay has no gluon, no subleading flow and no matched event;
its colours are at MadEvent's leading-colour patterns on one toy. Neither it nor the unit
tests know what Pythia accepts: that is measured, not gated. `sextet_event_scale` still
passes when only the first on-shell pair of an event is kept, so it does not test the
others, and it sees the scale only, not σ. The merged-parameter test fixes the relation, not that
MadGraph merges the same pairs.

## Clause by clause

- `sextet-to-four-body-event-scale-differs`: the replay shows which clusterings differ and
  why, **met**; the scale agrees per event on the public toy, **met** against the patched
  first call, which is the registered deviation; card 114, **the orchestrator's clause**.
- `events-with-a-diquark-lose-their-resonance-lines`: lines and colours for a triplet at an
  `ε` vertex and for a sextet, **met**, with the two departures above; the joint distribution,
  **met**; a resonance that cannot be written does not remove the others, **met**.
- `param-card-without-the-merged-parameter-refused`: the public cases, **met**; the private
  Type III card is **not run here**.

## Concepts corrected

`events/resonance-records.md`, `validation/madgraph-permuted-first-call.md`,
`validation/madgraph-defects.md`, `validation/madgraph-defect-policy.md` and
`model/param-card-classification.md` (whose row said MadGraph lets the other members follow
when one is moved alone: it refuses two values).

## Found

- **A nested cascade on both sides of a `bt bt~` pair was not read**: 173 of 300 toy events failed.
  The cause was the colour flows, not the record; fixed, see
  [the last part](#colour-flows-with-several-epsilon-pairs).
- **What an upstream report on the nested record would need.** The failing line is made in
  `addmothers.f` by `fix_s_color_indices`/`fix_tchannel_color`. A public reproducer needs a
  model with a diquark coupled twice through `ε` in a cascade; the committed toy does, and an
  R-parity-violating MSSM has the same vertices. It should show the event block, Pythia's message, and that the
  same block without the inner line is read. Nobody has looked at which consistent labelling
  Pythia would accept with the line kept, or asked whether the fault is Pythia's.
- **Two diquarks of one piece** (`g g > d3 d3~`) is a second report, and the easier one: a
  label with three ends, and a fix that Pythia reads on 150 of 150 events.
- **MadGraph cannot launch the card it wrote** when a restriction merges two masses of
  particles with free widths (the exception above). Small; no such case on a CMS card seen.
- **Identical legs under a resonance**: MadEvent always names the same one of two identical
  legs; vibegraph's choice is spread over both. Physically equivalent, visible in a
  leg-by-leg comparison of the files.

## Gate

On f5c63fa (integration branch b2ead9c merged); only files under `research/kb/` changed after it.

| command | result |
|---|---|
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings`, and with both `extended-validation` features | clean, both |
| `cargo test --workspace --no-fail-fast` | 2784 passed, 0 failed |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2784 passed, 0 failed |
| `pixi run --skip-deps -e madgraph validate-couplings` | 50 passed |
| … `validate-scales`, `validate-scale-couplings`, `validate-lhef`, `validate-mlm-samples` | 10, 1, 3, 1 passed |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_decay_chain_events --test cli_generate_proton` | 20 passed |
| `pixi run --skip-deps -e pythia generate-pythia-samples`, `validate-pythia` | exit 0, both |
| `python3 scripts/kb.py lint` | 0 errors, 12 warnings |

**Not run:** the whole of `pixi run validate`; `validate-kt-cluster`, `validate-mlm-dumps`,
`validate-mlm-sigma` and `validate-mlm-pythia` (`coupling/` is unchanged, and the matched record
is covered by `validate-mlm-samples` only); any private card.

## Colour flows with several epsilon pairs

After the gate above. The colour reduction contracted the first `ε` and `ε̄` it met, so with two or
more pairs it could take one from each of two decays. It now pairs neighbours, ends first
([the rule](../../../amplitudes/colour-crossing-epsilon-and-sextets.md#two-or-more-epsilon-pairs)).

A first version only put pairs with no common index last. It passed `dt dt~ > bt bt~` and every
row there was, and gave 24 flows against MadGraph's 8 on `ut ut~ > bt bt~`. That row found it.

| process, all on the public toy | flows before | now | MadGraph |
|---|---|---|---|
| `dt dt~ > bt bt~`, both sides nested | 20 | 8 | 8 |
| `ut ut~ > bt bt~`, both sides nested | 20 | 8 | 8 |
| `dt dt~ > bt dt~`, `bt` nested | 4 | 4 | 4 |
| `dt dt~ > bt bt~`, `bt` nested, `bt~ > dt~ zt` | 4 | 4 | 4 |
| `ut ut~ > d3 d3~`, both decaying | 4 | 4 | 4 |

Every flow's amplitude agrees per graph and per helicity to 1e-11.

- **The last row's inputs were changed after it disagreed.** With the card's widths its graphs were
  off by up to 1.5e-3. Standalone MadGraph keeps the width of a t-channel line, which
  MadEvent and this crate drop; the row now gives the exchanged fermions no width, as other rows do.
- **Census**, before and after, over every colour basis compiled by the library tests and the
  amplitude and colour gates (1213 processes): only the two six-body final states above change. Their
  sets without a decay chain go from 24 to 20 flows, with no MadGraph table to compare to. No
  manifest row changes. An R-parity-violating card was not run: no such model is public here.
- **Mutations:** the old order fails the two rows nested on both sides; "any pair with a common index"
  fails `ut ut~` only. The three other rows see neither.
- **The replay** has a tenth row, `nested_pair`; the nine others regenerate identically. MadEvent leaves
  an external line open in 4 of its 8 patterns (1 of 2000 events), so those are compared without colours.
- **The generator of that reference** runs MadEvent on one core: with two, linking twice failed on an
  archive without an index. One core worked the first time; the cause was not looked into further.
- **Stored grids** hold nothing indexed by flow, and need no new format for this. A grid trained with the
  old order and read by the new binary gives the same momenta as the old binary (300 of 300 events of the
  nested pair) and the same colours as a new grid (300 of 300).

Gate on b9dac81e, the merge with A1 and M1; only this report changed after it:

| command | result |
|---|---|
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, without and with `vibegraph-lib/extended-validation` | clean |
| `pixi run --skip-deps -e madgraph validate-color-cf`, `validate-color-flow-tags` | 127, 272 passed |
| `cargo test -p vibegraph-lib --features extended-validation --test standalone_jamps` | 190 passed |
| `cargo test -p vibegraph-lib --lib` (the chain rows, the replay, the record and generation tests) | 1788 passed |
| `pixi run --skip-deps validate-lhef` | 3 passed |
| `cargo test -p vibegraph --profile release-debug --features extended-validation --test cli_decay_chain_events --test cli_generate_proton` | 20 passed |

**Not run** for this part: the whole workspace test, `pixi run validate`, and `validate-pythia`.
The Pythia counts, the census, the mutations and the stored-grid check were made before that merge.

For the release notes: events of processes with two or more pairs of baryonic (epsilon) colour
vertices, such as a pair of heavy quarks that both decay through a diquark, could carry colour lines
between the two decays that MadGraph's events never have; cross sections were not affected. The code is
the same in every release from v0.2.0 to v0.5.1; no release binary was run.
