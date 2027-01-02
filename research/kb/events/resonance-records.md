---
type: Physics Convention
title: Status-2 resonance records
description: "MadEvent's addmothers/cut_bw rules for status-2 lines (flag, same-flavour daughters, order, mothers, colour, mass), written for decay chains and for matched events."
status: draft
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-10}]
tags: [events, lhef, resonances, decay-chains, madgraph-parity]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
sources:
  - {id: n38-e1, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/38-process-grammar-sprint-plan.md#L1032-L1143", title: "Note 38 E1, MadEvent's record rules and the decay-chain gates"}
  - {id: n41-m4, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L1415-L1616", title: "Note 41 M4, resonances under matching"}
  - {id: mg-addmothers, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/3.7.1/madgraph/iolibs/template_files/addmothers.f#L240-L350", title: "MadGraph 3.7.1 addmothers.f"}
  - {id: mg-cutbw, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/myamp.f#L2", title: "MadGraph myamp.f cut_bw"}
  - {id: n07-io, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/07-mg5-code-quality.md#L206-L227", title: "Note 07, MadGraph LHE output defects"}
---

# Status-2 resonance records

An LHE event may list intermediate particles with `ISTUP = 2`: resonances
whose mass a shower should preserve. MadEvent writes one for a propagator of
the event's configuration when `cut_bw` (`myamp.f`) leaves it flagged `OnBW`[^mg-cutbw],
and `addmothers` (`addmothers.f:253`, `ickkw = 0`) fills in the record[^mg-addmothers].
The rules below are vibegraph's reading, implemented in
`vibegraph-lib/src/lhef/resonance.rs` (`SubprocessResonances`) and written by
`SubprocessRecord::event_with_intermediates` (`lhef/build.rs`)[^n38-e1].

## Which lines are flagged

The candidate lines are the timelike propagators of the event's
configuration — the one its colour flow was drawn in
([events/colour-and-helicity-selection](colour-and-helicity-selection.md)),
resolved once per configuration from the diagram MadGraph writes it from
(`AmplitudeEvaluator::config_diagram`). A line is flagged when:

- it has positive width (`prwidth > 0`; a zero-width line is never a
  candidate) and its invariant mass is inside its window,
  `|√p² − M| < bwcutoff·Γ`, with `Γ` floored at `M·small_width_treatment`
  (`prwidth_tmp`), **and** it is narrow, `Γ/M < 0.1` — unless a decay chain
  forces it on shell (`gForceBW = 1`), in which case the width ratio is not
  tested. Forced lines are always inside their windows, since `cut_bw` rejects
  the point otherwise ([phase-space/resonance-and-pole-maps](../phase-space/resonance-and-pole-maps.md));
- the flag is withdrawn from a line with a daughter of its own flavour: always
  when that daughter is an external leg; otherwise from whichever of the two a
  decay chain does not force; when neither is forced, from the one further from
  its pole (`myamp.f:146-176`).

So free lines are flagged too: the `W` inside `t > b e+ ve` carries a record
whenever it lands in its own window (on 50 000 MadEvent
`p p > t t~, t > b e+ ve, t~ > b~ mu- vm~` events, 49 101 carry both `W`s, 897
one, 2 none), and the records of one subprocess differ event to event[^n38-e1].

No record is written when the drawn colour flow is outside the configuration's
leading-colour set (`is_LC`, `addmothers.f:129-131, 195`); the CLI counts those
events and reports them.

## The record layout

| item | rule |
|---|---|
| order | incoming legs, then resonances, then outgoing legs in process order; parents precede children |
| sibling order | MadEvent's follows `configs.inc` (`i = -ns … -1`), so it depends on the configuration (`g g` s-channel config writes `t W+ t~ W-`, t-channel configs `t~ W- t W+`); vibegraph orders siblings by lowest outgoing leg, since positions carry no physics |
| mothers | top-level resonance `1 2` (`1 0` on a decay, `unwgt.f:741`); a nested resonance and the daughters of a resonance `k k`, with `k` the parent's position |
| momentum | the daughters' sum |
| mass | the daughters' virtuality, not the pole mass |
| colour | the daughters' lines with colour/anticolour pairs contracted (`elim_indices`): a `t` gets `501 0` with the `b`'s 501, a `W` `0 0`; an `ε`-vertex triplet and a sextet follow the next section |
| `SPINUP` | `9` |
| identical decays | one pairing (`NSYM = 1`): `e+ e- > z z, z > e+ e-` lists the `Z`s over legs `(3,4)` and `(5,6)`; vibegraph picks the pairing by restricting the configuration draw to configurations whose forced lines are in their windows (`mask_unadmitted`) |

On MadEvent's side none of 199 099 records violates the momentum or mass rule.
A resonance whose daughters leave colour lines that cannot fit its
representation, one the subprocess has no code for, and two over the same legs
are not written with a wrong value: each is left out, its daughters hang from the
nearest listed resonance above them, the other records stay, and the event is
counted (`intermediates`, `generate/source.rs`).

## Colour lines of a diquark

`lhef/resonance_color.rs` resolves the lines of a whole configuration at once,
after `addmothers.f`'s `elim_indices`, `fix_s_color_indices` and
`fix_tchannel_color`:

- a **sextet** carries its daughters' two lines as `(a, −b)`, an antisextet as
  `(−b, a)`; `a` comes from the daughter with the highest lowest leg;
- a **triplet at an `ε` vertex** (`d3~ > u d`) carries a line neither daughter
  has: daughters 501 and 502 give `0 503`. Pythia reads the vertex as a junction;
- that new line goes on as an open line of the same step of the event (the decay of
  the innermost listed resonance above, or the hard process), where colour runs there
  without crossing another `ε` vertex. Two diquarks of one such part
  (`g g > d3 d3~`) share one new line. A pair made by an exchange with an `ε` vertex at
  each end (`u u~ > d3 d3~`) has two separate new lines, in MadEvent's file too.

`resonance_replay` (in-crate; `resonance_records_reference.json`, regenerated by
`pixi run generate-resonance-records` in under a minute) puts 180 MadEvent events on
the public toy, every pattern of configuration, colour flow and resonances seen in
nine processes, through the writer and compares PDG code, mothers and both
colour slots of each record. It has no gluon: the gluon cases are hand-built unit
tests from a scratch copy of the toy with a QCD vertex for `d3`.

### Where the record departs from MadEvent's

The record is MadEvent's except where Pythia rejects it, since it exists to be showered.
Each count below is of events in a Pythia of their own, at hadron level
(8.3, multiparton interactions off, 4 s an event):

| case | MadEvent's record | written here |
|---|---|---|
| two diquarks of one part, `g g > d3 d3~` | each takes a gluon's line: 116 of 150 rejected or crashed where the line is open, 65 of 150 where it is closed | one new line for the pair: 300 of 300 read, 108 of them closed |
| a diquark between two `ε` vertices, beside a quark that ends a line of one of its daughters: `b > u~ d3~, d3~ > u d` | the `d3~` line written: 0 of 300 read, `b` listed; with the `b` off shell Pythia hangs on every event | the `d3~` left out, the rest kept, the event counted in a warning: 300 of 300 read |

Pythia reads the sextet and the single-triplet records through the hadron level. A
`d3 d3~` pair made by exchange is read too, with about one colour repair and half a retry an
event, in MadEvent's file as in ours, so it is left as MadEvent writes it. Nothing in the
test suite checks what Pythia accepts here.

Where both sides of a `b b~` pair decay as in the second row, both inner lines are left out
and Pythia reads 300 of 300 events of `dt dt~ > bt bt~` on the public toy, and 300 of 300 of
the gluon process on a scratch model. MadEvent's own file of the first is rejected on 300 of 300
events and read on 300 of 300 without the inner lines. This needs colour flows that
keep each decay's lines among its own legs
([the order of the epsilon pairs](../amplitudes/colour-crossing-epsilon-and-sextets.md#two-or-more-epsilon-pairs)).
In the few events where the beams share a colour line, MadEvent also writes a label of its own on
one external leg, and its `b` carries a label that no decay product has; the replay compares
those events without their colours.

## When vibegraph writes them

| card | records |
|---|---|
| decay chain (`p p > t t~, t > b e+ ve, …`) | forced and free on-window lines, as above |
| plain process (`e+ e- > mu+ mu-` at the pole, `p p > mu+ mu- / a`) | **none**; MadEvent writes the on-window free `Z` (or `W`) here too |
| matched (`ickkw = 1`) | the clustered configuration's lines whose leg sets the integration channel put on its Breit–Wigner ([events/mlm-matched-event-record](mlm-matched-event-record.md)) |

The plain-process gap is open work: the backlog item
[feature/plain-process-onwindow-resonance-records](../backlog/feature/plain-process-onwindow-resonance-records.md)
records the decision to match MadEvent, accepting that this changes every
existing LHE file for such processes, because a shower keeps a resonance's
mass when it reshuffles momenta only if the resonance is in the record.
Under matching the test is `checkbw` over the integration channel's
propagators, keyed by leg set and applied to the clustered configuration's lines
— not "the lines the clustering found on their Breit–Wigner"[^n41-m4].

## Evidence

`cli_decay_chain_events` (`decay_chain_events_reference.json`; two generation
seeds × 20k events against five MadEvent 3.7.1 runs of 10k, χ² homogeneity with
p-floor 1e-4): on `pp_ttx_lep_dyn` the record trees p 0.099, `SPINUP` 0.93,
`m(t)` 0.17, `m(W+)` 0.17, `m(W−)` 0.021, `m(t̄)` 1.8e-3. An eight-seed probe read
`m(t̄)` p 0.02–0.89 and `m(W−)` 0.01–0.40, and MadEvent's own `m(W−)` against its
`m(W+)` reads p 0.04, so the low values follow the fixed reference sample.
`ttx_nested` (a forced `W+` under the `t`) and `zz_ee` pass likewise, and every
record on both sides satisfies the colour and momentum rules[^n38-e1]. Pythia
reads the decay-chain sample at process level and through the shower
([events/pythia-interop](pythia-interop.md)). How the `samples` columns are
built is [validation/samples-gate](../validation/samples-gate.md); per-field
conventions shared with external legs are
[events/lhef-record-conventions](lhef-record-conventions.md); decay-chain
enumeration is [process/decay-chains](../process/decay-chains.md).

MadGraph's own history of resonance-record defects (3.6.6's "intermediate
particles wrongly written to the event file", 1.5.9's wrong propagator codes
for symmetric diagrams) is why each written status-2 line is checked against an
actual propagator of the configuration rather than trusted
([validation/madgraph-defects](../validation/madgraph-defects.md))[^n07-io].

[^n38-e1]: Note 38 E1: MadEvent's record rules read from `addmothers.f`, `unwgt.f:737`, `myamp.f`'s `cut_bw` (`:2`) and five MadEvent runs; the gates.
[^n41-m4]: Note 41 M4, where §1.4's plan text was short of the source.
[^mg-addmothers]: MadGraph 3.7.1 `addmothers.f:253-268`, the status assignment.
[^mg-cutbw]: MadGraph `myamp.f`, `cut_bw` (declared at `:2`; the positive-width gate and window test at `:123-139`, the same-flavour withdrawal at `:146-176`).
[^n07-io]: Note 07, I/O and output-format defects.
