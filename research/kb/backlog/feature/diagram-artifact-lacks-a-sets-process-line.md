---
type: Backlog Item
title: "A diagram artifact does not say which process line a set came from"
description: "It stores the line's @N only. A run started from one cannot give neighbouring lines with the same number their own σ, and the record says so."
area: feature
state: open
priority: low
closes_when: "The diagram artifact stores the line of each set, and a run started from it reports σ per line for lines that share a number."
blocked_by: []
opened: 2027-01-02
tags: [artifact, process-lines, result-record]
generated: {by: claude-code/claude-opus-5-6, at: 2027-01-02}
---
Found by sprint P's M2. The record then has a null σ for these lines, with their joint σ and the reason
`lines_share_process_number`. Starting from the process card is not affected.
