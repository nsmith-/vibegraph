---
type: Session Report
title: "E0 report: the event layer for matched NLO samples"
description: "The interface a matched integrand implements, its artifact, generation and record, tested on a closed-form stand-in; Pythia's reader takes the files; massless partons are written as they are, by measurement."
status: draft
tags: [fxfx, nlo, events, matching, lhef, pythia, report]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: lib, resource: "https://github.com/nsmith-/vibegraph/commit/bb2f3c6", title: "feat(nlo): events of a matched cross section, from integrand to event file"}
  - {id: mass, resource: "https://github.com/nsmith-/vibegraph/commit/5a7d782", title: "test(pythia): measure what the partons' mass shells matter to the shower"}
  - {id: cli, resource: "https://github.com/nsmith-/vibegraph/commit/8c7c6f9", title: "feat(cli): generate and inspect take the artifact of a matched integration"}
  - {id: tests, resource: "https://github.com/nsmith-/vibegraph/commit/e9fdfc6", title: "test(nlo): refuse a candidate that is no event for what it is"}
  - {id: lines, resource: "https://github.com/nsmith-/vibegraph/commit/ed47afe", title: "feat(nlo): one process line per Born multiplicity in a merged event file"}
  - {id: kept, resource: "https://github.com/nsmith-/vibegraph/commit/b688bec", title: "test(nlo): lower the S events' maxima alone to show that the excess is kept"}
---
Brief: [E0](E0.md). Branch `claude/fxfx-E0`, from `af87f74`. Deliverables 1 to
6 are in, with one limit: **no process can be run from the command line yet**.
`vibegraph integrate` has no way to make a matched artifact and `generate`
refuses one after reading it, because both need the matched integrand. What is
tested runs on the stand-in.

| Path | What it is |
|---|---|
| `vibegraph-lib/src/nlo/events/mod.rs` | the interface: `EventIntegrand`, `EventCandidate`, `signed_pick` |
| `vibegraph-lib/src/nlo/events/record.rs` | the checks on a candidate, and its Les Houches record |
| `vibegraph-lib/src/nlo/events/integrate.rs` | `integrate`: grids, maxima, `σ` and `σ_abs` per part |
| `vibegraph-lib/src/nlo/events/artifact.rs` | `MatchedArtifact`, its file |
| `vibegraph-lib/src/generate/matched.rs` | `generate`: the event source and the file |
| `vibegraph-lib/tests/common/matched_standin.rs` | the stand-in, which is also the worked example |
| `vibegraph-lib/tests/matched_events.rs` | the tests |
| `vibegraph-cli/src/generate/matched.rs` | the command; `inspect` prints a summary |
| `validation/pythia/nlo_masses.py` | the mass measurement |
| `validation/pythia/data/standin-*.lhe` | two files the writer made, for the reader's tests |

# The interface

```rust
trait EventIntegrand: ChannelIntegrand + Sync {
    fn parts(&self) -> Vec<EventPart>;       // {kind: S|H, born_multiplicity, channels}, in channel order
    fn channel_weights(&self) -> Vec<f64>;   // α_j, included in the channel's value, sum 1
    fn candidate(&self, channel: usize, u: &[f64], labels: &[f64; LABEL_DRAWS])
        -> Result<EventCandidate, CandidateError>;
}
fn signed_pick(weights: &[f64], draw: f64) -> Option<SignedPick>;   // {index, value: sign(w_i)·Σ|w|}

struct EventCandidate { incoming: [CandidateLeg; 2], outgoing: Vec<CandidateLeg>,
    resonances: Vec<CandidateResonance>, scale, matching: Vec<fxfx::scales::Matching>, alpha_qed, alpha_qcd }
struct CandidateLeg { pdg, color: [i32; 2], momentum: [f64; 4], mass }    // laboratory frame

nlo::events::integrate::integrate(&I, MatchedSetup, Budget, seed, &StopSignal)
    -> Result<MatchedArtifact, MatchedIntegrationError>;
MatchedArtifact::{write_to_path, is_at, read_hashed, sigma_pb, sigma_abs_pb, negative_fraction, loaded_model, check_integrand};
generate::matched::generate(&MatchedArtifact, &I, &MatchedAssets, &GenerateSettings, &GenerateOptions)
    -> Result<GenerateSummary, GenerateError>;
```

Values are in GeV⁻². `IDPRUP`, `npNLO`, `XWGTUP` and the `<scales>` line are not the
integrand's to give: the first two are its part's, the third the accept/reject's,
the last follows from `scale` and `matching`.

## Worked example

The stand-in, shortened. The contributions at a point are the flavour
combinations; the last coordinate is the draw that picks one.

