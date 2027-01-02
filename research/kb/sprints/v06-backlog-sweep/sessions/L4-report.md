---
type: Session Report
title: "L4 report: a decay whose particle its process does not have"
description: "MadGraph drops such a decay with a warning, and so does vibegraph now: 526.53(27) fb against MadEvent's 526.24(14). Two lines that give one process stay refused, with a message that says MadGraph counts it twice."
status: draft
tags: [sprint-p, decay-chains, proc-card, duplicates, madgraph-parity, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, 4 vCPU, linux-64, 2027-01-02"
  command: "see each section"
sources:
  - {id: brief, resource: "L4.md", title: "L4 brief"}
  - {id: p16, resource: "../decisions/P16-drop-a-decay-without-a-parent-with-a-warning.md", title: "Decision P16"}
  - {id: p17, resource: "../decisions/P17-refuse-two-lines-that-give-one-process.md", title: "Decision P17"}
---
Starting commit `94380a91`.

## What changed

- **The drop** ([P16](../decisions/P16-drop-a-decay-without-a-parent-with-a-warning.md)). A decay
  whose particle the process one level up does not have is dropped with a warning, as MadGraph
  drops it. It was an error.
- **The refusal** ([P17](../decisions/P17-refuse-two-lines-that-give-one-process.md)). Two lines that
  give one process are still refused, and the message now says what MadGraph does. Nothing is summed.

**The defect on the starting commit**, through the binary:

```text
e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~
  ERROR decay chain '...': no final state of the core has W+ to decay; MadGraph would drop
  the decay (did a nested decay lose its parentheses?)
```

**The same card now:**

```text
WARN the decay 'w+ > e+ ve' in 'e+ e- > t t~, t > w+ b, w+ > e+ ve, t~ > w- b~' is dropped for W+:
no final state of 'e+ e- > t t~' has it. MadGraph drops it too, and the cross section is the one
without it; to decay the W+ of 't > w+ b', nest the decay in its parentheses: (t > w+ b, w+ > e+ ve)
```

## MadGraph's rule for a dropped decay

Run on 23 cards with the pinned 3.7.1. The code is `diagram_generation.py:1396`–`1431`.
It prints:

```text
WARNING: Decay without corresponding particle in core process found.
Decay information for particle(s) w+ is discarded.
```

| card | what MadGraph generates |
|---|---|
| `t t~, t > w+ b, w+ > e+ ve` | the W undecayed |
| `t t~, (t > w+ b, w+ > ta+ vt, ta+ > vt~ e+ ve)` | the inner decay alone goes: the W decays, the tau does not |
| `t t~, t > w+ b, (w+ > ta+ vt, ta+ > …)` | the group goes whole |
| `t t~, t > w+ b, w+ > ta+ vt, ta+ > …` | both go, in one warning naming `w+,ta-` |
| `t t~, w+ > e+ ve` | the core, undecayed |
| `w+ w-, wz > ll ll` with `wz = w+ z` | the W+ decays; only the Z is dropped |
| `z z, t > w+ b, z > e+ e-, z > mu+ mu-` | one matrix element: decays are assigned to legs after the drop |
| `t~ b w+, t~ > w- b~, w+ > e+ ve, w- > …` | the core's W+ decays, the top's W- does not |
| `t t~ > z z, t > w+ b, z > e+ e-, z > mu+ mu-` | **no warning**: the top is a beam. It decays nothing, but counts as a decay, so all three Z pairings come out |

vibegraph follows each row, and warns in the last one too.

## Two lines that give one process

| lines | MadGraph 3.7.1 |
|---|---|
| `e+ e- > mu+ mu-` twice, unnumbered | both generated, `P1_ll_ll` and `P2_ll_ll`, and added |
| the same, both `@1` | `InvalidCmd : Duplicate process Process: e+ e- > mu+ mu- WEIGHTED<=4 @1 found.` |
| `p p > e+ e-` and `u u~ > e+ e-`, numbered apart or both `@1` | both generated, and added |
| `t t~, t > w+ b, w+ > e+ ve` and the same with `w+ > mu+ vm` | both W decays dropped, both generated, and added |

**MadGraph prints nothing about the double count.** For the first row, everything it says about the
number of processes is:

```text
1 processes with 2 diagrams generated in … s
Total: 1 processes with 2 diagrams
1 processes with 2 diagrams generated in 0.001 s
Total: 2 processes with 4 diagrams
```

No warning follows, here or for the third and fourth rows. The second row is not in V1's
report, and the concepts now say it.

**Nor does it on card 98**, where both causes meet. What it prints for the first two lines, without the `INFO`
lines:

```text
generate   p p > R2p23 R2p23~, (R2p23 > b lepP),  (R2p23~ > t~ nuEM,  t~ > w- b~, w- > lepM anuEM) @0
WARNING:  Decay without corresponding particle in core process found.
Decay information for particle(s) w+ is discarded.
Please check your process definition carefully.
This warning usually means that you forgot parentheses in presence of subdecay.
Example of correct syntax: p p > t t~, ( t > w+ b, w+ > l+ vl)
1 processes with 53 diagrams generated in 0.048 s
Total: 1 processes with 53 diagrams
add process p p > R2p23 R2p23~, (R2p23 > b lepP),  (R2p23~ > t~ nuEM,  t~ > w- b~, w- > q5 q5) @1
WARNING:  Decay without corresponding particle in core process found.
Decay information for particle(s) w+ is discarded.
...
1 processes with 53 diagrams generated in 0.063 s
Total: 2 processes with 106 diagrams
```

So MadGraph warns of the dropped decay (by the name `w+`, whichever W it is), and says nothing of the two
processes being the same. Neither the generation log nor the run log of seed 1001 holds "duplicate", "twice"
or "same process". The run of seed 1005 shows the copies: 3.057, 3.055, 3.056 and 3.063e-7 pb for lines
`@0` to `@3`, added to 1.2232e-6.

The message here, on the fourth row's kind of card (the CMS card 98):

```text
ERROR process lines 1 ('p p > R2p23 R2p23*, …, w- > lepM anuEM)') and 2 ('…, w- > q5 q5)') both give
g g > b e+ W- b~ ve and 55 more subprocesses, so the cross section would count them twice. MadGraph
generates both and adds them without saying so. The lines read differently, but these decays are
dropped, because their particle is not in the process they are written under: 'w- > lepM anuEM' from
line 1; 'w- > q5 q5' from line 2. Nest each in parentheses with the decay that produces its particle,
or remove one of the lines
```

Lines with one number get the same message with MadGraph's rule for them: it refuses equal
amplitudes and adds the rest.

## Cross sections

Five seeds a side, unweighted means. Every seed is a fresh process directory on MadEvent's side for
the first row; the second row reuses one directory.

| row | MadEvent | here | pull | χ²/dof, MadEvent / here |
|---|---|---|---|---|
| `ttx_dropped_w`, 500 GeV | 526.24(14) fb | 526.53(27) fb | +0.94 | 0.59 / 0.89 |
| card 98, lines `@0` and `@2` only | half of 1221.6(9) zb = 610.8(4) zb | 610.5(5) zb | −0.53 | 0.53 / 0.42 |

- **The first row sees the drop.** With the W decayed, `(t > w+ b, w+ > e+ ve)`, the card reads
  57.12(7) fb here.
- **Card 98 on MadGraph 3.7.1 needs a renamed model** (see Found). MadGraph ran on a scratch copy
  of the model whose antiparticles are named `~` instead of `*`, with the gridpack's own param and run
  cards (`gridpack = False`, `use_syst = False`). vibegraph ran on the model as shipped. The gridpack's
  own number, from 2.9.18, is 1220.2(3.0) zb.
- As shipped, cards 98 and 99 are refused with the message above.

## Unchanged cards

The starting commit's binary against this change before the merge: the 104 cards of the decay-chain and s-channel
censuses, enumerated. 77 give equal SHA-256 of `diagrams.bin.zst` and of `diagrams.json`, 15 are
refused by both, and 12 were refused and are now accepted, all for a dropped decay. No
format number moves.

## What the tests see

| test | compares | cannot see |
|---|---|---|
| `decay_chain_census_matches_madgraph`, 14 new cards | which decay goes, at which level, and the assignment after it, with MadGraph's matrix elements | whether anything was said |
| `single_pairing_matches_the_madgraph_census` | the symmetry factor, with every decay dropped too | the same |
| `a_dropped_decay_is_named_with_the_parentheses_that_keep_it` | the warnings of the binary | whether the drop is MadGraph's |
| `lines_made_equal_by_their_dropped_decays_are_refused_with_them` | the refusal through the binary | the same |
| `a_subprocess_reached_from_two_lines_is_refused`, `lines_equal_only_after_a_drop_…` | every form of the message: equal lines, partial overlap, one number, after a drop | what MadGraph does; that is measured above |
| `dropped_decay_rows` | σ with MadEvent | an effect below about 0.3 % |

Mutations, before the merge with D1 and V1, each run against the census, `diagrams` and `cli_dropped_decay`:

| mutation | tests that fail |
|---|---|
| nothing dropped | both census tests |
| a decay of a beam particle dropped too | `decay_chain_census_matches_madgraph` |
| a label dropped whole | both census tests |
| no warning for a beam particle | `a_dropped_decay_is_named…` |
| the warning without the parentheses to write | the same |
| equal lines of different numbers accepted | the census, the two refusal tests, the CLI one, `one_assignment_on_two_lines…` |
| the dropped decays left out of the message | `lines_equal_only_after_a_drop…`, the CLI one |
| one number's text on every pair | `a_subprocess_reached…`, the CLI one |
| the shared subprocesses not counted | `a_subprocess_reached…` |
| after the merge: a dropped decay's `$` list kept | `lines_sharing_a_process_number_must_share_the_list` |

**Tests changed.** The census required a card with a dropped decay to be refused; it now compares it
with MadGraph, and requires a refusal where MadGraph holds one process twice.
`a_subprocess_reached_from_two_lines_is_refused` checks the new message on seven cards.

## With D1 and V1 merged

- **A dropped decay's `$` list is dropped too.** It marked no line, but it still counted among the card's
  lists. That refused the card for reweighting (`ForbiddenSChannel`), and refused two lines of one `@N` whose
  lists differed only there (`MixedOnShellVeto`). `LineLists::of_process` now leaves it out, and the lists
  of the decays nested in it. It reads the process's labels, not its subprocesses: where a label names the
  particle and no subprocess has it, the list stays and marks nothing.
- **Each card gets one refusal.** V1's two are about two decays on **one** line and come up while that line is
  enumerated. The equal-lines message is about **two** lines and comes after. Run through `enumerate` and
  `integrate`:

| card | refused by |
|---|---|
| `z z, z > e+ e- $ h, z > e+ e-, z > mu+ mu-`, written twice | V1's, two decays with different lists |
| `z h, h > b b~ $ z` and the same with `$ h`, one `@N` or two | the equal-lines message, not `MixedOnShellVeto`, whose advice (other numbers) would lead to it |
| `t t~, t > w+ b, w+ > e+ ve $ z, w+ > e+ ve $ h` | nothing: both are dropped before V1's check |

`onshell::tests::lines_sharing_a_process_number_must_share_the_list` holds the first point; `cli_dropped_decay`
holds that such a card is accepted.

## Signatures changed

- `DiagramError::DuplicateSubprocess` holds a `Box<DuplicateSubprocess>` instead of three strings.
- New: `diagrams::DuplicateSubprocess { first, second, subprocesses }` and
  `diagrams::RepeatedLine { position, number, process, dropped }`.

## Gate

On `a6064cbc`, with the integration branch at `54061a41` (D1 and V1 in) merged. The commit after it changes
only this report.

| command | result |
|---|---|
| `cargo fmt --all --check` | ok |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok |
| the same with both `extended-validation` features | ok |
| `cargo test --workspace --no-fail-fast` | 2739 passed, 0 failed, 32 ignored |
| `cargo test --locked --workspace --no-fail-fast`, second checkout without the submodule | 2739 passed, 0 failed, 32 ignored |
| `pixi run --skip-deps validate-diagrams` | 63 passed, 0 failed |
| `cli_decay_chain`, `cli_decay_chain_events`, `cli_onshell_veto`, `cli_refused_card_sigma`, `cli_refused_card_sigma_proton`, `cli_dropped_decay`, with `--profile release-debug --features extended-validation` | 2, 7, 4, 2, 3 and 2 passed, 0 failed |
| `python3 scripts/kb.py lint` | 0 errors |
| `bash scripts/check-tracked-files.sh` | ok |

Not run: `validate-amplitudes`, `validate-sigma`, `pixi run validate` and the long tiers. The stitched diagrams of every
card accepted before are unchanged (above), so no amplitude moves.

## The item

`decay-chain-without-nested-parentheses-refused`:

| clause | state |
|---|---|
| MadGraph's reading is established from its output for the LQLQ card | met: dropped, on 3.7.1 and in the gridpack |
| vibegraph matches it, with a warning if MadGraph drops | met |
| an LQLQToBLTNu card gets past enumeration | **not met as shipped**, by decision P17: the card's lines are equal in pairs. With the duplicates removed it enumerates and agrees with MadGraph |

## Found

- **MadGraph 3.7.1 cannot load the model of cards 98 and 99.** It rejects an antiparticle name ending in
  `*` (`antiname cannot be changed: r2p23* is not a valid particle name`), and the card then fails with
  `No particle r2p23* in model`. 2.9.18 takes it. A reference for these cards on 3.7.1 needs the renamed
  copy.

## Concepts corrected

- [decay chains](../../../process/decay-chains.md): the rule for a dropped decay; it is off the
  list of refusals; the census counts.
- [proc-card grammar](../../../process/proc-card-grammar.md): when MadGraph refuses two equal lines and
  when it adds them, and what the message here says.
- [s-channel restrictions](../../../process/s-channel-restrictions.md): two equal lines under one number.
- [supported-card check](../../../process/supported-card-check.md): the drop is a warning, not a refusal.
