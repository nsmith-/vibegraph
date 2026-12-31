---
type: Session Report
title: "P1 report: [QCD] in the proc card and the CLI"
description: "vibegraph integrate on a [QCD] card prints σ_LO, σ_NLO, the parts and K, and writes nlo.json; every request it cannot honour is refused by name."
status: draft
tags: [nlo, cli, process-grammar, report, sprint-nlo-fixed-order]
generated: {by: claude-code/claude-opus-5-6, at: 2026-12-31}
sources:
  - {id: brief, resource: "P1.md", title: "P1 brief"}
  - {id: design, resource: "../../../pipeline/nlo-subtraction-design.md", title: "Fixed-order NLO QCD by Catani–Seymour dipole subtraction"}
  - {id: commit, resource: "https://github.com/nsmith-/vibegraph/tree/claude/nlo-P1", title: "branch claude/nlo-P1: a7b9542, c0d7243 (merge)"}
---
`vibegraph integrate` accepts a process line ending in `[QCD]` and prints an NLO
cross section for both processes of exit criterion 1. All seven committed rows
run from their cards unchanged. A run leaves `nlo.json`, a record of numbers and
cards, and `generate` refuses it because a fixed-order result has no events.

## Commands for the sprint's rows

```sh
export LHAPDF_DATA_PATH=validation/pdf      # the fetched NNPDF23_lo_as_0130_qed
N=validation/nlo
vibegraph integrate $N/ee_jj_nlo_proc_card.dat --run-card $N/ee91_jj_run_card.dat  --out out/ee91_jj
vibegraph integrate $N/ee_jj_nlo_proc_card.dat --run-card $N/ee500_jj_run_card.dat --out out/ee500_jj
vibegraph integrate $N/dy13_nlo_proc_card.dat --run-card $N/dy13_m60_120_mu_mz_run_card.dat     --out out/dy_z
vibegraph integrate $N/dy13_nlo_proc_card.dat --run-card $N/dy13_m200_400_mu_mz_run_card.dat    --out out/dy_high
vibegraph integrate $N/dy13_nlo_proc_card.dat --run-card $N/dy13_m60_120_mu_2mz_run_card.dat    --out out/dy_2mz
vibegraph integrate $N/dy13_nlo_proc_card.dat --run-card $N/dy13_m60_120_mu_halfmz_run_card.dat --out out/dy_halfmz
vibegraph integrate $N/wp13_enu_nlo_proc_card.dat --run-card $N/wp13_mlnu50_run_card.dat --out out/wp13
```

One run each, default seed and the default 0.1% target, about 1 s of wall time.
These are readings of one seed and gate nothing. The references are the closed
form for the Drell–Yan rows and aMC@NLO for the others, in pb.

| row | σ_LO | reference | σ_NLO | reference | K | reference |
|---|---|---|---|---|---|---|
| `ee91_jj` | 33008(24) | 32970.2 | 34243(26) | 34205.6 | 1.03741(26) | 1.03747 |
| `ee500_jj` | 2.1724(15) | 2.17230 | 2.2536(18) | 2.25419 | 1.03739(47) | 1.03770 |
| `m60_120_mu_mz` | 1459.4(1.7) | 1455.61 | 1654.9(2.6) | 1652.05 | 1.1340(14) | 1.13495 |
| `m200_400_mu_mz` | 1.8884(18) | 1.88522 | 2.3800(30) | 2.37827 | 1.2603(13) | 1.26154 |
| `m60_120_mu_2mz` | 1624.2(2.1) | 1621.90 | 1670.0(3.1) | 1667.71 | 1.0282(14) | 1.02824 |
| `m60_120_mu_halfmz` | 1277.4(1.6) | 1275.49 | 1651.0(2.6) | 1648.93 | 1.2924(17) | 1.29278 |
| `wp13_mlnu50` | 9376(11) | 9369.67 | 10442(17) | 10443.9 | 1.1136(14) | 1.11465 |

σ_LO is high in all seven, by up to 2.2σ; the rows share one seed. Seeds 1–20 on
`m60_120_mu_mz`, same settings, unweighted mean with the error from the spread:
σ_LO 1454.96(37), σ_NLO 1651.37(52), K 1.13499(32), that is −1.8σ, −1.3σ and
+0.1σ. The mean of `((value − reference)/quoted error)²` is 1.03, 0.83 and 1.03,
so the printed errors are the right size.

## Decisions

