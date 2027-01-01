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
Drafted by `vg-planner` from the items' files. The orchestrator adds what its
wave-1 sessions turn out to need, then sends it **once**. It asks for copying
and looking up only: no runs, no builds.

## Files

For each card: the process, run, param and customize cards as the gridpack has
them, its UFO model if it is not MadGraph's own, and its LHAPDF set's id. They
go to one branch of `nsmith-/vibegraph-valdb`, `steering/sprint-p-inputs`,
with a directory per card number. CMS's PDF sets are not copied.

| For | Cards | Needed by |
|---|---|---|
| Low-mass Drell–Yan + 1 jet | 408, 410 | L1 |
| aQGC ZlepZhadJJ | 195 | L2 |
| VLF 4321 → 4b | 787, 142, 786 | L3 |
| LQLQToBLTNu | M2400 and M2600 | L4 |
| Interference-only VBS | 709, 764, 760, 136, 726 | I1 |
| HNL chains | 84, 438 | D1 |
| TypeIII, LQ S3, suu, VLQ → ττ, one each | 112, 100, 114, 498 | D1 |
| mmnl floor | 57, 328 | T1 |
| Z → νν without a τ floor | 351, 199, 1006 | T1 |
| Missing-ET cut | 154, 870 | K1 |
| Photon isolation | 425, 427 | K1 |
| The two Wto2Q-3Jets HT cards refused on a `$` veto | HT-400to800, HT-800to1500 | V1 |
| ssWW enumeration | 703 | E1 |
| Records cut by the 10 MiB cap | 51, 14 | M2 |

Card 986's inputs are already there (`steering/card-986-inputs`).

## Facts

1. For each card above: MadGraph's version, its σ and error, and whether that
   is a survey or a refined result.
2. LQLQToBLTNu: the gridpack's subprocess list, which shows whether the W is
   decayed.
3. Cards 408 and 410: MadGraph's σ per subprocess directory, if the gridpack
   keeps `results.dat`. The same for 195 and 787.
4. Card 195: σ and error of every seed already on record, per vibegraph version.
5. Cards 709, 764, 136 and 726: the last printed iteration table, if the logs
   were kept.
6. The instrumented `uux_to_ccx_emmm_qcd0` cluster dump (`output/ktdump`, listed
   in `validation/madgraph/kt_cluster_dump_manifest.json`): if it is on the
   host, this row's files on the same branch when they fit. Otherwise S1
   regenerates them.

If an entry is not on the host or takes more than a lookup, it is skipped and
the answer says so.
