---
type: Backlog Item
title: "cli_batch_stop::a_second_signal_takes_the_default_action fails intermittently under load"
description: "The test sends two SIGTERMs 100 ms apart. It failed in a workspace run and in 1 of 6 repeats on a loaded machine, 0 of 6 at low priority; two sessions saw it independently."
area: hygiene
state: open
priority: low
closes_when: "The test waits for evidence that the first signal was handled before sending the second, and 50 repeats under load pass."
blocked_by: []
opened: 2027-01-01
tags: [tests, flaky, signals]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-01}
sources:
  - {id: r6, resource: "../../sprints/fxfx-drell-yan/sessions/R6-report.md", title: "fxfx-drell-yan R6 report, Found 2"}
  - {id: x3, resource: "../../sprints/fxfx-drell-yan/sessions/X3-report.md", title: "fxfx-drell-yan X3 report, Found"}
---
[R6](../../sprints/fxfx-drell-yan/sessions/R6-report.md) (Found 2), [X3](../../sprints/fxfx-drell-yan/sessions/X3-report.md). A possible cause, untested: the kernel merges two
pending signals of the same number.

When it gives up it leaves its `vibegraph integrate` child running without end
(two of them took a core and a half for an hour in one session;
[E2](../../sprints/fxfx-drell-yan/sessions/E2-report.md)): the test waits 60 s for
the first iteration of 20 million points, which a busy machine does not finish.
The harness should kill its child when it is dropped, and closing this item
includes that.
