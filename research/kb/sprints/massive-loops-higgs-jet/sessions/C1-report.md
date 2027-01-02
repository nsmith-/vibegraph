---
type: Session Report
title: "C1 report: aMC@NLO run cards, the mode from the cards, the notice of loops left out"
description: "A [QCD] run reads aMC@NLO's own run card, chooses shower, merging and virtual from the cards, and names the massive quarks its loops lack."
status: draft
tags: [nlo, run-card, cli, mcatnlo, fxfx, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources: [6281a0c4, 874f3e49, 9329f9b9]
---
Branch `claude/mlh-C1`. `6281a0c4` is the run card, `874f3e49` the choices and the notice,
`9329f9b9` the merge of `origin/feat-nlo`, on which the gate below ran.

Done: all three parts of [the brief](C1.md). The survey's command line runs a four-flavour
FxFx card set with no option added. Its items `amcatnlo-run-cards-not-read`,
`nlo-run-mode-not-chosen-from-the-cards` and `nlo-run-does-not-say-heavy-loops-are-left-out`
can be closed.

**One thing to decide.** Every card that aMC@NLO writes has a `parton_shower` line, and the
default is HERWIG6. Under G1's rule the cards of the fixed-order reference rows therefore ask
for a shower that does not exist here, and are refused unless `--matched none` is given.
aMC@NLO itself chooses fixed order when it is launched, not in the card. I kept the rule and
added the `none` value, without which a fixed-order run from such a card is impossible.

## What was built

**The format.** A card is aMC@NLO's if it writes one name that only `RunCardNLO` has, at any
value. MadGraph looks at the process, or for the text `req_acc_FO`; every card it writes passes
both. A `[QCD]` run may also have a leading-order card, as all of this repository's do, so the
process cannot decide. A card with names of both is refused with the name to write instead, and
a name of neither is refused as unknown.

**The fields.** All 106 names of `RunCardNLO` at MadGraph 3.7.1, and three of our own
(`iappl`, `folding_over_legs`, `s_event_start`), have an entry in the table of
`vibegraph-lib/src/runcard/amcatnlo.rs` with the default and one of these uses:

| Use | Examples |
|---|---|
| sets the field of the same name | `ptj`, `jetradius`, `folding` |
| translated | the scales (reference × ratio), `mll`/`mll_sf` → `mmll`, `drll`/`drll_sf` → `drll`, `lhaid` (first of the list) |
| irrelevant to σ, with the reason | `req_acc*`, `npoints_FO*`, `QES_*`, `rw_*` |
| an output that is not written, with a warning | `reweight_scale`, `reweight_PDF`, `store_rwgt_info`, `pineappl` |
| refused off its default | `custom_fcts`, `pdfscheme`; `ickkw` of -1 or 4, `event_norm = bias` |
| refused for a matched run only | `shower_scale_factor`, `MCatNLO_DELTA`, `flavour_bias` |
| read with a photon in the final state only, refused there unless off | `ptgmin` and the isolation, `Rphreco`, `gamma_is_j` |

`mll*` and `drll*` act on other pairs in aMC@NLO than `mmll` and `drll` do here. They are
translated where the final states make the two the same, and refused otherwise.
`ickkw = 3` changes the scale flags and the jet definition as `check_validity` does, with a
warning for each.

**The mode.** `--matched`, else the card's `parton_shower`, else `ickkw = 3`, else fixed
order. **The virtual.** `--virtual`, else the closed form if it admits every subprocess, else
the loops over the model loaded again with its counterterms.

**The record.** `result` and `nlo.json` have `mode` (`run`, `shower`, `merging`, `because`),
and `virtual` has `because` and `quarks_left_out`. Fields were only added, so the version of
`nlo.json` stays 1.

**The notice.** `WARN the one-loop amplitudes leave out the closed loops of the massive quarks
b, t`, once per run, also under `--check`, and only if a subprocess has such loops:
`e+ e- > j j` has none.

## Public signatures

```rust
// vibegraph::runcard::amcatnlo
pub enum CardFormat { LeadingOrder, AmcAtNlo }
pub struct NloRunCard { pub card: RunCard, pub format: CardFormat,
                        pub parton_shower: Option<String>, pub warnings: Vec<String>, .. }
NloRunCard::parse(text, facts) / ::parse_file(path, facts) / ::of_leading_order(card)
NloRunCard::refuse_for_events(&self) -> Result<(), RunCardError>
NloRunCard::spelling(&self) -> Option<&'static str>
pub fn fields() -> impl Iterator<Item = (name, use, field or reason)>
// vibegraph::config
GlobalConfig::load_any_run_card(&self, parsed, model, facts) -> Result<NloRunCard, E>
// vibegraph::nlo::virtuals::left_out
pub fn quarks_left_out(borns: &[DiagramSet], model: &EvaluatedModel) -> Vec<String>
```

`parton_shower` is `None` unless the card writes the line: aMC@NLO's default is not a request.

## Deviations

- **`ickkw = 3` in a leading-order card now makes a matched run.** The brief asks both for that
  and for such a card to keep today's behaviour, which was a refusal. I took the first. Likewise
  a leading-order card with a jet process now gets the loops where it was refused.
- **Files outside the brief's list:** `vibegraph-lib/src/config.rs`,
  `vibegraph-lib/src/nlo/virtuals/left_out.rs`, `vibegraph-cli/src/error.rs`,
  `vibegraph-cli/src/integrate/choice.rs`, the guide's NLO section, the generated
  `docs/src/cli/reference.md`, and the defaults dump under `validation/madgraph/`.
  `nlo/integrand/run_card.rs` and `nlo/mcatnlo/run_card.rs` needed no change.
- **The notice enumerates the loop diagrams a second time.** `Omitted` is not reachable from
  the provider, and `oneloop/` was not mine to edit. The accessor wanted is under "For
  downstream sessions".

## Oracles

| Test | Compared against | Cannot see |
|---|---|---|
| `the_defaults_are_those_of_madgraphs_class` | a dump of MadGraph's own `RunCardNLO` | what a field's use is |
| `the_reference_cards_say_what_the_cards_of_their_rows_say` | the vibegraph card of each of 9 rows, every field; the differing names are listed exactly | what no card moves: the ratios, and `μR` taken for `μF` |
| `a_fixed_scale_is_its_reference_times_its_ratio` | numbers by hand, every factor different | the cross section |
| `lepton_pair_cuts_act_on_the_pairs_they_act_on_there` | `cuts.f`, read by hand | a misreading of `cuts.f` |
| `amcatnlos_own_card_gives_the_cross_section_of_ours` | the same seed from our card, all digits | what both cards share |
| `two_central_jets_from_the_card_of_the_reference` (extended) | aMC@NLO's σ_LO, σ_NLO and K | fields that the card leaves without effect |
| `the_option_decides_then_the_shower_then_the_merging` and the refusals beside it | G1's rule | whether the run obeys |
| `the_run_card_decides_where_no_option_does` | the artifacts; matched σ against fixed-order σ, within 4 standard errors | the split into S and H |
| `a_surveys_command_line_runs_a_merged_card_set` | the brief's command line, word for word | the numbers |
| `the_source_of_the_loops_follows_the_process` | the log of three processes and of a diagram artifact | the amplitudes |
| `the_massive_quarks_are_named_where_they_have_loops` | `b`, `t` by hand | how large the missing loops are |
| `a_loop_of_a_massive_quark_is_still_refused` | tripwire: fails once massive loops exist | |

σ from `amcatnlo/ee500_jj_ptj100_etaj15_run_card.dat`, seeds 21 to 25, unweighted mean:

| | here | aMC@NLO | pull | χ²/dof |
|---|---|---|---|---|
| σ_LO (pb) | 1.87789 ± 0.00038 | 1.87781 ± 0.00017 | +0.18 | 0.88 |
| σ_NLO (pb) | 1.81207 ± 0.00072 | 1.81263 ± 0.00023 | -0.74 | 1.61 |
| K | 0.96495 ± 0.00032 | 0.96529 ± 0.00015 | -0.94 | 1.46 |

The survey test runs the committed FxFx card with five edits: the density set (the tests have a
made-up one), `custom_fcts` removed, both beams at 1 TeV, and `ptj` at 20 GeV. The committed
card with its own densities was not run.

## Mutations

Each was switched on alone in one instrumented build of `9329f9b9`; with none on, all of these
tests pass. The last two rows are edits of an input.

| Mutation | Fails |
|---|---|
| a reason left empty | `every_entry_says_why` |
| the format told by `req_acc_FO` alone | `a_name_of_its_own_makes_a_card_amcatnlos` |
| leading-order names let through | `names_of_the_other_card_and_of_none_are_refused` |
| `muR_over_ref` dropped | `a_fixed_scale_is_its_reference_times_its_ratio` |
| `drll_sf` on pairs of two flavours | `lepton_pair_cuts_act_on_the_pairs_they_act_on_there` |
| `mll_sf` dropped | the reference cards, and two more |
| photon fields read without a photon | `photon_fields_act_on_photons_only`, and nine more |
| the refusals for events dropped | `settings_of_the_shower_are_refused_for_events_only` |
| a merging radius of 0.7 | `a_merged_card_is_made_consistent_as_madgraph_makes_it`, the reference cards |
| no warning for reweighting | `reweighting_changes_nothing_but_a_warning` |
| `pt_min_pdg` on a parton let through | `what_is_not_implemented_is_refused_by_name` |
| `custom_fcts` let through | `a_reference_card_with_user_code_is_refused_for_it` |
| `etaj` not read | the reference cards, `amcatnlos_own_card_gives_the_cross_section_of_ours` |
| quarks named without loops | `the_massive_quarks_are_named_where_they_have_loops` |
| massive loop lines accepted | `a_loop_of_a_massive_quark_is_still_refused` |
| `--matched none` ignored | both tests in `choice.rs`, `the_run_card_decides_where_no_option_does` |
| another shower taken for Pythia 8 | `what_the_card_cannot_have_is_refused_by_name` |
| the closed form taken for every process | `the_source_of_the_loops_follows_the_process` |
| no notice | `the_source_of_the_loops_follows_the_process` |
| `mll_sf` of 31 in the dump | `the_defaults_are_those_of_madgraphs_class` |
| `etaj = 5` in the card of the σ row, one seed | σ_LO = 1.9120 pb, 1.8% high where the gate allows 0.3% |

## Gate

On `9329f9b9`:

| Command | Result |
|---|---|
| `cargo fmt --all --check` | passed, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed, exit 0 |
| the same with `--features vibegraph/extended-validation,vibegraph-lib/extended-validation` | passed, exit 0 |
| `cargo test --workspace --no-fail-fast` | passed: 94 binaries `ok`, 3199 passed, 0 failed, 59 ignored |
| `cargo test --locked --workspace --no-fail-fast` in a checkout without the submodule | passed: 94 binaries `ok`, 3199 passed, 0 failed, 59 ignored |
| `cargo test -p vibegraph --features vibegraph/extended-validation,vibegraph-lib/extended-validation --test validate_nlo_amcatnlo -- two_central` | passed: `ok. 2 passed; 0 failed` |

No other test behind the feature was run.

`pixi run kb-lint` was not run: there is no `pixi` in this container.

## For downstream sessions

- **M2, and whoever wires massive loops in:** `quarks_left_out` assumes the provider's content is
  `LoopContent::massless_coloured`. It should ask the provider. The one accessor wanted is on
  `VirtualAmplitude`: the particles whose closed loops it left out, by name, empty by default,
  filled by `OneLoopProvider` from `LoopDiagramSet::omitted`. That needs `Omitted` to keep the
  particles and not only their number. `a_loop_of_a_massive_quark_is_still_refused` fails when
  this is due.
- **The survey:** count a gridpack as unpatched only if its card has no `custom_fcts`; a card
  with user cuts is refused by that name. Reweighting requests run, with a warning.
- **Anyone running an aMC@NLO card at fixed order:** give `--matched none`.
- **Tests that relied on the closed form being the default** and on its refusal have to say
  `--virtual analytic` now.

## Errors in the brief

- `iappl` is not a field of `RunCardNLO` at 3.7.1, which has `pineappl`. It is read as an older
  spelling.
- "Each aMC@NLO run card gives the same resolved settings" does not hold field by field. The
  seed differs; so do the cuts on photons, and on leptons where there are none, which our cards
  leave at the leading-order defaults; and the mass windows, which aMC@NLO's runs took from user
  code. The test lists the names for each row and allows no other.
- The cards of the proton rows cannot run as they stand, for that user code. The σ row is
  therefore one at lepton beams.

## Found

- `vibegraph run-card` reads every card as a leading-order one, so it reports the names of
  aMC@NLO's as unknown. The overview says so.
- A `[QCD]` process without a run card still gets MadGraph's leading-order default card, and is
  refused for its settings.
- A leading-order process with aMC@NLO's card is told "unknown run-card parameter", and not that
  the card is for another kind of process.
- Where the loops are chosen without an option, the param card is bound to two models in turn,
  and a warning about it appears twice.
