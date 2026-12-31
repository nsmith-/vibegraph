---
type: Session Report
title: "G1 report: signed weights through unweighting and the event file"
description: "Unweighting accepts on |w| and carries the sign, every emission strategy is defined for or refuses signed samples, XSECUP is signed, event tags take attributes; leading-order files are unchanged byte for byte."
status: draft
tags: [fxfx, nlo, events, unweighting, lhef, report]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: feat, resource: "https://github.com/nsmith-/vibegraph/commit/5f04da6", title: "feat(lhef): carry signed weights through unweighting and the event file"}
  - {id: name, resource: "https://github.com/nsmith-/vibegraph/commit/00a6ffa", title: "refactor(lhef): name the per-process modulus table"}
  - {id: doc, resource: "https://github.com/nsmith-/vibegraph/commit/708aee5", title: "test(unweight): describe the pinned pass in its own terms"}
---
Brief: [G1](G1.md). Branch `claude/fxfx-G1`, from `cacf62e`. All three
deliverables are in. Paths are under `vibegraph-lib/src/` unless they say
otherwise.

## What a signed sample is

With `σ_abs = ∫|f|` and `σ = ∫f`, the positive and negative events are two
strata of cross section `σ± = (σ_abs ± σ)/2`.

| strategy | each `XWGTUP` at `average` / `sum` / `unity` | mean (`average`) or sum (`sum`) of the weights |
|---|---|---|
| `Buffer` | the accepted weights, each part and sign normalised to its own `σ±` | `σ` exactly, in every part |
| `UnitWeight` | `±σ_abs` / `±σ_abs/N` / `±1` | an unbiased estimate of `σ` |
| `Quota` | the same; a part's count is its share of `σ_abs` | the same; only the signs inside a part fluctuate |
| `StochasticRounding` | refused: `IDWTUP = +3` declares every weight `+1` | n/a |

The estimate's error is the binomial one of the negative count,
`2·σ_abs·√(s(1 − s)/N)` at negative share `s`. The `±σ_abs` modulus is
aMC@NLO's (`driver_mintMC.f`, `event_weight`). `XSECUP` is signed and `XMAXUP`
is the largest modulus. A process's `XSECUP` is `σ₊f₊ − σ₋f₋`, and its error adds
the two signs' sampling errors.

## Public signatures

Unweighting (`unweight.rs`, `unweight/blocks.rs`):

```rust
trait ChannelIntegrand { fn keeps_negative_values(&self) -> bool { true } /* … */ }
struct AcceptedPoint { pub channel: usize, pub u: Vec<f64>, pub weight: f64 } // weight = ±max(1, |w|/w_max)
impl UnweightStats {
    pub accepted_negative: u64;            // a field
    fn event_abs_weight_sum(&self) -> f64;
    fn negative_weight_share(&self) -> f64; // of ∫|f|, over the trials
    fn positive_weight_share(&self) -> f64;
    fn negative_event_fraction(&self) -> f64;
}
Unweighter::{sigma_from_events, sigma_abs_from_events}(&self) -> f64;
Unweighter::{sigma_of_events, sigma_abs_of_events}(&self, &UnweightStats) -> f64;
BlockedPass::{sigma_from_events, sigma_abs_from_events}(&self) -> f64;
```

Emission (`lhef/emit.rs`):

```rust
trait EventSource {
    fn sigma_pb(&self) -> f64;
    fn sigma_abs_pb(&self) -> f64;                                  // new, required
    fn part_sigma_abs_pb(&self, part: usize) -> Option<f64> { None } // new
}
struct EmitPlan  { pub sigma_pb: f64, pub sigma_err_pb: f64, pub sigma_abs_pb: f64, /* … */ }
struct PartSigma { pub sigma_pb: f64, pub sigma_err_pb: f64, pub sigma_abs_pb: f64 }
PartSigma::unsigned(sigma_pb, sigma_err_pb) -> PartSigma
EmitError::{SignUnsupported, UndeclaredSign, ModulusBelowSigma}
EmitSummary { pub sample_sigma_abs_pb: f64, pub negative: u64, /* … */ }
SampleRecord { pub modulus: Option<ModulusRecord>, /* … */ }
```

The record (`lhef/record.rs`): `LheEvent { pub attributes: Vec<(String, String)>, /* … */ }`.

## Decisions and deviations

- **Leading-order integrands opt out of negative weights.** The three
  production integrands (`hadronic.rs`, `proton.rs`, `multiplicity.rs`) override
  `keeps_negative_values` to `false`, so a point with a negative parton density
  is dropped as before. Kept, such a point could not be written: the subprocess
  selection returns `None` for a point whose total is not positive, and the run
  would stop. This is why `keeps_negative_values` exists; the brief does not ask
  for it.
- **An undeclared sign is an error.** A plan whose `σ_abs` equals `σ` refuses a
  negative event (`UndeclaredSign`). Otherwise a signed source on an old-style
  plan would write a file wrong by `σ_abs/σ`.
