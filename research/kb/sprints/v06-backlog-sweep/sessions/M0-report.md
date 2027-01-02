---
type: Session Report
title: "M0 report: design of one stored maxima scan for every production job"
description: "Design of vibegraph scan-maxima, grid format 31 and generate's two new numbers. On three grids, jobs that each rescan give the same rare-weight shares as jobs sharing one scan: the item's merging bias is absent because overweights are written as copies. A refusal threshold would add a bias. Lint clean; no Rust changed."
status: draft
tags: [unweighting, maxima, generate, artifact, sprint-p, report]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
measured:
  host: "cloud container, linux-64, 4 cores, 2027-01-01 and 02"
  commit: "f543d963 plus an uncommitted probe (described below)"
  command: "under 'How the numbers were taken'"
sources:
  - {id: brief, resource: "M0.md", title: "M0 brief"}
  - {id: design, resource: "../../../events/production-maxima-scan.md", title: "The design"}
---
The deliverable is [the design](../../../events/production-maxima-scan.md). No
Rust changed, so the cargo gates were not run. This report holds what the design does not:
the evidence on the item, how the numbers were taken, and what was found beside them.

## The item, clause by clause

`stored-maxima-scan-chosen-once` stays open for M1. Of its `closes_when`:

| Clause | State |
|---|---|
| a command that scans an existing grid and stores the result | designed (§1, §3, §7) |
| `generate` reads it by default | designed (§2) |
| the two reported numbers | designed (§4) |
| the refuse-above-a-threshold question | answered: no (§5), for the orchestrator to confirm |

## The item's premise does not hold as written

The item says that jobs with maxima of their own under-count rare large weights
once merged. On three grids they do not. The
share of the merged sample above 4 times a fixed reference, in per cent of the cross section:

| Grid (truncation 0, `share`) | independent pools | each job its own scan | one scan shared |
|---|---|---|---|
| DY, 800 jobs of 1000 | 0.089 ± 0.003 | 0.094 ± 0.007 | 0.092 ± 0.006 |
| tt, 400 jobs of 2000 | 0.130 ± 0.007 | 0.142 ± 0.011 | 0.151 ± 0.010 |
| ee, 400 jobs of 2000 | 0.341 ± 0.019 | 0.332 ± 0.019 | 0.335 ± 0.016 |

The overweight copies make each job fair on its own. Larger regions agree as well (design,
"What the measurements say").

What a stored strict scan does buy is fewer copies, one scan instead of one per job,
and an acceptance known before the production. Those are reason enough to build it, and
they are what its documentation should claim.

The deficit the item describes is real for a sample whose repeated events were
dropped, or cut to one record each. A downstream step that removes events with equal
kinematics does that. Worth asking `vg-simshop`: what was observed, and does
anything downstream drop copies?

## How the numbers were taken

Three grids, integrated with the release binary of f543d963,
`integrate proc.dat --run-card run.dat --out out --fixed-budget --neval N --niter 8
--seed 11`:

| Grid | Process | Cuts | N | σ | channels | χ²/dof |
|---|---|---|---|---|---|---|
| ee | `e+ e- > u u~ g g`, 500 GeV | `ptj 20`, `pta 10`, `drjj 0.4`, `draj 0.4` | 40 000 | 89.19 ± 0.31 fb | 16 | 0.31 |
| DY | `p p > e+ e-` and `+ j`, 13 TeV | `ptj 80`, `mmll 50` | 60 000 | 685.0 ± 1.3 pb | 7 | 0.13 |
| tt | `p p > t t~` and `+ j`, the `pp_to_ttx_0j1j_mlm` run card | MLM | 60 000 | 1.0922 ± 0.0019 nb | 18 | 1.07 |

PDF set `NNPDF23_lo_as_0130_qed`, from the repository's fetch.

**The probe** was a module under `generate`, called where `generate` would sample, in a
scratch worktree. It uses the library's own scan streams, `MaxRule::apply`,
`Unweighter::from_stored`, blocked accept/reject pass, `part_quotas` and
`stochastic_multiplicity`, and writes no events.

- *Copies:* ten scan seeds. For each, one scan at `share*16`, whose prefixes are the
  smaller budgets, as in the product. A job per strategy, truncation and budget is read at
  1000 and at 10 000 events.
