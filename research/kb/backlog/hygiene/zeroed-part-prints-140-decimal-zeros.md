---
type: Backlog Item
title: "The σ of a zeroed part prints some 140 decimal zeros"
description: "An error near 1e-146 makes integrate print the value with as many decimals as the error asks for."
area: hygiene
state: open
priority: low
closes_when: "A part whose σ and error are zero to rounding prints as zero, and a test pins the line."
blocked_by: []
opened: 2027-01-02
tags: [cli, output]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
`integrate::measurement` in `vibegraph-cli/src/integrate.rs`. Found by sprint P's M2.
