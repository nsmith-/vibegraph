---
type: Validator Request
title: "Sprint P: the one early request to vg-validator"
description: "Cards, models and recorded facts that only the validator's host has, asked for once in wave 1. Files go to a private valdb branch; facts come back in one message."
status: draft
tags: [validator, cards, gridpacks, sprint-p]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-01}
sources:
  - {id: valdb, resource: "https://github.com/nsmith-/vibegraph-valdb", title: "vibegraph-valdb (private): steering code and card inputs"}
---
Drafted by `vg-planner` from the items' files and completed by the orchestrator
on 2027-01-01, then sent **once**, through `vg-planner`. It asks for copying and
looking up only: no runs, no builds.

What the orchestrator changed: families are asked for in full where an item's
`closes_when` counts cards; card 894 was added for M3; and the facts asked about
cards 408 and 410 were reduced, because their 3.7.1 reference is on record
([MadGraph defects](../../validation/madgraph-defects.md)).

## Files

For each card: the process, run, param and customize cards as the gridpack has
them, its UFO model if it is not MadGraph's own, and its LHAPDF set's id. They
go to one branch of `nsmith-/vibegraph-valdb`, `steering/sprint-p-inputs`,
with a directory per card number. A model shared by several cards is copied
once, under `models/`, and named in each card's directory. CMS's PDF sets are
not copied.

**In order of need.** Push after each block. A block that is missing is no
reason to hold the next one.

| Block | For | Cards | Needed by |
|---|---|---|---|
| A | Low-mass Drell–Yan + 1 jet | 408, 410 | L1 |
| A | aQGC ZlepZhadJJ | 195 | L2 |
| A | VLF 4321 → 4b | 787, 142, 786, 788 | L3 |
| A | LQLQToBLTNu | M2400 and M2600 | L4 |
| B | mmnl floor | 57, 58, 328, 329 | T1 |
| B | Z → νν without a τ floor | 351, 199, 200, 1006–1010 | T1 |
| B | Missing-ET cut | 154, 155, 870–874 | K1 |
| B | Photon isolation | 425, 427 | K1 |
| B | Interference-only VBS | 709, 764, 760, 136, 726 | I1 |
| B | g2HDM with χ²/dof up to 6e10 | 894 | M3 |
| C | HNL chains | 84, 85, 438–442 | D1 |
| C | TypeIII | 112, 113, 539–543 | D1 |
| C | LQ S3 | 100, 101, 478–482 | D1 |
| C | suu | 114, 115, 551–555 | D1 |
| C | VLQ → ττ | 498–507 | D1 |
| C | The two Wto2Q-3Jets HT cards refused on a `$` veto | HT-400to800, HT-800to1500 | V1 |
| C | ssWW enumeration | 703 | E1 |
| C | Records cut by the 10 MiB cap | 51, 14 | M2 |

Card 986's inputs are already there (`steering/card-986-inputs`).

## Facts

1. For each card above: MadGraph's version, its σ and error, and whether that
   is a survey or a refined result.
2. LQLQToBLTNu: the gridpack's subprocess list, which shows whether the W is
   decayed.
3. Cards 408 and 410: whether the MadGraph 3.7.1 regeneration of 2026-11-22
   (0.37578 ± 0.00037 and 0.016913 ± 0.000019 pb) kept its `results.dat` per
   subprocess directory. If so, those values. Its run card is enough otherwise.
4. Cards 195 and 787: MadGraph's σ per subprocess directory, if the gridpack
   keeps `results.dat`, and any 3.7.1 reading of either card.
5. Card 195: σ and error of every seed already on record, per vibegraph version.
6. Cards 709, 764, 136 and 726: the last printed iteration table, if the logs
   were kept.
7. Card 894: the printed iteration table of one v0.2.2 run with the large
   χ²/dof, if the log was kept.
8. The instrumented `uux_to_ccx_emmm_qcd0` cluster dump (`output/ktdump`, listed
   in `validation/madgraph/kt_cluster_dump_manifest.json`): if it is on the
   host, this row's files on the same branch when they fit. S1 is regenerating
   it meanwhile.
9. Cards 154, 155 and 870–874: the PDG codes of the final state, and the difference
   between the gridpack's `SubProcesses/cuts.f` and `setcuts.f` and the same
   files of its MadGraph version. Stock MadGraph counts only neutrinos as missing
   ET, which does not explain these cards
   ([P4](decisions/P4-misset-counts-neutrinos-and-refuses-other-invisibles.md)).

If an entry is not on the host or takes more than a lookup, it is skipped and
the answer says so.

## The answer

It arrived on 2027-01-02, relayed by `vg-planner`: branch `steering/sprint-p-inputs` of `nsmith-/vibegraph-valdb` at `030510f`, directory
`steering/sprint-p-inputs/`. Its `README.md` and `facts/README.md` describe the files. One directory per card number: `InputCards/` is what CMS
shipped, `mg/` what MadGraph ran with, `info.json` the version, model and σ. Models are under `models/`. All of it is
private ([dispatch](sessions/dispatch.md), "Private inputs").

- LQLQToBLTNu M2400 and M2600 are cards **98** and **99**. Wto2Q-3Jets HT-400to800 is **54**, HT-800to1500 is **53**.
- Every MadGraph σ on record is a survey without a refine (`facts/mg_reference.tsv`).
- **Fact 9: CMS patches `setcuts.f`.** The file is the same on all seven bbDM cards, and its one real change marks PDG 52 as
  `is_a_nu`. The orchestrator read the diff. See [P4](decisions/P4-misset-counts-neutrinos-and-refuses-other-invisibles.md).
- Cards 709 and 760 are the same card, and so are 425 and 427.
- Not available: 3.7.1 readings of 408, 410, 195 and 787, and the kT dump (S1 regenerated that one).