```rust
impl ChannelIntegrand for StandIn {
    fn channel_grid_ndim(&self, channel: usize) -> usize { 4 + 3 * self.part(channel).0.partons() }
    fn scale_draw_ndim(&self) -> usize { 1 }              // unadapted, returned with the accepted point
    fn value_in_channel(&self, channel: usize, u: &[f64]) -> f64 {
        let (part, share) = self.part(channel);
        signed_pick(&Self::weights(part, u), u[u.len() - 1])
            .map_or(0.0, |pick| pick.value * share / GEV2_TO_PB)
    }
}
impl EventIntegrand for StandIn {
    fn candidate(&self, channel: usize, u: &[f64], labels: &[f64; LABEL_DRAWS]) -> Result<EventCandidate, CandidateError> {
        let (part, _) = self.part(channel);
        let pick = signed_pick(&Self::weights(part, u), u[u.len() - 1])…;   // the same contribution again
        let shown = part.contributions[pick.index];
        // momenta from u; colour lines from labels[0]; the shower scale from labels[1]
        Ok(EventCandidate { … })
    }
}
```

For the matched integrand: `weights` is, for an S part, one entry per Born
flavour combination, the counterterms of every emission already added; for an
H part, one per real configuration and flavour combination. The colour flow is
drawn with `labels[0]` from the Born point's flows, `labels[1]` orders the two
lines of a gluon, `labels[2]` is the draw
`mcatnlo::scale::ShowerScales::written` takes. Five remain.

## Departures

- **From the brief: the value is `sign(w_i)·Σ|w|`, not the signed sum.** An event
  accepted on `|Σw|` whose flavours are then picked by modulus has the right
  total and wrong flavours wherever signs differ at one point: contribution
  `i` appears with mean `|w_i|·Σw/Σ|w|`, not `w_i`. Accepting on `Σ|w|` and
  taking the picked contribution's sign is right for each, and is what
  aMC@NLO does (S2 §4). The mean over the draw is still `Σw`. The cost is a
  larger `σ_abs` where combinations cancel. A test holds this.
- **From aMC@NLO: partons are massless**, by the measurement below.
- **From aMC@NLO: no `<MonteCarloMasses>` block**, since no parton has such a
  mass. The driver does not read it.
- **The artifact is a second format** (`VGMATCHD`, version 1), not a variant of
  the leading-order one, whose reader refuses it. It stores the integrand's
  value at one point per channel; `generate` refuses an integrand that differs
  by more than 1e-6 of it.
- A precision target is relative to `σ_abs`, so a small `σ` is not chased.
- `stochastic-rounding` (G1 refuses signs there) and `--reweight-card` and
  `--systematics` are refused. Systematics set in the run card are switched
  off with a log line, and the header says `use_syst = False`.
- `ickkw = 3` stays refused in a run card, so a merged run is asked for by
  `MatchedSetup::merging {ptj, max_multiplicity}`; the event file's run card
  then says `ickkw = 3` and `ptj`.

# What a file's weights estimate

**The integral, exactly in expectation, weight above the maxima included.**

- Every event weighs `±σ_abs`. An accepted point whose modulus is `r > 1` times
  its channel's maximum is written `⌊r⌋` times plus once more with probability
  `frac(r)`. Nothing is cut off. aMC@NLO drops the excess (the manager's note
  from R7: 944 ± 10 pb in the events against 904 ± 7 integrated for a one-jet
  part), so its raw weights are not comparable with these; its samples
  normalised to `<init>` are.
- Under `quota` a part's number of events is its share of the *integration's*
  `σ_abs`, and only the signs come from the events. A file therefore carries
  the integration's error on each `σ_abs,k` and the binomial error of its signs.
- `XSECUP` and `XERRUP` are the integration's. A merged file has one line per
  Born multiplicity, `LPRUP` = `IDPRUP` = `npNLO`, each with the summed `σ` of
  its S and H parts. An unmerged file has one line, number 0, as aMC@NLO's. The
  writer could so far only split the total by the sample's own shares;
  `EmitPlan::process_sigmas` is new, and empty for leading order.
- The log gives the share of the modulus above the maxima
  (`UnweightStats::excess_share`), and the result `overweight_share` (all the
  weight of the points concerned) and `duplicate_share`.
- Copies are identical events, so a file with many has a larger error than its
  event count suggests.

`weight_above_the_maxima_is_kept` lowers the S events' maxima to a fifth and still finds
the closed-form cross section of each flavour, whole and in part of the mass
range.

# Masses

**The writer writes massless partons as they are.** aMC@NLO's own events,
stripped of their masses, shower to the same distributions within the
measurement.

