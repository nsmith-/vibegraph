---
type: Design Decision
title: "LHEF weight strategy: Quota (default), UnitWeight, Buffer"
description: "σ is the mean XWGTUP at −4, the sum at −3, XSECUP at +3. Quota writes one weight with each part's count pinned to its integrated σ; UnitWeight leaves the counts to the sample; Buffer writes pb weights normalised per part."
status: draft
verified: [{by: claude-code/claude-opus-5-5, at: 2026-10-09}]
tags: [events, lhef, idwtup, unweighting, decision]
generated: {by: claude-code/claude-opus-5-5, at: 2026-10-09}
sources:
  - {id: n23-e2corr, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/23-event-output-lhef-plan.md#L344-L369", title: "Note 23 E2 correction: unit weights can carry the overweight tail"}
  - {id: n23-e4, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/23-event-output-lhef-plan.md#L571-L712", title: "Note 23 E4, the two strategies"}
  - {id: n27-b4, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/27-v3-backlog-plan.md#L482-L715", title: "Note 27 B4, IDWTUP = −3 and event_norm"}
  - {id: n41-p12, resource: "https://github.com/nsmith-/vibegraph/blob/787070e46f8b4d247ad020079ba9fcf9a5b37cd8/research/notes/41-mlm-feature-sprint-plan.md#L2299-L2357", title: "Note 41 P12, each part normalised to its integration"}
  - {id: mg-unwgt, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/Template/LO/SubProcesses/unwgt.f#L340-L410", title: "MadEvent unwgt.f store_events, each channel scaled to its integrated xsecabs"}
  - {id: mg-combine, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/various/lhe_parser.py#L1120-L1240", title: "MadGraph lhe_parser MultiEventFile: per-file scales, one global unweighting"}
  - {id: mg-event-norm, resource: "https://github.com/mg5amcnlo/mg5amcnlo/blob/b7687064b9a013317ca164aa1395bc9c0e39ae1e/madgraph/various/banner.py#L4298", title: "MadGraph banner.py, event_norm declaration"}
---

# LHEF weight strategy

The unweighting pass hands over events of dimensionless weight `1`, or
`w/w_max > 1` for a point above its channel's estimated maximum
([events/unweighting](unweighting.md)). A file has to represent that tail
somehow. `--strategy` picks between the `UnweightStrategy`s in
`vibegraph-lib/src/lhef/emit.rs`: `quota` (the default), `unit` and `buffer`.
`stochastic-rounding` is retired, and the command line refuses it with a
pointer to `quota`.

## What `IDWTUP` says about σ

| `IDWTUP` | `XWGTUP` | σ of the file is | who writes it |
|---|---|---|---|
| `-4` | pb | the **mean** of `XWGTUP` | vibegraph `Buffer`; MadGraph under `event_norm = average` |
| `-3` | pb | the **sum** of `XWGTUP` | MadGraph under `event_norm = sum` |
| `+3` | `1` | `XSECUP` | vibegraph `StochasticRounding` |

MadGraph picks `-4` or `-3` from the run card's `event_norm`, whose card
default is `average` but whose *system* default (used when the card never names
it) is `sum`[^mg-event-norm]:

```python
self.add_param("event_norm", "average", allowed=['sum','average','unity'],
               include=False, sys_default='sum', hidden=True)
```

So MadGraph's own full cards produce `-4` files and a hand-written minimal
card produces `-3`, whose weights differ by a factor of the event count with
nothing else in the file to distinguish them. Reading σ without looking at
`IDWTUP` is therefore a factor-`N` error; it was found once as a uniform
`2.0e5` ratio on a 200k-event Drell–Yan bank[^n27-b4]. `lhef::record::WeightStrategy`
names `+3`, `-3` and `-4` and keeps any other value verbatim as `Other(v)`, so a
file round-trips. The `samples` gate's reader (`EventSample::from_lhe`,
`vibegraph-lib/src/validation/samples.rs`) takes the mean under `-4`, the sum
under `-3`, `XSECUP` under `+3`, and **panics** on any other `IDWTUP` rather
than guessing. vibegraph never writes `-3`; a card that moves `event_norm`
off its default is refused at parse.

## The two strategies

| | `Buffer` | `StochasticRounding` (retired) |
|---|---|---|
| `IDWTUP` | `-4` | `+3` |
| `XWGTUP` | pb, each part's weights scaled so their mean over the file's `N` events is that part's integrated σ | `1` |
| `XSECUP` | per process, the integrated σ (split by event-weight share within a part) | per process, the integration's σ split by the realised event share |
| `XMAXUP` | the largest weight written | `1` |
| overweight tail | kept as a weight `> 1`, visible per event | kept as `floor(w) + Bernoulli(frac(w))` unit-weight copies |
| passes | one; the whole sample is held (~424 B/event at 2 → 2, ~42 MB at 100k) | one, streaming, no seekable sink; two (count, restart, write) when several `@N` need their shares in `<init>` first |
| several multiplicities | supported, one normalisation per part | **refused** (`refuse_rounding_on_mixed_multiplicity`, `vibegraph-cli/src/generate.rs:436`, and in `emit`) |
| header | `sample estimate before normalisation σ̂ +- err`, per part on a sum | — |

The normalisation rule and the `<init>` split are
[events/multi-process-normalisation](multi-process-normalisation.md)[^n41-p12].

## Why `-4` is a choice, not a necessity

A unit-weight file represents the overweight tail perfectly well, as
**multiplicity**: writing an event `k = floor(w) + Bernoulli(frac(w))` times
gives `E[k] = w` exactly[^n23-e2corr]. What `-4` buys is that the tail stays
visible event by event (a consumer reads `w = 8.4` instead of eight or nine
copies of one point) and that the file holds exactly the events asked for. What
it costs is that the normalising mean and `XMAXUP` are properties of the
realised sample, so a `-4` writer must hold the sample or replay it.

Stochastic rounding's variance is `f(1−f) ≤ ¼` with `f = frac(w)`, strictly
below the `Var = w` of a Poisson resample with the same mean, and exactly zero on
integer weights; for `w ≤ 1` it degenerates to plain accept/reject, so it only
touches the tail. It may overshoot `--nevents` by less than one event's
multiplicity rather than truncate the last copies[^n23-e4].

## `UnitWeight`: one weight across parts (`--strategy unit`)

`UnitWeight` (`lhef/emit.rs`) writes the overweight tail as
`StochasticRounding` does, as `floor(w) + Bernoulli(frac(w))` copies, but every
event carries one `XWGTUP` across all parts and processes. It writes that weight
under the `IDWTUP` the card's `event_norm` names, as `Buffer` does:

| `event_norm` | `IDWTUP` | every `XWGTUP` |
|---|---|---|
| `average` | `-4` | σ, the integration's total |
| `sum` | `-3` | σ / N, N the written events (from a count pass) |
| `unity` | `-3` | `1` |

It takes a sum over several parts, which `StochasticRounding` refuses. Each
part's share of the file is the realised sample's, not its integration's. That
is unbiased, because the accept/reject pass draws every channel of every part
against one summed maximum ([events/unweighting](unweighting.md)), so a generator
weight means the same thing in every part. The cost is the share's multinomial
error, where `Buffer` pins each part to its integration. `XSECUP` per process is
σ split by the realised share, with that share's sampling error in `XERRUP`.

A copy carries no independent kinematics: it is a record a downstream chain
processes without gaining a statistic. `EmitSummary::duplicates` counts the
copies, and `generate` reports them as `duplicate_share` in its result and its
log, with `most_copies`, the most records one event was written as, and
`largest_weight_over_maximum`. The levers that lower that share are the
truncation, a safety factor on every channel's maximum (`--max-scale S`, which
divides the acceptance by about S), and, the more the less is truncated, the scan
budget (`--scan-points share*K`, K times the integration's per-channel budget):
`vibegraph scan-maxima` stores a scan at such a recipe for every job
([production maxima scan](production-maxima-scan.md)). At 0.01 the budget barely
moves the copy share, since the maximum converges to a quantile. Measured over ten scan seeds on a 16-channel `e+ e- > u u~ g g`
grid and a two-part `p p > e+ e- (j)` sum, a truncation of 0.01 leaves 1.29% and
1.02% of the records as copies, and 0.003 leaves 0.68% and 0.36%, at 0.72 and
0.63 of the acceptance. `K = 64` steadies the summed maximum from seed to seed,
but moves the copy share only from 1.29% to 0.95%. A copy costs a full detector
simulation downstream, which dwarfs the generation, so `unit` truncates at
0.003 unless `--max-truncation` is named (user decision, 2026-12-01), as `quota`
does. `integrate` stores its maxima at 0.003 (user decision, 2026-12-03), so a
default run reads them, and a `buffer` run, at MadGraph's 0.01, scans again unless
`--max-truncation 0.003` is named. Maxima `scan-maxima` stored are read under
every strategy.

The file's header names the scan (`maxima share*16 truncation 0 scan seed N`),
whether the run read or ran it, and the closing `vibegraph sample record` carries
`most_copies` and `largest_weight` beside the copies, so they survive a merge of
shards as files. `sample_records_in` reads both by name, and a record without
them reads as before. No run is refused over its largest weight: that number
grows with the events drawn, and dropping the jobs that met a rare large weight
empties the tail of the merged sample.

## `Quota`: each part at its integrated share, one weight (`--strategy quota`, the default)

`Quota` writes `UnitWeight`'s one weight and copies, with each part's event
count fixed to its integrated share instead of left to the realised sample
(user decision, 2026-12-03). It closes what `StochasticRounding` refused:
one weight on a card of several parts, each part at its integrated σ.

- **Counts.** Part `k` gets `nₖ = ⌊Cₖ + u⌋ − ⌊Cₖ₋₁ + u⌋` events, with
  `Cₖ = N·Σ_{i≤k} σᵢ/σ` and one uniform `u` on a stream of its own
  (`part_quotas`). Each `nₖ` is `⌊N·σₖ/σ⌋` or one more, with mean exactly
  `N·σₖ/σ`, and the counts sum to `N` exactly. Independent `⌊·⌋ + Bernoulli`
  per part would give the same marginals but sum to `N` only on average. A
  multinomial draw was rejected: it adds count variance for nothing.
- **Passes.** Each part is drawn on a block pass of its own (`BlockedPass::in_lane`,
  lane `k`) over the unweighter restricted to its channels
  (`Unweighter::restricted_to`), so its events carry its own maxima. Lane 0 is
  the single-pass stream layout, so a one-part card writes `UnitWeight`'s file
  byte for byte after the header.
- **No efficiency gain, and none is claimed.** Drawing the part by `σₖ` and then
  a channel `∝ w_maxⱼ` within it costs `N·Σⱼ w_maxⱼ/σ` trials in expectation,
  the same as one pass over every channel. What changes is that the counts no
  longer scatter, and that each part is a pass that can run or stop on its own.
- **Order.** The next part is drawn with probability `∝` its remaining quota,
  on a stream of its own: sampling without replacement. Every prefix of the
  file (a shower's `nEvents`, a `head`, a shard cut) is a fair sample of it.
- **Copies** count toward their own part's quota. A part overshoots by less than
  one event's multiplicity rather than truncate the last event's copies.
- **Weight**, as `UnitWeight`'s: σ under `average`, σ/N under `sum`, `1` under
  `unity`. Shards of one grid under `average` or `unity` carry one weight
  whatever their size; under `sum` each shard is normalised to its own N.
- **`<init>`:** `XSECUP_p = σ·n_p/N`, with n_p the process's written records.
- **No per-part header line.** P12's per-part `sample estimate before
  normalisation` line has no place under `Quota`. A part's own estimate is known
  only after its pass, and the header precedes the events, so writing it there
  would cost a second full pass and double a matched generation. The estimate
  is in `generate`'s result (`parts[k].sample_sigma` ± `sample_sigma_err`), in
  the log with its pull against `σₖ`, and in the file's closing record.

### MadEvent's `@N` counts, from source

MadEvent pins each part's mean, not its count. `unwgt.f`'s `store_events`
scales each channel's stored weights to its integrated `xsecabs`
(`xscale = xsecabs/xsum`)[^mg-unwgt]. `lhe_parser.py`'s
`MultiEventFile.initialize_unweighting` sets each channel file's
`scales[i] = across[i]/cross['abs']`, so a file's weights sum to its
integrated σ, and `unweight` then accepts every event against one global
maximum[^mg-combine]. Each `@N` count is therefore binomial, with mean
proportional to the part's pre-shower integrated σ. `Quota` keeps that mean and
removes the scatter. Under MLM matching the counts follow the pre-shower σ, as
MadEvent's do: the shower's veto then removes events at each part's own
efficiency, and that is what makes the merged σ. Drawing by the post-veto σ
would apply the efficiency twice.

### Why copies and not truncation

A copy carries no independent generator-level kinematics, but showering,
hadronisation and detector simulation add their own randomness, so each copy's
downstream record scatters. Truncating the tail at the maximum biases σ low,
and raising the maximum until nothing is above it costs acceptance on every
event. Copies are unbiased and cost only their own records, about 0.3% of a
file at the default truncation (user's rationale, 2026-12-03).

### The duplicate record

`generate`'s result carries `duplicates` beside `duplicate_share`, and per part
the quota, the drawn and written events, the copies and the part's own
estimate. The file carries the same numbers in a closing XML comment, written
after the last event and before `</LesHouchesEvents>`, so it needs no extra
pass. Each copy (the second record of an event onward) carries a line
`#vibegraph copy k of m` inside its `<event>` block after the particle lines,
where MadGraph writes its own `#` lines.

## Why an interface that owns the loop

`<init>` precedes the first event and carries `XSECUP`, `XERRUP`, `XMAXUP`. A
strategy whose `<init>` depends on the realised sample cannot stream, so
`UnweightStrategy::emit(source, plan, sink)` owns the generation loop rather
than filtering events. `EventSource::restart` must reseed every stream and reset
every accumulator; `restarting_the_source_replays_the_same_events`
(`vibegraph-cli/src/generate.rs`) pins it, and the mutation of dropping the
reseed fires. That hook is all a third mode — streaming `-4` by a two-pass
replay, memory independent of event count — would need; it is
[feature/lhef-idwtup-minus4-buffers-whole-sample](../backlog/feature/lhef-idwtup-minus4-buffers-whole-sample.md)[^n23-e4].

## What the tests can and cannot see

- `the_rounding_rule_is_not_free` (`lhef/emit.rs`) pins the rounding on
  controlled weights: mean `1.300` against `floor`/`ceil`/`round`, variance
  against `f(1−f)`, and below `½w` against Poisson. The physics-level gate
  cannot see the rule: almost every real event has weight exactly `1`, where
  every plausible rule agrees.
- σ recovered from a `+3` file is exact by construction (its `XSECUP` is the
  integration's), so the strategies are compared on shape, on independent seeds
  (with a shared seed the source hands both the same accepted events)[^n23-e4].
- The Pythia read-back gate only ever feeds `-4` files to Pythia, and does not
  check Pythia's reading of the `<init>` cross section:
  [validation/pythia-gate-header-semantics-unchecked](../backlog/validation/pythia-gate-header-semantics-unchecked.md).

[^n23-e2corr]: Note 23 E2 correction: multiplicity carries the tail as well as weight does.
[^n23-e4]: Note 23 E4: the strategy table, the rounding variance, the restart hook and the gate's blind spots.
[^n27-b4]: Note 27 B4: the `IDWTUP = −3` defect in the samples reader and `event_norm`'s system default.
[^n41-p12]: Note 41 P12, policy 1.
[^mg-event-norm]: MadGraph `banner.py:4298` (documented at `:2846`; handed over in `madevent_interface.py:3885`; `lhe_parser.py:517-526` turns `sum` into `-3`).
[^mg-unwgt]: MadEvent `unwgt.f` `store_events`: `xscale = xsecabs/xsum`, each channel's stored weights scaled to its integrated cross section.
[^mg-combine]: `lhe_parser.py` `MultiEventFile`: `scales[i] = across[i]/cross['abs']` (L1154), then one accept/reject against a global maximum.
