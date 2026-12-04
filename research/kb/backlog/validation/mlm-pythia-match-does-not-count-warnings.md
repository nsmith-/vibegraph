---
type: Backlog Item
title: "The MLM Pythia matching run does not count Pythia's warnings"
description: "mlm_match.cc reports events read but not Pythia's printed warnings, so a no-LHEF-warning check needs a separate showers-off reader. Sprint M's O7 read used o7check.py for it."
area: validation
state: open
priority: low
closes_when: "validate-mlm-pythia records the count and the text of Pythia's Warning, Error and Abort lines for each file in mlm_pythia.json. The normal end-of-file abort is separated out."
blocked_by: []
opened: 2026-12-05
tags: [pythia, mlm, lhef, oracle]
generated: {by: claude-code/claude-opus-5-5, at: 2026-12-05}
---
Sprint M's O7 read on #254 had to check that Pythia reads quota files, copy
markers and the closing record with no LHEF warning. `mlm_match.cc` read every
file to completion but kept no tally of Pythia's messages. So the "no warning"
result came from a separate showers-off reader, `o7check.py`, compared line for
line against a MadEvent file.

A future change to the LHEF writer would be checked only by the matched run,
unless that run records what Pythia printed.