80,000 events of `p p > e+ e- [QCD]` (eight aMC@NLO seeds, D1's `matched` card,
σ = 1754 pb), each showered with eight Pythia seeds in three forms:
*written* (u, d 0.33, s 0.5, c 1.5 GeV), *massless* (outgoing
three-momenta kept, energies and beams recomputed), *reshuffled* (the
massless event put back on the same shells at fixed energy and pair mass).
Settings are the driver's; no hadronisation.

The variants share events, so the comparison is paired, event by event, which is
sharper than comparing two samples:

| p-value | `ptll` | `yll` | `ptj1` | `njet` | `d01` | `d12` | `d23` | largest leg pull |
|---|---|---|---|---|---|---|---|---|
| massless − written | 0.123 | 0.394 | 0.156 | 0.102 | 0.174 | 0.827 | 0.601 | 2.49 (limit 4.02) |
| reshuffled − written | 0.331 | 0.093 | 0.066 | 0.824 | 0.571 | 0.386 | 0.287 | 3.10 |
| massless − written, 1348 events with an outgoing charm | 0.49 to 0.91 | | | | | | | passes |

The driver's nulls pass (smallest p 0.058 between files, 0.106 between Pythia
seeds), and as independent samples both variants pass everything.

What it can see: 0.5 to 1 % per bin. The lowest bins sit 0.8 to 1.0 % low at
about two standard deviations (`ptll` −0.79 ± 0.47 %, `ptj1` −0.93 ± 0.42 %,
`d01` −1.03 ± 0.62 %), and the 2-jet bin at +2.3 ± 1.0 %. An effect of that size
is not excluded; one above 2 % is, except in the 2-jet bin. Reshuffling does not
do better (its smallest charm p-values are 0.028 and 0.031), so there is
nothing to gain from it.

What it does not cover: bottom quarks (the sample has none, incoming or
outgoing, so the heavy-quark row is charm), merged samples, and hadronised
events. A b-quark leg should be measured again before a five-flavour run is
trusted.

**The densities are not the reference setup's.** The pinned NNPDF30 set needs a
download, so the sample uses MadGraph's built-in `nn23nlo` (NNPDF2.3 NLO,
α_s 0.119) and Pythia read the same set from its own files.

```
PDLABEL=nn23nlo SEEDS="101 102 103 104 105 106 107 108" pixi run --skip-deps -e madgraph \
  bash validation/pythia/generate_nlo_samples.sh matched
pixi run -e pythia python validation/pythia/nlo_masses.py --files target/nlo-pythia-samples/matched-s10[1-8].lhe.gz \
  --pdf .pixi/envs/pythia/share/Pythia8/pdfdata/NNPDF23_nlo_as_0119_qed_0000.dat \
  --seeds 1 2 3 4 5 6 7 8 --jobs 3 --out target/nlo-pythia/masses.json
```

To repeat it with the pinned set, **which needs the owner's consent to
download**: `bash validation/pdf/fetch.sh NNPDF30_nlo_as_0118_nf_4`, remove
`target/nlo-pythia-samples/matched-*`, run the first command without
`PDLABEL`, and the second without `--pdf`.

# Gate

The full runs are on `ed47afe`. `b688bec` changes one test after them; on it I reran
`fmt`, `clippy` and `matched_events`, the last in both checkouts, all passing.

```
$ cargo fmt --all --check                                 (no output)
$ cargo clippy --workspace --all-targets -- -D warnings   Finished, exit 0
$ cargo test --workspace --no-fail-fast                   exit 0: 3026 passed, 0 failed, 39 ignored, 92 binaries
$ cargo test --locked --workspace --no-fail-fast          exit 0: 3026 passed, 0 failed, 39 ignored
      (../hermetic, research/refs/mg5amcnlo empty)
$ pixi run -e pythia test-nlo-pythia                      Ran 33 tests, OK
$ pixi run -e pythia test-mlm-pythia                      Ran 30 tests, OK
$ pixi run kb-lint                                        0 errors, 11 warnings, none on this file
```

No test here is behind `extended-validation`: none reads the submodule, a density
set or a MadGraph run.

# Oracles

Tests in `matched_events.rs` unless named.