1. **Artifact: a result-only record.** `nlo.json` holds a record name and version,
   the result object of `--output-ldjson`, and the text of the proc, run and param
   cards. It has no grids, so nothing could sample it, and it is not called
   `grid.bin.zst`. No artifact at all would have left a run without a trace of its
   cards. `generate` and `inspect` recognise the file, and also a missing
   `grid.bin.zst` beside it, and refuse with the reason.
2. **Multiparticle final states.** The NLO path sums the subprocesses of
   `e+ e- > j j` at fixed-energy beams. The LO refusal stays: its artifact and its
   event record are built for one external content, and lifting that is its own
   work. Different *incoming* particles (`l+ l- > j j`) are refused at both orders.
3. **Defaults are refused, not replaced.** A default run card has dynamical scales
   and five parton cuts. Switching them off for `[QCD]` would make one card mean
   two things, so one message lists every field with the value to set.
4. **The mass is checked before the virtual provider.** `p p > t t~` is outside the
   class three times over. The mass is the reason that a wider provider would not
   lift, so `NloProcess::new` reports it first, whatever the provider.
5. **Refused at the card, beyond the brief.** `[QCD]` with `> z >`, `/`, `$` or
   `$$`, since the selection has no counterpart in the loop; and a card where
   some lines have `[QCD]` and others do not.
6. **Options.** `--check`, the budget options, `--seed`, `--param-card` and
   `--no-maxima-scan` are honoured. `--map-*`, `--grid-*`, `--min-refine-accepted`,
   `--alpha-floor`, `--lanes` and `--allocate by-alpha` are refused together. An
   option given at its default value cannot be told from one not given, and is
   accepted. The budget is split by variance, under `--fixed-budget` too.
7. **A process with no coloured leg** (`e+ e- > mu+ mu- [QCD]`) runs, with a warning
   that the correction is zero, `K = 1 ± 0`, and only the Born part printed.
8. **`--output-ldjson` keeps `schema_version` 1.** An NLO result is marked by
   `perturbative_order`, a field no LO result has; `sigma` is σ_NLO.
9. **Event settings of the run card** (`nevents`, `use_syst`, …) are not read.

## Public interface

```rust
// diagrams::check
enum PerturbativeOrder { Lo, NloQcd }
SupportedProcess { perturbative_order: PerturbativeOrder, .. }
SupportedCard::perturbative_order(&self) -> PerturbativeOrder;     // one per card
enum LoopSpecRefusal { Orders { orders }, Mode { mode }, Decay }
Unsupported::{LoopSpec { process, reason: LoopSpecRefusal },
              NloSelection { process, selection }, MixedPerturbativeOrders { nlo, lo }}

// nlo::integrand::run_card (new)
struct FixedScales { mu_r: f64, mu_f: [f64; 2] }
fn fixed_scales(&RunCard) -> Result<FixedScales, UnsupportedRunCard>;   // every refusal at once
struct UnsupportedRunCard(pub Vec<RunCardRefusal>);
enum RunCardRefusal { DynamicalScale { .. }, NotAScale { .. }, Matching { .. }, Observable(..) }

// nlo::integrand::observable
struct PartonCut { field, value, off }            // shown as "ptj = 20 (set 0)"
ObservableError::PartonCuts(Vec<PartonCut>);      fn parton_cuts(&RunCard) -> Vec<PartonCut>;
```

The CLI side is `vibegraph-cli/src/integrate/nlo.rs`.

## Refusals

Each was run by hand on the built binary. Common text is shortened with `…`.

