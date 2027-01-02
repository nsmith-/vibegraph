---
type: Backlog Item
title: "An NLO run with a beam parton that is not a jet prints a wrong number"
description: "With b in the proton's list and not in the jet's, p p > e+ e- j [QCD] runs to the end and prints 1180 ± 220 pb where the answer is about 340: a splitting is left uncancelled and nothing says so."
area: validation
state: open
priority: high
closes_when: "A [QCD] process whose beam and jet multiparticles differ in massless partons is refused by name, or shown to be computed correctly, with a test on the card that printed 1180 pb."
blocked_by: []
opened: 2027-01-02
tags: [nlo, fks, cards, multiparticles, silent-wrong-answer]
generated: {by: claude-code/claude-fable-5-2, at: 2027-01-02}
---
Found while running five flavours with the top in the loops (report:
`research/kb/sprints/massive-loops-higgs-jet/sessions/M3-report.md`). The whole
excess is in the real emission minus its counterterms. The session takes the
uncancelled `g > b b~` to be the cause and did not trace it, nor look at what
aMC@NLO does with the same card. Such a line is not infrared safe; a card written
for four-flavour jets with a five-flavour proton is an easy mistake, so this is a
wrong number one command away from a correct one.

Also from that report, smaller: `import model sm-no_b_mass` with a `[QCD]` process
asks for `maxjetflavor = 5` before anything else, where aMC@NLO sets it from the
process when it writes the card.
