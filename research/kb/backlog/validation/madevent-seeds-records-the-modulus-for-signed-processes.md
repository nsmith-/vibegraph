---
type: Backlog Item
title: "madevent_seeds.sh records the integral of the modulus where a process is signed"
description: "The script reads the first column of results.dat, which for a process with negative weights is the integral of |σ| and not σ. A banked reference for an interference made with it would be wrong."
area: validation
state: open
priority: medium
closes_when: "The script records σ and the modulus by name, refuses or reports a difference between them, and every committed reference made with it is checked for a signed process."
blocked_by: []
opened: 2027-01-02
tags: [madevent, reference, interference, signed-weights, tooling]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: k1, resource: "../../sprints/v06-backlog-sweep/sessions/K1-report.md", title: "K1 report, sprint P, Found"}
---
Found by K1, which read the signed column by hand for cards 425 and 427. No committed row is known to be affected, and none was checked.