- **`Buffer` normalises each sign apart**, so its files are worth `σ` exactly.
  Its weights have no common modulus, as before.
- **The closing record** of a signed sample has one more line,
  `modulus negative N sample X integration Y`. An unsigned file has no such line.
- **Attributes** are written in the order the event lists them. A tag that was
  read keeps its own spelling until an attribute changes, so aMC@NLO's
  `<event npLO=' -1 ' npNLO=' 1 '>` round-trips byte for byte. A repeated name or
  one XML does not allow is an error on writing, and a malformed tag is an error
  with its line on reading.
- **Files outside the brief's list.** `generate.rs`, `generate/source.rs`,
  `validation/samples.rs` and `vibegraph-cli/src/check.rs` fill the new fields.
  `validation/pythia/consume.py` searched for the literal `<event>` and would
  have skipped a tag with attributes; it now matches both. `pylhe` is not
  installed here, so I ran only its `mutate_colour`, on one file with and
  without attributes: same mutation, same output.

## Gate

Run at `d8394d9`, whose code is that of `708aee5`. Both test runs had
`CARGO_INCREMENTAL=0` and debug info off, after a first pair with debug info
filled the disk and was thrown away.

```text
$ cargo fmt --all --check                                   # no output, exit 0
$ cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [optimized] target(s) in 52.76s
$ cargo clippy --workspace --all-targets --features extended-validation -- -D warnings
    Finished `dev` profile [optimized] target(s) in 30.11s
$ cargo test --workspace --no-fail-fast                     # exit 0
    89 result lines: 2876 passed, 0 failed, 37 ignored
$ cargo test --locked --workspace --no-fail-fast            # ../hermetic, no submodule, exit 0
    89 result lines: 2876 passed, 0 failed, 37 ignored
```

`pixi` is not installed on this machine, so `pixi run kb-lint` and the
MadGraph-backed gates were not run. The `extended-validation` tests are compiled
by the clippy line above and were not executed.

**Before and after.** The command-line tool built from `cacf62e` and from this
branch wrote 36 files each from fixed seeds: `e+ e- > u u~ g`, Drell-Yan,
Drell-Yan + 0/1 jet, and the latter with a synthetic density that goes negative;
`quota`, `unit` and `buffer`; `average`, `sum` and `unity`. All 36 pairs have the
same SHA-256.

**Existing tests that pin event-file bytes.** All pass unedited except where
marked.

- Against literal text: `lhef::write::tests::{init,event}_block_matches_the_madgraph_layout`.
- Against the bytes read: `lhef::parse::tests::madgraph_blocks_round_trip_byte_for_byte`,
  and `validate_lhef::banked_files_round_trip_byte_for_byte` (needs the MadGraph
  bundle; not run here).
- One run against another: `cli_lanes`, `cli_stored_maxima`,
  `cli_reweight_helicity`, `cli_generate`'s reproducibility test, and `emit.rs`'s
  test that a one-part quota writes `UnitWeight`'s bytes.

None holds a generated file against stored bytes, so none would notice a change
that moved every run alike. The 36-file comparison is what covers that, and it
is not a standing test.

## Oracles

Synthetic integrand: two channels on the unit square, polynomial, each with a
positive and a negative region; nets `+0.71` and `−0.12`, `σ = 0.59`,
`σ_abs = 1.85`. "Agree" means the unweighted mean over ten seeds is within four
of its errors and `χ²/dof` is between 0.1 and 3.

| test | compares against | cannot see |
|---|---|---|
| `a_non_negative_integrand_gives_the_pinned_points` | maxima, trials, points and weights printed by the code at `cacf62e`, five seeds | what only a negative value would show |
| `a_signed_integrand_is_unweighted_as_its_modulus` | the same pass on `\|f\|`, bit for bit | an error both passes share |
| `a_signed_sample_reproduces_the_closed_forms` | closed forms: `σ`, `σ_abs`, two signed means, negative share | which seed gives which points; a maximum taken on `w` (mutation 2: overweights make up for it) |
| `an_integrand_may_refuse_its_negative_values` | `∫f₊` | which integrands ask for it |
| `signed_files_are_worth_the_signed_cross_section` | closed forms, off the written bytes, every strategy and norm | an error common to source and plan |
| `the_declared_process_error_is_the_samples_spread` | spread of `XSECUP` over 200 samples, to 20 % | the integration's share of the error |
| `a_process_share_adds_its_two_signs` | numbers worked by hand | whether the formula is applied to the right counts |
| `the_sample_error_survives_a_cancellation` | spread of 400 samples, to 12 % | corrections of order the efficiency |
| `an_exact_cancellation_is_an_ordinary_sample` | `σ = 0`: finite weights, non-zero error | anything a non-zero `σ` would show |
| `what_a_signed_sample_cannot_be_is_refused` | the named errors | a wrong number in an accepted plan |
| `the_closing_record_states_the_modulus_of_a_signed_sample` | the summary, read back from the file | an error in the summary itself |
| `a_strategy_keeps_the_event_attributes` | the source's attributes, overweight copies included | the spelling |
| `event_attributes_are_written_in_order_and_read_back`, `a_tag_that_was_read_keeps_its_spelling_until_it_is_edited`, `a_malformed_event_tag_is_refused` | literal tags | what a shower makes of the names |