- *Merging:* productions of 20 or 40 jobs, twice over: each job on a scan of its own seed,
  and all jobs on one. The same job seeds serve both. An event's region is
  its raw weight over a fixed reference, the 1% maxima of a `share*64` scan
  (`share*16` for tt), so it does not depend on the maxima under test.
- *True shares:* weighted averages over independent pools of the reference's size.

**Seen with the released binary too**, without the probe (`generate --rescan` at 10 000 events
on the ee grid, `--seed` 1, 2, 3): 66, 59 and 100 duplicates at 0.003 and `share`; 12, 11
and 11 at 0 and `share*16`. This is that check, about two minutes from the repository root on a
release build. Each line is the recipe, the seed, `duplicates`, `events_drawn` and `pull`:

```bash
V=${V:-target/release/vibegraph}; D=$(mktemp -d)
printf 'import model sm\ngenerate e+ e- > u u~ g g\n' > $D/p.dat
printf '0 = lpp1\n0 = lpp2\n250 = ebeam1\n250 = ebeam2\n20 = ptj\n10 = pta\n0.4 = drjj\n0.4 = draj\n' > $D/r.dat
$V integrate $D/p.dat --run-card $D/r.dat --neval 40000 --niter 8 --fixed-budget --seed 11 --out $D/g --no-network --no-tui >/dev/null 2>&1
G=$D/g/grid.bin.zst
for r in "0.003 share" "0 share*16"; do set -- $r; for s in 1 2 3; do
$V generate $G --nevents 10000 --seed $s --max-truncation $1 --scan-points "$2" --rescan --no-network --output-ldjson -o $D/e.lhe --force 2>/dev/null | grep '"kind":"result"' | python3 -c "import sys,json;r=json.loads(sys.stdin.read());print('$r',$s,r['duplicates'],r['events_drawn'],'%.3f'%r['pull'])"
done; done
```

What these cannot see: a region that the grids themselves never sample, and a
bias common to the weighted pools and the jobs.

**Help order.** In a second scratch worktree, `scan-maxima` was registered with the option
list of the design. Without a pinned order, 111 lines changed in other
commands' `--help`. With `display_order` from 900 up on each global argument, one line was
added to the command list and no other command changed. Pinning alone moves 130 lines
against today.

## The layout sent to M2

Sent on 2027-01-01 and logged by the orchestrator. The artifact layout is unchanged. Two
changes to the ldjson keys, made on the orchestrator's review: inside `maxima_scan`, the
boolean `chosen` became the string `origin` (`integrate`, `scan-maxima`, `generate`), and `generate`'s
result gains a top-level `max_scale`. M2 must keep that key free too.

## Gate

- `python3 scripts/kb.py lint`: `0 errors, 11 warnings`, every warning on a backlog item this session did not touch
- Cargo lines: skipped, no Rust changed (`git diff --stat f543d963 -- '*.rs' '*.toml'` is
  empty but for what the integration branch brought).

## Concepts corrected

None. The design lists those M1 makes false or finds stale.

## Decisions wanted

1. **No refusal above a threshold** (§5), and no option for one.
2. **Defaults of a bare `scan-maxima`:** truncation 0 and `share*16`. The dearest choice
   that was measured, 3.4 to 4.2 times the trials of today's default.
3. **A new comment pair in the closing record and one header line** in every event file,
   also for unchanged command lines. Event records do not change. A consumer that
   compares whole files will see it.
4. **A warning, not a refusal**, where an explicit flag overrides a chosen scan (§2).

## Found

- `events/unweighting.md`, "Stored maxima", says that `integrate` scans at 1% truncation. The
  code uses `default_max_rule(Quota)`, 0.003, and the CLI overview says so.
- `docs/src/cli/overview.md` says that `share*K` "barely moves the copy share". True under
  a truncation of 0.01, half true at 0.003, false at 0, where `share*16` has a sixth of
  `share`'s copies.
- `IntegrateArtifact::write_to_path` is not atomic: an interrupted `integrate --force`
  over a good grid destroys it. M1's change of the writer covers it (§7).
- `vibegraph-lib/src/generate.rs`: the doc comment of `stored_budget` begins with a
  sentence of another function's, and `describe_scan_budget` carries two first lines.
- The run-to-run spread of the expected acceptance is large at the default recipe (a
  standard deviation of 24% of itself on tt, 22% on ee, 9% on DY, over scan seeds). The scan that `integrate`
  happens to store therefore sets a production's cost to that precision. Now it
  is at least printed.
