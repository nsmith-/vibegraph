---
type: Backlog Item
title: "from_topology_ladder and from_topology_tchannel accept a massless pole that breaks the channel's density"
description: "Both constructors are public and take the pole as given; with a bare massless pole the channel's density does not describe its draw. Production channels apply a floor, and only tests call these two."
area: hygiene
state: open
priority: low
closes_when: "Both constructors apply the pole floor that spine_chain applies, or are narrowed to tests and state the hazard; and lane_tests' mixed-remainder ladder has a regulated pole and a tolerance measured for it, so that it compares all its draws and not 6 of 192."
blocked_by: []
opened: 2027-01-02
tags: [phase-space, t-channel, visibility, tests]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
`spine_chain` raises every rung's pole to at least 1e-3 of a scale, so no production channel
draws on a rounding residue. `DiagramChannel::from_topology_ladder` and
`from_topology_tchannel` do not: on the test-local ladder of `lane_tests`, the walk weight and
`1/density` disagree at 2240 of 4000 points.

Regulating that ladder's pole is not free: at 1 and 80.4 GeV the lane and scalar weights differ by
5.3e-11 and 4.1e-12, over that test's 1e-12.

Found by sprint P's [C1](../../sprints/v06-backlog-sweep/sessions/C1-report.md).
