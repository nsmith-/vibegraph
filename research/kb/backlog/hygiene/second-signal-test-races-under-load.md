---
type: Backlog Item
title: "The second-signal test can fail on a loaded machine"
description: "a_second_signal_takes_the_default_action sends two signals 100 ms apart. If the process is not scheduled between them they merge, and the run exits with 1. Seen once in 81 runs."
area: hygiene
state: open
priority: low
closes_when: "The test waits for the first signal to be seen before it sends the second, or shows by another means that both arrived; and it passes with the process paused in between."
blocked_by: []
opened: 2027-01-02
tags: [tests, signals, flaky]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
`vibegraph-cli/tests/cli_batch_stop.rs`. Found by sprint P's M2 under two suites at once, and reproduced on the sprint's
starting commit by pausing the process while both signals arrive. Not a defect of the program.

**A second race (sprint P's P1, 2027-01-02).** The first signal can also land between the progress event and the run's check for a stop. With a sleep of
60 ms put there, the test fails 3 of 3 with the same message. The first way in `closes_when` does not cure this one. The test failed once in a
hermetic run of P1's, and passed twice when run alone.

**M1 (sprint P) reproduced it:** with the process paused while both signals arrive, main's code at 27a56008 and M1's branch both fail 7 of 8; on an idle machine both pass 10 of 10. Two signals merge when the process is not
scheduled between them, so the test must wait until the first was handled before it sends the second.

**It failed the orchestrator's gate on 6934c8a2** (2027-01-02, load average 12), and passes alone. Because the sprint's pull request should pass its first CI run, the sprint's hygiene review fixes it: wait for the run's own message about the first signal
in place of the 100 ms sleep.