The attribute test found a real fault while I wrote it: `quick-xml` 0.32's
`Attribute::unescape_value` resolves no entity, not even `&lt;`. The reader now
passes the predefined ones itself.

## Mutations

All in one build, switched by an environment variable, over the 123 `lhef::` and
`unweight::` library tests. With none switched on all 123 pass; each mutation
fails at least one.

| # | mutation | failing tests (new ones, unless said) |
|---|---|---|
| 1 | sign dropped at acceptance | modulus twin, closed forms, signed files, process error |
| 2 | maximum taken on `w` | modulus twin only |
| 3 | one more random draw per trial | pinned points, three emission tests, six existing `blocks` tests |
| 4 | a refusal of negative values ignored | refuse-negatives test |
| 5 | `XSECUP` of a process from `σ_abs` | process share, exact cancellation, signed files |
| 6 | `XSECUP` of a one-process file from `σ_abs` | exact cancellation |
| 7 | quota from a part's `\|σ\|` | signed files |
| 8 | sample error divided by the net weight | cancellation error |
| 9 | common modulus from `\|σ\|` | signed files, exact cancellation |
| 10 | sign dropped on writing | signed files, exact cancellation, strategy attributes |
| 11 | `Buffer` normalised by the net weight | signed files, exact cancellation |
| 12 | undeclared sign let through | refusals |
| 13 | negative event let into stochastic rounding | refusals |
| 14 | process error from its share of the net `σ` | process share, signed files, process error |
| 15 | `modulus` line written always | closing record |
| 16 | attributes not written | all four attribute tests |
| 17 | attributes sorted | order, strategy attributes |
| 18 | source's tag spelling ignored | tag spelling |
| 19 | attribute names unchecked | malformed tag |
| 20 | source's tag kept after an edit | tag spelling |
| 21 | attributes not read | order, tag spelling, strategy attributes |

## For downstream sessions

- Return the signed weight from `ChannelIntegrand::value_in_channel` and leave
  `keeps_negative_values` alone.
- Fill `sigma_abs_pb` in the plan from the integration, and in the source from
  `BlockedPass::sigma_abs_from_events`. For a source split in parts, answer
  `part_sigma_abs_pb` too.
- `σ_abs` is the integral of the modulus *of the integrand that is unweighted*. For
  S events, whose weight sums several contributions at one point, that is not the
  sum of the parts' moduli.
- `N` signed events measure `σ` as well as `(1 − 2s)²·N` positive ones.
- `npLO`/`npNLO` go in `LheEvent::attributes`. aMC@NLO pads the values with
  spaces and writes `-1` for the order the event is not of.
- `Buffer` at `unity` flattens its overweights, so its file does not estimate
  `σ`, signed or not. This is as before.

## What `generate` would still need for an NLO run

1. **An artifact.** `integrate` writes a result record for an NLO run, with
   `sigma` and `sigma_abs` per part, but no grids and no maxima. `generate`
   starts from both.
2. **An integrand of events.** The record's parts (`born`,
   `virtual_plus_insertion`, `real_minus_dipoles`, `collinear`) are independent
   samples. An S event needs its contributions summed at one Born point with the
   shower counterterm, and an H event the rest, each a `ChannelIntegrand`.
3. **Its `σ_abs`.** The integral of that integrand's modulus, per part. The
   record's per-part `sigma_abs` is of other integrands and cannot stand in.
4. **An `EventSource`** that turns an accepted point into a record: S or H
   kinematics, flavour, colour flow, starting scale, attributes. The present
   selection of a subprocess refuses a point whose total is not positive, so the
   selection must run on moduli or on the Born.
5. **Messages.** `generate` prints several numbers relative to `σ`, which is
   unhelpful where `σ` is small against `σ_abs`.
6. The refusal of signed squared-order selections, still in place.

## Errors in the brief or the conventions

- "Quota" and "the weighted ones" are listed as separate cases; `Buffer` is the
  only weighted strategy.
- "The sum of written weights, or their mean, is the signed cross section" holds
  exactly only for `Buffer`. With `±` a common modulus it holds as an estimate.
- The machine's harness asks for a co-author trailer and a session link in
  commits; the repository's rule was followed instead.

## Found

- A leading-order proton run drops points of negative total density without
  saying so, which biases `σ(events)` upwards against the integration. The
  statistics could count them.
- `report_heaviest` in `generate.rs` recovers `w_max` as `value/ratio`, negative
  for a negative point.
- The doc comment of `EmitPlan::event_norm` says only `Buffer` writes anything
  but `average`; `UnitWeight` and `Quota` do too.
- No standing test holds a generated file against stored bytes (see Gate).
