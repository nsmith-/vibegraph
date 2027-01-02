---
type: Session Report
title: "V1 report: `$` lists per process line and per decay, and vetoed pairing weights"
description: "Each subprocess is vetoed by its own line's `$` list, and a vetoed card's pairings are weighted by their vetoed amplitudes: dy_two_lists 481.93(24) against MadEvent's 481.89(34) pb. `$` on a decay: e+ e- > z h, h > e+ e- mu+ mu- $ z reads 80.57(7) zb against MadEvent's 80.51(6)."
status: draft
tags: [sprint-p, onshell-veto, decay-chains, identical-particles, cuts, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "V1.md", title: "V1 brief"}
  - {id: r1, resource: "R1-report.md", title: "R1 report, the amplitudes"}
  - {id: r2, resource: "R2-report.md", title: "R2 report, the cross sections"}
---
Starting commit `7ac997b5`. Item 1 is `528f71a2`, item 2 is `712cae98`, item 3 is
`90b3e176`, on the integration branch with D1 in it (`702c3564`). Items 1 and 2 were
handed back first, and their sections read as they did then. **[Item 3](#item-3-a-veto-on-a-decay)
has a section and a gate of its own.**

## What changed

- **Item 1.** Each subprocess takes the `$` list of its own process line, found by the
  process number its diagrams record (`OnShellLists`). Subprocesses marked differently
  get flavour groups of their own. A group's members still share the representative's
  marking, and that is still checked.
- **Item 2.** Each pairing amplitude has a veto of its own, inside its subprocess's, so
  the weight of pairing `p` is `|M'_p|² / Σ_q |M'_q|²`. The refusal is gone at fixed and
  at proton beams.

**The defects on the starting commit**, both through the binary:

```text
u u~ > e+ e- $ z  +  d d~ > e+ e- $ h
  ERROR 'u u~ > e+ e- $ z' and 'd d~ > e+ e- $ h' forbid different on-shell s-channels ('$');
  a card whose process lines differ in their '$' list is not supported
u d~ > z e+ ve $ w+, z > e+ e-   (cut_decays = F)
  ERROR 'u d~ > e+ e- e+ ve' carries a '$' veto, and its cut_decays = F exemption varies
  across pairings or subprocesses, ... that combination is not implemented.
```

Both cards integrate now.

## A subprocess that two lines generate

**Neither line wins in MadGraph.** Run on the pinned 3.7.1: both copies are generated,
kept and summed, each with its own marks.

| card | what MadGraph writes |
|---|---|
| `e+ e- > mu+ mu- $ z` + the same with `$ h`, unnumbered | `P1` with the vetoed `Z`, `P2` without |
| the same two lines, both `@1`, MadEvent | `matrix1` vetoed and `matrix2` plain, in one directory |
| the same, `output standalone` | one directory, which the last line overwrites |

`Process.__eq__` compares the id and the legs alone (`base_objects.py:3787`); a
duplicate raises only if the diagrams are equal as well (`madgraph_interface.py:3374`).
This crate keeps refusing the card (`DuplicateSubprocess`), with or without a `$`.

## Where every vetoed amplitude vanishes

The diagrams partition into the pairings, so `M' = Σ_p M'_p`. Where every `M'_p` is zero,
`M'` is too: the integrand is zero whatever the weights are, and they read zero. So the
definition is consistent everywhere. It is also forced, given the unvetoed card's
weights: shares of the unvetoed `|M_p|²` would give part of `|M'|²` to a pairing whose
diagrams are all zeroed.

## Cross sections

Five seeds a side, unweighted means, pb.

| row | MadEvent | here | pull | χ²/dof | check |
|---|---|---|---|---|---|
| `dy_two_lists` | 481.89(34) | 481.93(24) | +0.10 | 0.65 | agrees |
| `dy_uu_noz` | 176.00(15) | 176.18(9) | +1.06 | 1.00 | agrees |
| `dy_dd_noh` | 305.72(22) | 305.79(16) | +0.24 | 0.07 | agrees |
| `dy_dd_noz` | 43.780(35) | 43.805(32) | +0.53 | 2.44 | agrees |
| `zev_veto`, `single` | 1.4214(12)e-4 | 1.4206(22)e-4 | −0.32 | 1.09 | agrees |
| `zev_veto`, default | 1.4214(12)e-4 | 1.4310(16)e-4 | +4.78 | 1.75 | **deviates, +0.67 %** |
| `zev`, default | 5.1775(33)e-3 | 5.2198(75)e-3 | +5.14 | 0.90 | deviates, +0.82 % |

`zev_veto` in the default mode is `Today::Deviates`, as the brief asks: MadGraph keeps
one pairing.

## The closure of item 2

- **The weights.** 2000 points at √s = 500 and 105 GeV. Wherever a pairing survives, the
  two weights sum to one within 1e-14. Each equals the share of diagram subsets chosen by
  hand, with no difference. 1262 points moved from the unvetoed weight, 447 had one
  pairing gone, 63 had both.
- **`cut_decays = T`.** 124.46 ab, the mean of five seeds (124.16 to 124.76, each ± 0.61
  to 0.69), against R2's 124.4. The grids are byte-identical to the starting commit's,
  which integrated this card already. Point by point, `F` equals `T` wherever `T` accepts.
- **The window going to zero**, on one set of points and one map:

| window, widths | 15 | 0.4 | 0.2 | 0.1 | 0.05 |
|---|---|---|---|---|---|
| 1 − σ/σ(no veto) | 0.960 | 0.421 | 0.242 | 0.121 | 0.065 |

The window here is the veto's alone, because a card's `bwcutoff` also sets the decay's own
window. The last four steps follow the Breit–Wigner's `atan(2c)` within 6 %.

## An unchanged card

The starting commit's release binary against `712cae98`'s: 96 cards enumerated (both
censuses and six `$` cards), the SHA-256 of `diagrams.bin.zst` and of `diagrams.json`
equal on all 96, 13 of them refused alike. Eight fixed-seed integrations, four with a
`$`, give equal `grid.bin.zst`.

## What the tests see

| test | compares | cannot see |
|---|---|---|
| `chains_and_vetoes_against_madgraph_per_diagram` | `ee_to_llz_vetoes_per_line` per diagram with MadGraph | flavour grouping; the integrand |
| `lines_with_different_lists_are_marked_apart` | markings and groups of a two-list card | an amplitude |
| `lines_sharing_a_process_number_must_share_the_list` | the refusal | — |
| `a_vetoed_card_s_weights_are_those_of_the_vetoed_pairing_amplitudes` | weights with hand-picked diagram subsets | whether an integrand uses them |
| `a_vetoed_pairing_weighted_share_is_the_vetoed_pairing_amplitudes` | the fixed-beam value and the event record | which lines are marked |
| `each_ordering_s_pairing_weight_is_the_vetoed_amplitudes` | both proton beam orderings | which lines are marked |
| `a_vetoed_pairing_weighted_value_is_a_share_of_the_unweighted_one` | `F` with `T` and with no cuts, per point | a wrong weight between 0 and 1 |
| `a_vetoed_pairing_weighted_cross_section_tends_to_the_unvetoed_one` | σ against the window | a wrong weight |
| `a_vetoed_pairing_weighted_matrix_element_is_the_scalar_value_lane_by_lane` | lanes with scalar | an error both share |
| the σ rows | the binary with MadEvent | compensating errors; below about 0.3 % |

Mutations, run with env-switched mutants on item 2's tree:

| mutation | tests that fail |
|---|---|
| every set takes the first line's list | the amplitude row, `lines_with_different_lists…` |
| every set takes the union of the lists | the same two |
| groups not split by marking | `lines_with_different_lists…` |
| the same-number check dropped | `lines_sharing_a_process_number…` |
| weights from the unvetoed amplitudes | the hand-picked, fixed-beam and proton weight tests |
| the two pairings' vetoes swapped | the same three |
| veto not installed on the proton pairings | `each_ordering_s_pairing_weight…` |
| veto not installed on the fixed-beam pairings | **none at first**; the fixed-beam share test was added for it and fails |

**Tests replaced or removed**, because they pinned the refusal:
`onshell::a_veto_on_a_pairing_weighted_group_is_refused` became
`a_pairing_weighted_group_has_a_veto_per_pairing`; the `cli_hard_errors` test now checks
that such a card integrates, on `u d~ > z e+ ve $ w+, z > e+ e-`;
`decay_pairing::the_onshell_veto_refusal_lifts_in_single_mode` is deleted, and the
`single` row of `zev_veto` covers that mode.

## Signatures changed

These are items 1 and 2, which leave `diagrams/check.rs` alone. Item 3's are in
[its section](#item-3-a-veto-on-a-decay).

- Removed: `diagrams::forbidden_onshell_ids`, `onshell::refuse_vetoed_pairing_weights`,
  `OnShellVetoError::PairingWeighted`.
- New: `diagrams::OnShellLists`;
  `diagrams::forbidden_onshell_lists(&SupportedCard, &UFOModel) -> Result<OnShellLists, DiagramError>`;
  `onshell::with_pairing_vetoes(vetoes, sets, splits, cuts, lists, evaluated)`, which a
  fixed-beam caller has to call on a pairing-weighted card, or `use_onshell_veto` panics;
  `OnShellVetoError::UnknownLine`; `ProtonError::OnShellVeto`.
- `&OnShellLists` in place of `&[i64]`: `onshell::subprocess_vetoes`,
  `onshell::group_vetoes`, `proton::derive_flavor_groups_with`,
  `multiplicity::multiplicity_groups_of`, `multiplicity_groups_of_with`.
- `DiagramError::MixedOnShellVeto` now means two lines that share a process number.

Files outside the brief's list: `hadronic.rs`, `proton.rs`, `multiplicity.rs`,
`generate.rs`, `config_share.rs`, `hadronic/lanes/tests.rs`, `reweight/engine.rs`,
`diagrams/decay_pairing.rs`, and the CLI's `integrate.rs`, `generate.rs` and
`enumerate.rs`. No artifact or event-record format number moves.

## MadGraph's fermion `P1D`

Not reached. This crate never evaluates that propagator form: it drops the diagrams that
carry a zeroed line, for a pairing's veto as for a subprocess's. Vetoed fermions are
handled as before, and `w+ b w- b~ $ t t~` stays informational.

## Gate of items 1 and 2

On `a20c8143`, items 1 and 2 with the integration branch merged in. The commits after
it change only this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with both `extended-validation` features | ok |
| `cargo test --workspace --no-fail-fast` | 2698 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2698 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-diagrams` | 63 passed, 0 failed |
| `pixi run --skip-deps validate-amplitudes` | 51 passed, 0 failed |
| `pixi run --skip-deps validate-sigma` | 8 passed, 0 failed, 33 ignored (probes and the long tier) |
| the vetoed σ rows through the binary: `cli_onshell_veto`, `cli_refused_card_sigma`, `cli_refused_card_sigma_proton` | 4, 1 and 3 passed |
| `cli_decay_chain_events`, `a_forbidden_onshell_line_on_a_chain_core_matches_madevent` | 1 passed, pull +0.59 |
| `scripts/check-tracked-files.sh` | ok |
| `python3 scripts/kb.py lint` | 0 errors |

`validate-sigma` has no `$` row; those are in the three `cli_*` binaries, run with
`cargo test -p vibegraph --profile release-debug --features extended-validation --test <name>`.

Not run: `pixi run validate`, `validate-hadronic`, the long tiers.

## The items

| item | clause | state |
|---|---|---|
| `onshell-veto-lists-differing-per-line-refused` | a card with a list per line runs, each subprocess vetoing its own | met |
| | σ check against MadEvent on one such card | met, `dy_two_lists` |
| `onshell-veto-with-pairing-weighted-cut-refused` | weights formed from the vetoed amplitudes | met |
| | the two Wto2Q-3Jets HT cards integrate, or stay refused with the reason recorded | met, both integrate |
| `onshell-veto-on-decay-refused` | a chain card with `$` on a decay runs | met |
| | its σ matches MadEvent's under the seed policy | met, `zh_h4l_veto` |

The two private cards, each with its own run card, parameter card and PDF set (325300),
through `vibegraph integrate ... --target-rel 0.03 --no-maxima-scan -j 2` on `90b3e176`.
One seed each:

| card | `--check` | σ here / MadGraph − 1 | pull | wall |
|---|---|---|---|---|
| HT-400to800 | ok | −1.1 % ± 2.4 % | −0.5 | 418 s |
| HT-800to1500 | ok, with a substitute PDF set | +0.3 % ± 2.7 % | +0.1 | 399 s |

Both sides are the matrix-element cross section, with `xqcut` and the `ickkw = 1` scales
applied and **before** the shower's MLM veto, so matching does not enter the comparison. It
excludes a gross error in the veto or the pairing weights, not one of a few percent.
MadGraph's numbers are from 2.9.18, and its survey step.

## Item 3: a veto on a decay

The core and every decay of a line, nested ones included, have a `$` list of their own. A
propagator takes the list of the innermost decay whose products include all of the
line's, found by the chain node the diagram already records. Nothing new is stored on a
diagram, and no format number moves.

On `702c3564`, the base of this item, the binary says of `zh_h4l_veto`:

```text
ERROR ... the forbidden on-shell s-channel '$ z' is on the decay 'h > e+ e- mu+ mu-',
which is not supported: the veto marks the core process's propagators only.
```

### The marks through gluing and relabelling

MadGraph's `matrix.f` says which propagators are `P1D`, and the amplitude rows compare
every diagram, helicity and point with it. All five rows agree to 3e-12 or better.

| row | what it shows |
|---|---|
| `ee_to_zh_h_eemumu_vetoz`, the amplitude of `zh_h4l_veto` | both `Z` lines marked, inside, outside and either side of the window |
| `ee_to_zh_h_eetata_vetoz` | the photon diagrams survive |
| `ee_to_mumuh_h_eetata_vetoz` | the core's own `Z` on its pole is not marked |
| `udx_to_lm_m_lln_vetow`, **new** | `mt > lt- lt+ nt $ wt+`: a **Majorana** decays, and its `lt+` is identical to the core's. Both pairings equal MadGraph's at exchanged momenta. The `wt-` line is left alone |
| `udx_to_w_w_lm_m_lln_vetow`, **new** | the same list one decay deeper, below a forced line of the vetoed particle |

The products of `zh_h4l_veto` are four different particles, so it has no relabelling to
survive. Identical particles are covered by the two new rows and by
`a_decays_list_marks_its_own_lines`: seven chains, nested, with a list on either of two
decays, or a muon or electron pair shared between parts.

The new rows were banked with the pinned MadGraph. `gen_chain_jamps.py` could not read a
`W(1,n)` broken over two Fortran lines, which is fixed; a committed table
(`ee_to_mumuh_h_eetata_vetoz`) regenerates byte for byte.

### Cross section

pb, unweighted means.

| row | MadEvent, five seeds | here | pull | χ²/dof |
|---|---|---|---|---|
| `zh_h4l_veto`, the gate's five seeds | 8.0509(62)e-8 | 8.0812(110)e-8 | **+2.42** | 0.57 |
| `zh_h4l_veto`, twenty others | 8.0509(62)e-8 | 8.0572(72)e-8 | +0.66 | 0.94 |
| `zh_h4l`, the gate's five seeds | 2.1191(26)e-6 | 2.1214(25)e-6 | +0.64 | 0.55 |
| `zh_h4l`, eight others at twice the precision | 2.1191(26)e-6 | 2.1241(10)e-6 | +1.81 | 0.27 |

The +2.42 passes the test's limit of 3 but is close, so I checked it two ways. Twenty
other seeds do not repeat it. And neither card has a cut, nor the decay a photon diagram,
so the share of the width that the veto leaves is an exact two-dimensional quadrature:

| | σ(veto)/σ(full) |
|---|---|
| quadrature | 0.037956 |
| here, twenty and eight seeds | 0.03793(4) |
| MadEvent | 0.03799(6) |

`generate` runs on the same grid: of 5000 events, none has an electron or muon pair in
the window (54.567 to 127.809 GeV; the largest pair mass is 54.566), and each carries the
Higgs as its one status-2 record.

### What is refused, by name

Two decays of one particle to the same products with **different** lists:

- `e+ e- > z z, z > e+ e- mu+ mu- $ z, z > e+ e- mu+ mu-`. Exchanging all of the
  products gives the same graph with the other decay's lines marked, so the sum over
  pairings has no one vetoed amplitude.
- `e+ e- > z z z, z > e+ e- $ z, z > e+ e-`. MadGraph's process identity leaves the list
  out (`base_objects.py:3795`), so it takes the two for one and drops a list silently.

Equal lists run, and so do different lists that mark nothing. The fermion `P1D` is still
never evaluated: a decay's zeroed line drops its diagrams, as a core's does.

### An unchanged card

The release binary of `702c3564` against item 3's, by the check used for items 1 and 2:
96 of 96 enumerations equal (13 refused alike) and 8 of 8 fixed-seed grids equal, by SHA-256.

### Tests and mutations

| mutation | tests that fail |
|---|---|
| every line read against the core's list | the amplitude rows, `a_decays_list_marks…`, `…has_a_veto_per_pairing`, `decays_vetoed_in_two_ways…` |
| the outermost decay instead of the innermost | the amplitude rows, `a_decays_list_marks…` |
| forced lines marked too | `a_decays_list_marks…`, `decays_vetoed_in_two_ways…` |
| a decay's products taken where they were before relabelling | all four of the first row |
| the decays' lists dropped | the same four, and `lines_sharing_a_process_number…` |
| the decays' lists in reverse order | the amplitude rows, `a_decays_list_marks…` |
| a nested decay's nodes numbered from the wrong place | `decays_vetoed_in_two_ways…` |
| either of the two refusals dropped | `decays_vetoed_in_two_ways…` |

None of these tests sees the phase space or the flavour grouping; the σ row sees the
first, `lines_with_different_lists_are_marked_apart` the second. The σ row cannot see
anything below about 0.3 %.

**Tests changed because they pinned the refusal**: `check.rs`'s
`a_forbidden_onshell_line_on_a_decay_is_refused` became
`a_forbidden_onshell_line_is_kept_by_the_part_it_is_on`; in `cli_hard_errors`,
`cli_a_forbidden_onshell_line_on_a_decay_is_refused` became
`cli_decays_vetoed_in_two_ways_are_refused`; one card of `cli_check_only` changed the same way.

### Signatures changed by item 3

- `diagrams/check.rs`: the variant `Unsupported::DecayOnShellVeto` and the private
  `decay_text` are removed. No function signature changes.
- `diagrams/mod.rs`, crate-private: `LineLists` is new, and `OnShellLists::of` returns it
  in place of `&[i64]`. `OnShellLists::ids` and `is_empty` now cover the decays.
- `diagrams/chain.rs`, private: `stitch_set` takes the lists, `assignments` can refuse.
- `onshell.rs`, crate-private: `OnShellVeto::new`, `marked_lines` and `with_pairings` take
  `&LineLists`.

D1's lines (`slot_symmetric_key`, the relabelling) are untouched.

`ProcessFacts::onshell_veto` still reads the core alone: MadGraph sets `sde_strategy = 1`
from the line's own process and never looks at its decays (`banner.py:5058`).

## Gate of item 3

On `285ff713`, item 3 with the integration branch merged in, M2 included. The commits
after it change this report, one concept and a line number in a comment.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with both `extended-validation` features | ok |
| `cargo test --workspace --no-fail-fast` | 2735 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2735 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-diagrams` | 63 passed, 0 failed |
| `pixi run --skip-deps validate-amplitudes` | 51 passed, 0 failed |
| `pixi run --skip-deps validate-sigma` | 8 passed, 0 failed, 33 ignored (probes and the long tier) |
| `cli_onshell_veto`, `cli_refused_card_sigma`, `cli_refused_card_sigma_proton` | 4, 1 and 3 passed |
| `cli_decay_chain_events`, `a_forbidden_onshell_line_on_a_chain_core_matches_madevent` | 1 passed, pull +0.59 |
| `scripts/check-tracked-files.sh`, `python3 scripts/kb.py lint` | ok |

Not run: `pixi run validate`, `validate-hadronic`, the long tiers. The unchanged-card check,
the twenty seeds and the event sample used `90b3e176`, before the merge.

`zh_h4l_veto` also runs in the plain `cargo test`, where `onshell_veto_chain_rows` now takes
210 s on four cores. The refused row cost nothing there before.

## Found

- **Two lines with the same `@N` and different `$` lists are refused here and accepted by
  MadGraph.** A diagram records only the number of its line. The message says to use
  different numbers, which unnumbered lines get by themselves. No card in this
  checkout does it: 145 files hold process lines, 2 of them a `$` list, one of those
  over several lines. CMS's cards are not in the checkout and were not counted.
- **A card that generates one subprocess twice is refused here and summed by MadGraph.**
  This is not new and not about `$`.

- **One seed in twenty of `zh_h4l_veto` missed its target by a factor of seven**: seed 16
  quotes 81.5 ± 1.1 zb at `--target-rel 2e-3`, the others 0.10 to 0.34. Its value is
  consistent, so this is a rare large weight and no bias. I did not look further.

## Concepts corrected

- [s-channel restrictions](../../../process/s-channel-restrictions.md): a list per line,
  two lines with one subprocess or one number, the vetoed pairing weights, the `zev_veto` row.
- [supported-card check](../../../process/supported-card-check.md): what
  `MixedOnShellVeto` means.
- [identical particles across decays](../../../process/identical-particles-across-decays.md):
  the `$` interaction.
- For item 3: [s-channel restrictions](../../../process/s-channel-restrictions.md),
  [supported-card check](../../../process/supported-card-check.md),
  [decay chains](../../../process/decay-chains.md),
  [release scope](../../../pipeline/release-scope.md), and the guide's
  `docs/src/guide/03-diagrams.md`, which also still said that all lines share one list.