| request | text |
|---|---|
| no run card, or an LO one | `the run card has no next-to-leading-order reading:` then one line per setting: `fixed_ren_scale = False chooses the renormalisation scale per event … set fixed_ren_scale = True and scale to a scale in GeV`; the same for `fixed_fac_scale`; `the run card cuts on partons … ptj = 20 (set 0), drjj = 0.4 (set 0), draj = 0.4 (set 0), drjl = 0.4 (set 0), etaj = 5 (set -1)` |
| `50 = dsqrt_shat` | `… dsqrt_shat = 50 (set 0)` |
| no `mmll` at proton beams | `nothing bounds the invariant mass of the final state of '2 -2 > -11 11' from below … Set a minimum invariant mass (mmll, or mmnl with a neutrino)` |
| `p p > t t~ [QCD]` | `'21 21 > 6 -6': coloured leg 3 (PDG code 6) has mass 173 GeV; only massless partons are supported` |
| `e+ e- > b b~ [QCD]`, massive b | the same, `coloured leg 3 (PDG code 5) has mass 4.7 GeV` |
| `p p > e+ e- j [QCD]` | `no one-loop amplitude for 'g u > e+ e- u': it has 3 coloured external legs (1 (g), 2 (u), 5 (u)), not two; the only virtual provider covers one massless quark line joined once to a colourless vector boson` |
| `p p > e+ e- mu+ mu- [QCD]` | `… in diagram 17 the quark and the antiquark do not meet at one vertex …` |
| `u u~ > u u~ QED<=2 QCD<=2 [QCD]` | `Born diagrams have different coupling orders (QED=2 and QCD=2); fix them with '==' in the process line` |
| `l+ l- > j j [QCD]` | `'e+ e- > u u~' and 'mu+ mu- > u u~' have different incoming particles … name one initial state in the process line` |
| `[QED]`, `[QCD QED]` | `the perturbed order 'QED' is not supported; the only correction computed is the one in QCD, '[QCD]'` |
| `[real=QCD]` and the other modes | `the mode 'real' asks for part of a correction, or for a process without a Born; only the complete correction is computed, '[QCD]'` |
| `t > w+ b [QCD]` | `'[...]' is on a decay, whose width is computed at leading order only; remove the brackets` |
| `e+ e- > t t~, t > w+ b [QCD]` | the parser's, as in MadGraph: `'[...]' cannot be combined with decay chains` |
| `p p > z > e+ e- [QCD]` | `'> z >' selects among the Born diagrams, which has no counterpart in the loop and the real emission of a [QCD] line; remove it` |
| `[QCD]` line beside an LO one | `'…' is at next-to-leading order and '…' is not; a card has one order, so run the two separately` |
| `!a!` | unchanged |
| LO sampler options | `--allocate by-alpha, --alpha-floor, --lanes, --map-tau cannot be used with a [QCD] process card: …; drop the option` |
| `generate` on the record | `… is a fixed-order next-to-leading-order cross section, which has no events: its real-emission and subtraction weights have either sign and are not unweighted. To generate leading-order events, integrate the process without [QCD]` |
| `inspect` on the record | `… is the JSON record of a next-to-leading-order cross section, with no grids to inspect; its numbers are under "result" and can be read directly` |

`generate` without `--seed` asks for the seed first, as it does for any file.

## Cards

- The `dy13_*` and `wp13` run cards have the five parton-cut lines, `ee91_jj` and
  `ee500_jj` the two they lacked. `validate_nlo_drell_yan.rs` reads them as
  committed. The reference JSONs are unchanged.
- `wp13_mlnu50_run_card.dat` had `50.0 = dsqrt_shat`, which an NLO run refuses, and
  has `0.0` now. **A leading-order `vibegraph integrate` on this card needs
  `50.0 = dsqrt_shat` added**; the card says so.
- New proc cards: `dy13_nlo_proc_card.dat`, `ee_jj_nlo_proc_card.dat`,
  `wp13_enu_nlo_proc_card.dat`. The LO ones are unchanged.

## Changes to existing behaviour

- `integrate` checks that its output exists after reading the input card, not
  before, because the card decides the file name. It is still before enumeration.
- `enumerate` and `parameters` accept a `[QCD]` card and warn that they describe the
  Born only.
- The binary's one-line description names both orders.

## Gate