| Test | Compares against | Cannot see |
|---|---|---|
| `every_part_integrates_to_its_closed_form` | closed-form `σ`, `σ_abs` per part; ten seeds, unweighted mean and χ² | a wrong event at a right weight |
| `a_files_weights_estimate_…_binomial_error` | closed-form `σ`, `½(1 − σ/σ_abs)`, G1's error; ten seeds | flavours, momenta |
| `each_part_has_its_share_…_sign_balance` | each part's `σ_abs` share and sign balance | which flavours |
| `flavours_whose_signs_differ_…` | closed-form `σ` per flavour combination, whole and part of the mass range | colour, scales |
| `weight_above_the_maxima_is_kept` | the same closed forms, the S events' maxima lowered to a fifth | the size of the loss at ordinary maxima |
| `the_record_is_what_a_shower_reads` | D1's list, field by field | whether the integrand's numbers are right |
| `VibegraphFiles` (`test_nlo_shower.py`) | the driver's own reader, on the committed files; an aMC@NLO file's masses and widths | Pythia itself |
| `the_files_…_are_current` | those files against the writer now | |
| `a_cancelling_cross_section_…` | the messages at `σ ≈ σ_abs/50` | |
| `another_integrand_is_refused` | the stored probe values | a change that spares the probed points |
| `a_candidate_that_is_no_event_…` (`record.rs`) | one broken candidate per refusal | a consistent colour flow that is not the process's |
| `MassVariants` (`test_nlo_shower.py`) | momentum conservation, shells, pair mass | what Pythia does |

I also ran Pythia on the two committed files through `nlo_shower.py`: both are
showered, and in the merged one the hook's class counts equal the file's (24
matched, 8 weak, 0 events that differ).

Leading-order output: the binaries of `af87f74` and `ed47afe` gave 30 files of
equal SHA-256 (`e+ e- > mu+ mu-`, `> u u~ g`, `> w+ w-` with decays; the grid and
2000 events for each of `quota`, `unit`, `buffer` at `average`, `sum`, `unity`).
Fixed beams only: no density set is on this machine.

## Mutations

One build, each change behind a switch, `matched_events` run for each. Every one
fails at least one test; the unchanged code fails none.

| Change | Tests that fail |
|---|---|
| the sign of a value not kept apart in the shares | 9, among them the closed form |
| the event takes the sign of the summed weight | 5, among them the flavours |
| parts' quotas by `σ` instead of `σ_abs` | 8 |
| a part's events drawn from every channel | 7 |
| `npNLO` of an H event counts its partons | 3 |
| `npNLO` and `<scales>` written unmerged | the record, the committed files |
| an unmatched leg's scale at `SCALUP` | the record, the committed files |
| `ickkw` and `ptj` not written for a merged sample | the record, the committed files |
| the `<init>` lines split by the sample's shares | the record, the committed files |
| a weight above the maximum cut to one | `weight_above_the_maxima_is_kept` (1128 ± 4 pb against 1200), the committed files |
| no comparison with the stored values | `another_integrand_is_refused` |
| a point without an event passed over | `a_point_without_an_event_…` |
| the deviation quoted relative to `σ` | `a_cancelling_cross_section_…` |

# For downstream sessions

What the matched integrand must still supply:

1. An `EventIntegrand`. One channel weight per channel; a value that is a pure
   function of the point; contributions with equal labels and momenta added
   before `signed_pick`.
2. S and H on **separate channels**. A phase-space point that serves both is two
   channels, each with its own accept/reject; an H part's channel returns zero
   where only the S event exists.
3. Momenta in the laboratory frame, conserved to 1e-7 of the energy, and colour
   lines that close. `record` refuses anything else and the run stops with the
   reason, leaving no file.
4. `matching` for every outgoing leg, leptons included, when merged.
5. `scale` above 0.001 GeV.
6. In the CLI: replace the body of `integrand` in
   `vibegraph-cli/src/generate/matched.rs`, and its empty type; and decide the
   syntax by which `integrate` is asked for a matched run, then call
   `nlo::events::integrate::integrate` and `write_to_path`.

`summary(&artifact)` and `outcome(&artifact, &sample)` give the text lines for
both commands. Errors are quoted in pb and as percentages of `σ_abs`.

The process line must leave `/ b t` out: R6 reports that vibegraph refuses it on a
`[QCD]` line (its loops have no heavy quark).

# Errors found

- The brief asks for a value that is the signed sum *and* flavours picked by
  modulus. Together they give wrong flavour distributions; see Departures.
- The brief calls the leading-order writer's treatment a reshuffling. It does
  none.

# Found

- **A leg scale can fall in the wrong class by rounding.** The merging hook
  compares `trunc(1000·scale)` with that of the largest scale. An unmatched leg
  is written 0.001 below `SCALUP`, exactly one unit apart, so where `SCALUP`'s
  digits after the third decimal are zero, rounding in either product could make
  them equal. I did not observe it. aMC@NLO writes the same margin.
- `nlo_shower.py --pdf` now takes one grid file as well as a set directory, and
  `generate_nlo_samples.sh` takes `PDLABEL`.
