---
type: Backlog Item
title: "--version can name the wrong commit when two worktrees share one CARGO_TARGET_DIR"
description: "vibegraph-cli's build.rs reruns git describe only when the watched HEAD and refs change. A second worktree built into the same target dir kept the first's v0.4.0-7-g159f032a."
area: hygiene
state: open
priority: low
closes_when: "A binary built from a second worktree into a shared target dir reports that worktree's describe string, pinned by a test or a documented check; or build.rs documents the limitation and the bench scripts use separate target dirs."
blocked_by: []
opened: 2026-12-09
tags: [build, version, worktree, provenance]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
---
Found by `vg-validator` (2026-12-09), when timing #306 against main. Both
release binaries were built in turn into one `CARGO_TARGET_DIR` and both printed
`v0.4.0-7-g159f032a`. The #306 binary was still a #306 build: its hash
differed, and its log compiled from the #306 worktree.

`vibegraph-cli/build.rs` emits `rerun-if-changed` on the git dir's `HEAD` and
`refs`. Each linked worktree has its own git dir, and cargo's fingerprint for
the build script does not change when the source path does. So the cached
describe output is reused. A timing record that cites `--version` can
therefore name the wrong commit.
