---
type: Backlog Item
title: "A param card that MadGraph wrote is refused when a restriction merges two parameters"
description: "MadGraph writes only the first of a merged pair into param_card.dat. The second keeps the restriction's value here, and the card is refused as splitting the pair. It stops six CMS TypeIII cards."
area: feature
state: open
priority: medium
closes_when: "A param card without the second parameter of a merged pair gives both the first one's value, as MadGraph reads it, a card that sets both to different values stays refused, and one TypeIII card passes integrate --check as supplied."
blocked_by: []
opened: 2027-01-02
tags: [param-card, restriction, merged-parameters, cms, typeiii]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
sources:
  - {id: d1, resource: "../../sprints/v06-backlog-sweep/sessions/D1-report.md", title: "D1 report, sprint P, 'The 38 CMS cards' and 'Found in the last part'"}
---
Cards 113 and 539 to 543 set `mtr`, which the restriction merges with `mtrm`. The refusal is `CardError::SplitsMerged`, and its message says that the card sets `mtrm`, which it does not. With
the line added, the cards pass. Place: `ufo/bind.rs`. Cards 113, 539 and 542 also name a restriction file that the private inputs lack.
