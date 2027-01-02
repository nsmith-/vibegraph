---
type: Backlog Item
title: "UFO objects other than parameters are still passed over silently under a loop or try"
description: "A Particle, Vertex, Coupling, Lorentz, CouplingOrder or Propagator defined under for, while, with, try or a function is not read and not refused; only Parameter is refused there."
area: hygiene
state: open
priority: medium
closes_when: "Each of the six constructors outside the statements the loader reads is refused by name and line, each with a test, and the propagator forms the loader does not read ({0: 'U'}, a list whose first entry is not Prop.X) are refused too."
blocked_by: []
opened: 2027-01-02
tags: [ufo, refusal]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
`refuse_conditional_definitions` (`ufo/mod.rs`) walks only `if`. MadGraph runs the files as
Python, so an object defined in a loop exists there and is missing here, with no message.
`ast_util::unread_constructor_calls` takes the constructor's name and already serves
`Parameter`.

The two propagator forms still read as "no propagator".

Found by sprint P's [U1](../../sprints/v06-backlog-sweep/sessions/U1-report.md).
