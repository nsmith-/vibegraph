---
type: Backlog Item
title: "release/v0.2 publishes without the Latest rule"
description: "A tag runs the release.yml of its own commit, and release/v0.2 does not pass --latest, so the next v0.2.x tag could still take GitHub's Latest flag."
area: hygiene
state: open
priority: medium
closes_when: "release.yml on release/v0.2 passes --latest from scripts/release-latest.sh with a full-history checkout, and the script and its self-test are on that branch; or the v0.2 line is declared closed."
blocked_by: []
opened: 2027-01-02
tags: [release, ci, release-branches]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
`main` sets the flag only on the highest final version
([release binaries](../../tooling/release-binaries.md)). A tag on `release/v0.2` runs that
branch's own `release.yml`, which was read on 2027-01-02 and has no `--latest`. It must close
before the next v0.2.x tag. The change to copy is in `release.yml`'s `publish` job,
`scripts/release-latest.sh` and `scripts/test-release-latest.sh`.

Found by sprint P's [G1](../../sprints/v06-backlog-sweep/sessions/G1-report.md).
