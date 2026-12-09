---
type: Backlog Item
title: "The kt-cluster dump manifest's sha256 values are stale, so every regeneration rewrites them"
description: "kt_cluster_dump_manifest.json was last regenerated before the ktdump wrapper patches grew, so each regeneration changes every sha256 with identical coverage. Nothing reads the hashes."
area: hygiene
state: open
priority: low
closes_when: "The manifest's hashes are regenerated from the current wrapper patches and either checked by validate-kt-cluster or removed from the manifest, with the kt-cluster dump oracle concept saying which."
blocked_by: []
opened: 2026-12-09
tags: [kt-cluster, manifest, validation, reproducibility]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-09}
sources:
  - {id: oracle, resource: "../../validation/kt-cluster-dump-oracle.md", title: "The kt-cluster dump oracle"}
---
Found by the M3 session in PR #317, which makes the kt-dump replay check
numeric. `validation/madgraph/kt_cluster_dump_manifest.json` was last
regenerated in 41dbccc7 (2026-08-03). PR #14 (ae3c33d0) then extended the ktdump
wrapper patches: CONST2, Q2BCK, a per-event directory, and a census header.

A regeneration on the M3 matched the committed manifest in every field except
sha256. No gate reads the hashes, so they pin nothing reproducible.