At `c0d7243`, the code merged with the sprint tip `9cdc0ff` (A1's dipole cut):

```text
cargo fmt --all --check                                clean
cargo clippy --workspace --all-targets -- -D warnings  clean
cargo test --workspace --no-fail-fast                  2877 passed, 0 failed, 35 ignored (88 binaries, cli_reference_docs among them)
cargo test -p vibegraph-lib --features extended-validation --test validate_nlo_drell_yan   4 passed, 1 ignored
cargo test -p vibegraph --features extended-validation --test cli_nlo_proton               1 passed
```

Clippy with `extended-validation` of both crates was clean at `a7b9542`, before the
merge, and was not repeated. The mutations below were also run on that code. The
printed cross sections of `ee500_jj` and `m60_120_mu_mz` are the same digits before
and after the merge. The CLI leaves the dipole cut at its default, `α = 1`, and has
no option for it.

`pixi run validate` was not run, as briefed. The CLI reference was regenerated with
`bash scripts/gen-cli-docs.sh`; the book itself was not built (`mdbook` is not
installed), so its new links were checked by reading only.

## Oracles

| test | compares with | cannot see |
|---|---|---|
| `cli_nlo`: `two_jets_from_the_committed_cards_give_the_closed_form_ratio` | K against `1 + αs/π`; the parts' sum; the record against the text; `generate`, `inspect` and overwriting refused | an error common to σ_LO and σ_NLO below 1%; one seed |
| `the_ldjson_result_is_one_marked_object` | the fields, and the last progress phase against the plan | values |
| `check_accepts_without_sampling…` | the same refusal with and without `--check` | — |
| `a_leading_order_run_card_is_refused_with_every_setting_to_change` | text, for the default and a written card | — |
| `processes_outside_the_class…`, `other_loop_specifications…`, `leading_order_sampler_options…` | text | requests not listed |
| `a_colourless_process_has_no_correction` | K = 1 exactly, no other part | — |
| `cli_nlo_proton`: `one_seed_smoke_of_drell_yan…` (banked) | σ_LO, σ_NLO, K of the Z window, 4 of the run's errors | anything below about 0.4%: `K + P` as a whole is 5.0(1.2) pb there |
| `check.rs`: three tests; `run_card.rs`: four | the typed result or refusal | what the CLI does with it |
| unit: `a_ratio_is_printed_to_its_error`, the phase plan | literals | — |

## Mutations

Each applied alone, in a copy of the tree, over the new tests of both crates. With no
mutation all of them pass.

| change | tests that fail |
|---|---|
| the card's order is always LO | `a_qcd_correction_is_carried`, eight CLI tests, the proton smoke test |
| a mode (`real`, …) is not a reason | two in `check.rs`, `other_loop_specifications…` of both layers |
| `> z >` accepted beside `[QCD]` | `selections_and_mixed_orders…` |
| `μR` read from `dsqrt_q2fact1` | `the_scales_are_read_from_their_own_fields` only |
| `fixed_fac_scale1`/`2` unread | `a_factorisation_scale_is_asked_for…` only |
| parton cuts left out when a scale is refused too | `the_default_card_is_refused…`, two CLI tests |
| no mass check before the provider | `processes_outside_the_scope…`, `processes_outside_the_class…`, the `cli_hard_errors` stdin test |
| one phase too many in the plan | the phase unit test, `the_ldjson_result…` |
| `R - sum D` left out of σ_NLO and K | `two_jets…`, the proton smoke test |
| `generate` does not recognise the record | `two_jets…` |
| K printed with one digit too few | `a_ratio_is_printed_to_its_error` |
| parts printed for a process that has none | `a_colourless_process…` |
| LO sampler options ignored | `leading_order_sampler_options…` |
| `--check` answers before the run card is checked | `check_accepts_without_sampling…` |
| densities at `2 μF` | the proton smoke test |

## Bundle concepts to update

- `process/supported-card-check.md:31,75,113`: the `LoopSpec` row, the two new
  variants, the perturbative-order field.
- `process/proc-card-grammar.md:90`: which modes are honoured.
- `pipeline/release-scope.md:21,25,77,88,109`: fixed-order NLO QCD for this class is
  in; events are not.
- `pipeline/beyond-leading-order.md:3-31`: "leading order only" and "parses NLO
  syntax and refuses it".
- `pipeline/nlo-subtraction-design.md:119` and its scope section: the refusals as
  built, the record.
- `backlog/feature/nlo-generation-missing.md` and
  `loop-level-ufo-models-unsupported.md:4,21`: both say `[QCD]` is refused.

## For downstream sessions

- A wider provider replaces `QuarkLineProvider` in `integrate/nlo.rs`, one line. The
  mass, mixed-order and run-card refusals do not depend on it.
- A jet algorithm would replace `parton_cuts` in `fixed_scales`; the guide's section
  "Next to leading order" and the refusal text both say there is none.
- The record is versioned (`record_version`), and has no reader in this repository
  beyond the two refusals.

## Errors in the brief

- "The CLI's one-line description if it says leading order only": it did, and so did
  the README, the book's introduction, chapter 1 and the bibliography. All changed.
- "A loop spec on a decay" has two cases. On a chain the parser refuses it before the
  check, as MadGraph does; the typed refusal covers `t > w+ b [QCD]`.

## Found

- **A target run often ends just above its target and warns.** Six of the seven rows
  above print `the reported error, 0.10x%, is above the 0.100% target`. That is the
  two-stage rule at work, inherited from LO. At NLO the target is on `Σ|w|` summed
  over the parts, so the error quoted on σ_NLO is larger still (0.16% in the Z
  window).
- **σ_LO at proton beams in the seven one-seed runs is high throughout** because the
  rows share the default seed. A comparison table over rows needs independent seeds.
- **The error of K at proton beams comes from `K + P`**, whose modulus is far above
  its value, as X2 measured. Sampling its `q q̄` and `q g` pieces on common points
  would be the first thing to try for a faster K.
