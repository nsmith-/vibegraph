---
type: Backlog Item
title: "A failing cli_batch_stop test leaves its endless integrate child running"
description: "Two such children held two cores for 26 minutes after the test had timed out. The test's Run type has no Drop that kills the child."
area: hygiene
state: open
priority: low
closes_when: "A cli_batch_stop test that panics leaves no child process, shown by making one fail."
blocked_by: []
opened: 2027-01-02
tags: [tests, child-process, signals]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: src, resource: "../../sprints/v06-backlog-sweep/sessions/I1-report.md", title: "I1 report, sprint P, Found 5"}
---
Related: [second-signal-test-races-under-load](second-signal-test-races-under-load.md).
