---
type: Backlog Item
title: "integrate's info-level compile lines scale with the subprocess count"
description: "Each subprocess logs colour-flow, order-split and op-count lines at info; on VBFRadion cards this overran the 1k scan's 10 MB stdout cap, so runs that exited 0 lost their result record."
area: hygiene
state: open
priority: low
closes_when: "At the default log level, integrate's compile commentary is a bounded summary independent of the subprocess count (per-subprocess lines at debug), and a test pins the line count on a many-subprocess card."
blocked_by: []
opened: 2026-12-05
tags: [logging, ldjson, gridpack, compile]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
`vibegraph-lib/src/helas/eval/compile.rs` logs, at `info` and once per
subprocess, its colour-flow count and CF matrix size, the coupling-order split
when there is one, and the compiled op count. With `--output-ldjson` those
lines go to stdout next to the result record. On v0.3.0's 1k gridpack scan,
VBFRadion cards 635, 636 and 638 exited 0 after about 1010 s, but their stdout
passed the scan proxy's 10 MB cap. The result record was cut off, and the
runs were recorded as errors.

The cap belongs to the batch tooling, but the line volume is vibegraph's: the
commentary grows with the number of subprocesses, not with anything a user reads
line by line. A per-run summary at `info` (subprocess count, total ops, the
largest colour basis) with the per-subprocess lines at `debug` keeps the
information and bounds the stream.
